//! Reads glyphs that have their own colors, such as emoji.

use drawing::{
    Blend, Bounds, Clip, Color, Drawing, Fill, Gradient, GradientLine, Group, Mask, MaskKind,
    Paint, Path, Shape, Stop, Transform,
};
use skrifa::color::{Brush, ColorPainter, ColorStop, CompositeMode};
use skrifa::instance::LocationRef;
use skrifa::metrics::BoundingBox;
use skrifa::{FontRef, GlyphId, MetadataProvider};

use crate::outline::read_outline;

/// The number that fonts use for the color of the surrounding text.
const SURROUNDING_COLOR: u16 = 0xFFFF;

/// Reads a glyph in the units of the font. Glyphs without colors have the one of the text.
pub(crate) fn read_color_glyph(bytes: &[u8], glyph: u16) -> Drawing {
    let Ok(font) = FontRef::new(bytes) else {
        return Drawing::default();
    };
    let limits = font
        .metrics(skrifa::instance::Size::unscaled(), LocationRef::default())
        .bounds
        .unwrap_or_default();
    let mut painter = Painter {
        bytes,
        palette: read_palette(&font),
        transforms: vec![Transform::IDENTITY],
        layers: vec![Group::default()],
        bounds: to_bounds(limits),
    };
    let glyph = GlyphId::from(glyph);
    match font.color_glyphs().get(glyph) {
        Some(colored) => {
            // A damaged glyph is drawn as far as it can be read.
            let _ = colored.paint(LocationRef::default(), &mut painter);
        }
        None => painter.add_fill(glyph, Paint::Color(Color::Surrounding), 1.0),
    }
    painter.finish()
}

fn read_palette(font: &FontRef<'_>) -> Vec<([u8; 3], f32)> {
    font.color_palettes()
        .get(0)
        .map_or_else(Vec::new, |palette| {
            palette
                .colors()
                .iter()
                .map(|color| {
                    let opacity = f32::from(color.alpha) / 255.0;
                    ([color.red, color.green, color.blue], opacity)
                })
                .collect()
        })
}

struct Painter<'a> {
    bytes: &'a [u8],
    palette: Vec<([u8; 3], f32)>,
    /// Each includes the ones before it.
    transforms: Vec<Transform>,
    /// Groups that are not finished, from the outside in.
    layers: Vec<Group>,
    bounds: Bounds,
}

impl Painter<'_> {
    fn finish(mut self) -> Drawing {
        while self.layers.len() > 1 {
            self.pop_clip();
        }
        Drawing {
            bounds: self.bounds,
            shapes: self.pop_shapes(),
        }
    }

    fn pop_shapes(&mut self) -> Vec<Shape> {
        self.layers.pop().unwrap_or_default().shapes
    }

    fn transform(&self) -> Transform {
        self.transforms.last().copied().unwrap_or_default()
    }

    fn add(&mut self, shape: Shape) {
        if let Some(layer) = self.layers.last_mut() {
            layer.shapes.push(shape);
        }
    }

    fn outline(&self, glyph: GlyphId) -> Path {
        read_outline(self.bytes, glyph).transformed(self.transform())
    }

    fn add_fill(&mut self, glyph: GlyphId, paint: Paint, opacity: f32) {
        let fill = Fill {
            path: self.outline(glyph),
            is_even_odd: false,
            paint,
            opacity,
        };
        self.add(Shape::Fill(fill));
    }

    fn push_clip(&mut self, path: Path) {
        self.layers.push(Group {
            clip: Some(Clip {
                path,
                is_even_odd: false,
            }),
            ..Group::default()
        });
    }

    fn color(&self, index: u16, alpha: f32) -> (Color, f32) {
        if index == SURROUNDING_COLOR {
            return (Color::Surrounding, alpha);
        }
        self.palette
            .get(usize::from(index))
            .map_or((Color::Surrounding, alpha), |&(rgb, opacity)| {
                (Color::Rgb(rgb), opacity * alpha)
            })
    }

    fn stops(&self, stops: &[ColorStop]) -> Vec<Stop> {
        let mut stops: Vec<Stop> = stops
            .iter()
            .map(|stop| {
                let (color, opacity) = self.color(stop.palette_index, stop.alpha);
                Stop {
                    offset: stop.offset,
                    color,
                    opacity,
                }
            })
            .collect();
        stops.sort_by(|left, right| left.offset.total_cmp(&right.offset));
        stops
    }

    fn paint(&self, brush: &Brush<'_>, transform: Transform) -> (Paint, f32) {
        let (line, stops) = match *brush {
            Brush::Solid {
                palette_index,
                alpha,
            } => {
                let (color, opacity) = self.color(palette_index, alpha);
                return (Paint::Color(color), opacity);
            }
            Brush::LinearGradient {
                p0,
                p1,
                color_stops,
                ..
            } => {
                let line = GradientLine::Linear {
                    start: [p0.x, p0.y],
                    end: [p1.x, p1.y],
                };
                (line, self.stops(color_stops))
            }
            Brush::RadialGradient {
                c0,
                r0,
                c1,
                r1,
                color_stops,
                ..
            } => {
                let circles = [Circle::new(c0.x, c0.y, r0), Circle::new(c1.x, c1.y, r1)];
                radial_gradient(circles, self.stops(color_stops))
            }
            // PDF has no gradient that goes around a point.
            Brush::SweepGradient { color_stops, .. } => {
                let stops = self.stops(color_stops);
                let middle = stops.get(stops.len() / 2);
                return middle.map_or((Paint::Color(Color::Surrounding), 0.0), |stop| {
                    (Paint::Color(stop.color), stop.opacity)
                });
            }
        };
        let gradient = Gradient {
            line,
            stops,
            transform,
        };
        (Paint::Gradient(gradient), 1.0)
    }
}

impl ColorPainter for Painter<'_> {
    fn push_transform(&mut self, transform: skrifa::color::Transform) {
        self.transforms
            .push(self.transform().after(to_transform(transform)));
    }

    fn pop_transform(&mut self) {
        self.transforms.pop();
    }

    fn push_clip_glyph(&mut self, glyph: GlyphId) {
        self.push_clip(self.outline(glyph));
    }

    fn push_clip_box(&mut self, clip: BoundingBox) {
        let path = Path::rect([clip.x_min, clip.y_min], [clip.x_max, clip.y_max]);
        self.push_clip(path.transformed(self.transform()));
    }

    fn pop_clip(&mut self) {
        if let Some(group) = self.layers.pop().filter(|group| !group.shapes.is_empty()) {
            self.add(Shape::Group(group));
        }
    }

    fn fill(&mut self, brush: Brush<'_>) {
        let (paint, opacity) = self.paint(&brush, self.transform());
        let Bounds {
            min_x,
            min_y,
            max_x,
            max_y,
        } = self.bounds;
        let fill = Fill {
            path: Path::rect([min_x, min_y], [max_x, max_y]),
            is_even_odd: false,
            paint,
            opacity,
        };
        self.add(Shape::Fill(fill));
    }

    fn fill_glyph(
        &mut self,
        glyph: GlyphId,
        brush_transform: Option<skrifa::color::Transform>,
        brush: Brush<'_>,
    ) {
        let transform = brush_transform.map_or(self.transform(), |inner| {
            self.transform().after(to_transform(inner))
        });
        let (paint, opacity) = self.paint(&brush, transform);
        self.add_fill(glyph, paint, opacity);
    }

    fn push_layer(&mut self, _: CompositeMode) {
        self.layers.push(Group::default());
    }

    fn pop_layer_with_mode(&mut self, mode: CompositeMode) {
        let above = self.pop_shapes();
        if let Some(layer) = self.layers.last_mut() {
            combine(&mut layer.shapes, above, mode);
        }
    }
}

/// Puts shapes on top of others the way that `mode` says.
///
/// Modes that show only what the others do not cover have no counterpart in
/// PDF. They are drawn like normal shapes.
fn combine(below: &mut Vec<Shape>, above: Vec<Shape>, mode: CompositeMode) {
    let masked_by = |mask: Vec<Shape>, shapes: Vec<Shape>| {
        Shape::Group(Group {
            mask: Some(Mask {
                kind: MaskKind::Alpha,
                shapes: mask,
            }),
            ..Group::new(shapes)
        })
    };
    let blend = match mode {
        CompositeMode::Clear => {
            below.clear();
            return;
        }
        CompositeMode::Dest => return,
        CompositeMode::Src => {
            *below = above;
            return;
        }
        CompositeMode::DestOver => {
            below.splice(0..0, above);
            return;
        }
        CompositeMode::SrcIn => {
            *below = vec![masked_by(std::mem::take(below), above)];
            return;
        }
        CompositeMode::DestIn => {
            *below = vec![masked_by(above, std::mem::take(below))];
            return;
        }
        CompositeMode::SrcAtop => {
            below.push(masked_by(below.clone(), above));
            return;
        }
        CompositeMode::Screen | CompositeMode::Plus => Blend::Screen,
        CompositeMode::Overlay => Blend::Overlay,
        CompositeMode::Darken => Blend::Darken,
        CompositeMode::Lighten => Blend::Lighten,
        CompositeMode::ColorDodge => Blend::ColorDodge,
        CompositeMode::ColorBurn => Blend::ColorBurn,
        CompositeMode::HardLight => Blend::HardLight,
        CompositeMode::SoftLight => Blend::SoftLight,
        CompositeMode::Difference => Blend::Difference,
        CompositeMode::Exclusion => Blend::Exclusion,
        CompositeMode::Multiply => Blend::Multiply,
        CompositeMode::HslHue => Blend::Hue,
        CompositeMode::HslSaturation => Blend::Saturation,
        CompositeMode::HslColor => Blend::Color,
        CompositeMode::HslLuminosity => Blend::Luminosity,
        _ => {
            below.extend(above);
            return;
        }
    };
    below.push(Shape::Group(Group {
        blend,
        ..Group::new(above)
    }));
}

#[derive(Clone, Copy)]
struct Circle {
    x: f32,
    y: f32,
    radius: f32,
}

impl Circle {
    const fn new(x: f32, y: f32, radius: f32) -> Self {
        Self { x, y, radius }
    }

    fn toward(self, other: Self, share: f32) -> Self {
        let between = |from: f32, to: f32| from + (to - from) * share;
        Self {
            x: between(self.x, other.x),
            y: between(self.y, other.y),
            radius: between(self.radius, other.radius).max(0.0),
        }
    }
}

/// Cuts off the parts where the radius would be negative, which PDF does not allow.
fn radial_gradient([start, end]: [Circle; 2], stops: Vec<Stop>) -> (GradientLine, Vec<Stop>) {
    let zero_at = -start.radius / (end.radius - start.radius);
    let first = if start.radius < 0.0 { zero_at } else { 0.0 };
    let last = if end.radius < 0.0 { zero_at } else { 1.0 };
    let (from, to) = (start.toward(end, first), start.toward(end, last));
    let line = GradientLine::Radial {
        start: [from.x, from.y],
        start_radius: from.radius,
        end: [to.x, to.y],
        end_radius: to.radius,
    };
    let is_complete = first <= 0.0 && last >= 1.0;
    let stops = if is_complete {
        stops
    } else {
        cut_stops(&stops, first, last)
    };
    (line, stops)
}

/// Keeps the part of a gradient between two offsets and stretches it to its full length.
fn cut_stops(stops: &[Stop], first: f32, last: f32) -> Vec<Stop> {
    let edge = |offset: f32| {
        let next = stops.partition_point(|stop| stop.offset < offset);
        let after = stops.get(next).or(stops.last())?;
        let before = stops.get(next.saturating_sub(1)).unwrap_or(after);
        Some(mix(before, after, offset))
    };
    let inside = stops
        .iter()
        .filter(|stop| stop.offset > first && stop.offset < last)
        .copied();
    edge(first)
        .into_iter()
        .chain(inside)
        .chain(edge(last))
        .map(|stop| Stop {
            offset: (stop.offset - first) / (last - first),
            ..stop
        })
        .collect()
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn mix(before: &Stop, after: &Stop, offset: f32) -> Stop {
    let distance = after.offset - before.offset;
    let share = if distance > 0.0 {
        ((offset - before.offset) / distance).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let between = |from: f32, to: f32| from + (to - from) * share;
    let color = match (before.color, after.color) {
        (Color::Rgb(from), Color::Rgb(to)) => Color::Rgb(std::array::from_fn(|channel| {
            between(f32::from(from[channel]), f32::from(to[channel])).round() as u8
        })),
        (color, _) => color,
    };
    Stop {
        offset,
        color,
        opacity: between(before.opacity, after.opacity),
    }
}

const fn to_transform(transform: skrifa::color::Transform) -> Transform {
    Transform([
        transform.xx,
        transform.yx,
        transform.xy,
        transform.yy,
        transform.dx,
        transform.dy,
    ])
}

const fn to_bounds(bounds: BoundingBox) -> Bounds {
    Bounds {
        min_x: bounds.x_min,
        min_y: bounds.y_min,
        max_x: bounds.x_max,
        max_y: bounds.y_max,
    }
}

#[cfg(test)]
mod tests {
    use skrifa::color::Extend;

    use super::*;

    const BLUE: [u8; 3] = [0, 0, 200];
    const RED: [u8; 3] = [100, 0, 0];
    const MOVED: Transform = Transform([2.0, 0.0, 0.0, 2.0, 10.0, 0.0]);

    fn painter() -> Painter<'static> {
        Painter {
            bytes: fonts::INTER.regular,
            palette: vec![(BLUE, 1.0), (RED, 0.5)],
            transforms: vec![Transform::IDENTITY],
            layers: vec![Group::default()],
            bounds: Bounds {
                min_x: 0.0,
                min_y: 0.0,
                max_x: 100.0,
                max_y: 100.0,
            },
        }
    }

    fn solid(palette_index: u16) -> Brush<'static> {
        Brush::Solid {
            palette_index,
            alpha: 0.5,
        }
    }

    fn square(color: Color, opacity: f32) -> Shape {
        Shape::Fill(Fill {
            path: Path::rect([0.0, 0.0], [100.0, 100.0]),
            is_even_odd: false,
            paint: Paint::Color(color),
            opacity,
        })
    }

    fn below() -> Shape {
        square(Color::Rgb(BLUE), 0.5)
    }

    fn above() -> Shape {
        square(Color::Rgb(RED), 0.25)
    }

    fn stop(offset: f32, red: u8) -> Stop {
        Stop {
            offset,
            color: Color::Rgb([red, 0, 0]),
            opacity: 1.0,
        }
    }

    #[test]
    fn colors_come_from_the_palette() {
        let painter = painter();
        assert_eq!(painter.color(0, 0.5), (Color::Rgb(BLUE), 0.5));
        assert_eq!(painter.color(1, 0.5), (Color::Rgb(RED), 0.25));
        let surrounding = (Color::Surrounding, 0.5);
        assert_eq!(painter.color(SURROUNDING_COLOR, 0.5), surrounding);
        assert_eq!(painter.color(9, 0.5), surrounding);

        let palette = FontRef::new(fonts::EMOJI).map(|font| read_palette(&font));
        let palette = palette.unwrap_or_default();
        assert!(palette.len() > 100);
        assert!(palette.iter().all(|(_, opacity)| *opacity >= 1.0));
        assert_ne!(palette[0].0, palette[1].0);
    }

    #[test]
    fn clips_and_transforms_apply_to_what_is_drawn_inside() {
        let mut painter = painter();
        painter.push_transform(skrifa::color::Transform {
            xx: 2.0,
            yy: 2.0,
            dx: 10.0,
            ..skrifa::color::Transform::default()
        });
        painter.push_clip_box(BoundingBox {
            x_min: 1.0,
            y_min: 2.0,
            x_max: 3.0,
            y_max: 4.0,
        });
        painter.fill(solid(0));
        painter.pop_clip();
        painter.push_clip_glyph(GlyphId::new(0));
        painter.pop_clip();
        painter.pop_transform();
        painter.fill_glyph(GlyphId::new(2), None, solid(1));

        let shapes = painter.finish().shapes;
        let clipped = Shape::Group(Group {
            clip: Some(Clip {
                path: Path::rect([1.0, 2.0], [3.0, 4.0]).transformed(MOVED),
                is_even_odd: false,
            }),
            ..Group::new(vec![below()])
        });
        assert_eq!(shapes.len(), 2, "a clip without content is left out");
        assert_eq!(shapes[0], clipped);
        let outline = read_outline(fonts::INTER.regular, GlyphId::new(2));
        assert_ne!(outline.steps(), []);
        assert!(matches!(&shapes[1], Shape::Fill(fill) if fill.path == outline));
    }

    #[test]
    fn a_glyph_that_ends_too_early_keeps_its_open_groups() {
        let mut painter = painter();
        painter.push_clip_glyph(GlyphId::new(2));
        painter.fill(solid(0));
        assert_eq!(painter.finish().shapes.len(), 1);
    }

    #[test]
    fn layers_are_combined_as_their_mode_says() {
        let mix = |mode| {
            let mut painter = painter();
            painter.fill(solid(0));
            painter.push_layer(mode);
            painter.fill(solid(1));
            painter.pop_layer_with_mode(mode);
            painter.finish().shapes
        };
        let masked = |mask, shape| {
            Shape::Group(Group {
                mask: Some(Mask {
                    kind: MaskKind::Alpha,
                    shapes: vec![mask],
                }),
                ..Group::new(vec![shape])
            })
        };
        assert_eq!(mix(CompositeMode::Clear), []);
        assert_eq!(mix(CompositeMode::Src), [above()]);
        assert_eq!(mix(CompositeMode::Dest), [below()]);
        assert_eq!(mix(CompositeMode::SrcOver), [below(), above()]);
        assert_eq!(mix(CompositeMode::DestOver), [above(), below()]);
        assert_eq!(mix(CompositeMode::SrcIn), [masked(below(), above())]);
        assert_eq!(mix(CompositeMode::DestIn), [masked(above(), below())]);
        assert_eq!(
            mix(CompositeMode::SrcAtop),
            [below(), masked(below(), above())]
        );

        let blends = [
            (CompositeMode::Plus, Blend::Screen),
            (CompositeMode::Overlay, Blend::Overlay),
            (CompositeMode::Darken, Blend::Darken),
            (CompositeMode::Lighten, Blend::Lighten),
            (CompositeMode::ColorDodge, Blend::ColorDodge),
            (CompositeMode::ColorBurn, Blend::ColorBurn),
            (CompositeMode::HardLight, Blend::HardLight),
            (CompositeMode::SoftLight, Blend::SoftLight),
            (CompositeMode::Difference, Blend::Difference),
            (CompositeMode::Exclusion, Blend::Exclusion),
            (CompositeMode::Multiply, Blend::Multiply),
            (CompositeMode::HslHue, Blend::Hue),
            (CompositeMode::HslSaturation, Blend::Saturation),
            (CompositeMode::HslColor, Blend::Color),
            (CompositeMode::HslLuminosity, Blend::Luminosity),
        ];
        for (mode, blend) in blends {
            let blended = Shape::Group(Group {
                blend,
                ..Group::new(vec![above()])
            });
            assert_eq!(mix(mode), [below(), blended]);
        }
    }

    #[test]
    fn a_sweep_gradient_becomes_its_middle_color() {
        let color_stops = [(1.0, 0), (0.0, 1), (0.5, 0)].map(|(offset, palette_index)| ColorStop {
            offset,
            palette_index,
            alpha: 1.0,
        });
        let brush = Brush::SweepGradient {
            c0: skrifa::raw::types::Point::new(0.0, 0.0),
            start_angle: 0.0,
            end_angle: 360.0,
            color_stops: &color_stops,
            extend: Extend::Pad,
        };
        let painter = painter();
        let (paint, _) = painter.paint(&brush, Transform::IDENTITY);
        assert_eq!(paint, Paint::Color(Color::Rgb(BLUE)));
        let stops = painter.stops(&color_stops);
        assert!(stops.is_sorted_by_key(|stop| stop.offset));
    }

    #[test]
    fn a_circle_with_a_negative_radius_is_cut_off() {
        let stops = || vec![stop(0.0, 0), stop(0.5, 100), stop(1.0, 200)];
        let circles = |first, last| [Circle::new(0.0, 0.0, first), Circle::new(40.0, 80.0, last)];
        let radial = |start, start_radius, end, end_radius| GradientLine::Radial {
            start,
            start_radius,
            end,
            end_radius,
        };

        let whole = radial([0.0, 0.0], 10.0, [40.0, 80.0], 30.0);
        assert_eq!(
            radial_gradient(circles(10.0, 30.0), stops()),
            (whole, stops())
        );

        let (line, cut) = radial_gradient(circles(-10.0, 30.0), stops());
        assert_eq!(line, radial([10.0, 20.0], 0.0, [40.0, 80.0], 30.0));
        assert_eq!(cut[0], stop(0.0, 50));
        assert!((cut[1].offset - 1.0 / 3.0).abs() < 0.001);
        assert_eq!(cut[2], stop(1.0, 200));

        let (line, cut) = radial_gradient(circles(30.0, -10.0), stops());
        assert_eq!(line, radial([0.0, 0.0], 30.0, [30.0, 60.0], 0.0));
        assert_eq!((cut[0], cut[2]), (stop(0.0, 0), stop(1.0, 150)));
    }

    #[test]
    fn colors_and_opacity_mix_along_a_gradient() {
        let clear = Stop {
            opacity: 0.0,
            ..stop(0.5, 200)
        };
        let middle = mix(&stop(0.25, 100), &clear, 0.375);
        assert_eq!(middle.color, Color::Rgb([150, 0, 0]));
        assert!((middle.opacity - 0.5).abs() < 0.001);
        assert_eq!(mix(&stop(0.5, 10), &stop(0.5, 90), 0.5), stop(0.5, 10));
        let surrounding = Stop {
            color: Color::Surrounding,
            ..stop(0.0, 0)
        };
        assert_eq!(mix(&surrounding, &clear, 0.25).color, Color::Surrounding);
    }
}

use drawing::{
    Blend, Bounds, Clip, Color, Drawing, Fill, Gradient, GradientLine, Group, Mask, MaskKind,
    Paint, Path, Shape, Stop, Transform,
};
use usvg::roxmltree::{Document, ParsingOptions};
use usvg::tiny_skia_path::{self, PathSegment};
use usvg::{BaseGradient, ImageHrefResolver, Node, Options, SpreadMethod, Tree};

use crate::ImageError;

/// Marks the parts that take the color of the surrounding text while the file is read.
const SURROUNDING: usvg::Color = usvg::Color {
    red: 2,
    green: 1,
    blue: 254,
};
/// How finely curves are followed, which has to look right on a full page.
const DETAILS_PER_SIDE: f32 = 1000.0;
const SURROUNDING_STYLE: &str = "svg { color: #0201fe }";

pub(crate) fn read(text: &str) -> Result<Drawing, ImageError> {
    let options = ParsingOptions {
        allow_dtd: true,
        ..ParsingOptions::default()
    };
    let document = Document::parse_with_options(text, options).map_err(damaged)?;
    check_elements(&document)?;

    let has_own_color = document.root_element().has_attribute("color");
    let options = Options {
        style_sheet: (!has_own_color).then(|| SURROUNDING_STYLE.to_owned()),
        image_href_resolver: no_other_files(),
        ..Options::default()
    };
    let tree = Tree::from_xmltree(&document, &options).map_err(damaged)?;
    let size = tree.size();
    let reader = Reader {
        units_per_detail: size.width().max(size.height()) / DETAILS_PER_SIDE,
    };
    Ok(Drawing {
        bounds: Bounds {
            min_x: 0.0,
            min_y: 0.0,
            max_x: size.width(),
            max_y: size.height(),
        },
        shapes: reader.read_group(tree.root(), Transform::IDENTITY)?,
    })
}

#[allow(clippy::needless_pass_by_value)]
fn damaged(error: impl ToString) -> ImageError {
    ImageError::Damaged(error.to_string())
}

/// Rejects content that the reader would leave out without saying so.
fn check_elements(document: &Document<'_>) -> Result<(), ImageError> {
    let has = |name: &str| {
        document
            .descendants()
            .any(|node| node.is_element() && node.tag_name().name() == name)
    };
    if has("text") {
        return Err(ImageError::UnsupportedSvg(
            "text that is not converted to paths",
        ));
    }
    if has("image") {
        return Err(ImageError::UnsupportedSvg("other images"));
    }
    Ok(())
}

/// The reader opens files that an SVG refers to by default, which would be a security risk.
fn no_other_files() -> ImageHrefResolver<'static> {
    ImageHrefResolver {
        resolve_data: Box::new(|_, _, _| None),
        resolve_string: Box::new(|_, _| None),
    }
}

struct Reader {
    units_per_detail: f32,
}

impl Reader {
    fn read_group(&self, group: &usvg::Group, outer: Transform) -> Result<Vec<Shape>, ImageError> {
        let transform = outer.after(convert_transform(group.transform()));
        if !group.filters().is_empty() {
            return Err(ImageError::UnsupportedSvg("filters"));
        }
        let mut shapes = Vec::new();
        for child in group.children() {
            match child {
                Node::Group(inner) => shapes.extend(self.read_group(inner, transform)?),
                Node::Path(path) if path.is_visible() => {
                    self.read_path(path, transform, &mut shapes)?;
                }
                Node::Path(_) | Node::Image(_) | Node::Text(_) => {}
            }
        }
        if let Some(clip) = group.clip_path() {
            shapes = self.clipped(shapes, clip, transform)?;
        }
        let combined = Group {
            opacity: group.opacity().get(),
            blend: convert_blend(group.blend_mode())?,
            mask: group
                .mask()
                .map(|mask| self.read_mask(mask, transform))
                .transpose()?,
            ..Group::new(shapes)
        };
        Ok(if combined.is_isolated() {
            vec![Shape::Group(combined)]
        } else {
            combined.shapes
        })
    }

    fn clipped(
        &self,
        shapes: Vec<Shape>,
        clip: &usvg::ClipPath,
        outer: Transform,
    ) -> Result<Vec<Shape>, ImageError> {
        let transform = outer.after(convert_transform(clip.transform()));
        let mut visible = self.read_group(clip.root(), transform)?;
        let group = match visible.as_mut_slice() {
            [] => return Ok(Vec::new()),
            [Shape::Fill(fill)] => Group {
                clip: Some(Clip {
                    path: std::mem::take(&mut fill.path),
                    is_even_odd: fill.is_even_odd,
                }),
                ..Group::new(shapes)
            },
            _ => Group {
                mask: Some(Mask {
                    kind: MaskKind::Alpha,
                    shapes: visible,
                }),
                ..Group::new(shapes)
            },
        };
        let shapes = vec![Shape::Group(group)];
        match clip.clip_path() {
            Some(other) => self.clipped(shapes, other, outer),
            None => Ok(shapes),
        }
    }

    fn read_mask(&self, mask: &usvg::Mask, outer: Transform) -> Result<Mask, ImageError> {
        let rect = mask.rect();
        let area = Path::rect([rect.left(), rect.top()], [rect.right(), rect.bottom()]);
        let group = Group {
            clip: Some(Clip {
                path: area.transformed(outer),
                is_even_odd: false,
            }),
            mask: mask
                .mask()
                .map(|other| self.read_mask(other, outer))
                .transpose()?,
            ..Group::new(self.read_group(mask.root(), outer)?)
        };
        Ok(Mask {
            kind: match mask.kind() {
                usvg::MaskType::Luminance => MaskKind::Luminance,
                usvg::MaskType::Alpha => MaskKind::Alpha,
            },
            shapes: vec![Shape::Group(group)],
        })
    }

    fn read_path(
        &self,
        source: &usvg::Path,
        transform: Transform,
        shapes: &mut Vec<Shape>,
    ) -> Result<(), ImageError> {
        let first = shapes.len();
        if let Some(fill) = source.fill() {
            shapes.push(Shape::Fill(Fill {
                path: convert_path(source.data()).transformed(transform),
                is_even_odd: fill.rule() == usvg::FillRule::EvenOdd,
                paint: convert_paint(fill.paint(), transform)?,
                opacity: fill.opacity().get(),
            }));
        }
        if let Some(stroke) = source.stroke()
            && let Some(outline) = outline_of(source.data(), stroke, self.precision(transform))
        {
            shapes.push(Shape::Fill(Fill {
                path: convert_path(&outline).transformed(transform),
                is_even_odd: false,
                paint: convert_paint(stroke.paint(), transform)?,
                opacity: stroke.opacity().get(),
            }));
        }
        if source.paint_order() == usvg::PaintOrder::StrokeAndFill {
            shapes[first..].reverse();
        }
        Ok(())
    }

    fn precision(&self, transform: Transform) -> f32 {
        let Transform([a, b, c, d, ..]) = transform;
        a.hypot(b).max(c.hypot(d)) / self.units_per_detail
    }
}

/// Turns a line into the shape that it covers.
///
/// Some viewers draw every line at least one pixel wide, which ruins small details.
fn outline_of(
    path: &tiny_skia_path::Path,
    stroke: &usvg::Stroke,
    precision: f32,
) -> Option<tiny_skia_path::Path> {
    let mut style = stroke.to_tiny_skia();
    match style.dash.take() {
        Some(dashes) => path.dash(&dashes, precision)?.stroke(&style, precision),
        None => path.stroke(&style, precision),
    }
}

fn convert_path(source: &tiny_skia_path::Path) -> Path {
    let point = |point: tiny_skia_path::Point| [point.x, point.y];
    let mut path = Path::new();
    for segment in source.segments() {
        match segment {
            PathSegment::MoveTo(end) => path.move_to(point(end)),
            PathSegment::LineTo(end) => path.line_to(point(end)),
            PathSegment::QuadTo(control, end) => path.quad_to(point(control), point(end)),
            PathSegment::CubicTo(first, second, end) => {
                path.curve_to(point(first), point(second), point(end));
            }
            PathSegment::Close => path.close(),
        }
    }
    path
}

fn convert_paint(paint: &usvg::Paint, transform: Transform) -> Result<Paint, ImageError> {
    let (line, base): (_, &BaseGradient) = match paint {
        usvg::Paint::Color(color) => return Ok(Paint::Color(convert_color(*color))),
        usvg::Paint::LinearGradient(gradient) => (
            GradientLine::Linear {
                start: [gradient.x1(), gradient.y1()],
                end: [gradient.x2(), gradient.y2()],
            },
            gradient,
        ),
        usvg::Paint::RadialGradient(gradient) => (
            GradientLine::Radial {
                start: [gradient.fx(), gradient.fy()],
                start_radius: gradient.fr().get(),
                end: [gradient.cx(), gradient.cy()],
                end_radius: gradient.r().get(),
            },
            gradient,
        ),
        usvg::Paint::Pattern(_) => return Err(ImageError::UnsupportedSvg("patterns")),
    };
    if base.spread_method() != SpreadMethod::Pad {
        return Err(ImageError::UnsupportedSvg("repeating gradients"));
    }
    let stops = base.stops().iter().map(|stop| Stop {
        offset: stop.offset().get(),
        color: convert_color(stop.color()),
        opacity: stop.opacity().get(),
    });
    Ok(Paint::Gradient(Gradient {
        line,
        stops: stops.collect(),
        transform: transform.after(convert_transform(base.transform())),
    }))
}

fn convert_color(color: usvg::Color) -> Color {
    if color == SURROUNDING {
        Color::Surrounding
    } else {
        Color::Rgb([color.red, color.green, color.blue])
    }
}

const fn convert_transform(transform: usvg::Transform) -> Transform {
    Transform([
        transform.sx,
        transform.ky,
        transform.kx,
        transform.sy,
        transform.tx,
        transform.ty,
    ])
}

const fn convert_blend(mode: usvg::BlendMode) -> Result<Blend, ImageError> {
    Ok(match mode {
        usvg::BlendMode::Normal => Blend::Normal,
        usvg::BlendMode::Multiply => Blend::Multiply,
        usvg::BlendMode::Screen => Blend::Screen,
        usvg::BlendMode::Overlay => Blend::Overlay,
        usvg::BlendMode::Darken => Blend::Darken,
        usvg::BlendMode::Lighten => Blend::Lighten,
        usvg::BlendMode::ColorDodge => Blend::ColorDodge,
        usvg::BlendMode::ColorBurn => Blend::ColorBurn,
        usvg::BlendMode::HardLight => Blend::HardLight,
        usvg::BlendMode::SoftLight => Blend::SoftLight,
        usvg::BlendMode::Difference => Blend::Difference,
        usvg::BlendMode::Exclusion => Blend::Exclusion,
        usvg::BlendMode::Hue => Blend::Hue,
        usvg::BlendMode::Saturation => Blend::Saturation,
        usvg::BlendMode::Color => Blend::Color,
        usvg::BlendMode::Luminosity => Blend::Luminosity,
        usvg::BlendMode::PlusLighter => {
            return Err(ImageError::UnsupportedSvg("the blend mode plus-lighter"));
        }
    })
}

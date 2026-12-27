use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

/// A step in the outline of a glyph, for a font size of 1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum OutlineStep {
    MoveTo([f32; 2]),
    LineTo([f32; 2]),
    /// Two control points and the end point.
    CurveTo([[f32; 2]; 3]),
    Close,
}

pub(crate) fn read_outline(font: &[u8], glyph: u16) -> Vec<OutlineStep> {
    let mut recorder = Recorder::default();
    let settings = DrawSettings::unhinted(Size::new(1.0), LocationRef::default());
    let outline = FontRef::new(font)
        .ok()
        .and_then(|font| font.outline_glyphs().get(GlyphId::from(glyph)));
    if let Some(outline) = outline {
        // A damaged outline is drawn as far as it can be read.
        let _ = outline.draw(settings, &mut recorder);
    }
    recorder.steps
}

#[derive(Default)]
struct Recorder {
    steps: Vec<OutlineStep>,
    position: [f32; 2],
}

impl Recorder {
    fn add(&mut self, step: OutlineStep, position: [f32; 2]) {
        self.steps.push(step);
        self.position = position;
    }
}

impl OutlinePen for Recorder {
    fn move_to(&mut self, x: f32, y: f32) {
        self.add(OutlineStep::MoveTo([x, y]), [x, y]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.add(OutlineStep::LineTo([x, y]), [x, y]);
    }

    /// Raises the curve to a cubic one, because PDF has no quadratic curves.
    fn quad_to(&mut self, control_x: f32, control_y: f32, x: f32, y: f32) {
        let toward_control = |[from_x, from_y]: [f32; 2]| {
            [
                from_x + (control_x - from_x) * 2.0 / 3.0,
                from_y + (control_y - from_y) * 2.0 / 3.0,
            ]
        };
        let points = [
            toward_control(self.position),
            toward_control([x, y]),
            [x, y],
        ];
        self.add(OutlineStep::CurveTo(points), [x, y]);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.add(OutlineStep::CurveTo([[x1, y1], [x2, y2], [x, y]]), [x, y]);
    }

    fn close(&mut self) {
        self.steps.push(OutlineStep::Close);
    }
}

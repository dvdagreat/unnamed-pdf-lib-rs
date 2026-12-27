use drawing::Path;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{FontRef, GlyphId, MetadataProvider};

#[derive(Clone, Copy, Debug)]
pub(crate) enum OutlineSize {
    /// The letter M is about one unit wide.
    One,
    FontUnits,
}

pub(crate) fn read_outline(font: &[u8], glyph: GlyphId, size: OutlineSize) -> Path {
    let mut pen = PathPen::default();
    let settings = DrawSettings::unhinted(
        match size {
            OutlineSize::One => Size::new(1.0),
            OutlineSize::FontUnits => Size::unscaled(),
        },
        LocationRef::default(),
    );
    let outline = FontRef::new(font)
        .ok()
        .and_then(|font| font.outline_glyphs().get(glyph));
    if let Some(outline) = outline {
        // A damaged outline is drawn as far as it can be read.
        let _ = outline.draw(settings, &mut pen);
    }
    pen.path
}

#[derive(Default)]
struct PathPen {
    path: Path,
}

impl OutlinePen for PathPen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to([x, y]);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to([x, y]);
    }

    fn quad_to(&mut self, control_x: f32, control_y: f32, x: f32, y: f32) {
        self.path.quad_to([control_x, control_y], [x, y]);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.path.curve_to([x1, y1], [x2, y2], [x, y]);
    }

    fn close(&mut self) {
        self.path.close();
    }
}

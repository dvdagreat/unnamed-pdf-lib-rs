//! Compares where everything is on the pages with saved lists.
//!
//! Each design in `golden` has a text file with one line for each thing that
//! is painted. After a change that is meant to move something, write the files
//! again and read the difference:
//!
//! `UPDATE_GOLDEN=1 cargo test -p unnamed-pdf-layout --test golden`
#![allow(clippy::unwrap_used)]

use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

use document::Color;
use images::Image;
use layout::{Layout, PaintItem, PaintedBox, PaintedRun, PaintedText, Rect, layout};
use text::{FontFamily, Fonts};

fn fonts() -> Fonts {
    let hebrew = include_bytes!("../../../tests/fonts/NotoSansHebrew-Regular.ttf");
    let inter = FontFamily::new("Inter", fonts::INTER.regular)
        .and_then(|family| family.bold(fonts::INTER.bold))
        .unwrap();
    Fonts::new()
        .family(inter)
        .family(FontFamily::new("Hebrew", hebrew.as_slice()).unwrap())
}

fn arrange(design: &str) -> Layout {
    let photo = Image::new(include_bytes!("../../../tests/images/rgb.png")).unwrap();
    let document = json::read(design).unwrap().image("photo", photo);
    layout(&document, &fonts()).unwrap()
}

fn check(name: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let design = fs::read_to_string(folder.join(format!("{name}.json"))).unwrap();
    let found = describe(&arrange(&design));
    let saved_path = folder.join(format!("{name}.txt"));
    if env::var_os("UPDATE_GOLDEN").is_some() {
        fs::write(&saved_path, &found).unwrap();
    }

    let saved = fs::read_to_string(saved_path).unwrap();
    for (number, (found, saved)) in (1..).zip(found.lines().zip(saved.lines())) {
        assert_eq!(found, saved, "line {number} of {name}.txt");
    }
    assert_eq!(found, saved, "{name}.txt has another number of lines");
}

macro_rules! golden_tests {
    ($($name:ident),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                check(stringify!($name));
            }
        )+
    };
}

golden_tests!(
    breaks,
    cells,
    columns,
    crowded_tables,
    dividers,
    exact_fit,
    faded,
    lists,
    markers,
    positions,
    repeated,
    sizes,
    tables,
    tall_rows,
    texts
);

fn describe(layout: &Layout) -> String {
    let mut lines = Lines::default();
    for (number, page) in (1..).zip(&layout.pages) {
        lines.add(&format!("page {number}, content {}", place(page.content)));
        lines.add_items(&page.items);
    }
    for problem in &layout.problems {
        lines.add(&format!("problem: {problem}"));
    }
    lines.text
}

#[derive(Default)]
struct Lines {
    text: String,
    indent: usize,
}

impl Lines {
    fn add(&mut self, line: &str) {
        writeln!(self.text, "{:1$}{line}", "", 2 * self.indent).unwrap();
    }

    fn add_items(&mut self, items: &[PaintItem]) {
        self.indent += 1;
        for item in items {
            match item {
                PaintItem::Box(painted) => self.add(&describe_box(painted)),
                PaintItem::Text(text) => self.add_text(text),
                PaintItem::Image(image) => {
                    let (shape, visible) = (image.shape.map(|(rect, _)| rect), image.visible);
                    let parts = [("shape", shape), ("visible", visible)].map(optional_place);
                    self.add(&format!("image {}{}", place(image.rect), parts.concat()));
                }
                PaintItem::Dashes(line) => self.add(&format!(
                    "dashes {} dash {:.2} gap {:.2}",
                    place(line.rect),
                    line.dash,
                    line.gap
                )),
                PaintItem::Rotated(group) => {
                    let center = format!("{:.2} {:.2}", group.center_x, group.center_y);
                    self.add(&format!("turned by {} around {center}", group.degrees));
                    self.add_items(&group.items);
                }
                PaintItem::Faded(group) => {
                    self.add(&format!("faded to {}", group.opacity));
                    self.add_items(&group.items);
                }
                PaintItem::Link(link) => {
                    self.add(&format!("link {} to {}", place(link.rect), link.target));
                }
                PaintItem::Bookmark(mark) => {
                    self.add(&format!("bookmark {:.2} {}", mark.y, mark.title));
                }
                PaintItem::LinkTarget { id, x, y } => {
                    self.add(&format!("target {x:.2} {y:.2} {id}"));
                }
            }
        }
        self.indent -= 1;
    }

    fn add_text(&mut self, text: &PaintedText) {
        for run in &text.runs {
            self.add(&describe_run(run, &text.text));
        }
        for line in &text.decorations {
            self.add(&format!("line {} {}", place(line.rect), color(line.color)));
        }
        for link in &text.links {
            self.add(&format!("link {} to {}", place(link.rect), link.target));
        }
    }
}

fn describe_box(painted: &PaintedBox) -> String {
    let radii = painted.radii;
    let mut line = format!(
        "box {}{}",
        place(painted.rect),
        optional_place(("visible", painted.visible))
    );
    if !radii.is_square() {
        let [first, second] = [radii.top_left, radii.bottom_right];
        write!(line, " radius {first:.2} {second:.2}").unwrap();
    }
    if let Some(background) = painted.background {
        write!(line, " fill {}", color(background)).unwrap();
    }
    if let Some(border) = painted.border {
        write!(line, " border {:.2} {}", border.width, color(border.color)).unwrap();
    }
    line
}

fn describe_run(run: &PaintedRun, text: &str) -> String {
    let end = run.glyphs.iter().map(|glyph| glyph.advance).sum::<f32>();
    format!(
        "text {:.2} {:.2} width {end:.2} size {} {} {:?}",
        run.x,
        run.baseline,
        run.size,
        color(run.color),
        &text[run.range.clone()],
    )
}

/// From the top left corner of the page.
fn place(rect: Rect) -> String {
    let Rect {
        x,
        y,
        width,
        height,
    } = rect;
    format!("{x:.2} {y:.2} {width:.2} x {height:.2}")
}

fn optional_place((name, rect): (&str, Option<Rect>)) -> String {
    rect.map_or_else(String::new, |rect| format!(" {name} {}", place(rect)))
}

fn color(color: Color) -> String {
    let Color {
        red,
        green,
        blue,
        alpha,
    } = color;
    format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}")
}

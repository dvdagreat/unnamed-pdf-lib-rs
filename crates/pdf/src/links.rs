//! Writes the clickable areas of pages.

use std::collections::HashMap;

use document::Link;
use layout::PaintedLink;
use pdf_writer::types::{ActionType, AnnotationFlags, AnnotationType};
use pdf_writer::writers::Destination;
use pdf_writer::{Finish, Name, Rect, Ref, Str, TextStr};

use crate::objects::ObjectWriter;

/// Links are written last, because they can lead to later pages.
#[derive(Default)]
pub(crate) struct Links {
    areas: Vec<LinkArea>,
    destinations: HashMap<String, Place>,
}

/// A link on a page.
pub(crate) struct LinkArea {
    pub(crate) id: Ref,
    pub(crate) rect: Rect,
    pub(crate) link: PaintedLink,
    /// The number that leads from the area to its tag.
    pub(crate) parent_key: i32,
}

#[derive(Clone, Copy)]
struct Place {
    page: Ref,
    x: f32,
    y: f32,
}

impl Links {
    pub(crate) fn add(&mut self, area: LinkArea) {
        self.areas.push(area);
    }

    /// Remembers where a component is. If an id is used twice, the first one counts.
    pub(crate) fn add_destination(&mut self, id: &str, page: Ref, x: f32, y: f32) {
        self.destinations
            .entry(id.to_owned())
            .or_insert(Place { page, x, y });
    }

    pub(crate) fn write(&self, pdf: &mut ObjectWriter) {
        for area in &self.areas {
            let mut annotation = pdf.object().annotation(area.id);
            annotation
                .subtype(AnnotationType::Link)
                .rect(area.rect)
                .contents(TextStr(&area.link.description))
                .flags(AnnotationFlags::PRINT)
                .border(0.0, 0.0, 0.0, None)
                .struct_parent(area.parent_key);
            match &area.link.target {
                Link::Url(url) => {
                    annotation
                        .action()
                        .action_type(ActionType::Uri)
                        .uri(Str(encode(url).as_bytes()));
                }
                Link::Element(id) => {
                    if let Some(place) = self.destinations.get(id) {
                        annotation
                            .insert(Name(b"Dest"))
                            .start::<Destination>()
                            .page(place.page)
                            .xyz(place.x, place.y, None);
                    }
                }
            }
            annotation.finish();
        }
    }
}

/// PDF allows only ASCII in web addresses. Other characters are written as `%` codes.
fn encode(url: &str) -> String {
    use std::fmt::Write;

    let mut encoded = String::with_capacity(url.len());
    for byte in url.trim().bytes() {
        if byte.is_ascii_graphic() {
            encoded.push(char::from(byte));
        } else {
            // Writing to memory does not fail.
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::encode;

    #[test]
    fn addresses_become_ascii() {
        assert_eq!(
            encode(" https://example.com/a b?q=ü%20 "),
            "https://example.com/a%20b?q=%C3%BC%20"
        );
    }
}

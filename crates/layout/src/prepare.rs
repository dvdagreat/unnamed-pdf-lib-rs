//! Turns the text, tables and pictures of a document into leaves that can be measured.

use document::{BoxStyle, Color, Component, Container, ImageSource, Picture, TextAlign, TextStyle};

use images::Image;

use crate::LayoutError;
use crate::list::PreparedList;
use crate::picture::{PreparedPicture, tag_kind};
use crate::problem::ProblemKind;
use crate::table::PreparedTable;
use crate::tags::{TagId, TagKind};
use crate::text_block::{Inherited, PreparedText, TextContext};
use crate::tree::Findings;

/// What the layout engine needs to know about a component besides its style.
pub(crate) enum Leaf<'a> {
    Text(Box<PreparedText<'a>>),
    Table(Box<PreparedTable<'a>>),
    Picture(PreparedPicture<'a>),
    /// Followed by the leaves of its items.
    List(PreparedList),
}

/// Deeper documents could need more stack than a thread has.
const DEPTH_LIMIT: usize = 64;

/// What components take over from the ones around them.
#[derive(Clone, Copy)]
pub(crate) struct Around<'a, 's> {
    /// The id of the nearest component that has one.
    pub(crate) element: Option<&'a str>,
    pub(crate) text: Inherited<'s>,
    pub(crate) tag: Option<TagId>,
    /// How many lists are around the component.
    pub(crate) list_depth: usize,
    /// How many components of any kind are around it.
    pub(crate) depth: usize,
}

impl<'a> Around<'a, 'a> {
    /// For components that have nothing around them.
    pub(crate) fn nothing(context: TextContext<'a>) -> Self {
        Self {
            element: None,
            text: Inherited {
                style: context.style,
                align: TextAlign::Start,
            },
            tag: None,
            list_depth: 0,
            depth: 0,
        }
    }
}

pub(crate) struct Preparer<'a, 'p, 'f> {
    pub(crate) context: TextContext<'a>,
    pub(crate) findings: &'p mut Findings<'f>,
}

impl<'a> Preparer<'a, '_, '_> {
    /// Adds the leaves of all components to `leaves`, in reading order.
    pub(crate) fn prepare(
        &mut self,
        components: &'a [Component],
        around: Around<'a, '_>,
        leaves: &mut Vec<Leaf<'a>>,
    ) -> Result<(), LayoutError> {
        if around.depth > DEPTH_LIMIT {
            return Err(LayoutError::NestedTooDeep { limit: DEPTH_LIMIT });
        }
        for component in components {
            let around = Around {
                depth: around.depth + 1,
                element: component.box_style().id.as_deref().or(around.element),
                ..around
            };
            let around = match component {
                Component::Heading(_) | Component::Paragraph(_) => around,
                _ => self.link(component.box_style(), around),
            };
            let leaf = match component {
                Component::Container(container) => {
                    self.prepare_container(container, around, leaves)?;
                    continue;
                }
                Component::Divider(_) => continue,
                Component::Heading(heading) => {
                    let tag = self.add_tag(TagKind::Heading(heading.level), around.tag);
                    let text = PreparedText::heading(
                        &heading.content,
                        heading.level,
                        around.text,
                        self.context,
                        self.findings.tags,
                        tag,
                    )?;
                    self.text_leaf(text, around)
                }
                Component::List(list) => {
                    self.prepare_list(list, around, leaves)?;
                    continue;
                }
                Component::Paragraph(paragraph) => {
                    let tag = self.add_tag(TagKind::Paragraph, around.tag);
                    let text = PreparedText::paragraph(
                        &paragraph.content,
                        around.text,
                        self.context,
                        self.findings.tags,
                        tag,
                    )?;
                    self.text_leaf(text, around)
                }
                Component::Picture(picture) => {
                    let tag = tag_kind(picture).and_then(|kind| self.add_tag(kind, around.tag));
                    Leaf::Picture(PreparedPicture {
                        picture,
                        image: self.find_image(&picture.image, around.element),
                        tag,
                        color: color_of(picture, around.text.style),
                    })
                }
                Component::Table(table) => {
                    Leaf::Table(Box::new(PreparedTable::new(table, self, around)?))
                }
            };
            if leaves.is_empty() {
                leaves.reserve_exact(1);
            }
            leaves.push(leaf);
        }
        Ok(())
    }

    pub(crate) fn prepare_container(
        &mut self,
        container: &'a Container,
        around: Around<'a, '_>,
        leaves: &mut Vec<Leaf<'a>>,
    ) -> Result<(), LayoutError> {
        let own_style;
        let text_style = if container.text_style == TextStyle::default() {
            around.text.style
        } else {
            own_style = container.text_style.clone().or(around.text.style);
            &own_style
        };
        let inside = Around {
            text: Inherited {
                style: text_style,
                align: container.text_align.unwrap_or(around.text.align),
            },
            ..around
        };
        self.prepare(&container.children, inside, leaves)
    }

    /// Reports a problem if there is nothing to show.
    fn find_image(&mut self, source: &ImageSource, element: Option<&str>) -> Option<Image> {
        let (image, problem) = match source {
            ImageSource::Loaded(image) => return Some(image.clone()),
            ImageSource::Named(name) => (
                self.context.images.get(name).cloned(),
                ProblemKind::MissingImage { name: name.clone() },
            ),
            ImageSource::QrCode { text, correction } => (
                Image::qr_code(text, *correction).ok(),
                ProblemKind::QrCodeTextTooLong,
            ),
        };
        if image.is_none() {
            self.findings.problems.add(element, problem);
        }
        image
    }

    /// Puts everything inside a linked component into the tag of the link.
    pub(crate) fn link<'s>(&mut self, style: &BoxStyle, around: Around<'a, 's>) -> Around<'a, 's> {
        let Some(link) = &style.link else {
            return around;
        };
        let can_open = self.context.links.can_open(link);
        let tag = can_open.then(|| self.findings.tags.add(TagKind::Link, around.tag));
        self.findings.link_tags.push_back(tag);
        Around {
            tag: tag.or(around.tag),
            ..around
        }
    }

    pub(crate) fn add_tag(&mut self, kind: TagKind, parent: Option<TagId>) -> Option<TagId> {
        self.context
            .repeated
            .is_none()
            .then(|| self.findings.tags.add(kind, parent))
    }

    fn text_leaf(&mut self, text: PreparedText<'a>, around: Around<'a, '_>) -> Leaf<'a> {
        for problem in text.problems() {
            self.findings
                .problems
                .add(around.element, problem.clone().into());
        }
        Leaf::Text(Box::new(text))
    }
}

fn color_of(picture: &Picture, surrounding: &TextStyle) -> Color {
    let inherited = match picture.image {
        // Scanners need a dark code, whatever color the text has.
        ImageSource::QrCode { .. } => None,
        _ => surrounding.color,
    };
    picture.color.or(inherited).unwrap_or(Color::BLACK)
}

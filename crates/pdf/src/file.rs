use document::{Metadata, ReadingDirection};
use layout::{Page, Size, Tags};
use pdf_writer::types::{Direction, OutputIntentSubtype, TabOrder};
use pdf_writer::writers::{Catalog, DocumentInfo, Resources};
use pdf_writer::{Filter, Finish, Name, Rect, Ref, TextStr};
use text::Fonts;

use crate::bookmarks::Bookmarks;
use crate::color_font::UsedColorFonts;
use crate::content::{PageContent, draw_page, with_font_name, with_group_name};
use crate::drawings::GraphicsStates;
use crate::font::UsedFonts;
use crate::links::{LinkArea, Links};
use crate::marks::{self, MarkShapes};
use crate::objects::ObjectWriter;
use crate::opacity::{self, OpacityStates};
use crate::pictures::{self, UsedImages};
use crate::stream::{compress, compressed_stream};
use crate::tags::TagWriter;
use crate::{Accessibility, WriteError, srgb, xmp};

pub(crate) const PRODUCER: &str = "unnamed-pdf";

const CATALOG: Ref = Ref::new(1);
const PAGE_TREE: Ref = Ref::new(2);
const INFO: Ref = Ref::new(3);
const XMP: Ref = Ref::new(4);
const COLOR_PROFILE: Ref = Ref::new(5);
const TAG_TREE: Ref = Ref::new(6);
const DOCUMENT_TAG: Ref = Ref::new(7);
const FIRST_FREE: Ref = Ref::new(8);

/// Writes a layout as a PDF 1.7 file that follows PDF/A-2a.
///
/// The file also claims PDF/UA-1 when `accessibility` is complete. Each page is
/// freed once it is written, which keeps the memory use of long documents low.
pub fn write(
    pages: Vec<Page>,
    tags: &Tags,
    fonts: &Fonts,
    metadata: &Metadata,
    accessibility: Accessibility,
) -> Result<Vec<u8>, WriteError> {
    let mut pdf = ObjectWriter::new();
    let mut shared = SharedObjects {
        next: FIRST_FREE,
        opacity: OpacityStates::default(),
        fonts: UsedFonts::new(fonts),
        color_fonts: UsedColorFonts::new(fonts),
        marks: MarkShapes::default(),
        images: UsedImages::default(),
        tags: TagWriter::new(tags),
        links: Links::default(),
        bookmarks: Bookmarks::default(),
    };
    let page_ids = pages
        .into_iter()
        .map(|page| write_page(&mut pdf, &page, &mut shared))
        .collect::<Result<Vec<Ref>, _>>()?;

    pdf.object()
        .pages(PAGE_TREE)
        .count(i32::try_from(page_ids.len()).unwrap_or(i32::MAX))
        .kids(page_ids);
    shared.opacity.write(&mut pdf);
    shared.fonts.write(&mut pdf, &mut shared.next)?;
    shared.marks.write(&mut pdf, fonts)?;
    shared.links.write(&mut pdf);
    let outline = shared.bookmarks.write(&mut pdf, &mut shared.next);
    let mut states = GraphicsStates::default();
    shared
        .color_fonts
        .write(&mut pdf, &mut shared.next, &mut states)?;
    shared.images.write(&mut pdf, &mut shared.next, &mut states);
    states.write(&mut pdf);
    shared
        .tags
        .write(&mut pdf, TAG_TREE, DOCUMENT_TAG, &mut shared.next);
    write_info(&mut pdf, metadata);
    pdf.object()
        .metadata(XMP, xmp::packet(metadata, accessibility).as_bytes());
    pdf.object()
        .icc_profile(COLOR_PROFILE, &compress(&srgb::profile()))
        .n(3)
        .filter(Filter::FlateDecode);
    write_catalog(&mut pdf, metadata, outline);

    Ok(pdf.finish(CATALOG, INFO, shared.next))
}

/// Objects that several pages can use, and the next free object number.
pub(crate) struct SharedObjects<'a> {
    pub(crate) next: Ref,
    pub(crate) opacity: OpacityStates,
    pub(crate) fonts: UsedFonts<'a>,
    pub(crate) color_fonts: UsedColorFonts<'a>,
    pub(crate) marks: MarkShapes,
    pub(crate) images: UsedImages,
    pub(crate) tags: TagWriter<'a>,
    pub(crate) links: Links,
    pub(crate) bookmarks: Bookmarks,
}

fn write_page(
    pdf: &mut ObjectWriter,
    page: &Page,
    shared: &mut SharedObjects<'_>,
) -> Result<Ref, WriteError> {
    let page_id = shared.next.bump();
    let content_id = shared.next.bump();

    let mut content = draw_page(page, shared)?;
    compressed_stream(pdf.object(), content_id, &compress(&content.instructions));
    let has_transparency = content.has_transparency();
    write_groups(pdf, page_id, page.size, &mut content, shared);
    let tags = std::mem::take(&mut content.tags);
    let tag_list = (!tags.is_empty()).then(|| shared.tags.add_content(page_id, None, tags));
    let links = add_links(page_id, &mut content, shared);

    let mut dictionary = pdf.object().page(page_id);
    dictionary
        .parent(PAGE_TREE)
        .media_box(Rect::new(0.0, 0.0, page.size.width, page.size.height))
        .contents(content_id);
    if let Some(tag_list) = tag_list {
        dictionary.struct_parents(tag_list);
    }
    if tag_list.is_some() || !links.is_empty() {
        dictionary.tab_order(TabOrder::StructureOrder);
    }
    if !links.is_empty() {
        dictionary.annotations(links);
    }
    if has_transparency {
        dictionary.group().transparency().color_space().device_rgb();
    }
    write_resources(&mut dictionary.resources(), content, shared);
    dictionary.finish();
    Ok(page_id)
}

/// Writes the parts of a page that are shown as one picture.
fn write_groups(
    pdf: &mut ObjectWriter,
    page: Ref,
    size: Size,
    content: &mut PageContent,
    shared: &mut SharedObjects<'_>,
) {
    for (id, group) in &mut content.groups {
        write_groups(pdf, page, size, group, shared);
        let tags = std::mem::take(&mut group.tags);
        let tag_list = (!tags.is_empty()).then(|| shared.tags.add_content(page, Some(*id), tags));

        let instructions = compress(&group.instructions);
        let mut form = pdf.object().form_xobject(*id, &instructions);
        // Parts of a turned group can lie outside of the page before they are turned.
        let (width, height) = (size.width, size.height);
        form.filter(Filter::FlateDecode);
        form.bbox(Rect::new(-width, -height, 2.0 * width, 2.0 * height));
        if let Some(tag_list) = tag_list {
            form.struct_parents(tag_list);
        }
        form.group()
            .transparency()
            .isolated(true)
            .color_space()
            .device_rgb();
        write_resources(&mut form.resources(), std::mem::take(group), shared);
        form.finish();
    }
}

/// Registers the links and bookmarks of a page. Returns the numbers of its clickable areas.
fn add_links(page: Ref, content: &mut PageContent, shared: &mut SharedObjects<'_>) -> Vec<Ref> {
    for (id, x, y) in content.link_targets.drain(..) {
        shared.links.add_destination(&id, page, x, y);
    }
    for (bookmark, y) in content.bookmarks.drain(..) {
        shared.bookmarks.add(bookmark, page, y);
    }
    let mut ids = Vec::with_capacity(content.links.len());
    for (rect, link) in content.links.drain(..) {
        let id = shared.next.bump();
        let parent_key = shared.tags.add_link(link.tag, page, id);
        shared.links.add(LinkArea {
            id,
            rect,
            link,
            parent_key,
        });
        ids.push(id);
    }
    ids
}

/// Names the shared objects that a page uses.
fn write_resources(
    resources: &mut Resources<'_>,
    content: PageContent,
    shared: &mut SharedObjects<'_>,
) {
    let mut states = resources.ext_g_states();
    for alpha in content.alphas {
        let id = shared.opacity.id_for(alpha, &mut shared.next);
        opacity::with_name(alpha, |name| {
            states.pair(name, id);
        });
    }
    states.finish();

    let mut fonts = resources.fonts();
    for font in content.fonts {
        with_font_name(font, |name| {
            fonts.pair(name, font);
        });
    }
    fonts.finish();

    let mut shapes = resources.x_objects();
    for shape in content.marks {
        marks::with_name(shape, |name| {
            shapes.pair(name, shape);
        });
    }
    for image in content.images {
        pictures::with_name(image, |name| {
            shapes.pair(name, image);
        });
    }
    for (group, _) in content.groups {
        with_group_name(group, |name| {
            shapes.pair(name, group);
        });
    }
    shapes.finish();
}

fn write_info(pdf: &mut ObjectWriter, metadata: &Metadata) {
    let mut info = pdf.object().indirect(INFO).start::<DocumentInfo>();
    if let Some(title) = &metadata.title {
        info.title(TextStr(title));
    }
    if let Some(author) = &metadata.author {
        info.author(TextStr(author));
    }
    if let Some(subject) = &metadata.subject {
        info.subject(TextStr(subject));
    }
    if let Some(keywords) = xmp::joined_keywords(metadata) {
        info.keywords(TextStr(&keywords));
    }
    info.producer(TextStr(PRODUCER));
}

fn write_catalog(pdf: &mut ObjectWriter, metadata: &Metadata, outline: Option<Ref>) {
    let mut catalog = pdf.object().indirect(CATALOG).start::<Catalog>();
    catalog.pages(PAGE_TREE).metadata(XMP);
    if let Some(language) = &metadata.language {
        catalog.lang(TextStr(language));
    }
    if let Some(outline) = outline {
        catalog.outlines(outline);
    }
    let mut preferences = catalog.viewer_preferences();
    preferences.display_doc_title(true);
    if metadata.reading_direction == ReadingDirection::RightToLeft {
        preferences.direction(Direction::R2L);
    }
    preferences.finish();
    catalog.mark_info().marked(true);
    catalog.pair(Name(b"StructTreeRoot"), TAG_TREE);
    catalog
        .output_intents()
        .push()
        .subtype(OutputIntentSubtype::PDFA)
        .output_condition_identifier(TextStr("sRGB"))
        .info(TextStr("sRGB IEC61966-2.1"))
        .dest_output_profile(COLOR_PROFILE);
    catalog.finish();
}

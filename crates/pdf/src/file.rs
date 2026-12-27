use document::Metadata;
use layout::Page;
use pdf_writer::types::{OutputIntentSubtype, StructRole};
use pdf_writer::writers::StructTreeRoot;
use pdf_writer::{Finish, Name, Pdf, Rect, Ref, TextStr};
use xxhash_rust::xxh3::xxh3_128;

use crate::content::draw_page;
use crate::opacity::{self, OpacityStates};
use crate::{Accessibility, srgb, xmp};

pub(crate) const PRODUCER: &str = "unnamed-pdf";

const CATALOG: Ref = Ref::new(1);
const PAGE_TREE: Ref = Ref::new(2);
const INFO: Ref = Ref::new(3);
const XMP: Ref = Ref::new(4);
const COLOR_PROFILE: Ref = Ref::new(5);
const TAG_TREE: Ref = Ref::new(6);
const DOCUMENT_TAG: Ref = Ref::new(7);
const FIRST_FREE: Ref = Ref::new(8);

/// Writes pages as a PDF 1.7 file that follows PDF/A-2a.
///
/// The file also claims PDF/UA-1 when `accessibility` is complete.
pub fn write(pages: &[Page], metadata: &Metadata, accessibility: Accessibility) -> Vec<u8> {
    let mut pdf = Pdf::new();
    let mut next = FIRST_FREE;
    let mut opacity = OpacityStates::default();

    let page_ids: Vec<Ref> = pages
        .iter()
        .map(|page| write_page(&mut pdf, &mut next, &mut opacity, page))
        .collect();
    pdf.pages(PAGE_TREE)
        .count(i32::try_from(page_ids.len()).unwrap_or(i32::MAX))
        .kids(page_ids);

    opacity.write(&mut pdf);
    write_info(&mut pdf, metadata);
    pdf.metadata(XMP, xmp::packet(metadata, accessibility).as_bytes());
    pdf.icc_profile(COLOR_PROFILE, &srgb::profile()).n(3);
    write_tags(&mut pdf);
    write_catalog(&mut pdf, metadata);

    let id = xxh3_128(pdf.as_bytes()).to_be_bytes().to_vec();
    pdf.set_file_id((id.clone(), id));
    pdf.finish()
}

fn write_page(pdf: &mut Pdf, next: &mut Ref, opacity: &mut OpacityStates, page: &Page) -> Ref {
    let page_id = next.bump();
    let content_id = next.bump();

    let content = draw_page(page);
    pdf.stream(content_id, &content.instructions);

    let mut dictionary = pdf.page(page_id);
    dictionary
        .parent(PAGE_TREE)
        .media_box(Rect::new(0.0, 0.0, page.size.width, page.size.height))
        .contents(content_id);
    if !content.alphas.is_empty() {
        dictionary.group().transparency().color_space().device_rgb();
    }
    let mut resources = dictionary.resources();
    let mut states = resources.ext_g_states();
    for alpha in content.alphas {
        let id = opacity.id_for(alpha, next);
        opacity::with_name(alpha, |name| {
            states.pair(name, id);
        });
    }
    states.finish();
    resources.finish();
    dictionary.finish();
    page_id
}

fn write_info(pdf: &mut Pdf, metadata: &Metadata) {
    let mut info = pdf.document_info(INFO);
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

fn write_tags(pdf: &mut Pdf) {
    pdf.indirect(TAG_TREE)
        .start::<StructTreeRoot>()
        .child(DOCUMENT_TAG);
    pdf.struct_element(DOCUMENT_TAG)
        .kind(StructRole::Document)
        .parent(TAG_TREE);
}

fn write_catalog(pdf: &mut Pdf, metadata: &Metadata) {
    let mut catalog = pdf.catalog(CATALOG);
    catalog.pages(PAGE_TREE).metadata(XMP);
    if let Some(language) = &metadata.language {
        catalog.lang(TextStr(language));
    }
    catalog.viewer_preferences().display_doc_title(true);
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

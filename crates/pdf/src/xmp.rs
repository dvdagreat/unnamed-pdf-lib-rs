use document::Metadata;
use xmp_writer::pdfa::PdfUAIdDescriptionMode;
use xmp_writer::{LangId, XmpWriter};

use crate::Accessibility;
use crate::file::PRODUCER;

const DEFAULT_LANGUAGE: Option<LangId> = None;

/// Writes the metadata packet that states which standards the file meets.
pub(crate) fn packet(metadata: &Metadata, accessibility: Accessibility) -> String {
    let mut xmp = XmpWriter::new();

    if let Some(title) = &metadata.title {
        xmp.title([(DEFAULT_LANGUAGE, title.as_str())]);
    }
    if let Some(author) = &metadata.author {
        xmp.creator([author.as_str()]);
    }
    if let Some(subject) = &metadata.subject {
        xmp.description([(DEFAULT_LANGUAGE, subject.as_str())]);
    }
    if let Some(keywords) = joined_keywords(metadata) {
        xmp.pdf_keywords(&keywords);
    }
    if let Some(language) = &metadata.language {
        xmp.language([LangId(language)]);
    }
    xmp.producer(PRODUCER);
    xmp.pdfa_part(2).pdfa_conformance("A");

    if accessibility == Accessibility::Complete {
        xmp.pdfua_part(1);
        let mut schemas = xmp.extension_schemas();
        schemas
            .pdfua_id()
            .properties()
            .describe_all(PdfUAIdDescriptionMode::UA1);
    }
    xmp.finish(None)
}

pub(crate) fn joined_keywords(metadata: &Metadata) -> Option<String> {
    (!metadata.keywords.is_empty()).then(|| metadata.keywords.join(", "))
}

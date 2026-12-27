use document::{Span, SpanContent};
use proptest::collection::vec;
use proptest::option;
use proptest::prelude::*;

use crate::styles;
use crate::styles::TextSizes;

/// Pieces of text that are easy to get wrong.
const DIFFICULT: [&str; 22] = [
    "",
    " ",
    "\n",
    "\r\n\n",
    "\t",
    "word",
    "a rather long sentence that needs more than one line on most pages. ",
    "Donaudampfschifffahrtsgesellschaftskapitänsmütze",
    "https://example.com/a/very/long/path?with=many&parts=that&never=end",
    "नमस्ते दुनिया ",
    "مرحبا بالعالم ",
    "שלום 123 world ",
    "日本語の文章です。",
    "สวัสดีชาวโลก",
    "👨‍👩‍👧‍👦🇮🇳1️⃣",
    "e\u{301}\u{300}\u{323}",
    "\u{200B}\u{200D}\u{FEFF}",
    "soft\u{AD}hyphen",
    "\u{202E}reversed\u{202C}",
    "\u{0}\u{1B}\u{7F}",
    "\u{E000}\u{10FFFF}",
    "<b>&amp;</b> (\\) \"'",
];

/// Known difficult pieces and any other characters.
pub fn text() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        4 => prop::sample::select(DIFFICULT.as_slice()).prop_map(str::to_owned),
        1 => vec(any::<char>(), 0..12).prop_map(String::from_iter),
    ];
    vec(piece, 0..5).prop_map(|pieces| pieces.concat())
}

/// Text without page numbers, which are only allowed in repeated content.
pub(crate) fn spans(sizes: TextSizes) -> impl Strategy<Value = Vec<Span>> {
    vec(
        (
            text(),
            styles::text_style(sizes),
            option::weighted(0.1, styles::link()),
        )
            .prop_map(|(text, style, link)| Span {
                content: SpanContent::Text(text),
                style,
                link: link.map(Box::new),
            }),
        0..4,
    )
}

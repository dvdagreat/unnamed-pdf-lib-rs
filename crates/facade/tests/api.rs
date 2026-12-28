//! The part of the API that programs which use the library depend on. A change
//! that breaks this file needs a new major version.
#![allow(clippy::unwrap_used)]

use std::error::Error;
use std::fmt::Debug;

use unnamed_pdf::{
    AccessibilityWarning, Align, Bookmarks, Border, BoxStyle, BreakStyle, Cell, Color, Column,
    ColumnWidth, Component, Container, ContentProblem, Corners, DataProblem, DataUse, Description,
    Dimension, Divider, Document, Edges, ErrorCorrection, Fit, FlexDirection, FlexItemStyle,
    FlexStyle, FontError, FontFamily, FontStyle, Fonts, Heading, HeadingLevel, Image, ImageError,
    ImageSource, Justify, Layer, LayoutError, Length, LinePattern, Link, List, ListItem,
    ListMarker, Metadata, Output, PageSize, PageStyle, Paragraph, ParseColorError, Picture,
    Position, ProblemKind, RenderError, Row, Section, Span, SpanContent, Table, TableLines,
    TextAlign, TextBlock, TextError, TextStyle, VerticalAlign, Watermark, WriteError, bundled, cm,
    inch, json, mm, percent, pt, px, render, render_strict,
};

/// A server shares fonts and designs between threads.
fn assert_shared<T: Clone + Debug + PartialEq + Send + Sync + 'static>() {}
const fn assert_fonts<T: Clone + Debug + Send + Sync + 'static>() {}
fn assert_error<T: Error + Send + Sync + 'static>() {}

macro_rules! assert_all {
    ($check:ident: $($type:ty),+ $(,)?) => { $($check::<$type>();)+ };
}

#[test]
fn types_can_be_shared_between_threads() {
    assert_all!(assert_shared:
        AccessibilityWarning, Align, Bookmarks, Border, BoxStyle, BreakStyle, Cell, Color, Column,
        ColumnWidth, Component, Container, ContentProblem, Corners, DataProblem, DataUse, Description, Dimension,
        Divider, Document, Edges, ErrorCorrection, Fit, FlexDirection, FlexItemStyle, FlexStyle,
        FontStyle, Heading, HeadingLevel, Image, ImageSource, Justify, Layer, Length, LinePattern,
        Link, List, ListItem, ListMarker, Metadata, Output, PageSize, PageStyle, Paragraph,
        Picture, Position, ProblemKind, Row, Section, Span, SpanContent, Table, TableLines,
        TextAlign, TextBlock, TextStyle, VerticalAlign, Watermark, json::Template,
    );
    assert_all!(assert_fonts: FontFamily, Fonts);
}

#[test]
fn errors_work_with_the_question_mark() {
    assert_all!(assert_error:
        FontError, ImageError, LayoutError, ParseColorError, RenderError, TextError, WriteError,
        json::FillError, json::ReadError, json::WriteError,
    );
}

#[test]
fn functions_keep_their_signatures() {
    let _: fn(&Document, &Fonts) -> Result<Output, RenderError> = render;
    let _: fn(&Document, &Fonts) -> Result<Output, RenderError> = render_strict;
    let _: fn(&str) -> Result<Document, json::ReadError> = json::read;
    let _: fn(&Document) -> Result<String, json::WriteError> = json::write;
    let _: fn(&str) -> Result<json::Template, json::ReadError> = json::Template::read;
    let _: fn(&json::Template, &Vec<String>) -> Result<Document, json::FillError> =
        |template, data| template.fill(data);
    let _: fn() -> Result<FontFamily, FontError> = bundled::inter;
    let _: [fn(f32) -> Length; 5] = [pt, px, mm, cm, inch];
    let _: fn(f32) -> Dimension = percent;
}

#[test]
fn one_design_renders_on_many_threads() {
    let fonts = Fonts::new().family(bundled::inter().unwrap());
    let section = Section::new(PageSize::A4).child(Paragraph::new("Shared"));
    let document = Document::new().section(section);
    let expected = render(&document, &fonts).unwrap();

    std::thread::scope(|scope| {
        let start = || scope.spawn(|| render(&document, &fonts).unwrap());
        let threads: Vec<_> = (0..4).map(|_| start()).collect();
        for thread in threads {
            let is_same = thread.join().unwrap() == expected;
            assert!(is_same);
        }
    });
}

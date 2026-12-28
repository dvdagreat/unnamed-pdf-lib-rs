#![allow(clippy::unwrap_used)]

use document::{
    Align, Bookmarks, Border, Cell, Color, Column, Container, Corners, Description, Divider,
    Document, Edges, ErrorCorrection, Fit, FlexDirection, Heading, HeadingLevel, ImageSource,
    Justify, Layer, LinePattern, List, ListItem, ListMarker, PageSize, Paragraph, Picture,
    Position, Row, Section, Span, Table, TableLines, TextAlign, TextStyle, VerticalAlign,
    Watermark, cm, inch, mm, percent, pt, px,
};

const BLUE: Color = Color::rgb(29, 78, 216);

fn assert_kept(document: &Document) -> String {
    let text = json::write(document).unwrap();
    let loaded = json::read(&text).unwrap();
    assert_eq!(&loaded, document, "{text}");
    text
}

fn with(component: impl Into<document::Component>) -> Document {
    Document::new().section(Section::new(PageSize::A4).child(component))
}

/// Every text style is set.
fn text_style() -> TextStyle {
    TextStyle {
        family: Some("Inter".to_owned()),
        size: Some(pt(11.5)),
        color: Some(BLUE.with_alpha(100)),
        bold: Some(true),
        italic: Some(false),
        underline: Some(true),
        strikethrough: Some(false),
    }
}

#[test]
fn facts_about_a_document_are_kept() {
    let document = Document::new()
        .title("Title")
        .language("pt-BR")
        .author("Author")
        .subject("Subject")
        .keyword("one")
        .keyword("two")
        .text_style(text_style())
        .watermark(Watermark::new(Paragraph::new("Draft")).rotate(-45.0))
        .section(
            Section::new(PageSize::LETTER.rotated())
                .margin(Edges::symmetric(mm(20.0), inch(1.0)))
                .padding(cm(0.5))
                .background(Color::rgba(1, 2, 3, 4))
                .header(Paragraph::new("Header"))
                .footer(
                    Paragraph::new(Span::page_number())
                        .span(" / ")
                        .span(Span::page_count().bold(true)),
                )
                .layer(Layer::new("Stamp").order(-3).child(Paragraph::new("Paid"))),
        )
        .section(Section::new(PageSize::new(mm(80.0), mm(200.0))));
    let text = assert_kept(&document);
    assert!(text.contains("\"Letter landscape\""));
}

#[test]
fn every_box_style_is_kept() {
    let mut container = Container::row()
        .id("box")
        .link("#box")
        .width(percent(50.0))
        .height(mm(12.0))
        .min_width(pt(1.0))
        .min_height(pt(2.0))
        .max_width(pt(3.0))
        .max_height(percent(12.5))
        .margin(Edges::new(
            pt(1.0).into(),
            percent(2.0),
            document::Dimension::Auto,
            pt(-4.0).into(),
        ))
        .padding(Edges::new(pt(1.0), pt(2.0), pt(3.0), pt(4.0)))
        .border(px(1.0), BLUE)
        .radius(Corners::new(pt(1.0), pt(2.0), pt(3.0), pt(4.0)))
        .background(BLUE)
        .position(Position::Absolute)
        .top(pt(1.0))
        .right(pt(2.0))
        .bottom(pt(3.0))
        .left(percent(4.0))
        .grow(2.0)
        .shrink(0.0)
        .basis(pt(100.0))
        .align_self(Align::Baseline)
        .break_before(true)
        .keep_together(true)
        .keep_with_next(true)
        .justify(Justify::SpaceEvenly)
        .align(Align::End)
        .wrap(true)
        .text_style(text_style())
        .text_align(TextAlign::Justify);
    container.flex.row_gap = pt(3.0);
    container.flex.column_gap = pt(4.0);
    assert_kept(&with(container.clone()));

    for direction in [
        FlexDirection::Column,
        FlexDirection::RowReverse,
        FlexDirection::ColumnReverse,
    ] {
        assert_kept(&with(container.clone().direction(direction)));
    }
    container.style.border = Some(Border {
        width: pt(0.0),
        color: Color::TRANSPARENT,
    });
    assert_kept(&with(container.child(Container::new())));
}

#[test]
fn text_is_kept() {
    let heading = Heading::new("Heading")
        .level(HeadingLevel::Six)
        .keep_with_next(false)
        .align(TextAlign::Center)
        .line_height(1.25);
    assert_kept(&with(heading));
    let paragraph = Paragraph::new("plain ")
        .span(Span::new("linked").link("https://example.com"))
        .span(Span::new("").italic(true));
    assert_kept(&with(paragraph));
    let reference = Span::page_of("chapter-2").bold(true).link("#chapter-2");
    let text = assert_kept(&with(Paragraph::new("page ").span(reference)));
    assert!(text.contains(r##""pageOf": "#chapter-2""##), "{text}");
    assert_kept(&with(Paragraph::new(Span::page_count())));
    assert_kept(&with(Paragraph::default()));
    assert_kept(&with(Paragraph::new("\"quotes\" \\ \n emoji 🎉 \u{0}")));
}

#[test]
fn pictures_keep_the_name_of_their_image() {
    let mut picture = Picture::new("logo")
        .fit(Fit::Cover)
        .color(BLUE)
        .max_width(document::Dimension::Auto);
    let text = assert_kept(&with(picture.clone()));
    assert!(text.contains("\"name\": \"logo\""));

    picture.description = Description::Text("A logo".to_owned());
    assert_kept(&with(picture.clone()));
    assert_kept(&with(picture.decorative()));
    assert_kept(&with(Picture::icon("check", pt(12.0))));
}

#[test]
fn lists_are_kept() {
    let markers = [
        ListMarker::Bullet,
        ListMarker::Disc,
        ListMarker::Circle,
        ListMarker::Square,
        ListMarker::Number,
        ListMarker::LowerLetter,
        ListMarker::UpperLetter,
        ListMarker::LowerRoman,
        ListMarker::UpperRoman,
        ListMarker::Text("->".to_owned()),
        ListMarker::None,
    ];
    for marker in markers {
        let list = List::new(["one"])
            .item(ListItem::from("two").marker(marker.clone()))
            .item(ListItem::new(List::new(["inner"])).background(BLUE))
            .marker(marker)
            .start(7)
            .gap(pt(3.0))
            .indent(mm(9.0))
            .text_style(text_style())
            .marker_style(text_style())
            .id("list");
        assert_kept(&with(list));
    }
}

#[test]
fn tables_are_kept() {
    let mut row = Row::new(["Total", "1"]).background(BLUE);
    row.text_style = text_style();
    row.cells[0].column_span = 2;
    row.cells[0].row_span = 3;
    row.cells[0].padding = Some(Edges::ZERO);
    row.cells[0].vertical_align = Some(VerticalAlign::Bottom);
    row.cells[0].names_row = true;
    let table = Table::new()
        .column(Column::auto())
        .column(Column::fixed(mm(20.0)))
        .column(Column::percent(12.5))
        .column(Column::share(1.5).align(TextAlign::Right))
        .header(["a", "b", "c", "d"])
        .row(["1", "2", "3"])
        .row(row)
        .row([Cell::from(Container::row().child(Paragraph::new("x")))])
        .cell_padding(pt(1.0))
        .vertical_align(VerticalAlign::Middle)
        .lines(TableLines {
            width: pt(0.5),
            color: BLUE,
            between_rows: false,
            between_columns: true,
        })
        .stripes(BLUE)
        .text_style(text_style())
        .id("table");
    let text = assert_kept(&with(table));
    assert!(text.contains("\"1.5fr\"") && text.contains("\"12.5%\""));
}

#[test]
fn qr_codes_are_kept() {
    let code = Picture::qr_code("https://example.com").fit(Fit::Stretch);
    let text = assert_kept(&with(code.clone()));
    assert!(text.contains("\"qrCode\"") && !text.contains("description"));
    let code = code
        .correction(ErrorCorrection::Quartile)
        .description("Pay")
        .color(BLUE)
        .width(mm(30.0))
        .link("https://example.com");
    assert_kept(&with(code.clone()));
    assert_kept(&with(code.decorative()));
}

#[test]
fn dividers_are_kept() {
    for pattern in [LinePattern::Solid, LinePattern::Dashed, LinePattern::Dotted] {
        assert_kept(&with(Divider::new().pattern(pattern)));
    }
    let divider = Divider::vertical()
        .thickness(mm(1.0))
        .color(BLUE)
        .margin(pt(4.0))
        .link("#a")
        .id("a");
    assert_kept(&with(divider));
}

#[test]
fn the_choice_of_bookmarks_is_kept() {
    let document = with(Heading::new("a"));
    assert!(!assert_kept(&document).contains("bookmarks"));
    let text = assert_kept(&document.bookmarks(Bookmarks::None));
    assert!(text.contains("\"bookmarks\": false"));
}

#[test]
fn an_image_without_a_name_cannot_be_saved() {
    let bytes = include_bytes!("../../../tests/images/rgb.png");
    let image = images::Image::new(bytes).unwrap();
    let document = with(Picture::new(image.clone()));
    assert_eq!(json::write(&document), Err(json::WriteError::UnnamedImage));

    let named = with(Picture::new(ImageSource::from("photo"))).image("photo", image);
    let text = json::write(&named).unwrap();
    assert!(!text.contains("images"));
}

#[test]
fn numbers_that_json_cannot_hold_are_errors() {
    let document = with(Container::new().width(pt(f32::NAN)));
    assert_eq!(json::write(&document), Err(json::WriteError::InvalidNumber));
}

#[test]
fn every_side_is_kept() {
    for side in 0..4 {
        let sides: [f32; 4] = std::array::from_fn(|index| if index == side { 1.0 } else { 0.0 });
        let [top, right, bottom, left] = sides.map(pt);
        let edges = Edges::new(top, right, bottom, left);
        assert_kept(&with(Container::new().padding(edges)));
    }
}

#[test]
fn every_heading_level_is_kept() {
    for level in [
        HeadingLevel::One,
        HeadingLevel::Two,
        HeadingLevel::Three,
        HeadingLevel::Four,
        HeadingLevel::Five,
        HeadingLevel::Six,
    ] {
        assert_kept(&with(Heading::new("Title").level(level)));
    }
}

#[test]
fn a_row_can_have_only_a_background_or_only_a_text_style() {
    let row = || Row::from(["a"]);
    let table = Table::new()
        .row(row().background(BLUE))
        .row(row().text_style(text_style()));
    assert_kept(&with(table));
}

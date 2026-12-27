#![allow(clippy::unwrap_used)]

use document::{
    Color, Container, Document, Fit, ImageSource, PageSize, Picture, Section, TextStyle, percent,
    pt,
};
use images::Image;
use layout::{PaintItem, PaintedImage, TagKind, layout};
use text::Fonts;

/// The image has 60 by 40 pixels, which are 45 by 30 points.
fn picture() -> Picture {
    let bytes = include_bytes!("../../../tests/images/rgb.jpg");
    Picture::new(Image::new(bytes).unwrap())
}

/// Paints on a content area of 200 by 100 points.
fn paint(section_content: impl Into<document::Component>) -> Vec<Vec<PaintedImage>> {
    let section = Section::new(PageSize::new(pt(220.0), pt(120.0)))
        .margin(pt(10.0))
        .child(section_content);
    layout(&Document::new().section(section), &Fonts::new())
        .unwrap()
        .pages
        .into_iter()
        .map(|page| {
            page.items
                .into_iter()
                .filter_map(|item| match item {
                    PaintItem::Image(image) => Some(image),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

fn assert_place(content: impl Into<document::Component>, expected: [f32; 4]) {
    let rect = paint(content)[0][0].rect;
    let actual = [rect.x - 10.0, rect.y - 10.0, rect.width, rect.height];
    let is_equal = actual
        .iter()
        .zip(expected)
        .all(|(left, right)| (left - right).abs() < 0.05);
    assert!(is_equal, "{actual:?} is not {expected:?}");
}

#[test]
fn a_pixel_is_as_large_as_in_css() {
    assert_place(picture(), [0.0, 0.0, 45.0, 30.0]);
}

#[test]
fn proportions_follow_from_one_size() {
    assert_place(picture().width(pt(90.0)), [0.0, 0.0, 90.0, 60.0]);
    assert_place(picture().height(pt(20.0)), [0.0, 0.0, 30.0, 20.0]);
    assert_place(picture().width(percent(50.0)), [0.0, 0.0, 100.0, 66.67]);
    assert_place(picture().max_height(pt(15.0)), [0.0, 0.0, 22.5, 15.0]);
}

#[test]
fn a_wide_image_shrinks_to_its_space() {
    let narrow = Container::new().width(pt(30.0)).child(picture());
    assert_place(narrow, [0.0, 0.0, 30.0, 20.0]);
}

#[test]
fn an_image_can_fill_a_box_in_three_ways() {
    let boxed = |fit| picture().width(pt(90.0)).height(pt(90.0)).fit(fit);
    assert_place(boxed(Fit::Contain), [0.0, 15.0, 90.0, 60.0]);
    assert_place(boxed(Fit::Cover), [-22.5, 0.0, 135.0, 90.0]);
    assert_place(boxed(Fit::Stretch), [0.0, 0.0, 90.0, 90.0]);
}

#[test]
fn only_images_that_reach_past_their_shape_are_cut() {
    let shape = |picture: Picture| paint(picture)[0][0].shape;
    assert!(shape(picture()).is_none());
    assert!(shape(picture().radius(pt(5.0))).is_some());
    assert!(shape(picture().height(pt(80.0)).width(pt(80.0)).fit(Fit::Cover)).is_some());
}

#[test]
fn images_share_a_row() {
    let cell = || {
        Container::new()
            .grow(1.0)
            .child(picture().width(percent(100.0)).height(pt(60.0)))
    };
    let row = Container::row().child(cell()).child(cell()).child(cell());
    let images = &paint(row)[0];
    assert!(images.iter().all(|image| image.rect.width <= 66.7));
}

#[test]
fn an_image_moves_to_the_next_page_as_a_whole() {
    let pages = paint(
        Container::new()
            .child(Container::new().height(pt(80.0)))
            .child(picture()),
    );
    assert_eq!(pages[0].len(), 0);
    assert!((pages[1][0].rect.y - 10.0).abs() < 0.05);
    assert_eq!(pages[1][0].visible, None);
}

#[test]
fn decorative_images_have_no_tag() {
    let tags = |picture: Picture| {
        let document = Document::new().section(Section::new(PageSize::A6).child(picture));
        let layout = layout(&document, &Fonts::new()).unwrap();
        let kinds: Vec<TagKind> = layout
            .tags
            .iter()
            .map(|(_, tag)| tag.kind.clone())
            .collect();
        kinds
    };
    assert_eq!(tags(picture().decorative()), []);
    assert_eq!(
        tags(picture().description("A chart")),
        [TagKind::Figure {
            description: Some("A chart".to_owned())
        }]
    );
}

#[test]
fn a_picture_takes_the_color_of_the_text_around_it() {
    let red = Color::rgb(255, 0, 0);
    let blue = Color::rgb(0, 0, 255);
    let color = |picture: Picture| {
        let text_style = TextStyle {
            color: Some(red),
            ..TextStyle::default()
        };
        paint(Container::new().text_style(text_style).child(picture))[0][0].color
    };
    assert_eq!(color(picture()), red);
    assert_eq!(color(picture().color(blue)), blue);
    assert_eq!(paint(picture())[0][0].color, Color::BLACK);
}

#[test]
fn a_picture_can_name_an_image_of_the_document() {
    let named = Picture::new("logo").id("header-logo");
    let ImageSource::Loaded(image) = picture().image else {
        unreachable!()
    };
    let document = Document::new().section(
        Section::new(PageSize::A4)
            .child(named)
            .child(Container::new().height(pt(5.0)).background(Color::BLACK)),
    );

    let with_image = document.clone().image("logo", image);
    let result = layout(&with_image, &Fonts::new()).unwrap();
    assert_eq!(result.problems, []);
    assert_eq!(result.pages[0].items.len(), 2);

    let without_image = layout(&document, &Fonts::new()).unwrap();
    assert_eq!(without_image.pages[0].items.len(), 1);
    assert_eq!(
        without_image.problems[0].to_string(),
        "`header-logo`: the document has no image with the name `logo`"
    );
}

#[test]
fn a_qr_code_is_dark_whatever_the_text_color_is() {
    let white = TextStyle {
        color: Some(Color::WHITE),
        ..TextStyle::default()
    };
    let code = Picture::qr_code("https://example.com").width(pt(80.0));
    let painted = paint(Container::new().text_style(white).child(code.clone()));
    assert_eq!(painted[0][0].color, Color::BLACK);
    assert!((painted[0][0].rect.height - 80.0).abs() < 0.01);

    let blue = Color::rgb(0, 0, 255);
    assert_eq!(paint(code.color(blue))[0][0].color, blue);
}

#[test]
fn a_text_that_is_too_long_for_a_qr_code_is_reported() {
    let code = Picture::qr_code("a".repeat(3000)).id("code");
    let document = Document::new().section(Section::new(PageSize::A4).child(code));
    let result = layout(&document, &Fonts::new()).unwrap();
    assert_eq!(result.pages[0].items, []);
    assert_eq!(result.problems.len(), 1);
    assert_eq!(result.problems[0].element.as_deref(), Some("code"));
}

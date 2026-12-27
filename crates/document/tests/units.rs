use document::{Edges, Length, cm, inch, mm, pt, px};

fn assert_close(actual: Length, expected_points: f32) {
    assert!(
        (actual.points() - expected_points).abs() < 0.001,
        "{} is not close to {expected_points}",
        actual.points()
    );
}

#[test]
fn units_convert_to_points() {
    assert_close(pt(12.0), 12.0);
    assert_close(px(16.0), 12.0);
    assert_close(mm(25.4), 72.0);
    assert_close(cm(2.54), 72.0);
    assert_close(inch(1.0), 72.0);
}

#[test]
fn lengths_support_arithmetic() {
    assert_close(pt(10.0) + pt(5.0) - pt(3.0), 12.0);
    assert_close(pt(10.0) * 1.5, 15.0);
}

#[test]
fn symmetric_edges_follow_css_order() {
    assert_eq!(
        Edges::symmetric(pt(1.0), pt(2.0)),
        Edges::new(pt(1.0), pt(2.0), pt(1.0), pt(2.0))
    );
}

#[test]
fn a_single_length_becomes_equal_edges() {
    assert_eq!(Edges::from(pt(4.0)), Edges::all(pt(4.0)));
}

use document::Color;

#[test]
fn hex_notation_is_read() {
    assert_eq!("#fa0".parse(), Ok(Color::rgb(255, 170, 0)));
    assert_eq!("#fa08".parse(), Ok(Color::rgba(255, 170, 0, 136)));
    assert_eq!("#1F6feb".parse(), Ok(Color::rgb(31, 111, 235)));
    assert_eq!("#1f6feb80".parse(), Ok(Color::rgba(31, 111, 235, 128)));
}

#[test]
fn invalid_hex_is_rejected() {
    for text in ["", "#", "fa0", "#ab", "#abcde", "#ggg", "#1f6feb8", "#é00"] {
        let error = text.parse::<Color>().unwrap_err();
        assert!(error.to_string().contains(text));
    }
}

#[test]
fn alpha_can_be_replaced() {
    let faded = Color::BLACK.with_alpha(40);
    assert_eq!(faded, Color::rgba(0, 0, 0, 40));
    assert!(!faded.is_invisible());
    assert!(Color::TRANSPARENT.is_invisible());
}

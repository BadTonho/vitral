use vitral::prelude::*;

#[test]
fn prelude_and_root_expose_the_core_types() {
    let panel = Rect::new(0.0, 0.0, 200.0, 100.0).inset(Edges::all(10.0));
    assert!(panel.contains(Point::new(10.0, 10.0)));
    assert_eq!(panel.size, Size::new(180.0, 80.0));

    let accent: Color = "#3366ff".parse().unwrap();
    assert_eq!(
        accent,
        vitral::core::Color::from_rgba8(0x33, 0x66, 0xff, 0xff)
    );
    assert_eq!(
        vitral::Color::from_hex("#zz0000"),
        Err(vitral::ParseColorError)
    );
}

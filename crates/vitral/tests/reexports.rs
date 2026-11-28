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

#[test]
fn the_prelude_is_enough_to_describe_an_interface() {
    let count = signal(1);
    let doubled = memo(move || count.get() * 2);
    let view = column((
        text(move || format!("{}", doubled.get()))
            .font_size(18.0)
            .bold(),
        row((empty().grow(1.0), "right")).justify(Justify::End),
        container("card")
            .padding(Edges::symmetric(8.0, 12.0))
            .corner_radius(Corners::all(6.0))
            .border(Border::new(1.0, Color::BLACK))
            .width(Length::Px(120.0)),
    ))
    .align_items(Align::Start)
    .gap(4.0);
    let _: Element = view.into_element();
    let _ = (WindowOptions::new("unused"), MouseButton::Left);
    assert_eq!(doubled.get(), 2);
}

//! Buttons: every way to activate them, their states and their looks.

use std::{cell::Cell, rc::Rc};
use vitral_core::{Color, Point};
use vitral_layout::Align;
use vitral_reactive::signal;
use vitral_render::Primitive;
use vitral_testing::{HarnessOptions, TestHarness};
use vitral_theme::{Mode, Theme, Variant, contrast_ratio};
use vitral_view::{
    Element, MouseButton, Role, SemanticAction, ThemeChoice, column, container, dynamic, empty,
    row, text,
};
use vitral_widgets::{ButtonParts, Emphasis, Look, button, provide_look, vitral_look::ButtonStyle};

const EMPHASES: [Emphasis; 4] = [
    Emphasis::Normal,
    Emphasis::Primary,
    Emphasis::Danger,
    Emphasis::Subtle,
];

fn counting(count: &Rc<Cell<u32>>) -> impl FnMut() + 'static {
    let count = count.clone();
    move || count.set(count.get() + 1)
}

#[test]
fn pointer_keyboard_and_assistive_technology_all_activate() {
    let clicks = Rc::new(Cell::new(0));
    let mut ui = TestHarness::new(300.0, 100.0, || {
        column(button("Save").on_click(counting(&clicks))).align_items(Align::Start)
    });
    ui.click_role(Role::Button, "Save");
    assert_eq!(clicks.get(), 1);

    ui.focus_role(Role::Button, "Save");
    ui.press("Enter");
    assert_eq!(clicks.get(), 2);
    ui.press("Space");
    assert_eq!(clicks.get(), 3);

    let node = ui.get_by_role(Role::Button, "Save");
    assert!(ui.perform(node.id, SemanticAction::Click));
    assert_eq!(clicks.get(), 4);
    ui.assert_accessible();
}

#[test]
fn space_activates_on_release_and_can_be_cancelled() {
    let clicks = Rc::new(Cell::new(0));
    let mut ui = TestHarness::new(300.0, 100.0, || button("Go").on_click(counting(&clicks)));
    ui.tab();
    let space = |ui: &mut TestHarness, repeat: bool| {
        ui.tree().key_down(&vitral_view::KeyEvent {
            key: vitral_view::Key::Named(vitral_view::NamedKey::Space),
            code: vitral_view::Code::Named(vitral_view::NamedKey::Space),
            modifiers: Default::default(),
            repeat,
            text: Some(" ".into()),
        });
    };
    let release = |ui: &mut TestHarness| {
        ui.tree().key_up(&vitral_view::KeyEvent {
            key: vitral_view::Key::Named(vitral_view::NamedKey::Space),
            code: vitral_view::Code::Named(vitral_view::NamedKey::Space),
            modifiers: Default::default(),
            repeat: false,
            text: None,
        });
    };
    space(&mut ui, false);
    space(&mut ui, true);
    assert_eq!(clicks.get(), 0);
    release(&mut ui);
    assert_eq!(clicks.get(), 1);

    space(&mut ui, false);
    ui.press("Escape");
    release(&mut ui);
    assert_eq!(clicks.get(), 1);

    // Moving focus away also cancels.
    space(&mut ui, false);
    ui.tree().set_focus(None);
    release(&mut ui);
    assert_eq!(clicks.get(), 1);
}

#[test]
fn a_disabled_button_ignores_everything() {
    let clicks = Rc::new(Cell::new(0));
    let mut ui = TestHarness::new(300.0, 100.0, || {
        row(button("No").disabled(true).on_click(counting(&clicks)))
    });
    ui.click_role(Role::Button, "No");
    ui.tab();
    assert_eq!(ui.focused(), None);
    let node = ui.get_by_role(Role::Button, "No");
    assert!(node.disabled);
    assert!(!ui.perform(node.id, SemanticAction::Click));
    assert_eq!(clicks.get(), 0);
}

#[test]
fn a_callback_may_remove_its_own_button() {
    let mut ui = TestHarness::new(300.0, 200.0, || {
        let open = signal(true);
        column(dynamic(move || {
            if open.get() {
                column(button("Close").on_click(move || open.set(false)))
            } else {
                column(text("closed"))
            }
        }))
    });
    ui.focus_role(Role::Button, "Close");
    ui.press("Enter");
    assert!(ui.has_text("closed"));
    assert!(ui.take_errors().is_empty());
}

#[test]
fn a_button_built_in_a_dynamic_part_is_not_rebuilt_by_its_own_state() {
    let mut handle = None;
    let mut ui = TestHarness::new(300.0, 100.0, || {
        let disabled = signal(false);
        handle = Some(disabled);
        dynamic(move || button("Stay").disabled(move || disabled.get()))
    });
    ui.focus_role(Role::Button, "Stay");
    let before = ui.focused();
    ui.move_pointer(Point::new(10.0, 10.0));
    handle.expect("the view ran").set(false);
    assert_eq!(ui.focused(), before);
}

#[test]
fn unnamed_buttons_take_the_label_the_application_gives() {
    let mut ui = TestHarness::new(300.0, 100.0, || {
        button(empty().size(16.0, 16.0)).accessible_label("Add item")
    });
    ui.get_by_role(Role::Button, "Add item");
    ui.assert_accessible();
}

/// The colors of the boxes drawn behind the button's text.
fn fills(ui: &mut TestHarness) -> Vec<Color> {
    ui.scene()
        .items()
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::Box { paint, .. } => Some(paint.background),
            _ => None,
        })
        .collect()
}

#[test]
fn the_unstyled_look_paints_nothing() {
    let mut ui = TestHarness::new(300.0, 100.0, || {
        provide_look(Look::unstyled());
        column(EMPHASES.map(|emphasis| button("Plain").emphasis(emphasis)))
    });
    ui.tab();
    ui.move_pointer(Point::new(5.0, 5.0));
    assert!(
        ui.scene()
            .items()
            .iter()
            .all(|item| matches!(item.primitive, Primitive::Text { .. }))
    );
    assert_eq!(ui.all_by_role(Role::Button).len(), 4);
}

#[test]
fn a_look_or_a_single_button_can_have_its_own_skin() {
    let red = Color::rgba(1.0, 0.0, 0.0, 1.0);
    let blue = Color::rgba(0.0, 0.0, 1.0, 1.0);
    fn filled(color: Color) -> impl Fn(ButtonParts) -> Element {
        move |parts: ButtonParts| container(parts.content).background(color)
    }
    let clicks = Rc::new(Cell::new(0));
    let mut ui = TestHarness::new(300.0, 100.0, || {
        provide_look(Look::unstyled().with_button(filled(red)));
        column((
            button("look").on_click(counting(&clicks)),
            button("own").skin(filled(blue)),
        ))
    });
    assert_eq!(fills(&mut ui), [red, blue]);
    ui.click_role(Role::Button, "look");
    assert_eq!(clicks.get(), 1);
}

#[test]
fn vitrals_button_shows_hover_press_disabled_and_focus() {
    let mut handle = None;
    let mut ui = TestHarness::new(300.0, 100.0, || {
        let disabled = signal(false);
        handle = Some(disabled);
        column(
            button("State")
                .emphasis(Emphasis::Primary)
                .disabled(move || disabled.get()),
        )
        .padding(20.0)
        .align_items(Align::Start)
    });
    let colors = ui.tree().theme().colors;
    let normal = fills(&mut ui);
    assert_eq!(normal, [colors.accent]);
    let center = {
        let bounds = ui.get_by_role(Role::Button, "State").bounds;
        Point::new(
            bounds.origin.x + bounds.size.width / 2.0,
            bounds.origin.y + bounds.size.height / 2.0,
        )
    };
    ui.move_pointer(center);
    let hovered = fills(&mut ui);
    ui.pointer_down(center, MouseButton::Left);
    let pressed = fills(&mut ui);
    ui.pointer_up(center, MouseButton::Left);
    assert_ne!(hovered, normal);
    assert_ne!(pressed, hovered);

    // No ring for a pointer's focus, one for the keyboard's.
    ui.move_pointer(Point::new(290.0, 90.0));
    assert_eq!(fills(&mut ui).len(), 1);
    ui.tree().set_focus(None);
    ui.tab();
    assert_eq!(fills(&mut ui).len(), 2);

    handle.expect("the view ran").set(true);
    assert_eq!(fills(&mut ui), [colors.disabled_surface]);
}

#[test]
fn switching_variant_and_mode_keeps_the_button_and_its_focus() {
    let mut ui = TestHarness::new(300.0, 100.0, || button("Theme"));
    ui.focus_role(Role::Button, "Theme");
    let focused = ui.focused();
    let radius = |ui: &mut TestHarness| {
        ui.scene()
            .items()
            .iter()
            .find_map(|item| match &item.primitive {
                Primitive::Box { paint, .. } => Some(paint.corners.top_left),
                _ => None,
            })
            .expect("the button has a box")
    };
    let balanced = radius(&mut ui);
    ui.set_theme(ThemeChoice::fixed(Theme::vitral(
        Variant::Neutral,
        Mode::Dark,
    )));
    assert_ne!(radius(&mut ui), balanced);
    assert_eq!(ui.focused(), focused);
}

#[test]
fn a_larger_text_size_grows_the_button() {
    let height = |scale: f32| {
        let options = HarnessOptions {
            preferences: vitral_theme::SystemPreferences {
                text_scale: scale,
                ..Default::default()
            },
            ..HarnessOptions::default()
        };
        let mut ui = TestHarness::with_options(300.0, 200.0, options, || {
            column(button(text("Size"))).align_items(Align::Start)
        });
        let bounds = ui.get_by_role(Role::Button, "Size").bounds;
        let label = ui.find_text("Size").expect("shown");
        (bounds.size.height, label.size.height)
    };
    let (small, small_text) = height(1.0);
    let (large, large_text) = height(2.0);
    assert!(large_text > small_text * 1.6);
    // The room around the text stays, so the button grows a little less than the text.
    assert!(large > small * 1.4, "{small} -> {large}");
}

#[test]
fn every_button_style_stays_readable_in_every_theme() {
    for variant in [Variant::Neutral, Variant::Balanced, Variant::Glass] {
        for mode in [
            Mode::Light,
            Mode::Dark,
            Mode::HighContrastLight,
            Mode::HighContrastDark,
        ] {
            let theme = Theme::vitral(variant, mode);
            for accent in [None, Some("#ffcc00"), Some("#7a2ea8"), Some("#888888")] {
                let theme = match accent {
                    Some(accent) if !mode.is_high_contrast() => theme
                        .clone()
                        .with_accent(Color::from_hex(accent).expect("valid")),
                    _ => theme.clone(),
                };
                assert!(
                    vitral_theme::contrast_problems(&theme.colors, 4.5).is_empty(),
                    "{variant:?} {mode:?} {accent:?}: {:?}",
                    vitral_theme::contrast_problems(&theme.colors, 4.5)
                );
                for emphasis in EMPHASES {
                    let style = ButtonStyle::from_theme(&theme, emphasis);
                    let states = [
                        (style.background.normal, style.text.normal),
                        (style.background.hovered.expect("hover"), style.text.normal),
                        (style.background.pressed.expect("press"), style.text.normal),
                    ];
                    for (fill, text) in states {
                        // Quiet buttons are drawn over the surface behind them.
                        let shown = vitral_theme::composite(fill, theme.colors.surface);
                        let ratio = contrast_ratio(text, shown);
                        // Shading a quiet button may take a little from its contrast.
                        assert!(
                            ratio >= 4.0,
                            "{variant:?} {mode:?} {accent:?} {emphasis:?}: {ratio}"
                        );
                    }
                }
            }
        }
    }
}

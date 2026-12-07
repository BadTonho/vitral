//! The theme in a live interface: following the system, switching at run time, and drawing
//! with theme colors.

use vitral_core::{Color, Point};
use vitral_reactive::signal;
use vitral_render::Primitive;
use vitral_testing::{HarnessOptions, TestHarness};
use vitral_theme::{ColorScheme, Mode, SystemPreferences, Theme, Variant};
use vitral_view::{
    Platform, ScrollAxes, ThemeChoice, column, container, dynamic, text, text_edit, use_theme,
    use_theme_choice,
};

fn text_colors(ui: &mut TestHarness) -> Vec<Color> {
    ui.scene()
        .items()
        .iter()
        .filter_map(|item| match &item.primitive {
            Primitive::Text { color, .. } => Some(*color),
            _ => None,
        })
        .collect()
}

#[test]
fn text_without_a_color_follows_the_system_color_scheme() {
    let mut ui = TestHarness::new(300.0, 200.0, || column(text("Hello")));
    let light = Theme::vitral(Variant::Balanced, Mode::Light);
    assert_eq!(text_colors(&mut ui), [light.colors.text]);
    ui.set_preferences(SystemPreferences {
        color_scheme: ColorScheme::Dark,
        ..SystemPreferences::default()
    });
    let dark = Theme::vitral(Variant::Balanced, Mode::Dark);
    assert_eq!(text_colors(&mut ui), [dark.colors.text]);
    assert_eq!(ui.tree().theme().mode, Mode::Dark);
}

#[test]
fn views_read_the_theme_and_can_switch_it_at_run_time() {
    let mut ui = TestHarness::new(300.0, 200.0, || {
        let theme = use_theme();
        let choice = use_theme_choice();
        column(
            container(text(move || format!("{:?}", theme.get().variant)))
                .background(move || theme.get().colors.raised_surface)
                .on_click(move |_| choice.set(ThemeChoice::FollowSystem(Variant::Glass))),
        )
    });
    assert!(ui.has_text("Balanced"));
    ui.click_text("Balanced");
    assert!(ui.has_text("Glass"));
    ui.set_theme(ThemeChoice::fixed(Theme::vitral(
        Variant::Neutral,
        Mode::HighContrastDark,
    )));
    assert!(ui.has_text("Neutral"));
    assert_eq!(text_colors(&mut ui), [Color::WHITE]);
}

#[test]
fn larger_system_text_makes_theme_text_larger() {
    let mut ui = TestHarness::new(400.0, 200.0, || {
        let theme = use_theme();
        // Text styles are not reactive properties, so a part that uses the theme's typography
        // is rebuilt when it changes.
        column(dynamic(move || {
            text("Scaled").text_style(theme.get().typography.body)
        }))
    });
    let normal = ui.find_text("Scaled").unwrap().size;
    ui.set_preferences(SystemPreferences {
        text_scale: 2.0,
        ..SystemPreferences::default()
    });
    let scaled = ui.find_text("Scaled").unwrap().size;
    assert!(scaled.height > normal.height * 1.8, "{normal:?} {scaled:?}");
}

fn pixel(image: &vitral_render::Image, point: Point, scale: f32) -> [u8; 4] {
    image
        .pixel((point.x * scale) as u32, (point.y * scale) as u32)
        .expect("inside the image")
}

#[test]
fn selection_caret_and_scrollbars_are_drawn_with_theme_colors() {
    let value = signal("selected text".to_owned());
    let options = HarnessOptions {
        platform: Platform::Linux,
        ..HarnessOptions::default()
    };
    let mut ui = TestHarness::with_options(300.0, 200.0, options, move || {
        let rows: Vec<_> = (0..20)
            .map(|index| container(text(format!("Row {index}"))).height(30.0))
            .collect();
        column((
            text_edit(value).width(200.0).height(24.0),
            column(rows).height(120.0).scroll(ScrollAxes::Vertical),
        ))
        .padding(10.0)
    });
    ui.tab();
    ui.press("Ctrl+A");
    let image = match ui.render_image(1.0) {
        Ok(image) => image,
        Err(error) if std::env::var_os("VITRAL_REQUIRE_GPU").is_none() => {
            println!("SKIPPED: no graphics adapter ({error})");
            return;
        }
        Err(error) => panic!("a graphics adapter is required: {error}"),
    };
    let theme = Theme::default();
    let selection = vitral_theme::composite(theme.colors.selection, theme.colors.surface);
    let rect = ui.find_text("selected text").unwrap();
    // A spot inside the selection, between letters of the first word.
    let spot = pixel(
        &image,
        Point::new(rect.origin.x + 1.0, rect.origin.y + 2.0),
        1.0,
    );
    let expected = [
        (selection.r * 255.0) as i32,
        (selection.g * 255.0) as i32,
        (selection.b * 255.0) as i32,
    ];
    for (channel, want) in spot.iter().zip(expected) {
        assert!(
            (i32::from(*channel) - want).abs() <= 3,
            "{spot:?} vs {expected:?}"
        );
    }
    // The scrollbar thumb darkens the right edge of the list.
    let thumb = pixel(
        &image,
        Point::new(10.0 + 280.0 - 6.0, 10.0 + 24.0 + 10.0),
        1.0,
    );
    assert!(thumb[0] < 230, "{thumb:?}");
    // Away from it, the list is the surface color.
    let empty = pixel(&image, Point::new(250.0, 100.0), 1.0);
    assert!(empty[0] > 245, "{empty:?}");
}

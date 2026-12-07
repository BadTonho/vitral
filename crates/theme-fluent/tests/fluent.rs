use vitral_core::Color;
use vitral_theme::{
    ColorScheme, Layer, Material, Mode, SystemPreferences, composite, contrast_problems,
    contrast_ratio,
};
use vitral_theme_fluent::{from_preferences, look, theme, theme_choice};

const MODES: [Mode; 4] = [
    Mode::Light,
    Mode::Dark,
    Mode::HighContrastLight,
    Mode::HighContrastDark,
];

#[test]
fn fluent_colors_meet_contrast_in_every_mode() {
    for mode in MODES {
        let current = theme(mode);
        let minimum = if mode.is_high_contrast() { 7.0 } else { 4.5 };
        let problems = contrast_problems(&current.colors, minimum);
        assert!(problems.is_empty(), "{mode:?}: {problems:?}");
        let ring = contrast_ratio(current.colors.focus_ring, current.colors.surface);
        assert!(ring >= 3.0, "{mode:?}: focus ring {ring}");
    }
}

#[test]
fn fluent_data_palette_reads_and_differs() {
    for mode in MODES {
        let current = theme(mode);
        for (index, color) in current.colors.data.iter().enumerate() {
            let ratio = contrast_ratio(*color, current.colors.surface);
            assert!(ratio >= 4.5, "{mode:?} data[{index}]: {ratio}");
            assert!(!current.colors.data[index + 1..].contains(color));
        }
    }
}

#[test]
fn fluent_translucent_surfaces_read_over_black_and_white() {
    for mode in MODES {
        let current = theme(mode);
        for layer in [Layer::Base, Layer::Raised, Layer::Floating, Layer::Overlay] {
            let Material::Translucent { tint, blur } = current.materials.get(layer) else {
                continue;
            };
            assert!(blur > 0.0);
            for behind in [Color::BLACK, Color::WHITE] {
                let shown = composite(tint, behind);
                assert!(contrast_ratio(current.colors.text, shown) >= 4.5);
                assert!(contrast_ratio(current.colors.muted_text, shown) >= 4.5);
            }
        }
    }
}

#[test]
fn fluent_preferences_and_high_contrast_behave_safely() {
    for mode in [Mode::HighContrastLight, Mode::HighContrastDark] {
        let hc = theme(mode);
        for layer in [Layer::Base, Layer::Raised, Layer::Floating, Layer::Overlay] {
            assert!(!hc.materials.get(layer).is_translucent());
        }
    }

    let reduced = from_preferences(&SystemPreferences {
        color_scheme: ColorScheme::Dark,
        reduce_motion: true,
        reduce_transparency: true,
        ..SystemPreferences::default()
    });
    assert_eq!(reduced.mode, Mode::Dark);
    assert!(reduced.motion.fast.is_zero());
    assert!(!reduced.materials.get(Layer::Floating).is_translucent());

    for accent in [
        "#ffff00", "#00ffff", "#7f7f7f", "#000000", "#ffffff", "#e81123", "#0078d4",
    ] {
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            let resolved = from_preferences(&SystemPreferences {
                color_scheme: scheme,
                accent: Some(Color::from_hex(accent).unwrap()),
                ..SystemPreferences::default()
            });
            assert!(
                contrast_problems(&resolved.colors, 4.5).is_empty(),
                "{scheme:?} {accent}"
            );
        }
    }
}

#[test]
fn fluent_choice_and_look_are_consistent() {
    assert_eq!(theme_choice(), theme_choice());
    let dark = theme_choice().resolve(&SystemPreferences {
        color_scheme: ColorScheme::Dark,
        ..SystemPreferences::default()
    });
    assert_eq!(dark.mode, Mode::Dark);
    let _ = look();
}

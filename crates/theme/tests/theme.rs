use vitral_core::Color;
use vitral_text::FontFamily;
use vitral_theme::{
    ColorScheme, Layer, Material, Mode, SystemPreferences, TextRole, Theme, Variant, composite,
    contrast_problems, contrast_ratio,
};

const VARIANTS: [Variant; 3] = [Variant::Neutral, Variant::Balanced, Variant::Glass];
const MODES: [Mode; 4] = [
    Mode::Light,
    Mode::Dark,
    Mode::HighContrastLight,
    Mode::HighContrastDark,
];

#[test]
fn every_text_color_reads_on_every_surface() {
    for variant in VARIANTS {
        for mode in MODES {
            let theme = Theme::vitral(variant, mode);
            let minimum = if mode.is_high_contrast() { 7.0 } else { 4.5 };
            let problems = contrast_problems(&theme.colors, minimum);
            assert!(problems.is_empty(), "{variant:?} {mode:?}: {problems:?}");
            // Borders and the focus ring are shapes, which need 3:1.
            let ring = contrast_ratio(theme.colors.focus_ring, theme.colors.surface);
            assert!(ring >= 3.0, "{variant:?} {mode:?}: focus ring {ring}");
        }
    }
}

#[test]
fn data_colors_read_on_the_surface_and_differ_from_each_other() {
    for mode in [
        Mode::Light,
        Mode::Dark,
        Mode::HighContrastLight,
        Mode::HighContrastDark,
    ] {
        let theme = Theme::vitral(Variant::Balanced, mode);
        for (index, color) in theme.colors.data.iter().enumerate() {
            let ratio = contrast_ratio(*color, theme.colors.surface);
            assert!(ratio >= 4.5, "{mode:?} data color {index}: {ratio:.2}");
        }
        for (index, color) in theme.colors.data.iter().enumerate() {
            assert!(
                !theme.colors.data[index + 1..].contains(color),
                "{mode:?} repeats data color {index}"
            );
        }
    }
}

#[test]
fn variants_differ_in_materials_and_high_contrast_is_always_opaque() {
    let neutral = Theme::vitral(Variant::Neutral, Mode::Light);
    let balanced = Theme::vitral(Variant::Balanced, Mode::Light);
    let glass = Theme::vitral(Variant::Glass, Mode::Light);
    let layers = [Layer::Base, Layer::Raised, Layer::Floating, Layer::Overlay];
    assert!(
        layers
            .iter()
            .all(|&layer| !neutral.materials.get(layer).is_translucent())
    );
    assert!(!balanced.materials.get(Layer::Base).is_translucent());
    assert!(balanced.materials.get(Layer::Floating).is_translucent());
    assert!(
        layers
            .iter()
            .all(|&layer| glass.materials.get(layer).is_translucent())
    );
    for variant in VARIANTS {
        let theme = Theme::vitral(variant, Mode::HighContrastDark);
        assert!(
            layers
                .iter()
                .all(|&layer| !theme.materials.get(layer).is_translucent())
        );
    }
}

#[test]
fn text_reads_on_translucent_surfaces_whatever_is_behind_them() {
    for variant in VARIANTS {
        for mode in MODES {
            let theme = Theme::vitral(variant, mode);
            for layer in [Layer::Base, Layer::Raised, Layer::Floating, Layer::Overlay] {
                let Material::Translucent { tint, blur } = theme.materials.get(layer) else {
                    continue;
                };
                assert!(blur > 0.0);
                // Blurring only averages what is behind, so black and white bound it.
                for behind in [Color::BLACK, Color::WHITE] {
                    let surface = composite(tint, behind);
                    for (name, text) in [
                        ("text", theme.colors.text),
                        ("muted text", theme.colors.muted_text),
                    ] {
                        let ratio = contrast_ratio(text, surface);
                        assert!(
                            ratio >= 4.5,
                            "{variant:?} {mode:?} {layer:?} {name} over {behind:?}: {ratio}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn reduced_transparency_makes_every_surface_opaque() {
    let preferences = SystemPreferences {
        reduce_transparency: true,
        ..SystemPreferences::default()
    };
    let theme = Theme::from_preferences(Variant::Glass, &preferences);
    let plain = Theme::vitral(Variant::Glass, Mode::Light);
    for layer in [Layer::Base, Layer::Raised, Layer::Floating, Layer::Overlay] {
        let material = theme.materials.get(layer);
        assert!(!material.is_translucent());
        assert_eq!(material.fallback(), plain.materials.get(layer).fallback());
    }
}

#[test]
fn preferences_choose_the_mode_font_size_and_motion() {
    let preferences = SystemPreferences {
        color_scheme: ColorScheme::Dark,
        accent: None,
        font_family: Some("Ubuntu".into()),
        text_scale: 1.5,
        high_contrast: false,
        reduce_motion: true,
        reduce_transparency: false,
    };
    let theme = Theme::from_preferences(Variant::Glass, &preferences);
    let plain = Theme::vitral(Variant::Glass, Mode::Dark);
    assert_eq!(theme.mode, Mode::Dark);
    assert_eq!(theme.variant, Variant::Glass);
    assert_eq!(
        theme.typography.style(TextRole::Body).size,
        plain.typography.body.size * 1.5
    );
    assert_eq!(
        theme.typography.body.family,
        FontFamily::Named("Ubuntu".into())
    );
    assert_eq!(theme.typography.code.family, FontFamily::Monospace);
    assert!(theme.motion.fast.is_zero() && theme.motion.caret_blink.is_zero());
    assert_eq!(theme.motion.standard, plain.motion.standard);

    let contrast = SystemPreferences {
        high_contrast: true,
        accent: Some(Color::from_hex("#ff00ff").unwrap()),
        ..SystemPreferences::default()
    };
    let theme = Theme::from_preferences(Variant::Balanced, &contrast);
    assert_eq!(theme.mode, Mode::HighContrastLight);
    // High contrast keeps its own accent.
    assert_eq!(
        theme.colors.accent,
        Theme::vitral(Variant::Balanced, Mode::HighContrastLight)
            .colors
            .accent
    );
}

#[test]
fn any_system_accent_becomes_readable() {
    let accents = [
        "#ffff00", "#00ffff", "#7f7f7f", "#000000", "#ffffff", "#e81123", "#0078d4",
    ];
    for mode in [Mode::Light, Mode::Dark] {
        for accent in accents {
            let theme = Theme::vitral(Variant::Balanced, mode)
                .with_accent(Color::from_hex(accent).unwrap());
            let colors = &theme.colors;
            let on_accent = contrast_ratio(colors.accent_text, colors.accent);
            assert!(
                on_accent >= 4.5,
                "{mode:?} {accent}: text on accent {on_accent}"
            );
            let against_surface = contrast_ratio(colors.accent, colors.surface);
            assert!(
                against_surface >= 3.0,
                "{mode:?} {accent}: accent {against_surface}"
            );
            assert_eq!(colors.focus_ring, colors.accent);
            assert!(
                contrast_problems(colors, 4.5).is_empty(),
                "{mode:?} {accent}"
            );
        }
    }
}

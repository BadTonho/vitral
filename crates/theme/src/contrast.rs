//! Color contrast, as defined by the Web Content Accessibility Guidelines (WCAG 2).

use vitral_core::Color;

/// The relative luminance of a color, from 0 (black) to 1 (white). Alpha is ignored.
pub fn luminance(color: Color) -> f32 {
    fn channel(value: f32) -> f32 {
        let value = value.clamp(0.0, 1.0);
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

/// The contrast ratio between two colors, from 1 (none) to 21 (black on white). Text needs at
/// least 4.5, large text and interface shapes at least 3.
pub fn contrast_ratio(a: Color, b: Color) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    let (light, dark) = if a > b { (a, b) } else { (b, a) };
    (light + 0.05) / (dark + 0.05)
}

/// `color` on top of `background`, as the eye sees it: alpha blended into an opaque color.
pub fn composite(color: Color, background: Color) -> Color {
    let alpha = color.a.clamp(0.0, 1.0);
    Color::rgba(
        color.r * alpha + background.r * (1.0 - alpha),
        color.g * alpha + background.g * (1.0 - alpha),
        color.b * alpha + background.b * (1.0 - alpha),
        1.0,
    )
}

/// Black or white, whichever reads better on `background`.
pub fn readable_on(background: Color) -> Color {
    if contrast_ratio(Color::BLACK, background) >= contrast_ratio(Color::WHITE, background) {
        Color::BLACK
    } else {
        Color::WHITE
    }
}

/// `color`, darkened or lightened just enough to reach `ratio` against `against`. Moves away
/// from `against`'s luminance; returns black or white when even they fall short.
pub fn with_contrast(color: Color, against: Color, ratio: f32) -> Color {
    if contrast_ratio(color, against) >= ratio {
        return color;
    }
    let target = if luminance(against) > 0.5 {
        Color::BLACK
    } else {
        Color::WHITE
    };
    // Twenty steps are enough for every 8-bit color to land within a step of the ideal.
    for step in 1..=20 {
        let mixed = color.lerp(target, step as f32 / 20.0);
        if contrast_ratio(mixed, against) >= ratio {
            return mixed.with_alpha(color.a);
        }
    }
    target.with_alpha(color.a)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_ratios() {
        assert!((contrast_ratio(Color::BLACK, Color::WHITE) - 21.0).abs() < 0.01);
        assert_eq!(contrast_ratio(Color::WHITE, Color::WHITE), 1.0);
        let gray = Color::from_hex("#777777").unwrap();
        assert!((contrast_ratio(gray, Color::WHITE) - 4.48).abs() < 0.02);
    }

    #[test]
    fn colors_are_adjusted_until_they_read() {
        let pale = Color::from_hex("#a0c4ff").unwrap();
        let adjusted = with_contrast(pale, Color::WHITE, 4.5);
        assert!(contrast_ratio(adjusted, Color::WHITE) >= 4.5);
        assert!(luminance(adjusted) < luminance(pale));
        let dark = with_contrast(Color::from_hex("#202020").unwrap(), Color::BLACK, 7.0);
        assert!(contrast_ratio(dark, Color::BLACK) >= 7.0);
        assert_eq!(
            readable_on(Color::from_hex("#ffd400").unwrap()),
            Color::BLACK
        );
        assert_eq!(
            readable_on(Color::from_hex("#1d3f8f").unwrap()),
            Color::WHITE
        );
    }

    #[test]
    fn compositing_blends_with_the_background() {
        let half = Color::BLACK.with_alpha(0.5);
        let blended = composite(half, Color::WHITE);
        assert!((blended.r - 0.5).abs() < 1e-6 && blended.a == 1.0);
    }
}

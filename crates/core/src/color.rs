//! Colors with straight (not premultiplied) alpha.

use std::{fmt, str::FromStr};

/// A color with red, green, blue and alpha channels between 0.0 and 1.0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Color = Color::rgba(0.0, 0.0, 0.0, 0.0);
    pub const BLACK: Color = Color::rgba(0.0, 0.0, 0.0, 1.0);
    pub const WHITE: Color = Color::rgba(1.0, 1.0, 1.0, 1.0);

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub fn from_rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        let channel = |value: u8| f32::from(value) / 255.0;
        Self::rgba(channel(r), channel(g), channel(b), channel(a))
    }

    /// Parses `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
    pub fn from_hex(text: &str) -> Result<Self, ParseColorError> {
        let digits = text.strip_prefix('#').ok_or(ParseColorError)?;
        // `from_str_radix` alone would also accept a leading `+`.
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(ParseColorError);
        }
        let byte = |index: usize, width: usize| {
            let part = &digits[index * width..index * width + width];
            let value = u8::from_str_radix(part, 16).map_err(|_| ParseColorError)?;
            Ok(if width == 1 { value * 17 } else { value })
        };
        let (width, count) = match digits.len() {
            3 => (1, 3),
            4 => (1, 4),
            6 => (2, 3),
            8 => (2, 4),
            _ => return Err(ParseColorError),
        };
        let alpha = if count == 4 { byte(3, width)? } else { 255 };
        Ok(Self::from_rgba8(
            byte(0, width)?,
            byte(1, width)?,
            byte(2, width)?,
            alpha,
        ))
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }

    /// Mixes toward `other`: 0.0 gives `self`, 1.0 gives `other`. `t` is clamped to 0..=1.
    pub fn lerp(self, other: Color, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mix = |from: f32, to: f32| from + (to - from) * t;
        Self::rgba(
            mix(self.r, other.r),
            mix(self.g, other.g),
            mix(self.b, other.b),
            mix(self.a, other.a),
        )
    }
}

impl FromStr for Color {
    type Err = ParseColorError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::from_hex(text)
    }
}

/// The text is not a `#`-prefixed hexadecimal color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseColorError;

impl fmt::Display for ParseColorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("expected a color in the form #rgb, #rgba, #rrggbb or #rrggbbaa")
    }
}

impl std::error::Error for ParseColorError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_hex_form() {
        assert_eq!(
            Color::from_hex("#ff0000"),
            Ok(Color::rgba(1.0, 0.0, 0.0, 1.0))
        );
        assert_eq!(Color::from_hex("#f00"), Color::from_hex("#ff0000"));
        assert_eq!(Color::from_hex("#f008"), Color::from_hex("#ff000088"));
        assert_eq!("#00000000".parse::<Color>(), Ok(Color::TRANSPARENT));
        assert_eq!(Color::from_hex("#FFFFFF"), Ok(Color::WHITE));
    }

    #[test]
    fn rejects_malformed_hex() {
        for text in [
            "", "#", "ff0000", "#ff000", "#gg0000", "#ff00000", "#ffé0", "#+f0", "#+f0000",
        ] {
            assert_eq!(Color::from_hex(text), Err(ParseColorError), "{text:?}");
        }
    }

    #[test]
    fn lerp_mixes_and_clamps() {
        let mid = Color::BLACK.lerp(Color::WHITE, 0.5);
        assert_eq!(mid, Color::rgba(0.5, 0.5, 0.5, 1.0));
        assert_eq!(Color::BLACK.lerp(Color::WHITE, -1.0), Color::BLACK);
        assert_eq!(Color::BLACK.lerp(Color::WHITE, 2.0), Color::WHITE);
        assert_eq!(Color::WHITE.with_alpha(0.25).a, 0.25);
    }
}

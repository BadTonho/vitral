//! How text looks: size, line height, weight, slant and font family.

/// The font family to use. Generic families map to whatever the system provides.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum FontFamily {
    #[default]
    SansSerif,
    Serif,
    Monospace,
    /// A family by name, such as `"Inter"`.
    Named(String),
}

/// The appearance of a run of text.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// Font size in logical pixels.
    pub size: f32,
    /// Distance between lines, as a multiple of the font size.
    pub line_height: f32,
    /// From 100 (thin) to 900 (black); 400 is regular and 700 bold.
    pub weight: u16,
    pub italic: bool,
    pub family: FontFamily,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: 14.0,
            line_height: 1.3,
            weight: 400,
            italic: false,
            family: FontFamily::SansSerif,
        }
    }
}

impl TextStyle {
    /// The distance between lines in logical pixels. Never below one pixel.
    pub fn line_height_px(&self) -> f32 {
        (self.size * self.line_height).max(1.0)
    }

    /// Font size with invalid values replaced, so shaping never receives zero or NaN.
    pub(crate) fn safe_size(&self) -> f32 {
        if self.size.is_finite() && self.size > 0.0 {
            self.size
        } else {
            TextStyle::default().size
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_height_scales_with_size_and_stays_positive() {
        let style = TextStyle {
            size: 20.0,
            line_height: 1.5,
            ..TextStyle::default()
        };
        assert_eq!(style.line_height_px(), 30.0);
        let tiny = TextStyle {
            size: 0.1,
            line_height: 1.0,
            ..TextStyle::default()
        };
        assert_eq!(tiny.line_height_px(), 1.0);
        let broken = TextStyle {
            size: f32::NAN,
            ..TextStyle::default()
        };
        assert_eq!(broken.safe_size(), 14.0);
    }
}

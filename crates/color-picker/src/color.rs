//! Color models: hue, saturation and value or lightness, and hexadecimal text.

use vitral_core::Color;

/// A color as hue, saturation and value (brightness), the model of the picker's area.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hsv {
    /// In degrees, from 0 up to 360.
    pub h: f32,
    /// From 0 to 1.
    pub s: f32,
    /// From 0 to 1.
    pub v: f32,
    /// Opacity, from 0 to 1.
    pub a: f32,
}

/// A color as hue, saturation and lightness, as CSS writes them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hsl {
    /// In degrees, from 0 up to 360.
    pub h: f32,
    /// From 0 to 1.
    pub s: f32,
    /// From 0 to 1.
    pub l: f32,
    /// Opacity, from 0 to 1.
    pub a: f32,
}

/// The hue of `color` in degrees and its largest and smallest channels; the hue is 0 for
/// grays, which have none.
fn hue_and_range(color: Color) -> (f32, f32, f32) {
    let (r, g, b) = (
        color.r.clamp(0.0, 1.0),
        color.g.clamp(0.0, 1.0),
        color.b.clamp(0.0, 1.0),
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    let hue = if delta <= f32::EPSILON {
        0.0
    } else if max == r {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    (hue.rem_euclid(360.0), max, min)
}

/// The color of `hue` at full saturation and value, with `chroma`, the largest channel
/// minus the smallest, and `low`, the smallest.
fn from_hue(hue: f32, chroma: f32, low: f32, alpha: f32) -> Color {
    let sector = hue.rem_euclid(360.0) / 60.0;
    let x = chroma * (1.0 - (sector.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match sector as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    Color::rgba(r + low, g + low, b + low, alpha.clamp(0.0, 1.0))
}

impl Hsv {
    pub fn new(h: f32, s: f32, v: f32, a: f32) -> Self {
        Self { h, s, v, a }
    }

    pub fn from_color(color: Color) -> Self {
        let (h, max, min) = hue_and_range(color);
        let s = if max <= 0.0 { 0.0 } else { (max - min) / max };
        Self {
            h,
            s,
            v: max,
            a: color.a.clamp(0.0, 1.0),
        }
    }

    pub fn to_color(self) -> Color {
        let (s, v) = (self.s.clamp(0.0, 1.0), self.v.clamp(0.0, 1.0));
        let chroma = v * s;
        from_hue(self.h, chroma, v - chroma, self.a)
    }
}

impl Hsl {
    pub fn new(h: f32, s: f32, l: f32, a: f32) -> Self {
        Self { h, s, l, a }
    }

    pub fn from_color(color: Color) -> Self {
        let (h, max, min) = hue_and_range(color);
        let l = (max + min) / 2.0;
        let delta = max - min;
        let s = if delta <= f32::EPSILON {
            0.0
        } else {
            delta / (1.0 - (2.0 * l - 1.0).abs())
        };
        Self {
            h,
            s: s.clamp(0.0, 1.0),
            l,
            a: color.a.clamp(0.0, 1.0),
        }
    }

    pub fn to_color(self) -> Color {
        let (s, l) = (self.s.clamp(0.0, 1.0), self.l.clamp(0.0, 1.0));
        let chroma = (1.0 - (2.0 * l - 1.0).abs()) * s;
        from_hue(self.h, chroma, l - chroma / 2.0, self.a)
    }
}

/// The color's channels from 0 to 255, rounded.
pub fn to_rgba8(color: Color) -> [u8; 4] {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    [
        channel(color.r),
        channel(color.g),
        channel(color.b),
        channel(color.a),
    ]
}

/// `#rrggbb`, or `#rrggbbaa` when `alpha` is true and the color is not opaque.
pub fn to_hex(color: Color, alpha: bool) -> String {
    let [r, g, b, a] = to_rgba8(color);
    if alpha && a < 255 {
        format!("#{r:02x}{g:02x}{b:02x}{a:02x}")
    } else {
        format!("#{r:02x}{g:02x}{b:02x}")
    }
}

/// Reads `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`, with or without the `#`.
pub fn parse_hex(text: &str) -> Option<Color> {
    let text = text.trim();
    let digits = text.strip_prefix('#').unwrap_or(text);
    Color::from_hex(&format!("#{digits}")).ok()
}

/// Whether two colors are the same once written with eight bits a channel.
pub fn same_rgba8(a: Color, b: Color) -> bool {
    to_rgba8(a) == to_rgba8(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Color, b: Color) -> bool {
        [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a]
            .iter()
            .all(|delta| delta.abs() < 1e-4)
    }

    #[test]
    fn primaries_have_known_hues() {
        let red = Hsv::from_color(Color::rgba(1.0, 0.0, 0.0, 1.0));
        assert_eq!((red.h, red.s, red.v), (0.0, 1.0, 1.0));
        let green = Hsv::from_color(Color::rgba(0.0, 1.0, 0.0, 1.0));
        assert_eq!(green.h, 120.0);
        let blue = Hsl::from_color(Color::rgba(0.0, 0.0, 1.0, 0.5));
        assert_eq!((blue.h, blue.s, blue.l, blue.a), (240.0, 1.0, 0.5, 0.5));
        let gray = Hsv::from_color(Color::rgba(0.5, 0.5, 0.5, 1.0));
        assert_eq!((gray.h, gray.s), (0.0, 0.0));
        assert!(close(
            Hsv::new(360.0, 1.0, 1.0, 1.0).to_color(),
            Color::rgba(1.0, 0.0, 0.0, 1.0)
        ));
    }

    #[test]
    fn every_color_round_trips() {
        for r in (0..=255).step_by(15) {
            for g in (0..=255).step_by(17) {
                for b in (0..=255).step_by(51) {
                    let color = Color::from_rgba8(r, g, b, 200);
                    assert!(close(Hsv::from_color(color).to_color(), color), "{color:?}");
                    assert!(close(Hsl::from_color(color).to_color(), color), "{color:?}");
                }
            }
        }
    }

    #[test]
    fn hex_text_reads_and_writes() {
        let color = Color::from_rgba8(0x24, 0x63, 0xd9, 0x80);
        assert_eq!(to_hex(color, true), "#2463d980");
        assert_eq!(to_hex(color, false), "#2463d9");
        assert_eq!(to_hex(color.with_alpha(1.0), true), "#2463d9");
        assert!(same_rgba8(parse_hex("2463d980").unwrap(), color));
        assert!(same_rgba8(parse_hex(" #2463D980 ").unwrap(), color));
        assert_eq!(parse_hex("#fff"), Some(Color::WHITE));
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("blue"), None);
    }
}

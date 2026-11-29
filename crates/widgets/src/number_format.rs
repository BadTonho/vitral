//! How number fields write and read numbers.

use std::{fmt, rc::Rc};

type Write = Rc<dyn Fn(f64) -> String>;
type Read = Rc<dyn Fn(&str) -> Option<f64>>;

/// How a [number field](crate::number_field) writes and reads numbers. The framework knows
/// no language: give it the separators of the user's, or functions of your own.
///
/// ```
/// use vitral_widgets::NumberFormat;
///
/// let format = NumberFormat::new()
///     .decimal_separator(',')
///     .grouping_separator('.')
///     .precision(2);
/// assert_eq!(format.write(1234.5, format.fixed_precision()), "1.234,50");
/// assert_eq!(format.read("1.234,5"), Some(1234.5));
/// ```
#[derive(Clone)]
pub struct NumberFormat {
    decimal: char,
    grouping: Option<char>,
    precision: Option<u32>,
    custom: Option<(Write, Read)>,
}

impl fmt::Debug for NumberFormat {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NumberFormat")
            .field("decimal", &self.decimal)
            .field("grouping", &self.grouping)
            .field("precision", &self.precision)
            .field("custom", &self.custom.is_some())
            .finish()
    }
}

impl Default for NumberFormat {
    fn default() -> Self {
        Self::new()
    }
}

impl NumberFormat {
    /// A point before the decimals, no grouping, and as many decimals as the number has.
    pub fn new() -> Self {
        Self {
            decimal: '.',
            grouping: None,
            precision: None,
            custom: None,
        }
    }

    /// The character between the whole part and the decimals, such as `','`.
    pub fn decimal_separator(mut self, separator: char) -> Self {
        self.decimal = separator;
        self
    }

    /// A character between each three digits of the whole part, such as `'.'` or a space.
    /// It is optional in what the user types.
    pub fn grouping_separator(mut self, separator: char) -> Self {
        self.grouping = Some(separator);
        self
    }

    /// Writes this many decimals, and rounds what the user types to them. Integers have
    /// none.
    pub fn precision(mut self, decimals: u32) -> Self {
        self.precision = Some(decimals);
        self
    }

    /// Writes and reads numbers with functions of your own, such as for percentages or
    /// units. The field then accepts any text while typing; `read` returns `None` for what
    /// is not a number.
    pub fn custom(
        mut self,
        write: impl Fn(f64) -> String + 'static,
        read: impl Fn(&str) -> Option<f64> + 'static,
    ) -> Self {
        self.custom = Some((Rc::new(write), Rc::new(read)));
        self
    }

    /// The number of decimals set with [`NumberFormat::precision`].
    pub fn fixed_precision(&self) -> Option<u32> {
        self.precision
    }

    pub(crate) fn is_custom(&self) -> bool {
        self.custom.is_some()
    }

    /// `number` as text, with `precision` decimals, or as many as it has.
    pub fn write(&self, number: f64, precision: Option<u32>) -> String {
        if let Some((write, _)) = &self.custom {
            return write(number);
        }
        if !number.is_finite() {
            return String::new();
        }
        // Adding zero turns negative zero into zero.
        let number = number + 0.0;
        let plain = match precision {
            Some(digits) => format!("{number:.*}", digits.min(17) as usize),
            None => format!("{number}"),
        };
        let (sign, digits) = match plain.strip_prefix('-') {
            // A number rounded to zero has no sign.
            Some(digits) if digits.chars().any(|c| ('1'..='9').contains(&c)) => ("-", digits),
            Some(digits) => ("", digits),
            None => ("", plain.as_str()),
        };
        let (whole, fraction) = match digits.split_once('.') {
            Some((whole, fraction)) => (whole, Some(fraction)),
            None => (digits, None),
        };
        let mut text = sign.to_owned();
        for (index, digit) in whole.chars().enumerate() {
            if let Some(grouping) = self.grouping
                && index > 0
                && (whole.len() - index).is_multiple_of(3)
            {
                text.push(grouping);
            }
            text.push(digit);
        }
        if let Some(fraction) = fraction {
            text.push(self.decimal);
            text.push_str(fraction);
        }
        text
    }

    /// The number `text` stands for, or `None` when it is not one.
    pub fn read(&self, text: &str) -> Option<f64> {
        if let Some((_, read)) = &self.custom {
            return read(text).filter(|number| number.is_finite());
        }
        let mut plain = String::with_capacity(text.len());
        for character in text.trim().chars() {
            match character {
                c if c == self.decimal => plain.push('.'),
                c if self.is_grouping(c) => {}
                // The minus sign some keyboards and documents use.
                '\u{2212}' => plain.push('-'),
                c if c.is_ascii_digit() || c == '-' || c == '+' => plain.push(c),
                _ => return None,
            }
        }
        if !plain.chars().any(|c| c.is_ascii_digit()) {
            return None;
        }
        plain
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
    }

    fn is_grouping(&self, character: char) -> bool {
        match self.grouping {
            // Any kind of space stands for a space.
            Some(grouping) if grouping.is_whitespace() => character.is_whitespace(),
            Some(grouping) => character == grouping,
            None => false,
        }
    }

    /// `typed` without the characters a number cannot have.
    pub(crate) fn filter(&self, typed: &str, integer: bool) -> String {
        typed
            .chars()
            .filter(|&c| {
                c.is_ascii_digit()
                    || matches!(c, '-' | '+' | '\u{2212}')
                    || (!integer && c == self.decimal)
                    || self.is_grouping(c)
            })
            .collect()
    }
}

/// A value a [number field](crate::number_field) edits: an integer, a floating point number
/// or an `Option` of one, which the field may leave empty.
pub trait NumberValue: Clone + PartialEq + 'static {
    /// Whether only whole numbers are values.
    const INTEGER: bool;

    /// The number, or `None` for an empty value.
    fn to_number(&self) -> Option<f64>;

    /// The value for a number within [`NumberValue::bounds`], or for an empty field.
    /// `None` when the type has no such value.
    fn from_number(number: Option<f64>) -> Option<Self>;

    /// The smallest and largest numbers the type holds, within what a field can edit.
    fn bounds() -> (f64, f64);
}

/// The largest whole number that `f64` holds along with all those before it.
const EXACT: f64 = 9_007_199_254_740_992.0;

macro_rules! integers {
    ($($kind:ty),*) => {
        $(
            impl NumberValue for $kind {
                const INTEGER: bool = true;

                fn to_number(&self) -> Option<f64> {
                    Some(*self as f64)
                }

                fn from_number(number: Option<f64>) -> Option<Self> {
                    // `as` saturates at the ends of the type.
                    number.map(|number| number.round() as $kind)
                }

                fn bounds() -> (f64, f64) {
                    (
                        (<$kind>::MIN as f64).max(-EXACT),
                        (<$kind>::MAX as f64).min(EXACT),
                    )
                }
            }
        )*
    };
}

integers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

macro_rules! floats {
    ($($kind:ty),*) => {
        $(
            impl NumberValue for $kind {
                const INTEGER: bool = false;

                fn to_number(&self) -> Option<f64> {
                    let number = f64::from(*self);
                    number.is_finite().then_some(number)
                }

                fn from_number(number: Option<f64>) -> Option<Self> {
                    number.map(|number| number as $kind)
                }

                fn bounds() -> (f64, f64) {
                    (f64::from(<$kind>::MIN), f64::from(<$kind>::MAX))
                }
            }
        )*
    };
}

floats!(f32, f64);

impl<N: NumberValue> NumberValue for Option<N> {
    const INTEGER: bool = N::INTEGER;

    fn to_number(&self) -> Option<f64> {
        self.as_ref().and_then(N::to_number)
    }

    fn from_number(number: Option<f64>) -> Option<Self> {
        match number {
            None => Some(None),
            Some(_) => N::from_number(number).map(Some),
        }
    }

    fn bounds() -> (f64, f64) {
        N::bounds()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_with_the_given_separators() {
        let plain = NumberFormat::new();
        assert_eq!(plain.write(1234.5, None), "1234.5");
        assert_eq!(plain.write(-0.001, Some(2)), "0.00");
        assert_eq!(plain.write(-0.0, None), "0");
        let spaced = NumberFormat::new()
            .grouping_separator(' ')
            .decimal_separator(',');
        assert_eq!(spaced.write(-1234567.25, None), "-1 234 567,25");
        assert_eq!(spaced.write(100.0, Some(0)), "100");
        assert_eq!(spaced.write(f64::NAN, None), "");
    }

    #[test]
    fn reading_accepts_only_numbers_in_that_format() {
        let comma = NumberFormat::new().decimal_separator(',');
        assert_eq!(comma.read(" -12,5 "), Some(-12.5));
        assert_eq!(comma.read("\u{2212}3"), Some(-3.0));
        assert_eq!(comma.read("12.5"), None, "the point means nothing here");
        let spaced = NumberFormat::new().grouping_separator(' ');
        assert_eq!(spaced.read("1\u{a0}234"), Some(1234.0));
        for wrong in ["", "-", "1-2", "inf", "NaN", "1e9", "abc", "."] {
            assert_eq!(NumberFormat::new().read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn typing_is_limited_to_what_a_number_may_contain() {
        let format = NumberFormat::new().decimal_separator(',');
        assert_eq!(format.filter("a-1b,5.", false), "-1,5");
        assert_eq!(format.filter("1,5", true), "15");
    }

    #[test]
    fn types_report_their_bounds_and_empty_values() {
        assert_eq!(u8::bounds(), (0.0, 255.0));
        assert_eq!(i64::bounds(), (-EXACT, EXACT));
        assert_eq!(u32::from_number(None), None);
        assert_eq!(<Option<u32>>::from_number(None), Some(None));
        assert_eq!(<Option<u32>>::from_number(Some(2.6)), Some(Some(3)));
        assert_eq!(f32::from_number(Some(1.5)), Some(1.5));
    }
}

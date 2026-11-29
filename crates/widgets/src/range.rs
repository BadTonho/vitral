//! Numeric ranges with steps, shared by sliders, progress bars and number fields.

/// A range with finite, ordered ends, and an optional step above zero.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Range {
    pub min: f64,
    pub max: f64,
    pub step: Option<f64>,
}

impl Range {
    /// Ends given backwards are swapped; ends that are not numbers give 0 to 1.
    pub fn new(min: f64, max: f64, step: Option<f64>) -> Self {
        let (min, max) = if min.is_finite() && max.is_finite() {
            (min.min(max), min.max(max))
        } else {
            (0.0, 1.0)
        };
        Self {
            min,
            max,
            step: step.filter(|step| step.is_finite() && *step > 0.0),
        }
    }

    pub fn span(self) -> f64 {
        self.max - self.min
    }

    /// How much one press of an arrow key changes a value.
    pub fn key_step(self) -> f64 {
        self.step.unwrap_or_else(|| self.span() / 100.0)
    }

    pub fn clamp(self, value: f64) -> f64 {
        if value.is_nan() {
            self.min
        } else {
            value.clamp(self.min, self.max)
        }
    }

    /// Where `value` is in the range, from 0 to 1.
    pub fn fraction(self, value: f64) -> f64 {
        if self.span() <= 0.0 {
            return 0.0;
        }
        (self.clamp(value) - self.min) / self.span()
    }

    /// The allowed value nearest to the one `fraction` of the way along.
    pub fn at(self, fraction: f64) -> f64 {
        let fraction = if fraction.is_nan() { 0.0 } else { fraction };
        self.snap(self.min + self.span() * fraction.clamp(0.0, 1.0))
    }

    /// The allowed value nearest to `value`: a whole number of steps from the start, or
    /// either end.
    pub fn snap(self, value: f64) -> f64 {
        let value = self.clamp(value);
        let Some(step) = self.step else { return value };
        let snapped = tidy(self.min + ((value - self.min) / step).round() * step, step);
        // The end counts as a step even when the range is not a whole number of them.
        if (self.max - value).abs() < (snapped - value).abs() || snapped > self.max {
            self.max
        } else {
            snapped.max(self.min)
        }
    }

    /// `value` moved by `by`, landing on an allowed value.
    pub fn step_from(self, value: f64, by: f64) -> f64 {
        let target = self.clamp(value) + by;
        match self.step {
            // From an end that is between steps, a step down lands on the last whole one.
            Some(step) => {
                let steps = (target - self.min) / step;
                let steps = if (steps - steps.round()).abs() < 1e-6 {
                    steps.round()
                } else if by > 0.0 {
                    steps.floor()
                } else {
                    steps.ceil()
                };
                self.clamp(tidy(self.min + steps * step, step))
            }
            None => self.clamp(target),
        }
    }
}

/// Rounds away the error floating point arithmetic adds, such as 0.30000000000000004, to a
/// few digits beyond those of the step.
pub(crate) fn tidy(value: f64, step: f64) -> f64 {
    let digits = decimals(step) + 3;
    let factor = 10_f64.powi(digits.min(15) as i32);
    let scaled = value * factor;
    if scaled.is_finite() {
        scaled.round() / factor
    } else {
        value
    }
}

/// How many digits after the point are needed to write `step`, up to 12.
pub(crate) fn decimals(step: f64) -> u32 {
    (0..12)
        .find(|digits| {
            let scaled = step * 10_f64.powi(*digits as i32);
            (scaled - scaled.round()).abs() < 1e-9 * scaled.abs().max(1.0)
        })
        .unwrap_or(12)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn odd_ranges_are_made_usable() {
        assert_eq!(Range::new(10.0, 0.0, None), Range::new(0.0, 10.0, None));
        let broken = Range::new(f64::NAN, 5.0, Some(-1.0));
        assert_eq!((broken.min, broken.max, broken.step), (0.0, 1.0, None));
        let empty = Range::new(3.0, 3.0, None);
        assert_eq!(empty.fraction(3.0), 0.0);
        assert_eq!(empty.at(0.5), 3.0);
        assert_eq!(Range::new(0.0, 1.0, None).clamp(f64::NAN), 0.0);
    }

    #[test]
    fn steps_snap_without_accumulating_error_and_reach_the_end() {
        let range = Range::new(0.0, 1.0, Some(0.1));
        let mut value = 0.0;
        for _ in 0..3 {
            value = range.step_from(value, 0.1);
        }
        assert_eq!(value, 0.3);
        assert_eq!(range.at(0.74), 0.7);

        let uneven = Range::new(0.0, 10.0, Some(3.0));
        assert_eq!(uneven.snap(9.8), 10.0);
        assert_eq!(uneven.snap(9.2), 9.0);
        assert_eq!(uneven.step_from(9.0, 3.0), 10.0);
        assert_eq!(uneven.step_from(10.0, -3.0), 9.0);
        assert_eq!(uneven.step_from(0.0, -3.0), 0.0);
        assert_eq!(uneven.snap(f64::INFINITY), 10.0);
    }

    #[test]
    fn decimals_follow_the_step() {
        assert_eq!(decimals(1.0), 0);
        assert_eq!(decimals(0.5), 1);
        assert_eq!(decimals(0.01), 2);
        assert_eq!(decimals(25.0), 0);
    }
}

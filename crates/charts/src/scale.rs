//! Scales: how data values map to positions, and which values get ticks.

/// How values are spread along an axis.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScaleKind {
    /// Equal steps for equal differences.
    #[default]
    Linear,
    /// Equal steps for equal ratios, base 10. Only positive values can be shown.
    Log,
}

/// Maps values in `domain` to positions in `range`. A range may run backwards, as the
/// vertical axis does on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scale {
    pub kind: ScaleKind,
    pub domain: (f64, f64),
    pub range: (f32, f32),
}

impl Scale {
    pub fn new(kind: ScaleKind, domain: (f64, f64), range: (f32, f32)) -> Self {
        Self {
            kind,
            domain,
            range,
        }
    }

    fn transform(&self, value: f64) -> f64 {
        match self.kind {
            ScaleKind::Linear => value,
            ScaleKind::Log => value.max(f64::MIN_POSITIVE).log10(),
        }
    }

    /// The position of `value`.
    pub fn map(&self, value: f64) -> f32 {
        let (start, end) = (self.transform(self.domain.0), self.transform(self.domain.1));
        let span = end - start;
        let fraction = if span.abs() < f64::EPSILON {
            0.5
        } else {
            (self.transform(value) - start) / span
        };
        let (from, to) = self.range;
        from + (to - from) * fraction as f32
    }

    /// The value at `position`.
    pub fn invert(&self, position: f32) -> f64 {
        let (from, to) = self.range;
        let fraction = if (to - from).abs() < f32::EPSILON {
            0.0
        } else {
            f64::from((position - from) / (to - from))
        };
        let (start, end) = (self.transform(self.domain.0), self.transform(self.domain.1));
        let value = start + (end - start) * fraction;
        match self.kind {
            ScaleKind::Linear => value,
            ScaleKind::Log => 10f64.powf(value),
        }
    }
}

/// A step of 1, 2, 2.5 or 5 times a power of ten, at least `rough`.
fn nice_step(rough: f64) -> f64 {
    if !rough.is_finite() || rough <= 0.0 {
        return 1.0;
    }
    let power = 10f64.powf(rough.log10().floor());
    let fraction = rough / power;
    let nice = if fraction <= 1.0 {
        1.0
    } else if fraction <= 2.0 {
        2.0
    } else if fraction <= 2.5 {
        2.5
    } else if fraction <= 5.0 {
        5.0
    } else {
        10.0
    };
    nice * power
}

/// A domain that holds `min` and `max` and starts and ends on a tick, with the step between
/// ticks, aiming at about `count` ticks. Equal ends are widened so the range is not empty.
pub fn nice_domain(min: f64, max: f64, count: usize) -> ((f64, f64), f64) {
    let (mut min, mut max) = if min <= max { (min, max) } else { (max, min) };
    if !min.is_finite() || !max.is_finite() {
        return ((0.0, 1.0), 0.2);
    }
    if (max - min).abs() < f64::EPSILON {
        let pad = if min == 0.0 { 1.0 } else { min.abs() * 0.1 };
        min -= pad;
        max += pad;
    }
    let step = nice_step((max - min) / count.max(1) as f64);
    (
        ((min / step).floor() * step, (max / step).ceil() * step),
        step,
    )
}

/// The values from `domain.0` to `domain.1` every `step`, without rounding noise.
pub fn ticks(domain: (f64, f64), step: f64) -> Vec<f64> {
    if step <= 0.0 || !step.is_finite() {
        return vec![domain.0, domain.1];
    }
    let count = ((domain.1 - domain.0) / step).round() as i64;
    (0..=count.clamp(0, 1000))
        .map(|index| {
            let value = domain.0 + step * index as f64;
            // Snap to the step's precision, so 0.1 * 3 reads 0.3.
            let digits = decimals(step) as i32;
            let factor = 10f64.powi(digits);
            (value * factor).round() / factor
        })
        .collect()
}

/// The powers of ten from below `min` to above `max`, for a log scale.
pub fn log_domain(min: f64, max: f64) -> ((f64, f64), Vec<f64>) {
    let low = min.max(f64::MIN_POSITIVE).log10().floor() as i32;
    let high = max
        .max(f64::MIN_POSITIVE)
        .log10()
        .ceil()
        .max(f64::from(low + 1)) as i32;
    let ticks = (low..=high).map(|power| 10f64.powi(power)).collect();
    ((10f64.powi(low), 10f64.powi(high)), ticks)
}

/// How many decimal places show the difference between ticks `step` apart.
pub fn decimals(step: f64) -> usize {
    if !step.is_finite() || step <= 0.0 || step >= 1.0 {
        return if step.fract() != 0.0 && step > 1.0 {
            1
        } else {
            0
        };
    }
    let mut places = 0;
    let mut scaled = step;
    while places < 12 && (scaled - scaled.round()).abs() > 1e-9 {
        scaled *= 10.0;
        places += 1;
    }
    places
}

/// `value` with as many decimals as ticks `step` apart need, without grouping or a
/// thousands separator. Applications that show numbers in a language's format give their
/// own formatter to the chart.
pub fn format_value(value: f64, step: f64) -> String {
    let places = decimals(step);
    let text = format!("{value:.places$}");
    // Avoid "-0".
    if text
        .trim_start_matches('-')
        .chars()
        .all(|c| c == '0' || c == '.')
    {
        return text.trim_start_matches('-').to_owned();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domains_start_and_end_on_round_numbers() {
        assert_eq!(nice_domain(3.0, 97.0, 5), ((0.0, 100.0), 20.0));
        assert_eq!(nice_domain(-12.0, 47.0, 5), ((-20.0, 60.0), 20.0));
        let ((low, high), step) = nice_domain(0.13, 0.87, 4);
        assert_eq!(step, 0.2);
        assert_eq!((low, high), (0.0, 1.0));
        // A single value is widened.
        let ((low, high), _) = nice_domain(5.0, 5.0, 5);
        assert!(low < 5.0 && high > 5.0);
        assert_eq!(nice_domain(f64::NAN, 1.0, 5), ((0.0, 1.0), 0.2));
    }

    #[test]
    fn ticks_have_no_rounding_noise() {
        assert_eq!(ticks((0.0, 0.5), 0.1), vec![0.0, 0.1, 0.2, 0.3, 0.4, 0.5]);
        assert_eq!(ticks((0.0, 100.0), 25.0).len(), 5);
    }

    #[test]
    fn scales_map_and_invert() {
        let scale = Scale::new(ScaleKind::Linear, (0.0, 100.0), (200.0, 0.0));
        assert_eq!(scale.map(0.0), 200.0);
        assert_eq!(scale.map(25.0), 150.0);
        assert!((scale.invert(150.0) - 25.0).abs() < 1e-6);
        let log = Scale::new(ScaleKind::Log, (1.0, 1000.0), (0.0, 300.0));
        assert!((log.map(10.0) - 100.0).abs() < 1e-3);
        // Positions are single precision, so the value comes back within a small fraction.
        assert!((log.invert(200.0) / 100.0 - 1.0).abs() < 1e-4);
        let flat = Scale::new(ScaleKind::Linear, (5.0, 5.0), (0.0, 10.0));
        assert_eq!(flat.map(5.0), 5.0);
    }

    #[test]
    fn log_domains_cover_whole_powers_of_ten() {
        let ((low, high), ticks) = log_domain(3.0, 4500.0);
        assert_eq!((low, high), (1.0, 10000.0));
        assert_eq!(ticks, vec![1.0, 10.0, 100.0, 1000.0, 10000.0]);
    }

    #[test]
    fn values_show_the_decimals_their_step_needs() {
        assert_eq!(format_value(0.30000000000000004, 0.1), "0.3");
        assert_eq!(format_value(1500.0, 500.0), "1500");
        assert_eq!(format_value(0.125, 0.025), "0.125");
        assert_eq!(format_value(-0.0, 1.0), "0");
        assert_eq!(format_value(2.5, 2.5), "2.5");
    }
}

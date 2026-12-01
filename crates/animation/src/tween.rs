//! One value on its way to another.

use crate::{Interpolate, Transition};
use std::time::Duration;

/// A value moving from one state to another, sampled with the time of each frame. Times come
/// from any clock that never goes backward.
#[derive(Clone, Debug)]
pub struct Tween<T> {
    from: T,
    to: T,
    start: Duration,
    transition: Transition,
}

impl<T: Interpolate> Tween<T> {
    /// Starts moving from `from` to `to` at `now`.
    pub fn new(from: T, to: T, now: Duration, transition: Transition) -> Self {
        Self {
            from,
            to,
            start: now,
            transition,
        }
    }

    /// Where it is going.
    pub fn target(&self) -> &T {
        &self.to
    }

    /// The value at `now`: exactly the target once finished.
    pub fn value(&self, now: Duration) -> T {
        let elapsed = now.saturating_sub(self.start);
        if self.transition.is_finished(elapsed) {
            self.to.clone()
        } else {
            self.from
                .interpolate(&self.to, self.transition.progress(elapsed))
        }
    }

    pub fn is_finished(&self, now: Duration) -> bool {
        self.transition.is_finished(now.saturating_sub(self.start))
    }

    /// Heads for a new target from wherever it is at `now`, without jumping.
    pub fn retarget(&mut self, to: T, now: Duration, transition: Transition) {
        self.from = self.value(now);
        self.to = to;
        self.start = now;
        self.transition = transition;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vitral_theme::Easing;

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn it_ends_exactly_on_the_target() {
        let tween = Tween::new(
            0.0_f32,
            10.0,
            at(1000),
            Transition::eased(at(100), Easing::LINEAR),
        );
        assert_eq!(tween.value(at(1000)), 0.0);
        assert_eq!(tween.value(at(1050)), 5.0);
        assert_eq!(tween.value(at(1100)), 10.0);
        assert!(tween.is_finished(at(1100)));
        // A time before the start is the start.
        assert_eq!(tween.value(at(0)), 0.0);
    }

    #[test]
    fn a_new_target_starts_from_the_current_value() {
        let linear = Transition::eased(at(100), Easing::LINEAR);
        let mut tween = Tween::new(0.0_f32, 10.0, at(0), linear);
        tween.retarget(0.0, at(40), linear);
        assert!((tween.value(at(40)) - 4.0).abs() < 1e-5);
        assert!((tween.value(at(90)) - 2.0).abs() < 1e-5);
        assert_eq!(*tween.target(), 0.0);
        assert!(tween.is_finished(at(140)));
    }
}

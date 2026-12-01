//! How a change moves: over a set time along an easing curve, or on a spring.

use std::time::Duration;
use vitral_theme::Easing;

/// The longest a spring is allowed to take. One that would swing for longer is cut off.
const SPRING_LIMIT: Duration = Duration::from_secs(10);

/// How close to its target, as a fraction of the distance, a spring counts as settled.
const SPRING_REST: f32 = 0.001;

/// A weight on a spring: it speeds up toward the target and, with little damping, swings
/// past it before settling.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    /// How strongly it pulls toward the target.
    pub stiffness: f32,
    /// How quickly it loses energy.
    pub damping: f32,
    pub mass: f32,
}

impl Spring {
    /// Quick, without swinging past the target.
    pub const SMOOTH: Spring = Spring::new(300.0, 35.0);
    /// Swings a little past the target.
    pub const BOUNCY: Spring = Spring::new(300.0, 18.0);

    pub const fn new(stiffness: f32, damping: f32) -> Self {
        Self {
            stiffness,
            damping,
            mass: 1.0,
        }
    }

    pub const fn mass(mut self, mass: f32) -> Self {
        self.mass = mass;
        self
    }

    /// The natural frequency and damping ratio, with unusable values replaced so the spring
    /// always moves and settles.
    fn parameters(self) -> (f32, f32) {
        let usable = |value: f32, fallback: f32| {
            if value.is_finite() && value > 0.0 {
                value
            } else {
                fallback
            }
        };
        let mass = usable(self.mass, 1.0);
        let stiffness = usable(self.stiffness, Self::SMOOTH.stiffness);
        let frequency = (stiffness / mass).sqrt();
        let ratio = usable(self.damping, Self::SMOOTH.damping) / (2.0 * (stiffness * mass).sqrt());
        (frequency, ratio)
    }

    /// The progress, from 0 toward 1, after `elapsed`, starting at rest.
    pub fn progress(self, elapsed: Duration) -> f32 {
        let (frequency, ratio) = self.parameters();
        let t = elapsed.as_secs_f32();
        // The distance left to the target, starting at 1 with no speed.
        let left = if ratio < 0.9999 {
            let damped = frequency * (1.0 - ratio * ratio).sqrt();
            (-ratio * frequency * t).exp()
                * ((damped * t).cos() + ratio * frequency / damped * (damped * t).sin())
        } else if ratio <= 1.0001 {
            (-frequency * t).exp() * (1.0 + frequency * t)
        } else {
            let root = (ratio * ratio - 1.0).sqrt();
            let slow = -frequency * (ratio - root);
            let fast = -frequency * (ratio + root);
            (slow * (fast * t).exp() - fast * (slow * t).exp()) / (slow - fast)
        };
        1.0 - left
    }

    /// How long it takes to stay within a thousandth of the target.
    pub fn settle_time(self) -> Duration {
        let (frequency, ratio) = self.parameters();
        // The slowest part of the motion decays at least this fast.
        let rate = if ratio <= 1.0001 {
            ratio.min(1.0) * frequency
        } else {
            frequency * (ratio - (ratio * ratio - 1.0).sqrt())
        };
        let step = Duration::from_millis(4);
        // Start where the envelope is near the limit, then walk on until the motion itself
        // is at rest for good.
        let estimate = (-(SPRING_REST.ln()) / rate.max(0.001)).min(SPRING_LIMIT.as_secs_f32());
        let mut time = Duration::from_secs_f32(estimate);
        while time < SPRING_LIMIT && (1.0 - self.progress(time)).abs() > SPRING_REST {
            time += step;
        }
        // Critically damped motion decays a little slower than the envelope suggests; the
        // loop above covers that.
        time.min(SPRING_LIMIT)
    }
}

/// The shape of a [`Transition`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Eased { duration: Duration, easing: Easing },
    Spring(Spring),
}

/// How a value moves to a new one.
///
/// ```
/// use std::time::Duration;
/// use vitral_animation::Transition;
/// use vitral_theme::Easing;
///
/// let fade = Transition::eased(Duration::from_millis(200), Easing::LINEAR);
/// assert_eq!(fade.progress(Duration::from_millis(50)), 0.25);
/// assert!(fade.is_finished(Duration::from_millis(200)));
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    pub curve: Curve,
    /// How long it takes in all.
    duration: Duration,
}

impl Transition {
    /// Moves over `duration` along `easing`. A zero duration jumps.
    pub fn eased(duration: Duration, easing: Easing) -> Self {
        Self {
            curve: Curve::Eased { duration, easing },
            duration,
        }
    }

    /// Moves on a spring.
    pub fn spring(spring: Spring) -> Self {
        Self {
            curve: Curve::Spring(spring),
            duration: spring.settle_time(),
        }
    }

    /// Jumps at once.
    pub fn instant() -> Self {
        Self::eased(Duration::ZERO, Easing::LINEAR)
    }

    /// How long the whole motion takes.
    pub fn duration(&self) -> Duration {
        self.duration
    }

    pub fn is_finished(&self, elapsed: Duration) -> bool {
        elapsed >= self.duration
    }

    /// How far along the motion is after `elapsed`: 0 at the start and exactly 1 once
    /// finished. Springs may pass 1 on the way.
    pub fn progress(&self, elapsed: Duration) -> f32 {
        if self.is_finished(elapsed) {
            return 1.0;
        }
        match self.curve {
            Curve::Eased { duration, easing } => {
                easing.apply((elapsed.as_secs_f64() / duration.as_secs_f64()) as f32)
            }
            Curve::Spring(spring) => spring.progress(elapsed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn eased_motion_starts_at_zero_and_ends_exactly_at_one() {
        let transition = Transition::eased(at(100), Easing::LINEAR);
        assert_eq!(transition.progress(Duration::ZERO), 0.0);
        assert!((transition.progress(at(30)) - 0.3).abs() < 1e-4);
        assert_eq!(transition.progress(at(100)), 1.0);
        assert_eq!(transition.progress(at(1000)), 1.0);
        assert!(!transition.is_finished(at(99)));
    }

    #[test]
    fn instant_motion_is_finished_at_once() {
        let transition = Transition::instant();
        assert!(transition.is_finished(Duration::ZERO));
        assert_eq!(transition.progress(Duration::ZERO), 1.0);
    }

    #[test]
    fn springs_move_toward_the_target_and_settle() {
        for spring in [
            Spring::SMOOTH,
            Spring::BOUNCY,
            Spring::new(100.0, 100.0),
            Spring::new(100.0, 20.0),
        ] {
            let time = spring.settle_time();
            assert!(spring.progress(Duration::ZERO).abs() < 1e-4, "{spring:?}");
            assert!(spring.progress(at(50)) > 0.0, "{spring:?}");
            assert!(time < SPRING_LIMIT, "{spring:?} takes {time:?}");
            for extra in [0, 10, 100, 1000] {
                let left = (1.0 - spring.progress(time + at(extra))).abs();
                assert!(left <= SPRING_REST * 1.5, "{spring:?} left {left}");
            }
        }
    }

    #[test]
    fn only_springs_with_little_damping_overshoot() {
        let highest = |spring: Spring| {
            (0..1000)
                .map(|step| spring.progress(at(step * 2)))
                .fold(0.0_f32, f32::max)
        };
        assert!(highest(Spring::BOUNCY) > 1.05);
        assert!(highest(Spring::new(100.0, 100.0)) <= 1.0);
    }

    #[test]
    fn unusable_springs_still_settle() {
        for spring in [Spring::new(0.0, 0.0), Spring::new(f32::NAN, -1.0).mass(0.0)] {
            let transition = Transition::spring(spring);
            assert!(transition.duration() <= SPRING_LIMIT);
            assert!(transition.progress(at(100)).is_finite());
            assert_eq!(transition.progress(SPRING_LIMIT), 1.0);
        }
    }
}

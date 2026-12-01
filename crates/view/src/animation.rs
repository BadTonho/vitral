//! What moves over time in an interface: animated values and timers.
//!
//! Both are driven by the tree's clock when it draws a frame, so nothing moves on its own
//! thread, and tests move time by hand. Element properties animate with
//! [`Element::transition`](crate::Element::transition).

use crate::services::Clock;
use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    fmt,
    rc::{Rc, Weak},
    time::Duration,
};
use vitral_animation::{Interpolate, Transition, Tween};
use vitral_reactive::{Signal, effect, on_cleanup, signal, untrack, use_context};

/// How soon to draw again while something is moving. The screen's refresh paces drawing, so
/// this only has to be shorter than a frame.
pub(crate) const FRAME_INTERVAL: Duration = Duration::from_millis(8);

/// Advances one animated value. Returns whether it is still moving.
type Ticker = Box<dyn FnMut(Duration) -> bool>;

struct Timer {
    due: Duration,
    callback: Box<dyn FnOnce()>,
}

#[derive(Default)]
struct Queue {
    next_id: u64,
    tickers: BTreeMap<u64, Ticker>,
    timers: BTreeMap<u64, Timer>,
}

/// The values and timers of one tree.
pub(crate) struct Timeline {
    clock: Rc<dyn Clock>,
    queue: RefCell<Queue>,
    /// Whether the user asked for less motion, so changes happen at once.
    pub reduced: Cell<bool>,
}

impl Timeline {
    pub fn new(clock: Rc<dyn Clock>) -> Rc<Self> {
        Rc::new(Self {
            clock,
            queue: RefCell::default(),
            reduced: Cell::new(false),
        })
    }

    pub fn now(&self) -> Duration {
        self.clock.now()
    }

    fn reserve(&self) -> u64 {
        let mut queue = self.queue.borrow_mut();
        queue.next_id += 1;
        queue.next_id
    }

    /// Advances every animated value and runs the timers that are due. Application code runs
    /// here, so the tree must not be borrowed.
    pub fn advance(&self) {
        let now = self.now();
        let due: Vec<u64> = self
            .queue
            .borrow()
            .timers
            .iter()
            .filter(|(_, timer)| timer.due <= now)
            .map(|(id, _)| *id)
            .collect();
        for id in due {
            // An earlier callback may have cancelled it.
            let timer = self.queue.borrow_mut().timers.remove(&id);
            if let Some(timer) = timer {
                (timer.callback)();
            }
        }
        let moving: Vec<u64> = self.queue.borrow().tickers.keys().copied().collect();
        for id in moving {
            let ticker = self.queue.borrow_mut().tickers.remove(&id);
            if let Some(mut ticker) = ticker
                && ticker(now)
            {
                // Unless it was replaced while it ran.
                self.queue.borrow_mut().tickers.entry(id).or_insert(ticker);
            }
        }
    }

    pub fn is_animating(&self) -> bool {
        !self.queue.borrow().tickers.is_empty()
    }

    /// Whether a frame has something to do right now.
    pub fn is_due(&self) -> bool {
        let now = self.now();
        let queue = self.queue.borrow();
        !queue.tickers.is_empty() || queue.timers.values().any(|timer| timer.due <= now)
    }

    /// How long until the next timer or the next frame of an animation.
    pub fn next_deadline(&self) -> Option<Duration> {
        let now = self.now();
        let queue = self.queue.borrow();
        let timer = queue
            .timers
            .values()
            .map(|timer| timer.due.saturating_sub(now))
            .min();
        let frame = (!queue.tickers.is_empty()).then_some(FRAME_INTERVAL);
        match (timer, frame) {
            (Some(timer), Some(frame)) => Some(timer.min(frame)),
            (timer, frame) => timer.or(frame),
        }
    }

    /// Drops everything, as the tree goes away.
    pub fn clear(&self) {
        let old = std::mem::take(&mut *self.queue.borrow_mut());
        drop(old);
    }
}

/// The timeline of the interface being built.
#[derive(Clone)]
pub(crate) struct TimelineContext(pub Rc<Timeline>);

/// A value that moves smoothly to each new value of its source, made with [`animated`].
pub struct Animated<T: 'static> {
    value: Signal<T>,
}

impl<T> Clone for Animated<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Animated<T> {}

impl<T: Clone + 'static> Animated<T> {
    /// The value now. Reading it in a reactive closure makes the closure run again on every
    /// frame of the animation.
    pub fn get(&self) -> T {
        self.value.get()
    }

    pub fn get_untracked(&self) -> T {
        self.value.get_untracked()
    }
}

/// A value that follows `source`, moving to each new value as `transition` says. It starts
/// at the source's first value. With reduced motion, or outside an interface, it changes at
/// once.
///
/// ```
/// use std::time::Duration;
/// use vitral_reactive::signal;
/// use vitral_view::{Easing, Transition, animated, text};
///
/// let total = signal(0.0_f64);
/// let shown = animated(move || total.get(), || {
///     Transition::eased(Duration::from_millis(300), Easing::LINEAR)
/// });
/// let label = text(move || format!("{:.0}", shown.get()));
/// ```
pub fn animated<T: Interpolate + 'static>(
    source: impl Fn() -> T + 'static,
    transition: impl Fn() -> Transition + 'static,
) -> Animated<T> {
    let timeline = use_context::<TimelineContext>().map(|context| Rc::downgrade(&context.0));
    let first = untrack(&source);
    let value = signal(first.clone());
    let tween: Rc<RefCell<Option<Tween<T>>>> = Rc::default();
    // Where the value is heading; the source may report it again.
    let target = Rc::new(RefCell::new(first));
    let ticker_id: Rc<Cell<Option<u64>>> = Rc::default();
    {
        let timeline = timeline.clone();
        let ticker_id = ticker_id.clone();
        // Stops moving when what made it goes away.
        on_cleanup(move || {
            if let (Some(timeline), Some(id)) = (
                timeline.and_then(|timeline| timeline.upgrade()),
                ticker_id.get(),
            ) {
                timeline.queue.borrow_mut().tickers.remove(&id);
            }
        });
    }
    effect(move || {
        let next = source();
        if *target.borrow() == next {
            return;
        }
        *target.borrow_mut() = next.clone();
        let transition = untrack(&transition);
        let timeline = timeline.as_ref().and_then(Weak::upgrade);
        let Some(timeline) =
            timeline.filter(|timeline| !timeline.reduced.get() && !transition.duration().is_zero())
        else {
            *tween.borrow_mut() = None;
            value.set(next);
            return;
        };
        let now = timeline.now();
        {
            let mut tween = tween.borrow_mut();
            match tween.as_mut() {
                Some(tween) => tween.retarget(next, now, transition),
                None => {
                    *tween = Some(Tween::new(value.get_untracked(), next, now, transition));
                }
            }
        }
        let id = ticker_id.get().unwrap_or_else(|| timeline.reserve());
        ticker_id.set(Some(id));
        let moving = tween.clone();
        timeline.queue.borrow_mut().tickers.insert(
            id,
            Box::new(move |now| {
                let Some((next, finished)) = moving
                    .borrow()
                    .as_ref()
                    .map(|tween| (tween.value(now), tween.is_finished(now)))
                else {
                    return false;
                };
                if finished {
                    *moving.borrow_mut() = None;
                }
                if !value.is_alive() {
                    return false;
                }
                value.set(next);
                !finished
            }),
        );
    });
    Animated { value }
}

/// Runs code later, on the interface's thread, when a frame is drawn. Get one with
/// [`use_timers`].
#[derive(Clone)]
pub struct Timers {
    timeline: Weak<Timeline>,
}

/// A timer that has not run yet. Dropping the handle does not cancel it.
#[derive(Clone)]
pub struct TimerHandle {
    timeline: Weak<Timeline>,
    id: u64,
}

impl Timers {
    /// Runs `callback` once, `delay` from now. The callback must check that what it uses
    /// still exists, or be cancelled when it goes away. Outside an interface, it never runs.
    pub fn after(&self, delay: Duration, callback: impl FnOnce() + 'static) -> TimerHandle {
        let Some(timeline) = self.timeline.upgrade() else {
            return TimerHandle {
                timeline: Weak::new(),
                id: 0,
            };
        };
        let id = timeline.reserve();
        let due = timeline.now().saturating_add(delay);
        timeline.queue.borrow_mut().timers.insert(
            id,
            Timer {
                due,
                callback: Box::new(callback),
            },
        );
        TimerHandle {
            timeline: self.timeline.clone(),
            id,
        }
    }

    /// The time since an arbitrary fixed point, on the interface's clock.
    pub fn now(&self) -> Duration {
        self.timeline
            .upgrade()
            .map_or(Duration::ZERO, |timeline| timeline.now())
    }
}

impl TimerHandle {
    /// Stops the timer from running. Has no effect once it ran.
    pub fn cancel(&self) {
        if let Some(timeline) = self.timeline.upgrade() {
            let timer = timeline.queue.borrow_mut().timers.remove(&self.id);
            drop(timer);
        }
    }
}

impl fmt::Debug for Timers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Timers")
    }
}

impl fmt::Debug for TimerHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("TimerHandle")
    }
}

/// The timers of the interface being built. Call it in a view function and move the value
/// into event handlers.
pub fn use_timers() -> Timers {
    Timers {
        timeline: use_context::<TimelineContext>()
            .map_or_else(Weak::new, |context| Rc::downgrade(&context.0)),
    }
}

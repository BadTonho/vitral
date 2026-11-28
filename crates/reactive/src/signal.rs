//! Typed handles to values stored in the runtime.

use crate::runtime::{self, SignalId, Value};
use std::{any::Any, cell::Ref, fmt, marker::PhantomData};

/// Marks a handle as holding a `T` without owning one: `fn() -> T` keeps the handle `Copy` for
/// any `T`, and `*const ()` keeps it on the thread whose runtime holds the value.
type HandleMarker<T> = PhantomData<(fn() -> T, *const ())>;

/// A value that effects can depend on. It is a `Copy` handle, so closures can capture it
/// freely. Handles stay on the thread that created them.
pub struct Signal<T> {
    id: SignalId,
    marker: HandleMarker<T>,
}

impl<T> Clone for Signal<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Signal<T> {}

impl<T> PartialEq for Signal<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for Signal<T> {}

impl<T> fmt::Debug for Signal<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Signal").field(&self.id).finish()
    }
}

/// Creates a signal holding `value`. It belongs to the scope or effect that is running.
pub fn signal<T: 'static>(value: T) -> Signal<T> {
    Signal {
        id: runtime::create_signal(Box::new(value)),
        marker: PhantomData,
    }
}

fn disposed() -> ! {
    panic!("a signal was used after the scope that owned it was disposed")
}

fn borrow<T: 'static>(value: &Value) -> Ref<'_, T> {
    Ref::map(value.borrow(), |value| {
        (value.as_ref() as &dyn Any)
            .downcast_ref::<T>()
            .expect("signal handles always match their value type")
    })
}

impl<T: 'static> Signal<T> {
    /// Reads the value through `f`, and makes the running effect depend on this signal.
    ///
    /// # Panics
    /// If the signal's scope was disposed, or if `f` changes this same signal.
    pub fn with<R>(self, f: impl FnOnce(&T) -> R) -> R {
        let value = runtime::read_signal(self.id, true).unwrap_or_else(|| disposed());
        f(&borrow::<T>(&value))
    }

    /// Like [`Signal::with`], without making the running effect depend on this signal.
    pub fn with_untracked<R>(self, f: impl FnOnce(&T) -> R) -> R {
        let value = runtime::read_signal(self.id, false).unwrap_or_else(|| disposed());
        f(&borrow::<T>(&value))
    }

    /// Replaces the value and runs the effects that depend on it.
    pub fn set(self, value: T) {
        self.update(|current| *current = value);
    }

    /// Changes the value in place and runs the effects that depend on it.
    pub fn update(self, f: impl FnOnce(&mut T)) {
        let value = runtime::read_signal(self.id, false).unwrap_or_else(|| disposed());
        {
            let mut value = value.borrow_mut();
            let value = (value.as_mut() as &mut dyn Any)
                .downcast_mut::<T>()
                .expect("signal handles always match their value type");
            f(value);
        }
        runtime::notify(self.id);
    }

    /// Whether the scope that owns the signal is still alive.
    pub fn is_alive(self) -> bool {
        runtime::signal_exists(self.id)
    }
}

impl<T: Clone + 'static> Signal<T> {
    /// A copy of the value. The running effect depends on this signal.
    pub fn get(self) -> T {
        self.with(T::clone)
    }

    /// A copy of the value, without making the running effect depend on this signal.
    pub fn get_untracked(self) -> T {
        self.with_untracked(T::clone)
    }
}

/// A value computed from signals. Effects that read it only run again when the computed
/// value actually changes.
pub struct Memo<T> {
    inner: Signal<Option<T>>,
}

impl<T> Clone for Memo<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Memo<T> {}

impl<T> fmt::Debug for Memo<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Memo").field(&self.inner.id).finish()
    }
}

/// Computes `f` now and again when the signals it reads change, keeping the result.
pub fn memo<T: Clone + PartialEq + 'static>(mut f: impl FnMut() -> T + 'static) -> Memo<T> {
    let inner = signal(None::<T>);
    runtime::effect(move || {
        let value = f();
        let changed = inner.with_untracked(|old| old.as_ref() != Some(&value));
        if changed {
            inner.set(Some(value));
        }
    });
    Memo { inner }
}

impl<T: 'static> Memo<T> {
    /// Reads the computed value through `f`; the running effect depends on it.
    pub fn with<R>(self, f: impl FnOnce(&T) -> R) -> R {
        self.inner.with(|value| {
            f(value
                .as_ref()
                .expect("a memo computes its value when created"))
        })
    }

    /// Like [`Memo::with`], without making the running effect depend on the memo.
    pub fn with_untracked<R>(self, f: impl FnOnce(&T) -> R) -> R {
        self.inner.with_untracked(|value| {
            f(value
                .as_ref()
                .expect("a memo computes its value when created"))
        })
    }

    /// Whether the scope that owns the memo is still alive.
    pub fn is_alive(self) -> bool {
        self.inner.is_alive()
    }
}

impl<T: Clone + 'static> Memo<T> {
    /// A copy of the computed value; the running effect depends on it.
    pub fn get(self) -> T {
        self.with(T::clone)
    }

    /// A copy of the computed value, without making the running effect depend on it.
    pub fn get_untracked(self) -> T {
        self.with_untracked(T::clone)
    }
}

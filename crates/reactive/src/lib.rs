//! Fine-grained reactivity: signals hold values, effects run again when the signals they
//! read change, and memos cache derived values.
//!
//! Each thread has its own runtime. Signals and effects are cheap `Copy` handles into it.
//! Effects created while a [`Scope`] runs belong to that scope and stop when it is disposed,
//! which is how interface elements clean up after themselves.
//!
//! ```
//! use vitral_reactive::{effect, signal};
//! use std::{cell::RefCell, rc::Rc};
//!
//! let count = signal(1);
//! let seen = Rc::new(RefCell::new(Vec::new()));
//! let log = seen.clone();
//! effect(move || log.borrow_mut().push(count.get()));
//! count.set(2);
//! assert_eq!(*seen.borrow(), [1, 2]);
//! ```

mod runtime;
mod signal;

pub use runtime::{
    Effect, ReactiveError, Scope, batch, effect, on_cleanup, set_change_hook, set_error_hook,
    untrack,
};
pub use signal::{Memo, Signal, memo, signal};

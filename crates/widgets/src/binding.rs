//! Two-way values.

use std::{fmt, rc::Rc};
use vitral_reactive::Signal;

/// A value a component shows and the user changes. A [`Signal`] is one; build others to
/// bind a part of a larger value, such as a field of a form's data:
///
/// ```
/// use vitral_reactive::signal;
/// use vitral_widgets::Binding;
///
/// #[derive(Clone)]
/// struct Settings { muted: bool }
///
/// let settings = signal(Settings { muted: false });
/// let muted = Binding::new(
///     move || settings.with(|settings| settings.muted),
///     move |muted| settings.update(|settings| settings.muted = muted),
/// );
/// muted.set(true);
/// assert!(settings.get().muted);
/// ```
pub struct Binding<T> {
    get: Rc<dyn Fn() -> T>,
    set: Rc<dyn Fn(T)>,
}

impl<T> Clone for Binding<T> {
    fn clone(&self) -> Self {
        Self {
            get: self.get.clone(),
            set: self.set.clone(),
        }
    }
}

impl<T> fmt::Debug for Binding<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Binding")
    }
}

impl<T: 'static> Binding<T> {
    /// `get` reads the value and must be reactive, reading it through signals; `set`
    /// stores a value the user chose.
    pub fn new(get: impl Fn() -> T + 'static, set: impl Fn(T) + 'static) -> Self {
        Self {
            get: Rc::new(get),
            set: Rc::new(set),
        }
    }

    /// The current value. Reactive.
    pub fn get(&self) -> T {
        (self.get)()
    }

    pub fn set(&self, value: T) {
        (self.set)(value);
    }
}

impl<T: Clone + 'static> From<Signal<T>> for Binding<T> {
    fn from(signal: Signal<T>) -> Self {
        Self::new(
            move || signal.get(),
            move |value| {
                if signal.is_alive() {
                    signal.set(value);
                }
            },
        )
    }
}

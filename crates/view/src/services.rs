//! What the tree needs from its surroundings: time, the clipboard and services that
//! optional crates provide.

use std::{
    any::{Any, TypeId},
    cell::{Cell, RefCell},
    collections::HashMap,
    fmt,
    rc::Rc,
    time::{Duration, Instant},
};

/// Tells the tree how much time has passed, for double clicks and the caret blink.
pub trait Clock {
    /// Time since an arbitrary fixed point, such as when the clock was created. Never goes
    /// backward.
    fn now(&self) -> Duration;
}

/// The real time.
#[derive(Debug)]
pub struct SystemClock {
    start: Instant,
}

impl SystemClock {
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }
}

/// A clock that only moves when told to, for tests.
#[derive(Clone, Debug, Default)]
pub struct ManualClock {
    now: Rc<Cell<Duration>>,
}

impl ManualClock {
    pub fn new() -> Self {
        Self::default()
    }

    /// Moves the clock forward.
    pub fn advance(&self, by: Duration) {
        self.now.set(self.now.get().saturating_add(by));
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Duration {
        self.now.get()
    }
}

/// Why the clipboard could not be used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipboardError(pub String);

impl fmt::Display for ClipboardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the clipboard is not available: {}", self.0)
    }
}

impl std::error::Error for ClipboardError {}

/// The system clipboard, for text.
pub trait Clipboard {
    /// The text on the clipboard, or `None` when it holds no text.
    fn read_text(&self) -> Result<Option<String>, ClipboardError>;
    fn write_text(&self, text: &str) -> Result<(), ClipboardError>;
}

/// A clipboard that lives in memory, shared by everything holding a clone of it. Used when
/// no system clipboard is available, and in tests.
#[derive(Clone, Debug, Default)]
pub struct MemoryClipboard {
    text: Rc<RefCell<Option<String>>>,
}

impl MemoryClipboard {
    pub fn new() -> Self {
        Self::default()
    }

    /// What was last written, if anything.
    pub fn contents(&self) -> Option<String> {
        self.text.borrow().clone()
    }
}

impl Clipboard for MemoryClipboard {
    fn read_text(&self) -> Result<Option<String>, ClipboardError> {
        Ok(self.text.borrow().clone())
    }

    fn write_text(&self, text: &str) -> Result<(), ClipboardError> {
        *self.text.borrow_mut() = Some(text.to_owned());
        Ok(())
    }
}

/// The clipboard of the interface being built, found with [`use_clipboard`].
#[derive(Clone)]
pub struct ClipboardHandle(pub(crate) Rc<dyn Clipboard>);

impl ClipboardHandle {
    pub fn read_text(&self) -> Result<Option<String>, ClipboardError> {
        self.0.read_text()
    }

    pub fn write_text(&self, text: &str) -> Result<(), ClipboardError> {
        self.0.write_text(text)
    }
}

impl fmt::Debug for ClipboardHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ClipboardHandle")
    }
}

/// The clipboard of the window being built. Call it in a view function and move the handle
/// into event handlers. Outside a view, a private in-memory clipboard.
pub fn use_clipboard() -> ClipboardHandle {
    vitral_reactive::use_context::<ClipboardHandle>()
        .unwrap_or_else(|| ClipboardHandle(Rc::new(MemoryClipboard::new())))
}

/// Values the surroundings of a tree give to its views, one per type. Optional crates use
/// them to reach what the platform provides, such as the system tray or notifications,
/// without the core knowing about them. Views find them with [`use_service`].
#[derive(Clone, Default)]
pub struct Services {
    values: HashMap<TypeId, Rc<dyn Any>>,
}

impl Services {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `value`, replacing any earlier value of the same type.
    pub fn insert<T: 'static>(&mut self, value: Rc<T>) {
        self.values.insert(TypeId::of::<T>(), value);
    }

    /// Chained form of [`Services::insert`].
    #[must_use]
    pub fn with<T: 'static>(mut self, value: Rc<T>) -> Self {
        self.insert(value);
        self
    }

    /// The value of type `T`, if one was given.
    pub fn get<T: 'static>(&self) -> Option<Rc<T>> {
        self.values
            .get(&TypeId::of::<T>())
            .and_then(|value| value.clone().downcast::<T>().ok())
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// Adds every value of `other`, replacing values of the same type.
    pub fn extend(&mut self, other: Services) {
        self.values.extend(other.values);
    }
}

impl fmt::Debug for Services {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Services")
            .field("len", &self.values.len())
            .finish()
    }
}

/// The service of type `T` that the surroundings of the tree provide, such as one added by an
/// optional crate. `None` outside a view or when nothing provided it.
pub fn use_service<T: 'static>() -> Option<Rc<T>> {
    vitral_reactive::use_context::<Services>().and_then(|services| services.get::<T>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_clocks_move_only_when_told() {
        let clock = ManualClock::new();
        let shared = clock.clone();
        assert_eq!(clock.now(), Duration::ZERO);
        shared.advance(Duration::from_millis(30));
        assert_eq!(clock.now(), Duration::from_millis(30));
        assert!(SystemClock::new().now() < Duration::from_secs(60));
    }

    #[test]
    fn memory_clipboards_are_shared_by_their_clones() {
        let clipboard = MemoryClipboard::new();
        assert_eq!(clipboard.read_text(), Ok(None));
        clipboard.clone().write_text("hello").unwrap();
        assert_eq!(clipboard.contents().as_deref(), Some("hello"));
        // Outside a view, the fallback clipboard works on its own.
        let fallback = use_clipboard();
        fallback.write_text("x").unwrap();
        assert_eq!(fallback.read_text(), Ok(Some("x".to_owned())));
    }

    #[test]
    fn services_are_found_by_type() {
        struct Tray(u32);
        let mut services = Services::new().with(Rc::new(Tray(7)));
        assert_eq!(services.get::<Tray>().map(|tray| tray.0), Some(7));
        assert!(services.get::<String>().is_none());
        services.insert(Rc::new(Tray(9)));
        assert_eq!(services.len(), 1);
        assert_eq!(services.get::<Tray>().map(|tray| tray.0), Some(9));
        // Outside a view nothing is provided.
        assert!(use_service::<Tray>().is_none());
    }
}

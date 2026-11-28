//! Reading the user's appearance preferences from the operating system and noticing when
//! they change.
//!
//! - Windows: `UISettings` (dark mode from the background color, accent color, text scale,
//!   animations), `AccessibilitySettings` (high contrast) and the system message font, with
//!   change events.
//! - Linux: the XDG desktop portal's settings (color scheme, accent
//!   color, contrast, reduced motion, and the GNOME and KDE font, text scale and animation
//!   settings), with change signals on a background thread. Without a portal, the defaults.
//! - macOS: AppKit (appearance, accent color, increased contrast, reduced motion, system
//!   font). Changes are picked up when the appearance changes or the application becomes
//!   active again.

// Each system uses part of the parsers; all of them are tested on every system.
#[allow(dead_code)]
mod parse;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;
#[cfg(target_os = "windows")]
use windows as system;

use std::fmt;
use vitral_theme::SystemPreferences;

/// Why the preferences could not be read. The application keeps running with defaults.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreferencesError(pub String);

impl fmt::Display for PreferencesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "cannot read the system preferences: {}", self.0)
    }
}

impl std::error::Error for PreferencesError {}

/// Reads the preferences now.
#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub(crate) fn read() -> Result<SystemPreferences, PreferencesError> {
    system::read()
}

/// Other systems have no preferences Vitral can read yet.
#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub(crate) fn read() -> Result<SystemPreferences, PreferencesError> {
    Ok(SystemPreferences::default())
}

/// Keeps a subscription to preference changes alive.
pub(crate) struct Watcher {
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    _system: system::Watcher,
}

/// Calls `notify`, possibly from another thread, whenever the preferences may have changed.
pub(crate) fn watch(
    notify: impl Fn() + Send + Sync + Clone + 'static,
) -> Result<Watcher, PreferencesError> {
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    {
        Ok(Watcher {
            _system: system::watch(notify)?,
        })
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = notify;
        Ok(Watcher {})
    }
}

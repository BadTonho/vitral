//! Windows, input and system integration for the Vitral UI framework, on Windows, Linux and
//! macOS.
//!
//! [`App`] opens the windows and runs the event loop. It turns system events into Vitral
//! pointer, wheel, keyboard and input method events, keeps the system clipboard and the
//! system appearance preferences available to every window, and redraws a window only when
//! something it shows has changed.

mod app;
mod clipboard;
mod dialogs;
mod extension;
mod input;
mod inspector;
mod preferences;
mod runner;
mod window;
mod window_renderer;

pub use app::{App, Error, RendererPreference};
pub use extension::{ExtensionCx, ExtensionProxy, PlatformExtension, WindowAccess};
pub use preferences::PreferencesError;
pub use raw_window_handle;
pub use vitral_view::WindowOptions;

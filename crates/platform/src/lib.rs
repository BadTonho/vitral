//! Windows and input for the Vitral UI framework, on Windows, Linux and macOS.
//!
//! [`App`] opens the windows, runs the event loop, turns `winit` events into Vitral pointer
//! events and redraws a window only when something it shows has changed.

mod app;
mod convert;

pub use app::{App, Error, WindowOptions};

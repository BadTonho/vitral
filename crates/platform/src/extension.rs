//! Extensions: optional crates that add to what the platform does, such as a system tray,
//! notifications or webviews, without the platform knowing about them.

use crate::{app::Error, runner::UserEvent};
use raw_window_handle::{
    DisplayHandle, HandleError, HasDisplayHandle, HasWindowHandle, WindowHandle as RawWindowHandle,
};
use std::{
    any::Any,
    fmt,
    sync::{Arc, Mutex},
    time::Instant,
};
use vitral_core::Size;
use vitral_view::{Services, WindowHandle, WindowHub, WindowKey, Windows};
use winit::{event_loop::EventLoopProxy, window::Window};

/// Something an optional crate adds to the application, registered with
/// [`App::extension`](crate::App::extension).
///
/// Every method runs on the thread of the event loop, which on macOS is the main thread, and
/// has an empty default. Work on other threads reaches the extension through
/// [`ExtensionProxy::send`], which arrives in [`PlatformExtension::message`].
pub trait PlatformExtension: 'static {
    /// The event loop started, before the first windows open.
    fn started(&mut self, cx: &mut ExtensionCx) {
        let _ = cx;
    }

    /// A window is about to build its interface: add what its views find with
    /// [`use_service`](vitral_view::use_service).
    fn services(&mut self, window: &WindowAccess, services: &mut Services) {
        let _ = (window, services);
    }

    /// A window opened and shows its interface.
    fn window_opened(&mut self, window: &WindowAccess, cx: &mut ExtensionCx) {
        let _ = (window, cx);
    }

    /// A window closed. Native content inside it must be let go of.
    fn window_closed(&mut self, window: WindowKey, cx: &mut ExtensionCx) {
        let _ = (window, cx);
    }

    /// A message sent with this extension's [`ExtensionProxy`].
    fn message(&mut self, message: Box<dyn Any + Send>, cx: &mut ExtensionCx) {
        let _ = (message, cx);
    }

    /// The loop handled every pending event and is about to wait for more. Use
    /// [`ExtensionCx::wake_at`] to be called again by a given time, for example to pump
    /// another toolkit's events.
    fn about_to_wait(&mut self, cx: &mut ExtensionCx) {
        let _ = cx;
    }

    /// Whether the application keeps running after its last window closes, for example while
    /// an icon in the system tray can bring a window back. Asked each time the loop checks.
    fn keeps_running(&self) -> bool {
        false
    }

    /// The application is ending. Native resources should be let go of.
    fn exiting(&mut self) {}
}

/// An open window, as an extension sees it: the system handles to parent native content to,
/// its size and scale.
#[derive(Clone)]
pub struct WindowAccess {
    pub(crate) key: WindowKey,
    pub(crate) window: Arc<Window>,
}

impl WindowAccess {
    /// Which window it is, the same key its views get from
    /// [`use_window`](vitral_view::use_window).
    pub fn key(&self) -> WindowKey {
        self.key
    }

    /// Physical pixels per logical pixel.
    pub fn scale_factor(&self) -> f64 {
        self.window.scale_factor()
    }

    /// The size of the window's content area, in logical pixels.
    pub fn size(&self) -> Size {
        let size = self
            .window
            .inner_size()
            .to_logical::<f32>(self.scale_factor());
        Size::new(size.width, size.height)
    }

    /// Asks for the window to be drawn again.
    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }
}

impl HasWindowHandle for WindowAccess {
    fn window_handle(&self) -> Result<RawWindowHandle<'_>, HandleError> {
        self.window.window_handle()
    }
}

impl HasDisplayHandle for WindowAccess {
    fn display_handle(&self) -> Result<DisplayHandle<'_>, HandleError> {
        self.window.display_handle()
    }
}

impl fmt::Debug for WindowAccess {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowAccess")
            .field("key", &self.key)
            .finish_non_exhaustive()
    }
}

/// Sends messages to an extension from any thread. They arrive, in order, in
/// [`PlatformExtension::message`] on the thread of the event loop.
#[derive(Clone)]
pub struct ExtensionProxy {
    index: usize,
    proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>,
}

impl ExtensionProxy {
    pub(crate) fn new(index: usize, proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>) -> Self {
        Self { index, proxy }
    }

    /// Sends `message`. Returns `false` once the event loop has ended, when nothing will
    /// receive it.
    pub fn send(&self, message: impl Any + Send) -> bool {
        let Ok(proxy) = self.proxy.lock() else {
            return false;
        };
        proxy
            .send_event(UserEvent::Extension {
                index: self.index,
                message: Box::new(message),
            })
            .is_ok()
    }
}

impl fmt::Debug for ExtensionProxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtensionProxy")
            .field("index", &self.index)
            .finish_non_exhaustive()
    }
}

/// What an extension can reach while one of its methods runs.
pub struct ExtensionCx {
    pub(crate) proxy: ExtensionProxy,
    pub(crate) hub: WindowHub,
    pub(crate) windows: Vec<WindowAccess>,
    pub(crate) errors: Vec<Error>,
    pub(crate) wake_at: Option<Instant>,
    pub(crate) exit: bool,
}

impl ExtensionCx {
    pub(crate) fn new(proxy: ExtensionProxy, hub: WindowHub, windows: Vec<WindowAccess>) -> Self {
        Self {
            proxy,
            hub,
            windows,
            errors: Vec::new(),
            wake_at: None,
            exit: false,
        }
    }

    /// Sends messages to this extension from other threads.
    pub fn proxy(&self) -> ExtensionProxy {
        self.proxy.clone()
    }

    /// The open windows.
    pub fn windows(&self) -> &[WindowAccess] {
        &self.windows
    }

    /// The open window `key`, if it is still open.
    pub fn window(&self, key: WindowKey) -> Option<&WindowAccess> {
        self.windows.iter().find(|window| window.key == key)
    }

    /// Opens windows, as [`use_windows`](vitral_view::use_windows) does in a view. They open
    /// once the extension returns.
    pub fn app_windows(&self) -> Windows {
        self.hub.windows()
    }

    /// Focuses, retitles or closes the window `key`.
    pub fn window_handle(&self, key: WindowKey) -> WindowHandle {
        self.hub.window(key)
    }

    /// Reports a problem to the application's [`App::on_error`](crate::App::on_error) hook.
    /// The message must not contain credentials or user content.
    pub fn report(&mut self, message: impl Into<String>) {
        self.errors.push(Error::Extension(message.into()));
    }

    /// Asks for [`PlatformExtension::about_to_wait`] to run again by `when` at the latest.
    pub fn wake_at(&mut self, when: Instant) {
        self.wake_at = Some(self.wake_at.map_or(when, |earlier| earlier.min(when)));
    }

    /// Ends the application, as closing its last window would, for example from a tray
    /// menu's quit item.
    pub fn exit(&mut self) {
        self.exit = true;
    }
}

impl fmt::Debug for ExtensionCx {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ExtensionCx")
            .field("windows", &self.windows)
            .finish_non_exhaustive()
    }
}

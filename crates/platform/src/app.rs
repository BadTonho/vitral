//! The application: windows, the event loop and redraw scheduling.

use crate::convert::{is_opaque, logical_point, logical_size, mouse_button, valid_scale};
use std::{fmt, sync::Arc};
use vitral_core::{Color, Point, Size};
use vitral_reactive::{ReactiveError, set_change_hook, set_error_hook};
use vitral_render::{RenderError, Renderer, WindowSurface};
use vitral_text::TextSystem;
use vitral_view::{Element, View, ViewTree};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    window::{Window, WindowAttributes, WindowId},
};

/// Why the application stopped or a window could not open.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// The operating system's event loop could not start or failed.
    EventLoop(String),
    /// A window could not be created.
    Window(String),
    /// Drawing could not start for a window.
    Render(RenderError),
    /// The application's effects kept triggering each other and were stopped.
    Reactive(ReactiveError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::EventLoop(error) => write!(f, "the event loop failed: {error}"),
            Error::Window(error) => write!(f, "cannot open a window: {error}"),
            Error::Render(error) => error.fmt(f),
            Error::Reactive(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<RenderError> for Error {
    fn from(error: RenderError) -> Self {
        Error::Render(error)
    }
}

/// How a window opens.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    pub title: String,
    /// Inner size in logical pixels.
    pub size: Size,
    pub min_size: Option<Size>,
    pub resizable: bool,
    /// The color behind everything the window draws.
    pub background: Color,
}

impl WindowOptions {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            size: Size::new(800.0, 600.0),
            min_size: None,
            resizable: true,
            background: Color::WHITE,
        }
    }

    pub fn size(mut self, width: f32, height: f32) -> Self {
        self.size = Size::new(width, height);
        self
    }

    pub fn min_size(mut self, width: f32, height: f32) -> Self {
        self.min_size = Some(Size::new(width, height));
        self
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn background(mut self, color: Color) -> Self {
        self.background = color;
        self
    }

    fn attributes(&self) -> WindowAttributes {
        let mut attributes = Window::default_attributes()
            .with_title(&self.title)
            .with_inner_size(LogicalSize::new(self.size.width, self.size.height))
            .with_resizable(self.resizable)
            .with_transparent(!is_opaque(self.background));
        if let Some(min) = self.min_size {
            attributes = attributes.with_min_inner_size(LogicalSize::new(min.width, min.height));
        }
        attributes
    }
}

type ViewFn = Box<dyn FnOnce() -> Element>;
type ErrorHook = Box<dyn Fn(&Error)>;
type SharedErrorHook = Arc<dyn Fn(&Error)>;

/// Events sent to the loop from outside a window event.
#[derive(Debug)]
enum UserEvent {
    /// A signal changed; windows whose tree changed must redraw.
    Changed,
}

struct OpenWindow {
    window: Arc<Window>,
    renderer: Renderer,
    surface: WindowSurface,
    tree: ViewTree,
    background: Color,
    cursor: Point,
}

impl OpenWindow {
    fn scale(&self) -> f64 {
        valid_scale(self.window.scale_factor())
    }

    fn logical_size(&self) -> Size {
        logical_size(self.window.inner_size(), self.scale())
    }
}

/// A Vitral application: one or more windows, each showing a view.
///
/// ```no_run
/// use vitral_platform::{App, WindowOptions};
/// use vitral_view::text;
///
/// App::new()
///     .window(WindowOptions::new("Hello").size(320.0, 200.0), || text("Hello, world"))
///     .run()
///     .unwrap();
/// ```
pub struct App {
    pending: Vec<(WindowOptions, ViewFn)>,
    fonts: Vec<Vec<u8>>,
    error_hook: Option<ErrorHook>,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self {
            pending: Vec::new(),
            fonts: Vec::new(),
            error_hook: None,
        }
    }

    /// Opens a window showing the view `view` builds. The function runs once, when the
    /// window opens.
    pub fn window<V: View + 'static>(
        mut self,
        options: WindowOptions,
        view: impl FnOnce() -> V + 'static,
    ) -> Self {
        self.pending
            .push((options, Box::new(move || view().into_element())));
        self
    }

    /// Adds a font file (TrueType or OpenType) next to the system fonts.
    pub fn font(mut self, data: Vec<u8>) -> Self {
        self.fonts.push(data);
        self
    }

    /// Receives problems that do not stop the application, such as a window that could not
    /// open while others are running, or effects that kept triggering each other. Without a
    /// hook, those effect loops panic, since they are bugs.
    pub fn on_error(mut self, hook: impl Fn(&Error) + 'static) -> Self {
        self.error_hook = Some(Box::new(hook));
        self
    }

    /// Runs the application until every window is closed. Fails if the event loop cannot
    /// start or the first window cannot be shown.
    pub fn run(self) -> Result<(), Error> {
        let event_loop = EventLoop::<UserEvent>::with_user_event()
            .build()
            .map_err(|error| Error::EventLoop(error.to_string()))?;
        let mut text = TextSystem::new();
        for font in self.fonts {
            text.load_font(font);
        }
        let mut runner = Runner {
            pending: self.pending,
            windows: Vec::new(),
            text,
            proxy: event_loop.create_proxy(),
            error_hook: self.error_hook.map(Arc::from),
            fatal: None,
        };
        event_loop
            .run_app(&mut runner)
            .map_err(|error| Error::EventLoop(error.to_string()))?;
        match runner.fatal {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

struct Runner {
    pending: Vec<(WindowOptions, ViewFn)>,
    windows: Vec<OpenWindow>,
    text: TextSystem,
    proxy: EventLoopProxy<UserEvent>,
    error_hook: Option<SharedErrorHook>,
    /// The error that stopped the application, returned by [`App::run`].
    fatal: Option<Error>,
}

impl Runner {
    fn open(
        &mut self,
        event_loop: &ActiveEventLoop,
        options: WindowOptions,
        view: ViewFn,
    ) -> Result<(), Error> {
        let window = event_loop
            .create_window(options.attributes())
            .map_err(|error| Error::Window(error.to_string()))?;
        let window = Arc::new(window);
        let size = window.inner_size();
        let (renderer, surface) = Renderer::for_window(window.clone(), size.width, size.height)?;
        let tree = ViewTree::new(view);
        window.request_redraw();
        self.windows.push(OpenWindow {
            window,
            renderer,
            surface,
            tree,
            background: options.background,
            cursor: Point::default(),
        });
        Ok(())
    }

    fn report(&self, error: &Error) {
        if let Some(hook) = &self.error_hook {
            hook(error);
        }
    }

    fn request_redraws(&self) {
        for open in &self.windows {
            if open.tree.needs_frame() {
                open.window.request_redraw();
            }
        }
    }
}

impl ApplicationHandler<UserEvent> for Runner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let proxy = self.proxy.clone();
        set_change_hook(move || {
            // Fails only when the loop has ended, and then nothing needs drawing.
            let _ = proxy.send_event(UserEvent::Changed);
        });
        if let Some(hook) = self.error_hook.clone() {
            set_error_hook(move |error| hook(&Error::Reactive(error)));
        }
        let pending = std::mem::take(&mut self.pending);
        for (options, view) in pending {
            if let Err(error) = self.open(event_loop, options, view) {
                if self.windows.is_empty() {
                    // Nothing could be shown: stop and return the error from `run`.
                    self.fatal = Some(error);
                    event_loop.exit();
                    return;
                }
                self.report(&error);
            }
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Changed => self.request_redraws(),
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(index) = self.windows.iter().position(|open| open.window.id() == id) else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => {
                self.windows.remove(index);
                if self.windows.is_empty() {
                    event_loop.exit();
                }
                return;
            }
            WindowEvent::Resized(size) => {
                let open = &mut self.windows[index];
                open.surface.resize(&open.renderer, size.width, size.height);
                open.window.request_redraw();
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.windows[index].window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                let open = &mut self.windows[index];
                let (scale, size) = (open.scale(), open.logical_size());
                if size.is_empty() {
                    return;
                }
                let scene = open.tree.frame(size, &mut self.text);
                open.renderer.draw(
                    &mut open.surface,
                    &scene,
                    &mut self.text,
                    scale as f32,
                    open.background,
                );
            }
            WindowEvent::CursorMoved { position, .. } => {
                let open = &mut self.windows[index];
                open.cursor = logical_point(position, open.scale());
                open.tree.pointer_moved(open.cursor);
            }
            WindowEvent::CursorLeft { .. } => {
                let open = &self.windows[index];
                open.tree.pointer_left(open.cursor);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let open = &self.windows[index];
                let button = mouse_button(button);
                match state {
                    ElementState::Pressed => open.tree.pointer_pressed(open.cursor, button),
                    ElementState::Released => open.tree.pointer_released(open.cursor, button),
                }
            }
            _ => {}
        }
        // Handlers may have changed what the window shows.
        if let Some(open) = self.windows.get(index)
            && open.tree.needs_frame()
        {
            open.window.request_redraw();
        }
    }
}

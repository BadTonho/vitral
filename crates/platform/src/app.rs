//! The application: what it opens and how it is set up.

use crate::{extension::PlatformExtension, preferences::PreferencesError, runner::Runner};
use std::{cell::RefCell, fmt, rc::Rc, sync::Arc};
use vitral_reactive::ReactiveError;
use vitral_render::RenderError;
use vitral_text::TextSystem;
use vitral_view::{
    Element, FileDialogError, IntoShortcut, Keymap, ThemeChoice, View, ViewError, WindowOptions,
};
use winit::event_loop::EventLoop;

/// Why the application stopped, a window could not open, or something did not work.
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
    /// A problem in an interface, such as a shortcut that cannot be parsed or a clipboard
    /// that cannot be used.
    View(ViewError),
    /// The system preferences could not be read; defaults are used.
    Preferences(PreferencesError),
    /// A file dialog could not be shown. The interface that asked is told too.
    FileDialog(FileDialogError),
    /// An extension, such as a system tray or a webview, reported a problem.
    Extension(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::EventLoop(error) => write!(f, "the event loop failed: {error}"),
            Error::Window(error) => write!(f, "cannot open a window: {error}"),
            Error::Render(error) => error.fmt(f),
            Error::Reactive(error) => error.fmt(f),
            Error::View(error) => error.fmt(f),
            Error::Preferences(error) => error.fmt(f),
            Error::FileDialog(error) => error.fmt(f),
            Error::Extension(error) => write!(f, "an extension failed: {error}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<RenderError> for Error {
    fn from(error: RenderError) -> Self {
        Error::Render(error)
    }
}

pub(crate) type ViewFn = Box<dyn FnOnce() -> Element>;
type ErrorHook = Box<dyn Fn(&Error)>;
pub(crate) type SharedErrorHook = Arc<dyn Fn(&Error)>;

/// Which rendering backend an application uses for its native windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RendererPreference {
    /// Try GPU first, then CPU for opaque windows if the software feature is enabled.
    #[default]
    Auto,
    Gpu,
    Software,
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
    theme: ThemeChoice,
    keymap: Keymap,
    pub(crate) development: DevelopmentOptions,
}

#[derive(Default)]
pub(crate) struct DevelopmentOptions {
    pub renderer: RendererPreference,
    pub inspector: bool,
    /// Moved to the runner when it starts.
    pub extensions: Vec<Box<dyn PlatformExtension>>,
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
            theme: ThemeChoice::default(),
            keymap: Keymap::new(),
            development: DevelopmentOptions::default(),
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

    /// The theme of every window. By default, Vitral's own theme in its Balanced variant,
    /// following the system preferences. Views can change it at run time with
    /// [`use_theme_choice`](vitral_view::use_theme_choice).
    pub fn theme(mut self, theme: ThemeChoice) -> Self {
        self.theme = theme;
        self
    }

    /// Binds `shortcut` to `action` in every window. Element bindings take precedence.
    pub fn bind<A: 'static>(mut self, shortcut: impl IntoShortcut, action: A) -> Self {
        self.keymap = std::mem::take(&mut self.keymap).bind(shortcut, action);
        self
    }

    /// Adds every binding of `keymap` to every window, after earlier ones.
    pub fn keymap(mut self, keymap: Keymap) -> Self {
        self.keymap = std::mem::take(&mut self.keymap).extend(keymap);
        self
    }

    /// Adds an extension, such as a system tray, notifications or webviews from an optional
    /// crate. Extensions are called in the order they were added.
    pub fn extension(mut self, extension: impl PlatformExtension) -> Self {
        self.development.extensions.push(Box::new(extension));
        self
    }

    /// Choose how native windows are rendered. The default tries the GPU first.
    pub fn renderer(mut self, renderer: RendererPreference) -> Self {
        self.development.renderer = renderer;
        self
    }

    /// Enable the developer inspector. F12 toggles it in the focused window.
    pub fn inspector(mut self) -> Self {
        self.development.inspector = true;
        self
    }

    /// Receives problems that do not stop the application, such as a window that could not
    /// open while others are running, a shortcut that cannot be parsed, a clipboard failure or
    /// preferences that cannot be read. Without a hook, effects that kept triggering each other
    /// panic, since they are bugs, and the other problems are ignored.
    pub fn on_error(mut self, hook: impl Fn(&Error) + 'static) -> Self {
        self.error_hook = Some(Box::new(hook));
        self
    }

    /// Runs the application until every window is closed. Fails if the event loop cannot
    /// start or the first window cannot be shown.
    pub fn run(self) -> Result<(), Error> {
        let event_loop = EventLoop::with_user_event()
            .build()
            .map_err(|error| Error::EventLoop(error.to_string()))?;
        let mut text = TextSystem::new();
        for font in self.fonts {
            text.load_font(font);
        }
        let mut runner = Runner::new(
            self.pending,
            Rc::new(RefCell::new(text)),
            event_loop.create_proxy(),
            self.error_hook.map(Arc::from),
            self.theme,
            self.keymap,
            self.development,
        );
        event_loop
            .run_app(&mut runner)
            .map_err(|error| Error::EventLoop(error.to_string()))?;
        match runner.into_fatal() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

//! The event loop: opening windows, turning system events into tree events, preferences and
//! redraw scheduling.

use crate::{
    app::{DevelopmentOptions, Error, SharedErrorHook, ViewFn},
    clipboard::SystemClipboard,
    dialogs::{self, Answer},
    extension::{ExtensionCx, ExtensionProxy, PlatformExtension, WindowAccess},
    input::{
        is_opaque, key_event, logical_point, modifiers, mouse_button, preedit_cursor, scroll_delta,
    },
    preferences::{self, Watcher},
    window::{OpenWindow, attributes},
    window_renderer::WindowRenderer,
};
use accesskit_winit::{Adapter, WindowEvent as AccessibilityEvent};
use std::{
    cell::RefCell,
    collections::HashMap,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Instant,
};
use vitral_a11y::AccessibilityTree;
use vitral_core::Point;
use vitral_reactive::{Scope, Signal, set_change_hook, set_error_hook, signal};
use vitral_render::RenderError;
use vitral_text::TextSystem;
use vitral_theme::SystemPreferences;
use vitral_view::{
    CursorIcon, FileDialogDone, FileDialogError, Keymap, Modifiers, ThemeChoice, TreeOptions,
    ViewTree, WindowCommand, WindowHub, WindowKey, WindowOptions,
};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, Ime, StartCause, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoopProxy},
    window::WindowId,
};

/// Events sent to the loop from outside a window event.
#[derive(Debug)]
pub(crate) enum UserEvent {
    /// A signal changed; windows whose tree changed must redraw.
    Changed,
    /// The system preferences may have changed.
    PreferencesChanged,
    /// An assistive technology started or stopped listening, or asks for something.
    Accessibility(accesskit_winit::Event),
    /// A file dialog was answered.
    FileDialog { id: u64, answer: Answer },
    /// A message for the extension at `index`.
    Extension {
        index: usize,
        message: Box<dyn std::any::Any + Send>,
    },
}

impl From<accesskit_winit::Event> for UserEvent {
    fn from(event: accesskit_winit::Event) -> Self {
        UserEvent::Accessibility(event)
    }
}

pub(crate) struct Runner {
    pending: Vec<(WindowOptions, ViewFn)>,
    windows: Vec<OpenWindow>,
    text: Rc<RefCell<TextSystem>>,
    proxy: EventLoopProxy<UserEvent>,
    error_hook: Option<SharedErrorHook>,
    theme: ThemeChoice,
    keymap: Keymap,
    clipboard: Rc<SystemClipboard>,
    /// Owns the signals shared by every window, such as the preferences.
    scope: Scope,
    preferences: Option<Signal<SystemPreferences>>,
    watcher: Option<Watcher>,
    /// What the interfaces ask of the windows.
    hub: WindowHub,
    /// The file dialogs shown and not yet answered.
    dialogs: HashMap<u64, (WindowKey, FileDialogDone)>,
    next_dialog: u64,
    /// The error that stopped the application, returned by [`App::run`](crate::App::run).
    fatal: Option<Error>,
    development: DevelopmentOptions,
    extensions: Vec<Box<dyn PlatformExtension>>,
    /// The proxy shared with extensions, which may use it from other threads.
    shared_proxy: Arc<Mutex<EventLoopProxy<UserEvent>>>,
    /// When an extension asked to be woken, at the latest.
    extension_wake: Option<Instant>,
}

impl Runner {
    pub fn new(
        pending: Vec<(WindowOptions, ViewFn)>,
        text: Rc<RefCell<TextSystem>>,
        proxy: EventLoopProxy<UserEvent>,
        error_hook: Option<SharedErrorHook>,
        theme: ThemeChoice,
        keymap: Keymap,
        development: DevelopmentOptions,
    ) -> Self {
        let DevelopmentOptions {
            renderer,
            inspector,
            extensions,
        } = development;
        let development = DevelopmentOptions {
            renderer,
            inspector,
            extensions: Vec::new(),
        };
        let shared_proxy = Arc::new(Mutex::new(proxy.clone()));
        Self {
            extensions,
            shared_proxy,
            extension_wake: None,
            pending,
            windows: Vec::new(),
            text,
            proxy,
            error_hook,
            theme,
            keymap,
            clipboard: Rc::new(SystemClipboard::new()),
            scope: Scope::new(),
            preferences: None,
            watcher: None,
            hub: WindowHub::new(),
            dialogs: HashMap::new(),
            next_dialog: 0,
            fatal: None,
            development,
        }
    }

    pub fn into_fatal(self) -> Option<Error> {
        self.fatal.clone()
    }

    fn window_access(&self) -> Vec<WindowAccess> {
        self.windows
            .iter()
            .map(|open| WindowAccess {
                key: open.key,
                window: open.window.clone(),
            })
            .collect()
    }

    /// Calls `call` on every extension, then reports what they reported and keeps the
    /// earliest time they asked to be woken.
    fn with_extensions(
        &mut self,
        event_loop: Option<&ActiveEventLoop>,
        mut call: impl FnMut(usize, &mut dyn PlatformExtension, &mut ExtensionCx),
    ) {
        if self.extensions.is_empty() {
            return;
        }
        let windows = self.window_access();
        let mut extensions = std::mem::take(&mut self.extensions);
        for (index, extension) in extensions.iter_mut().enumerate() {
            let proxy = ExtensionProxy::new(index, self.shared_proxy.clone());
            let mut cx = ExtensionCx::new(proxy, self.hub.clone(), windows.clone());
            call(index, extension.as_mut(), &mut cx);
            for error in cx.errors {
                self.report(&error);
            }
            if let Some(wake) = cx.wake_at {
                self.extension_wake = Some(
                    self.extension_wake
                        .map_or(wake, |earlier| earlier.min(wake)),
                );
            }
            if cx.exit
                && let Some(event_loop) = event_loop
            {
                event_loop.exit();
            }
        }
        // Extensions added while calling are not possible, so the list is put back whole.
        self.extensions = extensions;
    }

    fn report(&self, error: &Error) {
        if let Some(hook) = &self.error_hook {
            hook(error);
        }
    }

    /// Reads the preferences again and updates them if they changed.
    fn refresh_preferences(&self) {
        let Some(signal) = self.preferences else {
            return;
        };
        match preferences::read() {
            Ok(read) => {
                if signal.with_untracked(|current| *current != read) {
                    signal.set(read);
                }
            }
            Err(error) => self.report(&Error::Preferences(error)),
        }
    }

    fn start_preferences(&mut self) {
        let initial = match preferences::read() {
            Ok(read) => read,
            Err(error) => {
                self.report(&Error::Preferences(error));
                SystemPreferences::default()
            }
        };
        self.preferences = Some(self.scope.run(|| signal(initial)));
        // Notifications may come from other threads, so the proxy is shared behind a lock.
        let proxy = Arc::new(Mutex::new(self.proxy.clone()));
        let notify = move || {
            if let Ok(proxy) = proxy.lock() {
                // Fails only when the loop has ended, and then nothing needs updating.
                let _ = proxy.send_event(UserEvent::PreferencesChanged);
            }
        };
        match preferences::watch(notify) {
            Ok(watcher) => self.watcher = Some(watcher),
            Err(error) => self.report(&Error::Preferences(error)),
        }
    }

    fn open(
        &mut self,
        event_loop: &ActiveEventLoop,
        key: WindowKey,
        options: WindowOptions,
        view: ViewFn,
    ) -> Result<(), Error> {
        // The accessibility adapter must exist before the window is first shown.
        let window = event_loop
            .create_window(attributes(&options).with_visible(false))
            .map_err(|error| Error::Window(error.to_string()))?;
        let window = Arc::new(window);
        let adapter = Adapter::with_event_loop_proxy(event_loop, &window, self.proxy.clone());
        let renderer = WindowRenderer::new(
            event_loop,
            window.clone(),
            self.development.renderer,
            options.background.is_some_and(|color| !is_opaque(color)),
        )?;
        let access = WindowAccess {
            key,
            window: window.clone(),
        };
        let mut services = vitral_view::Services::new();
        for extension in &mut self.extensions {
            extension.services(&access, &mut services);
        }
        let tree_options = TreeOptions {
            text: Some(self.text.clone()),
            clock: None,
            clipboard: Some(self.clipboard.clone()),
            preferences: self.preferences,
            theme: self.theme.clone(),
            keymap: self.keymap.clone(),
            default_keymap: None,
            platform: vitral_view::Platform::current(),
            window: Some((self.hub.clone(), key)),
            services,
        };
        let tree = self
            .scope
            .run(|| ViewTree::with_options(tree_options, view));
        window.set_visible(true);
        window.request_redraw();
        let mut open = OpenWindow {
            key,
            window,
            adapter,
            accessibility: AccessibilityTree::new(options.title),
            renderer,
            inspector: Default::default(),
            tree,
            background: options.background,
            cursor: Point::default(),
            modifiers: Modifiers::NONE,
            ime_allowed: true,
            ime_password: false,
            ime_area: None,
            cursor_icon: CursorIcon::Default,
            resize_border: if options.decorations {
                0.0
            } else {
                options.resize_border
            },
            resize_edge: None,
            shown_resize: None,
            hovered_files: Vec::new(),
            wake_at: None,
        };
        // Start from a known state: no input method until an editor has focus.
        open.ime_allowed = !open.tree.ime_allowed();
        open.sync_system_state();
        self.windows.push(open);
        self.report_tree_errors(self.windows.len() - 1);
        self.with_extensions(Some(event_loop), |_, extension, cx| {
            extension.window_opened(&access, cx);
        });
        Ok(())
    }

    fn report_tree_errors(&self, index: usize) {
        if let Some(open) = self.windows.get(index) {
            for error in open.tree.take_errors() {
                self.report(&Error::View(error));
            }
        }
    }

    /// Answers an assistive technology: describes the window, or does what it asks.
    fn accessibility_event(&mut self, event: accesskit_winit::Event) {
        let Some(index) = self
            .windows
            .iter()
            .position(|open| open.window.id() == event.window_id)
        else {
            return;
        };
        let open = &mut self.windows[index];
        match event.window_event {
            AccessibilityEvent::InitialTreeRequested => open.describe(true),
            AccessibilityEvent::ActionRequested(request) => {
                if let Some((element, action)) = open.accessibility.translate(&request) {
                    open.tree.perform_semantic_action(element, &action);
                }
                open.sync_system_state();
                open.window.request_redraw();
            }
            AccessibilityEvent::AccessibilityDeactivated => open.accessibility.deactivate(),
        }
        self.report_tree_errors(index);
    }

    /// Removes a window and what waits for it.
    fn remove(&mut self, key: WindowKey) {
        self.windows.retain(|open| open.key != key);
        // Their answers would reach an interface that is gone.
        self.dialogs.retain(|_, (window, _)| *window != key);
        self.hub.closed(key);
        self.with_extensions(None, |_, extension, cx| extension.window_closed(key, cx));
    }

    fn window_of(&mut self, key: WindowKey) -> Option<&mut OpenWindow> {
        self.windows.iter_mut().find(|open| open.key == key)
    }

    /// Does what the interfaces asked of their windows. Closes the application once no
    /// window is left.
    fn run_commands(&mut self, event_loop: &ActiveEventLoop) {
        // What one command does may ask for more; a limit stops a view that never stops
        // opening windows from hanging the loop.
        for _ in 0..16 {
            let commands = self.hub.take_commands();
            if commands.is_empty() {
                break;
            }
            for command in commands {
                self.run_command(event_loop, command);
            }
        }
        if self.windows.is_empty()
            && !self.hub.has_commands()
            && !self
                .extensions
                .iter()
                .any(|extension| extension.keeps_running())
        {
            event_loop.exit();
        }
    }

    fn run_command(&mut self, event_loop: &ActiveEventLoop, command: WindowCommand) {
        match command {
            WindowCommand::Open {
                window,
                options,
                view,
            } => {
                if let Err(error) = self.open(event_loop, window, options, view) {
                    self.hub.closed(window);
                    self.report(&error);
                }
            }
            WindowCommand::Close(window) => self.remove(window),
            WindowCommand::Focus(window) => {
                if let Some(open) = self.window_of(window) {
                    open.window.set_minimized(false);
                    open.window.focus_window();
                }
            }
            WindowCommand::SetTitle(window, title) => {
                if let Some(open) = self.window_of(window) {
                    open.window.set_title(&title);
                    open.accessibility.set_title(title);
                    open.describe(false);
                }
            }
            WindowCommand::Minimize(window) => {
                if let Some(open) = self.window_of(window) {
                    open.window.set_minimized(true);
                }
            }
            WindowCommand::SetMaximized(window, maximized) => {
                if let Some(open) = self.window_of(window) {
                    open.window.set_maximized(maximized);
                    let current = open.window.is_maximized();
                    self.hub.set_maximized_state(window, current);
                }
            }
            WindowCommand::SetFullscreen(window, fullscreen) => {
                if let Some(open) = self.window_of(window) {
                    let mode = fullscreen.then(|| {
                        winit::window::Fullscreen::Borderless(open.window.current_monitor())
                    });
                    open.window.set_fullscreen(mode);
                    let current = open.window.fullscreen().is_some();
                    self.hub.set_fullscreen_state(window, current);
                }
            }
            WindowCommand::DragWindow(window) => {
                if let Some(open) = self.window_of(window) {
                    let _ = open.window.drag_window();
                }
            }
            WindowCommand::FileDialog {
                window,
                request,
                done,
            } => {
                let Some(parent) = self.window_of(window).map(|open| open.window.clone()) else {
                    return;
                };
                self.next_dialog += 1;
                let id = self.next_dialog;
                let proxy = self.proxy.clone();
                let shown = dialogs::show(&parent, request, move |answer| {
                    // Fails only when the loop has ended, and then nothing waits.
                    let _ = proxy.send_event(UserEvent::FileDialog { id, answer });
                });
                match shown {
                    Ok(()) => {
                        self.dialogs.insert(id, (window, done));
                    }
                    Err(error) => self.answer(done, Err(error)),
                }
            }
            _ => {}
        }
    }

    fn answer(&self, done: FileDialogDone, answer: Answer) {
        if let Err(error) = &answer
            && *error != FileDialogError::Unavailable
        {
            self.report(&Error::FileDialog(error.clone()));
        }
        done(answer);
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
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        for extension in &mut self.extensions {
            extension.exiting();
        }
    }

    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let proxy = self.proxy.clone();
        set_change_hook(move || {
            // Fails only when the loop has ended, and then nothing needs drawing.
            let _ = proxy.send_event(UserEvent::Changed);
        });
        if let Some(hook) = self.error_hook.clone() {
            set_error_hook(move |error| hook(&Error::Reactive(error)));
        }
        if self.preferences.is_none() {
            self.start_preferences();
            self.with_extensions(Some(event_loop), |_, extension, cx| extension.started(cx));
        }
        let pending = std::mem::take(&mut self.pending);
        for (options, view) in pending {
            let key = self.hub.register();
            if let Err(error) = self.open(event_loop, key, options, view) {
                self.hub.closed(key);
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

    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if let StartCause::ResumeTimeReached { .. } = cause {
            let now = Instant::now();
            for open in &mut self.windows {
                if open.wake_at.is_some_and(|wake| wake <= now) {
                    open.wake_at = None;
                    open.window.request_redraw();
                }
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Changed => self.request_redraws(),
            UserEvent::PreferencesChanged => self.refresh_preferences(),
            UserEvent::Accessibility(event) => self.accessibility_event(event),
            UserEvent::FileDialog { id, answer } => {
                if let Some((_, done)) = self.dialogs.remove(&id) {
                    self.answer(done, answer);
                }
            }
            UserEvent::Extension { index, message } => {
                let mut message = Some(message);
                self.with_extensions(Some(event_loop), |at, extension, cx| {
                    if at == index
                        && let Some(message) = message.take()
                    {
                        extension.message(message, cx);
                    }
                });
            }
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.extension_wake = None;
        self.with_extensions(Some(event_loop), |_, extension, cx| {
            extension.about_to_wait(cx);
        });
        if self.fatal.is_none() {
            self.run_commands(event_loop);
        }
        let now = Instant::now();
        let mut next: Option<Instant> = self.extension_wake;
        for open in &mut self.windows {
            // A window with nothing to show, such as a minimized one, is not drawn, so
            // waking for it would only spin.
            open.wake_at = (!open.logical_size().is_empty()
                && open.window.is_minimized() != Some(true))
            .then(|| open.tree.next_deadline())
            .flatten()
            .map(|delay| now + delay);
            if let Some(wake) = open.wake_at {
                next = Some(next.map_or(wake, |next| next.min(wake)));
            }
        }
        event_loop.set_control_flow(match next {
            Some(wake) => ControlFlow::WaitUntil(wake),
            None => ControlFlow::Wait,
        });
    }

    fn window_event(&mut self, _event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(index) = self.windows.iter().position(|open| open.window.id() == id) else {
            return;
        };
        {
            let open = &mut self.windows[index];
            open.adapter.process_event(&open.window, &event);
        }
        match event {
            WindowEvent::CloseRequested => {
                // The interface may keep it, for example to ask about unsaved work. The
                // application ends, if no window is left, before the loop waits again.
                let key = self.windows[index].key;
                if self.hub.request_close(key) {
                    self.remove(key);
                    return;
                }
            }
            WindowEvent::Resized(size) => {
                let (key, maximized, fullscreen) = {
                    let open = &mut self.windows[index];
                    open.renderer.resize(size.width, size.height);
                    open.window.request_redraw();
                    (
                        open.key,
                        open.window.is_maximized(),
                        open.window.fullscreen().is_some(),
                    )
                };
                self.hub.set_maximized_state(key, maximized);
                self.hub.set_fullscreen_state(key, fullscreen);
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                self.windows[index].window.request_redraw();
            }
            WindowEvent::ThemeChanged(_) => self.refresh_preferences(),
            // Preferences changed in the system settings apply when the user comes back.
            WindowEvent::Focused(true) => self.refresh_preferences(),
            // Held buttons will not be released here.
            WindowEvent::Focused(false) => self.windows[index].tree.window_focus_lost(),
            WindowEvent::RedrawRequested => {
                let open = &mut self.windows[index];
                let (scale, size) = (open.scale(), open.logical_size());
                if size.is_empty() {
                    return;
                }
                let mut scene = open.tree.frame(size);
                let background = open.clear_color();
                let drawn = {
                    let mut text = self.text.borrow_mut();
                    if open.inspector.active {
                        open.inspector
                            .paint(&mut scene, &open.tree, &mut text, size);
                    }
                    open.renderer
                        .draw(&scene, &mut text, scale as f32, background)
                };
                open.describe(false);
                match drawn {
                    Ok(skipped) => {
                        for id in skipped {
                            self.report(&Error::Render(RenderError::GpuSurfaceUnavailable(id)));
                        }
                    }
                    Err(error) => self.report(&Error::Render(error)),
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let open = &mut self.windows[index];
                open.cursor = logical_point(position, open.scale());
                open.update_resize_edge();
                if !open.inspector.active {
                    open.tree.pointer_moved(open.cursor);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                let open = &mut self.windows[index];
                open.resize_edge = None;
                open.tree.pointer_left(open.cursor);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let open = &mut self.windows[index];
                let button = mouse_button(button);
                if open.inspector.active {
                    if state == ElementState::Pressed && button == vitral_view::MouseButton::Left {
                        let size = open.logical_size();
                        open.inspector.click(&open.tree, open.cursor, size);
                        open.window.request_redraw();
                    }
                    return;
                }
                // A press on the band along the edges resizes the window instead.
                if state == ElementState::Pressed
                    && button == vitral_view::MouseButton::Left
                    && let Some(direction) = open.resize_edge
                {
                    let _ = open.window.drag_resize_window(direction);
                    return;
                }
                match state {
                    ElementState::Pressed => open.tree.pointer_pressed(open.cursor, button),
                    ElementState::Released => open.tree.pointer_released(open.cursor, button),
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let open = &mut self.windows[index];
                let delta = scroll_delta(delta, open.scale());
                if open.inspector.active {
                    let size = open.logical_size();
                    open.inspector.scroll(&open.tree, size, delta.pixels().y);
                    open.window.request_redraw();
                } else {
                    open.tree.wheel(open.cursor, delta);
                }
            }
            WindowEvent::ModifiersChanged(state) => {
                let open = &mut self.windows[index];
                open.modifiers = modifiers(state.state());
                open.tree.set_modifiers(open.modifiers);
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                let open = &mut self.windows[index];
                let converted = key_event(&event, open.modifiers);
                if self.development.inspector
                    && let vitral_view::Key::Named(key) = converted.key
                {
                    if key == vitral_view::NamedKey::F(12) && converted.modifiers == Modifiers::NONE
                    {
                        if event.state == ElementState::Pressed
                            && !is_synthetic
                            && !converted.repeat
                        {
                            open.inspector.active = !open.inspector.active;
                            open.tree.pointer_cancel();
                            open.window.request_redraw();
                        }
                        return;
                    }
                    if open.inspector.active
                        && event.state == ElementState::Pressed
                        && !is_synthetic
                    {
                        let size = open.logical_size();
                        if open.inspector.key(key, &open.tree, size) {
                            open.window.request_redraw();
                            return;
                        }
                    }
                }
                match event.state {
                    // Keys reported as already held when the window gains focus are not
                    // presses the user made in it.
                    ElementState::Pressed if !is_synthetic => {
                        open.tree.key_down(&converted);
                    }
                    ElementState::Pressed => {}
                    ElementState::Released => {
                        open.tree.key_up(&converted);
                    }
                }
            }
            WindowEvent::Ime(ime) => {
                let open = &self.windows[index];
                match ime {
                    Ime::Preedit(text, cursor) => {
                        let cursor = preedit_cursor(&text, cursor);
                        open.tree.ime_preedit(&text, cursor);
                    }
                    Ime::Commit(text) => open.tree.ime_commit(&text),
                    Ime::Disabled => open.tree.ime_preedit("", None),
                    Ime::Enabled => {}
                }
            }
            WindowEvent::HoveredFile(path) => {
                let open = &mut self.windows[index];
                if !open.hovered_files.contains(&path) {
                    open.hovered_files.push(path);
                }
                open.tree
                    .files_hovered(open.cursor, open.hovered_files.clone());
            }
            WindowEvent::HoveredFileCancelled => {
                let open = &mut self.windows[index];
                open.hovered_files.clear();
                open.tree.files_hover_cancelled();
            }
            WindowEvent::DroppedFile(path) => {
                let open = &mut self.windows[index];
                open.hovered_files.clear();
                open.tree.files_dropped(open.cursor, vec![path]);
            }
            _ => {}
        }
        // Handlers may have changed what the window shows, its input method or its pointer.
        if let Some(open) = self.windows.get_mut(index) {
            open.sync_system_state();
            if open.tree.needs_frame() {
                open.window.request_redraw();
            }
        }
        self.report_tree_errors(index);
    }
}

impl Drop for Runner {
    fn drop(&mut self) {
        // What waits for a dialog goes with the windows that asked.
        self.dialogs.clear();
        // Trees go before the scope that owns the signals they read.
        self.windows.clear();
        self.scope.dispose();
    }
}

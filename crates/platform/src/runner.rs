//! The event loop: opening windows, turning system events into tree events, preferences and
//! redraw scheduling.

use crate::{
    app::{Error, SharedErrorHook, ViewFn},
    clipboard::SystemClipboard,
    input::{key_event, logical_point, modifiers, mouse_button, preedit_cursor, scroll_delta},
    preferences::{self, Watcher},
    window::{OpenWindow, WindowOptions},
};
use accesskit_winit::{Adapter, WindowEvent as AccessibilityEvent};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{Arc, Mutex},
    time::Instant,
};
use vitral_a11y::AccessibilityTree;
use vitral_core::Point;
use vitral_reactive::{Scope, Signal, set_change_hook, set_error_hook, signal};
use vitral_render::Renderer;
use vitral_text::TextSystem;
use vitral_theme::SystemPreferences;
use vitral_view::{CursorIcon, Keymap, Modifiers, ThemeChoice, TreeOptions, ViewTree};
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
    /// The error that stopped the application, returned by [`App::run`](crate::App::run).
    fatal: Option<Error>,
}

impl Runner {
    pub fn new(
        pending: Vec<(WindowOptions, ViewFn)>,
        text: Rc<RefCell<TextSystem>>,
        proxy: EventLoopProxy<UserEvent>,
        error_hook: Option<SharedErrorHook>,
        theme: ThemeChoice,
        keymap: Keymap,
    ) -> Self {
        Self {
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
            fatal: None,
        }
    }

    pub fn into_fatal(self) -> Option<Error> {
        self.fatal.clone()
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
        options: WindowOptions,
        view: ViewFn,
    ) -> Result<(), Error> {
        // The accessibility adapter must exist before the window is first shown.
        let window = event_loop
            .create_window(options.attributes().with_visible(false))
            .map_err(|error| Error::Window(error.to_string()))?;
        let window = Arc::new(window);
        let adapter = Adapter::with_event_loop_proxy(event_loop, &window, self.proxy.clone());
        let size = window.inner_size();
        let (renderer, surface) = Renderer::for_window(window.clone(), size.width, size.height)?;
        let tree_options = TreeOptions {
            text: Some(self.text.clone()),
            clock: None,
            clipboard: Some(self.clipboard.clone()),
            preferences: self.preferences,
            theme: self.theme.clone(),
            keymap: self.keymap.clone(),
            default_keymap: None,
            platform: vitral_view::Platform::current(),
        };
        let tree = self
            .scope
            .run(|| ViewTree::with_options(tree_options, view));
        window.set_visible(true);
        window.request_redraw();
        let mut open = OpenWindow {
            window,
            adapter,
            accessibility: AccessibilityTree::new(options.title),
            renderer,
            surface,
            tree,
            background: options.background,
            cursor: Point::default(),
            modifiers: Modifiers::NONE,
            ime_allowed: true,
            ime_password: false,
            ime_area: None,
            cursor_icon: CursorIcon::Default,
            wake_at: None,
        };
        // Start from a known state: no input method until an editor has focus.
        open.ime_allowed = !open.tree.ime_allowed();
        open.sync_system_state();
        self.windows.push(open);
        self.report_tree_errors(self.windows.len() - 1);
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
        if self.preferences.is_none() {
            self.start_preferences();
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

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Changed => self.request_redraws(),
            UserEvent::PreferencesChanged => self.refresh_preferences(),
            UserEvent::Accessibility(event) => self.accessibility_event(event),
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let mut next: Option<Instant> = None;
        for open in &mut self.windows {
            open.wake_at = open.tree.next_deadline().map(|delay| now + delay);
            if let Some(wake) = open.wake_at {
                next = Some(next.map_or(wake, |next| next.min(wake)));
            }
        }
        event_loop.set_control_flow(match next {
            Some(wake) => ControlFlow::WaitUntil(wake),
            None => ControlFlow::Wait,
        });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(index) = self.windows.iter().position(|open| open.window.id() == id) else {
            return;
        };
        {
            let open = &mut self.windows[index];
            open.adapter.process_event(&open.window, &event);
        }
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
                let scene = open.tree.frame(size);
                let background = open.clear_color();
                open.renderer.draw(
                    &mut open.surface,
                    &scene,
                    &mut self.text.borrow_mut(),
                    scale as f32,
                    background,
                );
                open.describe(false);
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
            WindowEvent::MouseWheel { delta, .. } => {
                let open = &self.windows[index];
                open.tree
                    .wheel(open.cursor, scroll_delta(delta, open.scale()));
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
                let open = &self.windows[index];
                let converted = key_event(&event, open.modifiers);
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
        // Trees go before the scope that owns the signals they read.
        self.windows.clear();
        self.scope.dispose();
    }
}

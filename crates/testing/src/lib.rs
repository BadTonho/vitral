//! Tests for Vitral interfaces without a window.
//!
//! A [`TestHarness`] builds a view, lays it out in a window of a chosen size and lets a test
//! use it as a person would: move the pointer, click, drag, scroll, type, press shortcuts,
//! compose text with an input method, and read back the texts on screen. Time, the clipboard
//! and the system preferences are under the test's control. [`TestHarness::render_image`]
//! draws the frame on a GPU when one is available, to check pixels.
//!
//! Text is measured with an embedded copy of the Inter font, so results are the same on every
//! machine regardless of the fonts installed.
//!
//! ```
//! use vitral_reactive::signal;
//! use vitral_testing::TestHarness;
//! use vitral_view::{column, container, text};
//!
//! let mut ui = TestHarness::new(300.0, 200.0, || {
//!     let count = signal(0);
//!     column((
//!         text(move || format!("Clicks: {}", count.get())),
//!         container("Add").on_click(move |_| count.update(|count| *count += 1)),
//!     ))
//! });
//! ui.click_text("Add");
//! assert!(ui.has_text("Clicks: 1"));
//! ```

use std::{cell::RefCell, rc::Rc, time::Duration};
use vitral_core::{Point, Rect, Size};
use vitral_reactive::{Scope, Signal, signal};
use vitral_render::{Image, RenderError, Renderer, Scene};
use vitral_text::{Selection, TextSystem};
use vitral_theme::SystemPreferences;
use vitral_view::{
    Code, ElementId, Key, KeyEvent, Keymap, ManualClock, MemoryClipboard, Modifiers, MouseButton,
    NamedKey, Platform, Role, ScrollDelta, SemanticAction, SemanticNode, SemanticTree, Services,
    Shortcut, ShortcutKey, TextInfo, ThemeChoice, TreeOptions, View, ViewError, ViewTree,
    WindowCommand, WindowHub, WindowKey, WindowOptions,
};

/// The font used to measure text in tests: Inter 4.1 Regular, under the SIL Open Font License
/// (see `testdata/fonts` in the repository).
pub const TEST_FONT: &[u8] = include_bytes!("../../../testdata/fonts/Inter-Regular.ttf");

/// How a harness sets up its window.
pub struct HarnessOptions {
    /// Whose keyboard conventions the shortcuts follow, such as what `Mod` means. The
    /// platform the test runs on by default.
    pub platform: Platform,
    pub theme: ThemeChoice,
    pub preferences: SystemPreferences,
    /// Window-wide bindings, as an application would give them.
    pub keymap: Keymap,
    /// Values for `use_service`, such as fakes of what platform extensions provide.
    pub services: Services,
}

impl Default for HarnessOptions {
    fn default() -> Self {
        Self {
            platform: Platform::current(),
            theme: ThemeChoice::default(),
            preferences: SystemPreferences::default(),
            keymap: Keymap::new(),
            services: Services::new(),
        }
    }
}

impl HarnessOptions {
    /// Adds a value for `use_service`, such as a fake tray or notifier.
    #[must_use]
    pub fn service<T: 'static>(mut self, value: Rc<T>) -> Self {
        self.services.insert(value);
        self
    }
}

/// A view laid out in a pretend window.
pub struct TestHarness {
    tree: Option<ViewTree>,
    size: Size,
    platform: Platform,
    clock: ManualClock,
    clipboard: MemoryClipboard,
    preferences: Signal<SystemPreferences>,
    modifiers: Modifiers,
    scope: Scope,
    hub: WindowHub,
    window: WindowKey,
}

impl TestHarness {
    /// Builds `view` in a window of `width` by `height` logical pixels.
    pub fn new<V: View>(width: f32, height: f32, view: impl FnOnce() -> V) -> Self {
        Self::with_options(width, height, HarnessOptions::default(), view)
    }

    /// Like [`TestHarness::new`], with a platform, theme, preferences and keymap.
    pub fn with_options<V: View>(
        width: f32,
        height: f32,
        options: HarnessOptions,
        view: impl FnOnce() -> V,
    ) -> Self {
        let hub = WindowHub::new();
        let window = hub.register();
        Self::in_window(width, height, options, hub, window, view)
    }

    /// Opens a window the interface asked for, from a [`WindowCommand::Open`], as another
    /// harness of the same application.
    pub fn open_window<V: View>(
        &self,
        window: WindowKey,
        options: &WindowOptions,
        view: impl FnOnce() -> V,
    ) -> Self {
        Self::in_window(
            options.size.width,
            options.size.height,
            HarnessOptions {
                platform: self.platform,
                preferences: self.preferences.get_untracked(),
                ..HarnessOptions::default()
            },
            self.hub.clone(),
            window,
            view,
        )
    }

    fn in_window<V: View>(
        width: f32,
        height: f32,
        options: HarnessOptions,
        hub: WindowHub,
        window: WindowKey,
        view: impl FnOnce() -> V,
    ) -> Self {
        // Apart from whatever is running, so harnesses may be dropped in any order.
        let scope = Scope::detached();
        let preferences = scope.run(|| signal(options.preferences));
        let clock = ManualClock::new();
        let clipboard = MemoryClipboard::new();
        let tree_options = TreeOptions {
            text: Some(Rc::new(RefCell::new(TextSystem::with_fonts([
                TEST_FONT.to_vec()
            ])))),
            clock: Some(Rc::new(clock.clone())),
            clipboard: Some(Rc::new(clipboard.clone())),
            preferences: Some(preferences),
            theme: options.theme,
            keymap: options.keymap,
            default_keymap: None,
            platform: options.platform,
            window: Some((hub.clone(), window)),
            services: options.services,
        };
        let mut harness = Self {
            tree: Some(scope.run(|| ViewTree::with_options(tree_options, view))),
            size: Size::new(width, height),
            platform: options.platform,
            clock,
            clipboard,
            preferences,
            modifiers: Modifiers::NONE,
            scope,
            hub,
            window,
        };
        harness.layout();
        harness
    }

    /// The live tree, for checks the harness does not cover.
    pub fn tree(&self) -> &ViewTree {
        self.tree
            .as_ref()
            .expect("the tree lives as long as the harness")
    }

    /// Changes the window size and lays the view out again.
    pub fn resize(&mut self, width: f32, height: f32) {
        self.size = Size::new(width, height);
        self.layout();
    }

    fn layout(&mut self) {
        self.tree().layout(self.size);
    }

    /// Lays out what changed and lists what the window would draw.
    pub fn scene(&mut self) -> Scene {
        self.tree().frame(self.size)
    }

    // ---- reading the screen --------------------------------------------------------------

    /// Every visible text with its rectangle, in painting order. Editable text elements show
    /// their content.
    pub fn texts(&mut self) -> Vec<TextInfo> {
        self.layout();
        self.tree().texts()
    }

    /// Whether some element shows exactly `content`.
    pub fn has_text(&mut self, content: &str) -> bool {
        self.texts().iter().any(|info| info.text == content)
    }

    /// The rectangle of the first element showing exactly `content`.
    pub fn find_text(&mut self, content: &str) -> Option<Rect> {
        self.texts()
            .into_iter()
            .find(|info| info.text == content)
            .map(|info| info.rect)
    }

    fn rect_of_text(&mut self, content: &str) -> Rect {
        match self.find_text(content) {
            Some(rect) => rect,
            None => {
                let visible: Vec<String> = self.texts().into_iter().map(|info| info.text).collect();
                panic!("no element shows {content:?}; visible texts: {visible:?}");
            }
        }
    }

    // ---- pointer --------------------------------------------------------------------------

    /// Moves the pointer to `point`, as a mouse would.
    pub fn move_pointer(&mut self, point: Point) {
        self.layout();
        self.tree().pointer_moved(point);
    }

    /// Presses `button` at `point` and keeps it held.
    pub fn pointer_down(&mut self, point: Point, button: MouseButton) {
        self.layout();
        let tree = self.tree();
        tree.pointer_moved(point);
        tree.pointer_pressed(point, button);
        self.layout();
    }

    /// Releases `button` at `point`.
    pub fn pointer_up(&mut self, point: Point, button: MouseButton) {
        self.layout();
        let tree = self.tree();
        tree.pointer_moved(point);
        tree.pointer_released(point, button);
        self.layout();
    }

    /// Presses and releases the left button at `point`.
    pub fn click(&mut self, point: Point) {
        self.layout();
        let tree = self.tree();
        tree.pointer_moved(point);
        tree.pointer_pressed(point, MouseButton::Left);
        tree.pointer_released(point, MouseButton::Left);
    }

    /// Clicks twice in a row at `point`, quickly enough to count as a double click.
    pub fn double_click(&mut self, point: Point) {
        self.click(point);
        self.click(point);
    }

    /// Clicks three times in a row at `point`.
    pub fn triple_click(&mut self, point: Point) {
        self.click(point);
        self.click(point);
        self.click(point);
    }

    /// Presses the left button at `from`, moves to `to` and releases it there.
    pub fn drag(&mut self, from: Point, to: Point) {
        self.layout();
        let tree = self.tree();
        tree.pointer_moved(from);
        tree.pointer_pressed(from, MouseButton::Left);
        let steps = 4;
        for step in 1..=steps {
            let t = step as f32 / steps as f32;
            tree.pointer_moved(Point::new(
                from.x + (to.x - from.x) * t,
                from.y + (to.y - from.y) * t,
            ));
        }
        tree.pointer_released(to, MouseButton::Left);
        self.layout();
    }

    /// Simulates hovering external OS files over `point`.
    pub fn hover_files(&mut self, point: Point, paths: Vec<std::path::PathBuf>) {
        self.layout();
        self.tree().files_hovered(point, paths);
        self.layout();
    }

    /// Simulates dropping external OS files onto `point`.
    pub fn drop_files(&mut self, point: Point, paths: Vec<std::path::PathBuf>) {
        self.layout();
        self.tree().files_dropped(point, paths);
        self.layout();
    }

    /// Simulates cancelling an external OS file drag.
    pub fn cancel_file_hover(&mut self) {
        self.tree().files_hover_cancelled();
        self.layout();
    }

    /// Clicks the center of the first element showing exactly `content`.
    ///
    /// # Panics
    /// If no element shows that text; the message lists the texts that are visible.
    pub fn click_text(&mut self, content: &str) {
        let rect = self.rect_of_text(content);
        self.click(center(rect));
    }

    /// Scrolls the wheel over `point` by `delta`. Returns whether something scrolled.
    pub fn scroll(&mut self, point: Point, delta: ScrollDelta) -> bool {
        self.layout();
        let tree = self.tree();
        tree.pointer_moved(point);
        let scrolled = tree.wheel(point, delta);
        self.layout();
        scrolled
    }

    // ---- keyboard -------------------------------------------------------------------------

    /// Holds `modifiers` for the pointer events that follow, as for Shift+click.
    pub fn hold(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
        self.tree().set_modifiers(modifiers);
    }

    /// Presses and releases a key. Returns whether the interface used the press.
    pub fn key(&mut self, event: KeyEvent) -> bool {
        self.layout();
        let used = self.tree().key_down(&event);
        let release = KeyEvent {
            text: None,
            ..event
        };
        self.tree().key_up(&release);
        self.layout();
        used
    }

    /// Presses the shortcut `shortcut`, such as `"Mod+S"`, `"Shift+Tab"` or `"Ctrl+K Ctrl+C"`,
    /// with the harness's platform conventions. Returns whether its last key was used.
    ///
    /// # Panics
    /// If the shortcut cannot be parsed.
    pub fn press(&mut self, shortcut: &str) -> bool {
        let parsed =
            Shortcut::parse_for(shortcut, self.platform).unwrap_or_else(|error| panic!("{error}"));
        let mut used = false;
        for stroke in parsed.strokes() {
            used = self.key(key_event(&stroke.key, stroke.modifiers));
        }
        used
    }

    /// Types `text` one character at a time, as a keyboard would.
    pub fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            let shift = character.is_uppercase();
            let modifiers = Modifiers {
                shift,
                ..Modifiers::NONE
            };
            let mut event = key_event(&ShortcutKey::Character(character), modifiers);
            event.key = Key::Character(character.to_string());
            event.text = Some(character.to_string());
            self.key(event);
        }
    }

    /// Presses Tab.
    pub fn tab(&mut self) {
        self.press("Tab");
    }

    /// Presses Shift+Tab.
    pub fn shift_tab(&mut self) {
        self.press("Shift+Tab");
    }

    /// Shows `text` being composed by an input method, with its caret at the end.
    pub fn ime_preedit(&mut self, text: &str) {
        self.tree().ime_preedit(text, Some(text.len()..text.len()));
        self.layout();
    }

    /// Ends the composition, inserting `text`.
    pub fn ime_commit(&mut self, text: &str) {
        self.tree().ime_commit(text);
        self.layout();
    }

    // ---- focus and editors ------------------------------------------------------------------

    /// The element with keyboard focus.
    pub fn focused(&self) -> Option<ElementId> {
        self.tree().focused()
    }

    /// The content and selection of the focused editor.
    pub fn focused_editor(&self) -> Option<(String, Selection)> {
        self.focused().and_then(|id| self.tree().editor_state(id))
    }

    /// The text of the focused editor.
    ///
    /// # Panics
    /// If no editor has focus.
    pub fn focused_text(&self) -> String {
        self.focused_editor()
            .map(|(text, _)| text)
            .expect("an editable text element has focus")
    }

    // ---- accessibility --------------------------------------------------------------------------

    /// What assistive technologies see.
    pub fn semantics(&mut self) -> SemanticTree {
        self.layout();
        self.tree().semantics()
    }

    /// Every element with `role`, in order.
    pub fn all_by_role(&mut self, role: Role) -> Vec<SemanticNode> {
        let mut nodes = self.semantics().nodes;
        nodes.retain(|node| node.role == role);
        nodes
    }

    /// The first element with `role` and `name`.
    pub fn find_role(&mut self, role: Role, name: &str) -> Option<SemanticNode> {
        self.all_by_role(role)
            .into_iter()
            .find(|node| node.name == name)
    }

    /// Like [`TestHarness::find_role`].
    ///
    /// # Panics
    /// If there is no such element; the message lists the names with that role.
    pub fn get_by_role(&mut self, role: Role, name: &str) -> SemanticNode {
        match self.find_role(role, name) {
            Some(node) => node,
            None => {
                let names: Vec<String> = self
                    .all_by_role(role)
                    .into_iter()
                    .map(|node| node.name)
                    .collect();
                panic!("no {role:?} is named {name:?}; names with that role: {names:?}");
            }
        }
    }

    /// Clicks the center of the element with `role` and `name`, as a mouse would.
    pub fn click_role(&mut self, role: Role, name: &str) {
        let node = self.get_by_role(role, name);
        self.click(center(node.bounds));
    }

    /// Moves keyboard focus to the element with `role` and `name`.
    ///
    /// # Panics
    /// If it cannot take focus.
    pub fn focus_role(&mut self, role: Role, name: &str) {
        let node = self.get_by_role(role, name);
        assert!(
            self.perform(node.id, SemanticAction::Focus),
            "the {role:?} named {name:?} cannot take focus"
        );
    }

    /// Does what an assistive technology asks of an element.
    pub fn perform(&mut self, id: ElementId, action: SemanticAction) -> bool {
        self.layout();
        let handled = self.tree().perform_semantic_action(id, &action);
        self.layout();
        handled
    }

    /// Checks that everything a user can act on, and every image, has a name for screen
    /// readers.
    ///
    /// # Panics
    /// Listing the elements without one.
    pub fn assert_accessible(&mut self) {
        let unnamed: Vec<String> = self
            .semantics()
            .nodes
            .into_iter()
            .filter(|node| {
                let needs_name = node.role.is_interactive()
                    || matches!(node.role, Role::Image | Role::ProgressIndicator)
                    || node.clickable;
                needs_name && node.name.trim().is_empty()
            })
            .map(|node| format!("{:?} at {:?}", node.role, node.bounds))
            .collect();
        assert!(unnamed.is_empty(), "elements without a name: {unnamed:#?}");
    }

    // ---- windows --------------------------------------------------------------------------------

    /// What the interfaces of the application asked of its windows since the last call:
    /// opening, closing, titles and file dialogs. Nothing happens until the test does it,
    /// with [`TestHarness::open_window`], [`TestHarness::windows`] or by answering a
    /// dialog.
    pub fn take_window_commands(&self) -> Vec<WindowCommand> {
        self.hub.take_commands()
    }

    /// The application's windows, for reporting that one closed.
    pub fn windows(&self) -> &WindowHub {
        &self.hub
    }

    /// The window this harness shows.
    pub fn window_key(&self) -> WindowKey {
        self.window
    }

    /// The user asks to close the window. Returns whether the interface let it; if so it
    /// counts as closed.
    pub fn request_close(&mut self) -> bool {
        let close = self.hub.request_close(self.window);
        if close {
            self.hub.closed(self.window);
        }
        self.layout();
        close
    }

    // ---- surroundings ---------------------------------------------------------------------------

    /// The clipboard the interface copies to and pastes from.
    pub fn clipboard(&self) -> &MemoryClipboard {
        &self.clipboard
    }

    /// Puts `text` on the clipboard, as if the user copied it elsewhere.
    pub fn clipboard_write(&self, text: &str) {
        vitral_view::Clipboard::write_text(&self.clipboard, text)
            .expect("the memory clipboard always works");
    }

    /// The text on the clipboard.
    pub fn clipboard_text(&self) -> String {
        vitral_view::Clipboard::read_text(&self.clipboard)
            .expect("the memory clipboard always works")
            .unwrap_or_default()
    }

    /// Changes the system preferences, as if the user changed them in the system settings.
    pub fn set_preferences(&mut self, preferences: SystemPreferences) {
        self.preferences.set(preferences);
        self.layout();
    }

    /// Changes the window's theme choice.
    pub fn set_theme(&mut self, choice: ThemeChoice) {
        self.tree().theme_choice().set(choice);
        self.layout();
    }

    /// Moves time forward, for double clicks and the caret blink.
    pub fn advance_time(&mut self, by: Duration) {
        self.clock.advance(by);
    }

    /// The problems the tree found, such as shortcuts that could not be parsed.
    pub fn take_errors(&self) -> Vec<ViewError> {
        self.tree().take_errors()
    }

    /// Draws the current frame at `scale` on the theme's surface color and reads the pixels
    /// back. Fails when the machine has no graphics adapter.
    pub fn render_image(&mut self, scale: f32) -> Result<Image, RenderError> {
        static GPU_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = GPU_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let scene = self.scene();
        let mut renderer = Renderer::headless()?;
        let width = (self.size.width * scale).ceil() as u32;
        let height = (self.size.height * scale).ceil() as u32;
        let background = self.tree().theme().colors.surface;
        let text = self.tree().text_system();
        let mut text = text.borrow_mut();
        renderer.render_image(&scene, &mut text, width, height, scale, background)
    }
}

impl Drop for TestHarness {
    fn drop(&mut self) {
        // The tree goes first: its effects read the preferences the scope owns.
        self.tree.take();
        self.scope.dispose();
    }
}

fn center(rect: Rect) -> Point {
    Point::new(
        rect.origin.x + rect.size.width / 2.0,
        rect.origin.y + rect.size.height / 2.0,
    )
}

/// The event a keyboard sends for `key` with `modifiers`.
fn key_event(key: &ShortcutKey, modifiers: Modifiers) -> KeyEvent {
    let (key, code, text) = match key {
        ShortcutKey::Character(character) => {
            let shown = if modifiers.shift {
                character.to_uppercase().to_string()
            } else {
                character.to_string()
            };
            let code = if character.is_ascii_alphabetic() {
                Code::Letter(character.to_ascii_uppercase())
            } else if character.is_ascii_digit() {
                Code::Digit(*character)
            } else {
                match character {
                    '-' => Code::Minus,
                    '=' | '+' => Code::Equal,
                    '[' => Code::BracketLeft,
                    ']' => Code::BracketRight,
                    '\\' => Code::Backslash,
                    ';' => Code::Semicolon,
                    '\'' => Code::Quote,
                    '`' => Code::Backquote,
                    ',' => Code::Comma,
                    '.' => Code::Period,
                    '/' | '?' => Code::Slash,
                    _ => Code::Other(*character as u32),
                }
            };
            let text = Some(shown.clone());
            (Key::Character(shown), code, text)
        }
        ShortcutKey::Named(named) => {
            let text = match named {
                NamedKey::Space => Some(" ".to_owned()),
                NamedKey::Enter => Some("\r".to_owned()),
                NamedKey::Tab => Some("\t".to_owned()),
                _ => None,
            };
            (Key::Named(*named), Code::Named(*named), text)
        }
    };
    KeyEvent {
        key,
        code,
        modifiers,
        repeat: false,
        text,
    }
}

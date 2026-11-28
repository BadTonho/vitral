//! Tests for Vitral interfaces without a window.
//!
//! A [`TestHarness`] builds a view, lays it out in a window of a chosen size and lets a test
//! click, move the pointer and read back the texts on screen, exactly as the platform layer
//! would, but without an event loop or a GPU. [`TestHarness::render_image`] draws the frame on
//! a GPU when one is available, to check pixels.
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

use vitral_core::{Color, Point, Rect, Size};
use vitral_render::{Image, RenderError, Renderer, Scene};
use vitral_text::TextSystem;
use vitral_view::{MouseButton, TextInfo, View, ViewTree};

/// The font used to measure text in tests: Inter 4.1 Regular, under the SIL Open Font License
/// (see `testdata/fonts` in the repository).
pub const TEST_FONT: &[u8] = include_bytes!("../../../testdata/fonts/Inter-Regular.ttf");

/// A view laid out in a pretend window.
pub struct TestHarness {
    tree: ViewTree,
    text: TextSystem,
    size: Size,
}

impl TestHarness {
    /// Builds `view` in a window of `width` by `height` logical pixels.
    pub fn new<V: View>(width: f32, height: f32, view: impl FnOnce() -> V) -> Self {
        let mut harness = Self {
            tree: ViewTree::new(view),
            text: TextSystem::with_fonts([TEST_FONT.to_vec()]),
            size: Size::new(width, height),
        };
        harness.layout();
        harness
    }

    /// The live tree, for checks the harness does not cover.
    pub fn tree(&self) -> &ViewTree {
        &self.tree
    }

    /// Changes the window size and lays the view out again.
    pub fn resize(&mut self, width: f32, height: f32) {
        self.size = Size::new(width, height);
        self.layout();
    }

    fn layout(&mut self) {
        self.tree.layout(self.size, &mut self.text);
    }

    /// Lays out what changed and lists what the window would draw.
    pub fn scene(&mut self) -> Scene {
        self.tree.frame(self.size, &mut self.text)
    }

    /// Every visible text with its rectangle, in painting order.
    pub fn texts(&mut self) -> Vec<TextInfo> {
        self.layout();
        self.tree.texts()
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

    /// Moves the pointer to `point`, as a mouse would.
    pub fn move_pointer(&mut self, point: Point) {
        self.layout();
        self.tree.pointer_moved(point);
    }

    /// Presses and releases the left button at `point`.
    pub fn click(&mut self, point: Point) {
        self.layout();
        self.tree.pointer_moved(point);
        self.tree.pointer_pressed(point, MouseButton::Left);
        self.tree.pointer_released(point, MouseButton::Left);
    }

    /// Clicks the center of the first element showing exactly `content`.
    ///
    /// # Panics
    /// If no element shows that text; the message lists the texts that are visible.
    pub fn click_text(&mut self, content: &str) {
        let Some(rect) = self.find_text(content) else {
            let visible: Vec<String> = self.texts().into_iter().map(|info| info.text).collect();
            panic!("no element shows {content:?}; visible texts: {visible:?}");
        };
        self.click(Point::new(
            rect.origin.x + rect.size.width / 2.0,
            rect.origin.y + rect.size.height / 2.0,
        ));
    }

    /// Draws the current frame at `scale` on a white background and reads the pixels back.
    /// Fails when the machine has no graphics adapter.
    pub fn render_image(&mut self, scale: f32) -> Result<Image, RenderError> {
        let scene = self.scene();
        let mut renderer = Renderer::headless()?;
        let width = (self.size.width * scale).ceil() as u32;
        let height = (self.size.height * scale).ceil() as u32;
        renderer.render_image(&scene, &mut self.text, width, height, scale, Color::WHITE)
    }
}

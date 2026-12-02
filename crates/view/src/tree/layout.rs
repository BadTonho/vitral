//! Layout, and keeping scroll containers and editors in step with it.

use super::{
    animation, editor,
    focus::reveal_rect,
    node::{Inner, NodeKind, Shared, set_later, settle},
    overlay,
};
use crate::{handles::ScrollMetrics, overlay::DismissReason};
use vitral_core::Size;

impl Inner {
    /// Lays out the tree if anything changed, then applies scroll offsets. Returns whether a
    /// layout ran.
    fn compute_layout(&mut self, size: Size) -> bool {
        if !self.needs_layout && self.laid_out_size == Some(size) {
            return false;
        }
        let Some(root) = self.root else { return false };
        let Inner {
            nodes,
            layout,
            text,
            ..
        } = self;
        let mut text = text.borrow_mut();
        layout.compute(root, size, |id, input| {
            let width = input.known_width.or(input.max_width);
            let Some(node) = nodes.get(id) else {
                return Size::default();
            };
            match &node.kind {
                NodeKind::Text { content } => {
                    let measured = text.measure(content, &node.text_style, width);
                    // Rounded up, so the width given back at paint time never wraps sooner.
                    Size::new(measured.width.ceil(), measured.height.ceil())
                }
                NodeKind::Editor(state) => editor::measure(&mut text, state, width),
                NodeKind::Image(state) => {
                    state.measure(input.known_width, input.known_height, input.max_width)
                }
                #[cfg(feature = "svg")]
                NodeKind::Svg(state) => {
                    state.measure(input.known_width, input.known_height, input.max_width)
                }
                _ => Size::default(),
            }
        });
        self.laid_out_size = Some(size);
        self.needs_layout = false;
        self.needs_paint = true;
        true
    }

    /// Applies each scroll container's requested offset, and reports offsets the layout had to
    /// limit and new viewport sizes back to their handles.
    fn sync_scrolling(&mut self) {
        let requests: Vec<_> = self
            .nodes
            .iter()
            .filter_map(|(id, node)| {
                let scroll = node.scroll.as_ref()?;
                Some((id, scroll.handle.offset.get_untracked()))
            })
            .collect();
        if requests.is_empty() {
            return;
        }
        self.layout.set_scroll_offsets(&requests);
        for (id, requested) in requests {
            let applied = self.layout.scroll_offset(id);
            let metrics = ScrollMetrics {
                viewport: self
                    .layout
                    .rect(id)
                    .map(|rect| rect.size)
                    .unwrap_or_default(),
                range: self.layout.scroll_range(id),
            };
            let Some(scroll) = self.nodes.get_mut(id).and_then(|node| node.scroll.as_mut()) else {
                continue;
            };
            let handle = scroll.handle;
            if scroll.metrics != metrics {
                scroll.metrics = metrics;
                self.defer(set_later(handle.metrics, metrics));
            }
            // An offset the content cannot reach is corrected, once the container has a
            // size. Before the first layout nothing is known, so requests made while
            // building are kept until then.
            if applied != requested && metrics.viewport != Size::default() {
                self.defer(set_later(handle.offset, applied));
            }
        }
        self.needs_paint = true;
    }

    /// Reports each canvas element's resolved content size to its reactive signal so its
    /// draw closure runs with the exact size.
    fn sync_canvases(&mut self) {
        let updates: Vec<_> = self
            .nodes
            .iter()
            .filter_map(|(id, node)| {
                let NodeKind::Canvas(state) = &node.kind else {
                    return None;
                };
                let rect = self.layout.rect(id)?;
                let content = rect.inset(node.layout.padding).size;
                (state.size.get_untracked() != content).then_some((state.size, content))
            })
            .collect();
        for (signal, size) in updates {
            self.defer(set_later(signal, size));
        }
    }
}

/// Lays out the tree, then lets everything that depends on the layout catch up: scroll
/// handles, lists that build rows for the visible part, and editors that keep their caret in
/// view. Repeats while that changes the tree, a few times at most.
pub(crate) fn update(tree: &Shared, size: Size) {
    animation::advance(tree);
    for _ in 0..8 {
        {
            let mut inner = tree.borrow_mut();
            let ran = inner.compute_layout(size);
            if ran {
                inner.sync_canvases();
            }
            // Offsets set from outside are brought within range even without a new layout.
            if ran || inner.scroll_dirty {
                inner.scroll_dirty = false;
                inner.sync_scrolling();
            }
        }
        settle(tree);
        let gone = tree.borrow_mut().position_overlays(size);
        for id in gone {
            overlay::dismiss(tree, id, DismissReason::AnchorGone);
        }
        settle(tree);
        reveal_caret(tree);
        reveal_focus(tree);
        settle(tree);
        let again = tree.borrow().needs_layout;
        if !again {
            break;
        }
    }
}

/// Scrolls an element focused as an overlay opened into view, once it has a place.
fn reveal_focus(tree: &Shared) {
    let target = {
        let mut inner = tree.borrow_mut();
        // Placing overlays may ask for another layout first.
        if inner.needs_layout {
            return;
        }
        let Some(id) = inner.reveal_focus.take() else {
            return;
        };
        inner.layout.rect(id).map(|rect| (id, rect))
    };
    if let Some((id, rect)) = target {
        reveal_rect(tree, id, rect);
    }
}

/// Scrolls the caret of an editor that just changed into view.
fn reveal_caret(tree: &Shared) {
    let mut inner = tree.borrow_mut();
    let Some(id) = inner.reveal_caret.take() else {
        return;
    };
    editor::keep_caret_visible(&mut inner, id);
    let caret = editor::caret_rect(&inner, id);
    drop(inner);
    if let Some(caret) = caret {
        reveal_rect(tree, id, caret);
    }
}

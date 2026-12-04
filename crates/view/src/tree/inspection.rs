//! Read-only structural metadata for development tools.

use super::{ElementId, ViewTree};
use crate::Role;
use vitral_core::Rect;
use vitral_layout::Display;

/// A node's layout and state, without its text, values, or accessible name.
#[derive(Clone, Debug, PartialEq)]
pub struct InspectionNode {
    pub id: ElementId,
    pub parent: Option<ElementId>,
    pub depth: usize,
    pub bounds: Rect,
    pub display: Display,
    pub role: Option<Role>,
    pub focused: bool,
    pub disabled: bool,
}

impl ViewTree {
    /// Visible layout nodes in tree order, including open overlays. Uses the most recent layout.
    pub fn inspection(&self) -> Vec<InspectionNode> {
        let inner = self.inner.borrow();
        let mut pending: Vec<_> = inner
            .overlays
            .iter()
            .rev()
            .copied()
            .filter(|id| inner.is_overlay_shown(*id))
            .map(|id| (id, None, 0))
            .chain(inner.root.map(|id| (id, None, 0)))
            .collect();
        let mut result = Vec::new();
        while let Some((id, parent, depth)) = pending.pop() {
            let Some(node) = inner.nodes.get(id) else {
                continue;
            };
            let Some(bounds) = inner.layout.rect(id) else {
                continue;
            };
            if node.hidden || node.layout.display == Display::None {
                continue;
            }
            result.push(InspectionNode {
                id,
                parent,
                depth,
                bounds,
                display: node.layout.display,
                role: (!node.semantics_hidden)
                    .then(|| inner.role_of(id, node))
                    .flatten(),
                focused: inner.focused == Some(id),
                disabled: inner.is_disabled(id),
            });
            pending.extend(
                node.children
                    .iter()
                    .rev()
                    .map(|child| (*child, Some(id), depth + 1)),
            );
        }
        result
    }
}

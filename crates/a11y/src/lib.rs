//! Screen reader support for the Vitral UI framework through
//! [AccessKit](https://accesskit.dev).
//!
//! [`AccessibilityTree`] turns the [`SemanticTree`] of a window into AccessKit updates,
//! sending only what changed, and turns the requests of assistive technologies back into
//! [`SemanticAction`]s. It knows nothing about windows: the platform layer connects it to
//! the system's accessibility interfaces.

mod actions;
mod convert;
mod text;

pub use accesskit;

use accesskit::{
    Action, ActionData, ActionRequest, Affine, Node, NodeId, TreeId, TreeInfo, TreeUpdate,
};
use std::collections::HashMap;
use vitral_view::{ElementId, SemanticAction, SemanticTree};

/// The AccessKit id of an element.
pub fn node_id(element: ElementId) -> NodeId {
    NodeId(element.as_u64())
}

/// What a window has told assistive technologies, to send them only what changes.
#[derive(Default)]
pub struct AccessibilityTree {
    /// The window's title, which names its root.
    title: String,
    sent: HashMap<NodeId, Node>,
    elements: HashMap<NodeId, ElementId>,
    text: text::Runs,
}

impl AccessibilityTree {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// Renames the window; the next update says so.
    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    /// Everything, as assistive technologies need when they start asking. `scale` is the
    /// window's physical pixels per logical pixel.
    pub fn full_update(&mut self, tree: &SemanticTree, scale: f64) -> TreeUpdate {
        self.sent.clear();
        self.update(tree, scale)
    }

    /// What changed since the last update, and where focus is. The first update, and the
    /// one after [`AccessibilityTree::deactivate`], holds everything.
    pub fn update(&mut self, tree: &SemanticTree, scale: f64) -> TreeUpdate {
        let first = self.sent.is_empty();
        let root = tree.root().map_or(NodeId(0), |node| node_id(node.id));
        let focus = tree.focused().map_or(root, |node| node_id(node.id));
        let present: HashMap<NodeId, ElementId> = tree
            .nodes
            .iter()
            .map(|node| (node_id(node.id), node.id))
            .collect();
        let mut nodes = Vec::new();
        let mut sent = HashMap::with_capacity(tree.nodes.len());
        self.text.clear();
        for semantic in &tree.nodes {
            let id = node_id(semantic.id);
            let mut node = convert::node(semantic, &present);
            if id == root {
                node.set_transform(Affine::scale(scale));
                if !self.title.is_empty() {
                    node.set_label(self.title.clone());
                }
            }
            let mut described = vec![(id, node)];
            if let Some(content) = &semantic.text {
                // The lines of editable text become its children, so that screen readers
                // can follow the caret and the selection.
                let (_, input) = &mut described[0];
                let runs = self.text.describe(semantic.id, content, input);
                described.extend(runs);
            }
            for (id, node) in described {
                if self.sent.get(&id) != Some(&node) {
                    nodes.push((id, node.clone()));
                }
                sent.insert(id, node);
            }
        }
        self.sent = sent;
        self.elements = present;
        let elements = &self.elements;
        self.text
            .retain(|element| elements.contains_key(&node_id(element)));
        TreeUpdate {
            nodes,
            tree: first.then(|| TreeInfo::new(root)),
            tree_id: TreeId::ROOT,
            focus,
        }
    }

    /// The element and action a request asks for, if it names an element of the last
    /// update and something Vitral does.
    pub fn translate(&self, request: &ActionRequest) -> Option<(ElementId, SemanticAction)> {
        let element = *self.elements.get(&request.target_node)?;
        let action = match &request.data {
            Some(ActionData::SetTextSelection(selection))
                if request.action == Action::SetTextSelection =>
            {
                SemanticAction::SetTextSelection {
                    anchor: self.text.offset(element, selection.anchor)?,
                    focus: self.text.offset(element, selection.focus)?,
                }
            }
            _ => actions::translate(request)?,
        };
        Some((element, action))
    }

    /// Forgets what was sent, when no assistive technology is listening any more.
    pub fn deactivate(&mut self) {
        self.sent.clear();
        self.elements.clear();
        self.text.clear();
    }
}

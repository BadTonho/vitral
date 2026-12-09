//! Listing the tree for assistive technologies, and doing what they ask.

use super::{
    ElementId, control, editor,
    focus::{reveal_rect, set_focus},
    node::{Inner, Node, NodeKind, Shared, settle},
    pointer,
};
use crate::{
    control::ControlEvent,
    event::Propagation,
    semantics::{Role, SemanticAction, SemanticNode, SemanticTree, TextContent},
};
use vitral_core::Point;

impl Inner {
    /// The role an element has: the one given to it, or else the one its content implies.
    /// `None` for containers that mean nothing by themselves.
    pub(super) fn role_of(&self, id: ElementId, node: &Node) -> Option<Role> {
        // A text field turns into a password field and back with its mask.
        if let Some(role) = node.semantic_role
            && !(node.editor().is_some()
                && matches!(
                    role,
                    Role::TextInput | Role::MultilineTextInput | Role::PasswordInput
                ))
        {
            return Some(role);
        }
        match &node.kind {
            NodeKind::Stroke { .. } => None,
            NodeKind::Image(_) => Some(Role::Image),
            #[cfg(feature = "svg")]
            NodeKind::Svg(_) => Some(Role::Image),
            NodeKind::NativeHost(_) => None,
            NodeKind::Canvas(_) | NodeKind::Surface(_) => {
                node.semantics.label.is_some().then_some(Role::Image)
            }
            NodeKind::Text { .. } => Some(Role::Label),
            NodeKind::Editor(editor) => Some(if editor.buffer.is_masked() {
                Role::PasswordInput
            } else if editor.buffer.is_multiline() {
                Role::MultilineTextInput
            } else {
                Role::TextInput
            }),
            NodeKind::Container if node.scroll.is_some() => Some(Role::ScrollView),
            // What takes clicks or focus, or was given a name, is worth telling about.
            NodeKind::Container => (self.is_clickable(node)
                || node.focus.focusable
                || node.semantics.label.is_some()
                || self.focused == Some(id))
            .then_some(Role::Group),
        }
    }

    fn is_clickable(&self, node: &Node) -> bool {
        node.handlers.click.is_some()
            || node
                .control
                .as_ref()
                .is_some_and(|control| control.is_clickable())
    }

    fn is_shown(&self, id: ElementId) -> bool {
        self.ancestors(id).iter().all(|ancestor| {
            self.nodes
                .get(*ancestor)
                .is_some_and(|node| !node.hidden && !node.semantics_hidden)
        })
    }

    /// The text inside an element, joined with spaces, as it would be read aloud.
    fn content_text(&self, id: ElementId, out: &mut Vec<String>) {
        let Some(node) = self.nodes.get(id) else {
            return;
        };
        if node.hidden || node.semantics_hidden {
            return;
        }
        match &node.kind {
            NodeKind::Text { content } => {
                if !content.is_empty() {
                    out.push(content.clone());
                }
            }
            _ => {
                if let Some(label) = &node.semantics.label {
                    out.push(label.clone());
                    return;
                }
            }
        }
        for &child in &node.children {
            self.content_text(child, out);
        }
    }

    fn name_of(&self, id: ElementId, node: &Node, role: Role) -> String {
        if let Some(label) = &node.semantics.label {
            return label.clone();
        }
        let joined = |id: ElementId| {
            let mut texts = Vec::new();
            self.content_text(id, &mut texts);
            texts.join(" ")
        };
        if let Some(labelled_by) = node.semantics.labelled_by
            && let Some(label) = labelled_by.get_untracked()
        {
            return joined(label);
        }
        match &node.kind {
            NodeKind::Text { content, .. } => content.clone(),
            _ if role.is_named_by_content() || (role == Role::Group && self.is_clickable(node)) => {
                joined(id)
            }
            _ => String::new(),
        }
    }

    /// Adds the semantic nodes of `id` to `out` and their ids to `siblings`. Text that
    /// already names an element around it is left out.
    fn collect_semantics(
        &self,
        id: ElementId,
        disabled: bool,
        named_by_content: bool,
        siblings: &mut Vec<ElementId>,
        out: &mut Vec<SemanticNode>,
    ) {
        let Some(node) = self.nodes.get(id) else {
            return;
        };
        if node.hidden || node.semantics_hidden {
            return;
        }
        let disabled = disabled || node.disabled;
        let role = self
            .role_of(id, node)
            .filter(|role| !(named_by_content && *role == Role::Label));
        let Some(role) = role else {
            for child in self.semantic_children(id, node) {
                self.collect_semantics(child, disabled, named_by_content, siblings, out);
            }
            return;
        };
        siblings.push(id);
        let named_by_content = named_by_content
            || role.is_named_by_content()
            || (role == Role::Group && self.is_clickable(node));
        // A password's characters are never given out, only their count.
        let mut data = node.semantics.clone();
        let text = node
            .editor()
            .map(|editor| {
                let selection = editor.buffer.selection();
                TextContent {
                    text: editor.buffer.shown_text(),
                    anchor: editor.buffer.to_shown(selection.anchor),
                    focus: editor.buffer.to_shown(selection.focus),
                    lines: editor::text_lines(self, id),
                }
            })
            .or_else(|| data.text.take());
        if let Some(editor) = node.editor() {
            data.read_only |= editor.read_only;
            if data.placeholder.is_none() && !editor.placeholder.is_empty() {
                data.placeholder = Some(editor.placeholder.clone());
            }
        }
        let index = out.len();
        out.push(SemanticNode {
            id,
            role,
            name: self.name_of(id, node, role),
            data,
            bounds: self.layout.rect(id).unwrap_or_default(),
            disabled,
            focusable: node.focus.focusable,
            focused: self.focused == Some(id),
            clickable: self.is_clickable(node),
            children: Vec::new(),
            text,
        });
        let mut children = Vec::new();
        for child in self.semantic_children(id, node) {
            self.collect_semantics(child, disabled, named_by_content, &mut children, out);
        }
        out[index].children = children;
    }

    /// An element's children, then what floats from it: assistive technologies find an
    /// overlay where it belongs.
    fn semantic_children(&self, id: ElementId, node: &Node) -> Vec<ElementId> {
        let mut children = node.children.clone();
        children.extend(self.overlays.iter().copied().filter(|overlay| {
            self.nodes
                .get(*overlay)
                .is_some_and(|overlay| overlay.parent == Some(id))
        }));
        children
    }

    pub(super) fn semantic_tree(&self) -> SemanticTree {
        let mut tree = self.list_semantics();
        number_sets(&mut tree);
        tree
    }

    fn list_semantics(&self) -> SemanticTree {
        let mut nodes = Vec::new();
        if let Some(root) = self.root
            && let Some(node) = self.nodes.get(root)
        {
            nodes.push(SemanticNode {
                id: root,
                role: Role::Window,
                name: String::new(),
                data: Default::default(),
                bounds: self.layout.rect(root).unwrap_or_default(),
                disabled: false,
                focusable: false,
                focused: false,
                clickable: false,
                children: Vec::new(),
                text: None,
            });
            let mut children = Vec::new();
            match self.overlays_above_modal() {
                // Only a modal overlay, and what is above it, can be used while it is open.
                Some(above) => {
                    for &overlay in above {
                        let disabled = self.is_disabled(overlay);
                        self.collect_semantics(overlay, disabled, false, &mut children, &mut nodes);
                    }
                    let mut seen = std::collections::HashSet::new();
                    // One nested in another is listed under it only.
                    let nested: Vec<ElementId> = nodes
                        .iter()
                        .flat_map(|node| node.children.iter().copied())
                        .collect();
                    children.retain(|child| !nested.contains(child) && seen.insert(*child));
                    let mut listed = std::collections::HashSet::new();
                    nodes.retain(|node| listed.insert(node.id));
                }
                None => {
                    for &child in &node.children {
                        self.collect_semantics(child, false, false, &mut children, &mut nodes);
                    }
                }
            }
            nodes[0].children = children;
        }
        SemanticTree { nodes }
    }
}

/// Numbers the radio buttons of each radio group and the options of each list, where the
/// application did not.
fn number_sets(tree: &mut SemanticTree) {
    let sets: Vec<Vec<ElementId>> = tree
        .nodes
        .iter()
        .filter_map(|set| {
            let member = match set.role {
                Role::RadioGroup => Role::RadioButton,
                Role::ListBox => Role::ListBoxOption,
                _ => return None,
            };
            // Members may sit inside groups within the set.
            let mut members = Vec::new();
            let mut stack: Vec<ElementId> = set.children.iter().rev().copied().collect();
            while let Some(id) = stack.pop() {
                let Some(node) = tree.get(id) else { continue };
                if node.role == member {
                    members.push(id);
                } else if node.role != set.role {
                    stack.extend(node.children.iter().rev().copied());
                }
            }
            Some(members)
        })
        .collect();
    for members in sets {
        let size = members.len();
        for (index, id) in members.into_iter().enumerate() {
            if let Some(node) = tree.nodes.iter_mut().find(|node| node.id == id) {
                node.data.position_in_set.get_or_insert((index + 1, size));
            }
        }
    }
}

/// Does what an assistive technology asks of an element. Returns false for elements that
/// are gone, hidden or disabled, and for actions the element does not support.
pub(crate) fn perform(tree: &Shared, id: ElementId, action: &SemanticAction) -> bool {
    let (focusable, rect, is_editor) = {
        let inner = tree.borrow();
        let Some(node) = inner.nodes.get(id) else {
            return false;
        };
        if !inner.is_shown(id) || inner.is_closing(id) || inner.is_behind_modal(id) {
            return false;
        }
        // Looking at a disabled element is fine; changing it is not.
        if inner.is_disabled(id) && *action != SemanticAction::ScrollIntoView {
            return false;
        }
        (
            node.focus.focusable,
            inner.layout.rect(id),
            node.editor().is_some(),
        )
    };
    if control::send(tree, id, &ControlEvent::Assistive(action)) == Propagation::Stop {
        return true;
    }
    let handled = match action {
        SemanticAction::Focus if focusable => {
            set_focus(tree, Some(id), true);
            true
        }
        SemanticAction::Blur => {
            if tree.borrow().focused == Some(id) {
                set_focus(tree, None, false);
            }
            true
        }
        SemanticAction::ScrollIntoView => {
            if let Some(rect) = rect {
                reveal_rect(tree, id, rect);
            }
            true
        }
        SemanticAction::SetValue(text) if is_editor => editor::replace_all(tree, id, text),
        SemanticAction::ReplaceSelectedText(text) if is_editor => {
            editor::insert_text(tree, id, text)
        }
        SemanticAction::SetTextSelection { anchor, focus } if is_editor => {
            editor::select(tree, id, *anchor, *focus)
        }
        SemanticAction::Click => {
            let center = rect.map_or(Point::default(), |rect| {
                Point::new(
                    rect.origin.x + rect.size.width / 2.0,
                    rect.origin.y + rect.size.height / 2.0,
                )
            });
            pointer::click(tree, id, center)
        }
        _ => false,
    };
    settle(tree);
    handled
}

//! Turning semantic nodes into AccessKit nodes.

use crate::node_id;
use accesskit::{Action, Invalid, Node, NodeId, Orientation, Rect, Role as AccessRole, Toggled};
use std::collections::HashMap;
use vitral_view::{ElementId, Role, SemanticNode};

fn role(role: Role) -> AccessRole {
    match role {
        Role::Window => AccessRole::Window,
        Role::Group => AccessRole::Group,
        Role::Label => AccessRole::Label,
        Role::Button => AccessRole::Button,
        Role::CheckBox => AccessRole::CheckBox,
        Role::RadioGroup => AccessRole::RadioGroup,
        Role::RadioButton => AccessRole::RadioButton,
        Role::Switch => AccessRole::Switch,
        Role::Slider => AccessRole::Slider,
        Role::TextInput => AccessRole::TextInput,
        Role::MultilineTextInput => AccessRole::MultilineTextInput,
        Role::PasswordInput => AccessRole::PasswordInput,
        Role::SpinButton => AccessRole::SpinButton,
        Role::ComboBox => AccessRole::ComboBox,
        Role::ListBox => AccessRole::ListBox,
        Role::ListBoxOption => AccessRole::ListBoxOption,
        Role::Grid => AccessRole::Grid,
        Role::Row => AccessRole::Row,
        Role::ColumnHeader => AccessRole::ColumnHeader,
        Role::GridCell => AccessRole::GridCell,
        Role::Tree => AccessRole::Tree,
        Role::TreeItem => AccessRole::TreeItem,
        Role::TabList => AccessRole::TabList,
        Role::Tab => AccessRole::Tab,
        Role::TabPanel => AccessRole::TabPanel,
        Role::Splitter => AccessRole::Splitter,
        Role::ProgressIndicator => AccessRole::ProgressIndicator,
        Role::Image => AccessRole::Image,
        Role::Figure => AccessRole::Figure,
        Role::Document => AccessRole::Document,
        Role::ScrollView => AccessRole::ScrollView,
        Role::Menu => AccessRole::Menu,
        Role::MenuItem => AccessRole::MenuItem,
        Role::MenuItemCheckBox => AccessRole::MenuItemCheckBox,
        Role::MenuItemRadio => AccessRole::MenuItemRadio,
        // AccessKit has no separator of its own for menus; a splitter is one.
        Role::Separator => AccessRole::Splitter,
        Role::Dialog => AccessRole::Dialog,
        Role::AlertDialog => AccessRole::AlertDialog,
        Role::Alert => AccessRole::Alert,
        Role::Status => AccessRole::Status,
        // Roles added later are groups until they are mapped here.
        _ => AccessRole::Group,
    }
}

/// The AccessKit node of `semantic`. `present` holds every element of the tree, so a
/// relation never points to one that is not there.
pub(crate) fn node(semantic: &SemanticNode, present: &HashMap<NodeId, ElementId>) -> Node {
    let data = &semantic.data;
    let mut node = Node::new(role(semantic.role));
    let bounds = semantic.bounds;
    node.set_bounds(Rect {
        x0: bounds.origin.x.into(),
        y0: bounds.origin.y.into(),
        x1: bounds.right().into(),
        y1: bounds.bottom().into(),
    });
    // AccessKit reads the text of a label from its value.
    if semantic.role == Role::Label {
        node.set_value(semantic.name.clone());
    } else if !semantic.name.is_empty() {
        node.set_label(semantic.name.clone());
    }
    if let Some(description) = &data.description {
        node.set_description(description.clone());
    }
    if let Some(text) = &semantic.text {
        node.set_value(text.text.clone());
    } else if let Some(value) = &data.value {
        node.set_value(value.clone());
    }
    if let Some(placeholder) = &data.placeholder {
        node.set_placeholder(placeholder.clone());
    }
    if let Some(numeric) = data.numeric {
        if let Some(value) = numeric.value {
            node.set_numeric_value(value);
        }
        if let Some(min) = numeric.min {
            node.set_min_numeric_value(min);
        }
        if let Some(max) = numeric.max {
            node.set_max_numeric_value(max);
        }
        if let Some(step) = numeric.step {
            node.set_numeric_value_step(step);
        }
    }
    if let Some(toggled) = data.toggled {
        node.set_toggled(match toggled {
            vitral_view::Toggled::Off => Toggled::False,
            vitral_view::Toggled::On => Toggled::True,
            vitral_view::Toggled::Mixed => Toggled::Mixed,
        });
    }
    if let Some(selected) = data.selected {
        node.set_selected(selected);
    }
    if let Some(expanded) = data.expanded {
        node.set_expanded(expanded);
    }
    if data.invalid {
        node.set_invalid(Invalid::True);
    }
    if data.read_only {
        node.set_read_only();
    }
    if data.modal {
        node.set_modal();
    }
    if let Some(live) = data.live {
        node.set_live(match live {
            vitral_view::Live::Polite => accesskit::Live::Polite,
            vitral_view::Live::Assertive => accesskit::Live::Assertive,
        });
    }
    if let Some(shortcut) = &data.shortcut {
        node.set_keyboard_shortcut(shortcut.clone());
    }
    if let Some(orientation) = data.orientation {
        node.set_orientation(match orientation {
            vitral_view::Orientation::Horizontal => Orientation::Horizontal,
            vitral_view::Orientation::Vertical => Orientation::Vertical,
        });
    }
    if let Some((position, size)) = data.position_in_set {
        node.set_position_in_set(position);
        node.set_size_of_set(size);
    }
    if let Some((rows, columns)) = data.grid_size {
        node.set_row_count(rows);
        node.set_column_count(columns);
    }
    if let Some((row, column)) = data.grid_position {
        node.set_row_index(row);
        node.set_column_index(column);
    }
    if let Some(level) = data.level {
        // Vitral follows the one-based level used by ARIA. AccessKit expects zero-based.
        node.set_level(level.saturating_sub(1));
    }
    if let Some(ascending) = data.sort_ascending {
        node.set_sort_direction(if ascending {
            accesskit::SortDirection::Ascending
        } else {
            accesskit::SortDirection::Descending
        });
    }
    if let Some(controlled) = data
        .controls
        .and_then(|element| element.get_untracked())
        .map(node_id)
        .filter(|id| present.contains_key(id))
    {
        node.set_controls(vec![controlled]);
    }
    if semantic.disabled {
        node.set_disabled();
    }
    node.set_children(
        semantic
            .children
            .iter()
            .map(|child| node_id(*child))
            .collect::<Vec<_>>(),
    );
    add_actions(&mut node, semantic);
    node
}

fn add_actions(node: &mut Node, semantic: &SemanticNode) {
    if semantic.role == Role::Window {
        return;
    }
    node.add_action(Action::ScrollIntoView);
    if semantic.disabled {
        return;
    }
    if semantic.focusable {
        node.add_action(Action::Focus);
        node.add_action(Action::Blur);
    }
    if semantic.clickable {
        node.add_action(Action::Click);
    }
    let read_only = semantic.data.read_only;
    if semantic.text.is_some() {
        node.add_action(Action::SetTextSelection);
    }
    if semantic.text.is_some() && !read_only {
        node.add_action(Action::SetValue);
        node.add_action(Action::ReplaceSelectedText);
    }
    if matches!(
        semantic.role,
        Role::Slider | Role::SpinButton | Role::Splitter
    ) && !read_only
    {
        node.add_action(Action::Increment);
        node.add_action(Action::Decrement);
        node.add_action(Action::SetValue);
    }
    if semantic.data.expanded.is_some() {
        node.add_action(Action::Expand);
        node.add_action(Action::Collapse);
    }
}

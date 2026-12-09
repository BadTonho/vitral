//! The updates are checked by feeding them to AccessKit's own consumer, which rejects
//! trees with missing or orphaned nodes.

use accesskit::{Action, ActionData, ActionRequest, NodeId, Role, Toggled, TreeId};
use accesskit_consumer::{NodeRef, Tree, TreeChangeHandler};
use vitral_a11y::{AccessibilityTree, node_id};
use vitral_core::Size;
use vitral_reactive::signal;
use vitral_view::{
    Role as ViewRole, SemanticAction, Semantics, Toggled as ViewToggled, View, ViewTree, column,
    container, dynamic, text, text_edit,
};

struct Ignore;

impl TreeChangeHandler for Ignore {
    fn node_added(&mut self, _: &NodeRef) {}
    fn node_updated(&mut self, _: &NodeRef, _: &NodeRef) {}
    fn focus_moved(&mut self, _: Option<&NodeRef>, _: Option<&NodeRef>) {}
    fn node_removed(&mut self, _: &NodeRef) {}
}

const WINDOW: Size = Size {
    width: 300.0,
    height: 200.0,
};

#[test]
fn advanced_roles_and_metadata_reach_accesskit() {
    let tree = build(|| {
        column((
            column((
                text("Name").semantics(
                    Semantics::new(ViewRole::ColumnHeader)
                        .grid_position((0, 0))
                        .sort_ascending(|| Some(false)),
                ),
                text("Sparse row").semantics(
                    Semantics::new(ViewRole::GridCell)
                        .grid_position((250, 0))
                        .selected(true),
                ),
            ))
            .semantics(Semantics::new(ViewRole::Grid).grid_size(|| (10_001, 1))),
            text("Branch").semantics(Semantics::new(ViewRole::TreeItem).level(2).expanded(false)),
            text("Divider")
                .focusable()
                .semantics(Semantics::new(ViewRole::Splitter)),
        ))
    });
    let mut bridge = AccessibilityTree::new("Advanced controls");
    let update = bridge.full_update(&tree.semantics(), 1.0);
    let node = |role| {
        update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == role)
            .unwrap()
            .1
            .clone()
    };
    assert_eq!(node(Role::Grid).row_count(), Some(10_001));
    assert_eq!(node(Role::Grid).column_count(), Some(1));
    assert_eq!(node(Role::GridCell).row_index(), Some(250));
    assert_eq!(node(Role::GridCell).is_selected(), Some(true));
    assert_eq!(
        node(Role::ColumnHeader).sort_direction(),
        Some(accesskit::SortDirection::Descending)
    );
    assert_eq!(node(Role::TreeItem).level(), Some(1));
    assert!(node(Role::TreeItem).supports_action(Action::Expand));
    assert!(node(Role::Splitter).supports_action(Action::Increment));
    Tree::new(update, true);
}

fn build<V: View>(view: impl FnOnce() -> V) -> ViewTree {
    let tree = ViewTree::new(view);
    tree.layout(WINDOW);
    tree
}

#[test]
fn updates_describe_the_interface_and_send_only_changes() {
    let mut handles = None;
    let tree = build(|| {
        let muted = signal(false);
        let extra = signal(false);
        let name = signal("Ada".to_owned());
        handles = Some((muted, extra));
        column((
            text("Settings"),
            container(text("Mute"))
                .focusable()
                .on_click(|_| {})
                .semantics(Semantics::new(ViewRole::Switch).toggled(move || {
                    if muted.get() {
                        ViewToggled::On
                    } else {
                        ViewToggled::Off
                    }
                })),
            text_edit(name).accessible_label("Name"),
            dynamic(move || {
                if extra.get() {
                    text("More")
                } else {
                    container(())
                }
            }),
        ))
    });
    let (muted, extra) = handles.expect("the view ran");
    let mut bridge = AccessibilityTree::new("Window title");
    let update = bridge.full_update(&tree.semantics(), 2.0);
    assert!(update.tree.is_some());
    assert_eq!(update.tree_id, TreeId::ROOT);
    let mut consumer = Tree::new(update, true);
    {
        let root = consumer.state().root();
        assert_eq!(root.role(), Role::Window);
        assert_eq!(root.label().as_deref(), Some("Window title"));
        let roles: Vec<Role> = root.children().map(|child| child.role()).collect();
        assert_eq!(roles, [Role::Label, Role::Switch, Role::TextInput]);
        let label = root.children().next().expect("a label");
        assert_eq!(label.value().as_deref(), Some("Settings"));
        let switch = root.children().nth(1).expect("a switch");
        assert_eq!(switch.label().as_deref(), Some("Mute"));
        assert_eq!(switch.toggled(), Some(Toggled::False));
        // Bounds are given in physical pixels through the root's transform.
        let width = switch.bounding_box().expect("bounds").x1;
        assert_eq!(width, 600.0);
        let field = root.children().nth(2).expect("a field");
        assert_eq!(field.value().as_deref(), Some("Ada"));
    }

    // Nothing changed: nothing is sent but the focus.
    let quiet = bridge.update(&tree.semantics(), 2.0);
    assert!(quiet.nodes.is_empty() && quiet.tree.is_none());
    consumer.update_and_process_changes(quiet, &mut Ignore);

    muted.set(true);
    tree.layout(WINDOW);
    let change = bridge.update(&tree.semantics(), 2.0);
    assert_eq!(change.nodes.len(), 1);
    consumer.update_and_process_changes(change, &mut Ignore);

    extra.set(true);
    tree.layout(WINDOW);
    consumer.update_and_process_changes(bridge.update(&tree.semantics(), 2.0), &mut Ignore);
    assert_eq!(consumer.state().root().children().count(), 4);
    extra.set(false);
    tree.layout(WINDOW);
    consumer.update_and_process_changes(bridge.update(&tree.semantics(), 2.0), &mut Ignore);
    assert_eq!(consumer.state().root().children().count(), 3);

    // Focus is reported, and the window has it when nothing does.
    let switch = tree
        .semantics()
        .nodes
        .into_iter()
        .find(|node| node.role == ViewRole::Switch)
        .expect("a switch");
    tree.set_focus(Some(switch.id));
    let focused = bridge.update(&tree.semantics(), 2.0);
    assert_eq!(focused.focus, node_id(switch.id));
    consumer.update_and_process_changes(focused, &mut Ignore);

    // After the technology goes away, everything is sent again.
    bridge.deactivate();
    assert!(bridge.update(&tree.semantics(), 1.0).tree.is_some());
}

/// The selected text, as the screen reader sees it.
fn selected(consumer: &Tree) -> String {
    let input = consumer
        .state()
        .root()
        .children()
        .next()
        .expect("the input");
    input
        .text_selection()
        .map(|range| range.text())
        .unwrap_or_default()
}

#[test]
fn editable_text_is_described_line_by_line_with_its_selection() {
    let mut handle = None;
    let tree = build(|| {
        let value = signal(String::new());
        handle = Some(value);
        column(text_edit(value).multiline().accessible_label("Notes"))
    });
    let value = handle.expect("the view ran");
    let mut bridge = AccessibilityTree::default();
    let mut consumer = Tree::new(bridge.full_update(&tree.semantics(), 1.0), true);
    // Empty text, wrapped lines, line breaks and long lines are all accepted.
    let long = "word ".repeat(150);
    let samples = [
        String::new(),
        "one\ntwo\n".to_owned(),
        format!("e\u{301} {long}\nlast"),
        "x".repeat(700),
    ];
    for sample in samples {
        value.set(sample.clone());
        tree.layout(WINDOW);
        consumer.update_and_process_changes(bridge.update(&tree.semantics(), 1.0), &mut Ignore);
        let input = consumer
            .state()
            .root()
            .children()
            .next()
            .expect("the input");
        assert!(input.supports_text_ranges());
        assert_eq!(input.document_range().text(), sample);
    }

    value.set("hello wide world".into());
    tree.layout(WINDOW);
    let node = tree
        .semantics()
        .nodes
        .into_iter()
        .find(|node| node.text.is_some())
        .expect("the input");
    tree.perform_semantic_action(
        node.id,
        &SemanticAction::SetTextSelection {
            anchor: 6,
            focus: 10,
        },
    );
    tree.layout(WINDOW);
    let update = bridge.update(&tree.semantics(), 1.0);
    consumer.update_and_process_changes(update, &mut Ignore);
    assert_eq!(selected(&consumer), "wide");

    // A request from the screen reader names a run and a character in it.
    let selection = *consumer
        .state()
        .root()
        .children()
        .next()
        .expect("the input")
        .data()
        .text_selection()
        .expect("a selection");
    let request = ActionRequest {
        action: Action::SetTextSelection,
        target_tree: TreeId::ROOT,
        target_node: node_id(node.id),
        data: Some(ActionData::SetTextSelection(selection)),
    };
    assert_eq!(
        bridge.translate(&request),
        Some((
            node.id,
            SemanticAction::SetTextSelection {
                anchor: 6,
                focus: 10
            }
        ))
    );
}

#[test]
fn requests_become_actions_on_elements_that_exist() {
    let tree = build(|| container(text("Press")).on_click(|_| {}));
    let mut bridge = AccessibilityTree::default();
    bridge.full_update(&tree.semantics(), 1.0);
    let target = tree
        .semantics()
        .nodes
        .into_iter()
        .find(|node| node.clickable)
        .expect("clickable");
    let request = |action, target_node, data| ActionRequest {
        action,
        target_tree: TreeId::ROOT,
        target_node,
        data,
    };
    assert_eq!(
        bridge.translate(&request(Action::Click, node_id(target.id), None)),
        Some((target.id, SemanticAction::Click))
    );
    assert_eq!(
        bridge.translate(&request(
            Action::SetValue,
            node_id(target.id),
            Some(ActionData::NumericValue(2.5))
        )),
        Some((target.id, SemanticAction::SetNumericValue(2.5)))
    );
    // Missing data and unknown nodes are ignored.
    assert_eq!(
        bridge.translate(&request(Action::SetValue, node_id(target.id), None)),
        None
    );
    assert_eq!(
        bridge.translate(&request(Action::Click, NodeId(u64::MAX), None)),
        None
    );
}

#[test]
fn text_drawn_by_the_element_itself_is_described_and_its_requests_reach_its_control() {
    use std::{cell::RefCell, rc::Rc};
    use vitral_core::Rect;
    use vitral_view::{
        Control, ControlCx, ControlEvent, Propagation, TextCharacter, TextContent, TextLine,
    };

    /// A canvas editor: the text it draws, with the caret after "one".
    fn content(selection: (usize, usize)) -> TextContent {
        let lines = ["one\n", "two"];
        let mut start = 0;
        let lines = lines
            .iter()
            .enumerate()
            .map(|(row, line)| {
                let range = start..start + line.len();
                start = range.end;
                TextLine {
                    range,
                    bounds: Rect::new(10.0, 10.0 + row as f32 * 20.0, 200.0, 20.0),
                    characters: line
                        .chars()
                        .enumerate()
                        .map(|(column, character)| TextCharacter {
                            length: character.len_utf8(),
                            x: column as f32 * 8.0,
                            width: 8.0,
                        })
                        .collect(),
                    word_starts: vec![0],
                }
            })
            .collect();
        TextContent {
            text: "one\ntwo".into(),
            anchor: selection.0,
            focus: selection.1,
            lines,
        }
    }

    struct Canvas(Rc<RefCell<Vec<SemanticAction>>>);
    impl Control for Canvas {
        fn event(&self, _cx: &mut ControlCx, event: &ControlEvent) -> Propagation {
            match event {
                ControlEvent::Assistive(action) => {
                    self.0.borrow_mut().push((*action).clone());
                    Propagation::Stop
                }
                _ => Propagation::Continue,
            }
        }
    }

    let requests = Rc::new(RefCell::new(Vec::new()));
    let selection = signal((3, 3));
    let seen = requests.clone();
    let tree = build(move || {
        column(
            container(())
                .size(200.0, 40.0)
                .focusable()
                .semantics(
                    Semantics::new(ViewRole::MultilineTextInput)
                        .label("Editor")
                        .text(move || content(selection.get())),
                )
                .control(Canvas(seen)),
        )
    });
    let mut bridge = AccessibilityTree::default();
    let mut consumer = Tree::new(bridge.full_update(&tree.semantics(), 1.0), true);
    let input = consumer
        .state()
        .root()
        .children()
        .next()
        .expect("the editor");
    assert!(input.supports_text_ranges());
    assert_eq!(input.document_range().text(), "one\ntwo");

    // The selection follows the element's own state.
    selection.set((4, 7));
    tree.layout(WINDOW);
    consumer.update_and_process_changes(bridge.update(&tree.semantics(), 1.0), &mut Ignore);
    assert_eq!(selected(&consumer), "two");

    // A request to select goes to the element, which moves its own caret.
    let node = tree
        .semantics()
        .nodes
        .into_iter()
        .find(|node| node.text.is_some())
        .expect("the editor");
    assert!(tree.perform_semantic_action(
        node.id,
        &SemanticAction::SetTextSelection {
            anchor: 0,
            focus: 3
        },
    ));
    assert!(
        tree.perform_semantic_action(node.id, &SemanticAction::ReplaceSelectedText("ONE".into()),)
    );
    assert_eq!(
        *requests.borrow(),
        [
            SemanticAction::SetTextSelection {
                anchor: 0,
                focus: 3
            },
            SemanticAction::ReplaceSelectedText("ONE".into()),
        ]
    );
}

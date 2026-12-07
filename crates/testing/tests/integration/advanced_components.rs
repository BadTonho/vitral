use vitral_core::Point;
use vitral_reactive::signal;
use vitral_testing::TestHarness;
use vitral_view::{Orientation, Role, SemanticAction, View, column, text, text_edit};
use vitral_widgets::{GridColumn, GridSort, Tab, TreeItem, data_grid, split_pane, tabs, tree_view};

#[test]
fn grid_virtualizes_and_edits_only_on_successful_commit() {
    let order = signal((0..10_000).collect::<Vec<_>>());
    let selection = signal(None);
    let sort = signal(None);
    let name = signal("Mint".to_owned());
    let mut ui = TestHarness::new(320.0, 240.0, move || {
        data_grid(
            "Inventory",
            vec![
                GridColumn::new("Name", 150.0).sortable().editable(),
                GridColumn::new("Code", 200.0),
            ],
            move || order.get(),
            selection,
            move |key, column| match (key, column) {
                (0, 0) => name.get(),
                (key, _) => key.to_string(),
            },
        )
        .sort(sort)
        .on_edit(move |key, column, value| {
            if value.trim().is_empty() {
                return Err("A name is required".to_owned());
            }
            if (*key, column) == (0, 0) {
                name.set(value.to_owned());
            }
            Ok(())
        })
    });
    assert!(ui.all_by_role(Role::GridCell).len() < 40);
    assert_eq!(
        ui.get_by_role(Role::Grid, "Inventory").data.grid_size,
        Some((10_001, 2))
    );
    ui.click_role(Role::ColumnHeader, "Name");
    assert_eq!(
        sort.get(),
        Some(GridSort {
            column: 0,
            ascending: true
        })
    );
    ui.click_role(Role::ColumnHeader, "Name");
    assert_eq!(
        sort.get(),
        Some(GridSort {
            column: 0,
            ascending: false
        })
    );
    let first = ui
        .all_by_role(Role::GridCell)
        .into_iter()
        .find(|cell| cell.data.grid_position == Some((1, 0)))
        .unwrap();
    assert!(!first.bounds.size.is_empty(), "{first:?}");
    ui.click(Point::new(
        first.bounds.origin.x + 6.0,
        first.bounds.origin.y + 6.0,
    ));
    assert_eq!(selection.get(), Some((0, 0)));
    assert!(ui.press("F2"));
    let editor = ui.get_by_role(Role::TextInput, "Name");
    assert!(editor.focused);
    assert!(ui.perform(editor.id, SemanticAction::SetValue(String::new())));
    assert!(ui.press("Enter"));
    assert_eq!(name.get(), "Mint");
    assert!(ui.get_by_role(Role::TextInput, "Name").data.invalid);
    assert!(ui.has_text("A name is required"));
    assert!(ui.press("Escape"));
    assert!(ui.all_by_role(Role::TextInput).is_empty());
    assert_eq!(name.get(), "Mint");
    assert!(ui.press("Enter"));
    let editor = ui.get_by_role(Role::TextInput, "Name");
    assert!(ui.perform(editor.id, SemanticAction::SetValue("Basil".to_owned())));
    assert!(ui.press("Enter"));
    assert_eq!(name.get(), "Basil");
    assert!(ui.all_by_role(Role::TextInput).is_empty());
    assert!(ui.press("Right"));
    assert_eq!(selection.get(), Some((0, 1)));
    assert!(ui.press("Down"));
    assert_eq!(selection.get(), Some((1, 1)));
    assert!(ui.press("Left"));
    assert!(ui.press("Enter"));
    order.update(|keys| {
        keys.remove(1);
    });
    ui.scene();
    assert!(ui.all_by_role(Role::TextInput).is_empty());
}

#[test]
fn tree_supports_keyboard_and_accessibility_expansion() {
    let selected = signal(None);
    let expanded = signal(Vec::new());
    let mut ui = TestHarness::new(300.0, 200.0, move || {
        tree_view(
            "Folders",
            || {
                vec![
                    TreeItem::new(1, "Recipes").children(vec![TreeItem::new(2, "Soup")]),
                    TreeItem::new(3, "Music"),
                ]
            },
            selected,
            expanded,
        )
    });
    assert!(ui.find_role(Role::TreeItem, "Soup").is_none());
    let root = ui.get_by_role(Role::TreeItem, "Recipes");
    assert!(ui.perform(root.id, SemanticAction::Expand));
    assert_eq!(expanded.get(), vec![1]);
    assert_eq!(ui.get_by_role(Role::TreeItem, "Soup").data.level, Some(2));
    ui.tab();
    ui.press("Home");
    ui.press("Right");
    assert_eq!(selected.get(), Some(2));
    ui.press("Left");
    assert_eq!(selected.get(), Some(1));
    ui.press("Left");
    assert!(ui.find_role(Role::TreeItem, "Soup").is_none());
}

#[test]
fn tabs_activate_on_arrows_and_show_only_one_panel() {
    let selected = signal(0);
    let mut ui = TestHarness::new(300.0, 200.0, move || {
        tabs(
            "Workspace",
            selected,
            vec![
                Tab::new("Overview", || text("Summary")),
                Tab::new("Details", || text("Record")),
            ],
        )
    });
    assert!(ui.has_text("Summary"));
    assert!(!ui.has_text("Record"));
    ui.tab();
    assert!(ui.get_by_role(Role::Tab, "Overview").focused);
    assert!(ui.press("Right"));
    assert_eq!(selected.get(), 1);
    assert!(ui.get_by_role(Role::Tab, "Details").focused);
    assert!(!ui.has_text("Summary"));
    assert!(ui.has_text("Record"));
    selected.set(99);
    assert!(ui.has_text("Summary"));
}

#[test]
fn tabs_can_close_and_change_their_headers() {
    use vitral_view::{DragPayload, DragStart, DropEffect};
    let open = signal(vec!["Overview", "Details", "Notes"]);
    let selected = signal(1);
    let dropped = signal(None::<&'static str>);
    let mut ui = TestHarness::new(400.0, 200.0, move || {
        column((
            vitral_view::dynamic(move || {
                tabs(
                    "Workspace",
                    selected,
                    open.get()
                        .into_iter()
                        .map(|name| {
                            Tab::new(name, move || text(format!("{name} panel")))
                                .closable("Close", move || {
                                    open.update(|open| open.retain(|other| *other != name))
                                })
                                // The header can become a drag source.
                                .header(move |header| {
                                    header.on_drag_start(move |_| {
                                        Some(DragStart::new(DragPayload::new(name)))
                                    })
                                })
                        })
                        .collect(),
                )
            }),
            vitral_view::container(text("Drop here"))
                .height(80.0)
                .on_drag_over(|_| DropEffect::Move)
                .on_drop(move |event| {
                    dropped.set(event.payload.downcast_ref::<&'static str>().copied());
                    DropEffect::Move
                }),
        ))
    });
    assert_eq!(ui.all_by_role(Role::Button).len(), 3);
    // The close button closes its own tab and selects nothing new.
    let close_notes = ui.all_by_role(Role::Button)[2].bounds;
    ui.click(Point::new(
        close_notes.origin.x + close_notes.size.width / 2.0,
        close_notes.origin.y + close_notes.size.height / 2.0,
    ));
    assert_eq!(open.get(), vec!["Overview", "Details"]);
    assert_eq!(selected.get(), 1);
    // A tab dragged by its header carries what the change gave it.
    let details = ui.get_by_role(Role::Tab, "Details").bounds;
    let target = ui.find_text("Drop here").unwrap();
    ui.drag(
        Point::new(details.origin.x + 4.0, details.origin.y + 4.0),
        Point::new(target.origin.x + 4.0, target.origin.y + 4.0),
    );
    assert_eq!(dropped.get(), Some("Details"));
    // Delete closes the focused tab.
    ui.focus_role(Role::Tab, "Overview");
    ui.press("Delete");
    assert_eq!(open.get(), vec!["Details"]);
}

#[test]
fn splitter_supports_pointer_keyboard_and_minimums() {
    let ratio = signal(0.5);
    let mut ui = TestHarness::new(308.0, 200.0, move || {
        split_pane(
            "Resize panels",
            Orientation::Horizontal,
            ratio,
            text("Left"),
            text("Right"),
        )
        .minimums(80.0, 100.0)
    });
    ui.focus_role(Role::Splitter, "Resize panels");
    assert!(ui.press("End"));
    assert!((ratio.get() - 2.0 / 3.0).abs() < 0.001);
    let grip = ui.get_by_role(Role::Splitter, "Resize panels").bounds;
    let start = Point::new(grip.origin.x + 4.0, grip.origin.y + grip.size.height / 2.0);
    ui.drag(start, Point::new(12.0, start.y));
    assert!(
        (ratio.get() - 80.0 / 300.0).abs() < 0.001,
        "ratio: {}, grip: {grip:?}",
        ratio.get()
    );
    assert!(ui.press("Right"));
    assert!(ratio.get() > 80.0 / 300.0);
}

#[test]
fn inspection_reports_visible_structure_without_payloads() {
    let ui = TestHarness::new(300.0, 200.0, || {
        column((
            text_edit(signal("private".to_owned())).accessible_label("also private"),
            text("Hidden").hidden(true),
        ))
        .into_element()
    });
    let nodes = ui.tree().inspection();
    let field = nodes
        .iter()
        .find(|node| node.role == Some(Role::TextInput))
        .unwrap();
    assert!(field.parent.is_some());
    assert!(field.bounds.size.width > 0.0);
    assert!(nodes.iter().all(|node| node.role != Some(Role::Label)));
    assert!(!format!("{nodes:?}").contains("private"));
}

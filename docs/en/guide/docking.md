# Docking Panels

The `dock` feature adds `vitral-dock`, re-exported as `vitral::dock`. It arranges panels in groups of tabs inside resizable splits, as editors, IDEs, design tools and trading screens do. People drag tabs to rearrange them, and can move a panel into a window of its own:

```toml
vitral = { version = "0.0.6", features = ["dock"] }
# With `serde`, layouts can be saved and restored:
vitral = { version = "0.0.6", features = ["dock", "serde"] }
```

## The layout

A `DockLayout` is plain data. Docked groups sit in a tree of splits, and other groups float in windows. Panels are named by ids the application chooses, and each id appears once.

```rust
use vitral::dock::{DockLayout, Zone};

let mut layout = DockLayout::new();
let files = layout.add("files", None);
let editor = layout.split(files, Zone::Right, ["main.rs", "lib.rs"]).unwrap();
layout.split(editor, Zone::Bottom, ["terminal"]);
layout.resize(files, 0.25); // the files group takes a quarter of the width
```

| Operation | Does |
| --- | --- |
| `add(panel, group)` | Adds a panel as the shown tab of a group, or of the first group. |
| `split(group, zone, panels)` | Puts panels in a new group beside a group, taking half of its space. |
| `dock(panel, group, zone)` | Moves a panel among a group's tabs (`Zone::Center`) or beside it. |
| `move_to(panel, group, index)` | Moves a panel to a tab position, also within its own group. |
| `float(panel, width, height)` | Moves a panel into a floating group. |
| `dock_floating(group)` | Puts a floating group's panels back as tabs of the first docked group. |
| `close(panel)` | Removes a panel. An empty group goes, and its split gives its space to the other side. |
| `activate(panel)`, `set_active(group, index)` | Shows a tab. |
| `resize(group, fraction)` | Sets the part a group takes of the split it is in. |
| `find`, `group`, `groups`, `panels`, `floating`, `root` | Read the layout. |

## The view

`dock(layout, labels, panel)` shows a layout kept in a signal. `panel` says what each id shows, as a `Panel` with a title and content. The content is built when its tab is shown, and again after the panel moves.

```rust
use vitral::dock::{DockLabels, Panel, dock};

let layout = signal(start);
dock(layout, DockLabels {
    panels: "Panels".into(),
    close: "Close".into(),
    resize: "Resize".into(),
    float: "Open in a new window".into(),
    dock: "Put back".into(),
}, |id| match id {
    "files" => Panel::new("Files", file_list),
    file => {
        let file = file.to_owned();
        Panel::new(file.clone(), move || editor(&file)).closable(true)
    }
})
```

The layout signal changes as people move panels, so the application can follow it, for example to save it when the window closes. Changes to the dividers or to the shown tab do not rebuild any panel; only moving panels does.

## Interaction

- **Dragging a tab** onto a group shows where it would go. Over the outer quarter of a side, a new group splits off on that side; over the middle, the panel joins the group's tabs. Dropping onto a tab puts the panel before it, which also reorders tabs within a group.
- **Dragging a tab out of the window** moves the panel into a floating window. This works where the system keeps sending pointer events while a button is held outside the window: on Windows, macOS and X11.
- **Each tab's context menu** (right click, the Menu key or Shift+F10) has "float" in docked groups and "dock" in floating ones, with the labels' words. It is the keyboard's way to float a panel and put it back.
- **Floating windows** open at the size the layout records, titled with their shown panel. Closing one puts its panels back in the docked area. A floating window has one group, which only takes tabs.
- **Closable panels** have a close button on their tab, and Delete on the focused tab closes them.
- **F6 and Shift+F6** move focus to the shown tab of the next or previous docked group. Inside a group, the tabs follow the usual keys: the arrows, Home and End.
- **Dividers** are splitters: drag them, or focus them and use the arrow keys.

`Dock::floating_windows(false)` keeps panels in the main window: dragging out of it does nothing, the menu has no effect, and floating groups already in the layout are not shown.

## Saving layouts

With the `serde` feature, `DockLayout` and its parts implement `Serialize` and `Deserialize`, in any format the application picks:

```rust
let saved = serde_json::to_string(&layout.get())?;
// Later:
layout.set(serde_json::from_str(&saved)?);
```

A saved layout may name panels the application no longer has. Remove them with `close` before showing it.

## Example

```sh
cargo run -p vitral --example source_browser --features code-view,dock
```

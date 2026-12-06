# Advanced Components

## Editable data grid

Build a grid with `data_grid(label, columns, rows, selection, read_cell)`. The rows callback returns unique, stable keys in the current display order. A `GridColumn` defines the header, width in logical pixels, and whether the column supports sorting or editing. The grid creates only the rows around the viewport. Its selection binding stores a row key and a zero-based column index.

Connect `.sort(binding)` to the state that orders your rows. Selecting a sortable header alternates ascending and descending order. Move between cells with the arrow keys. Select an editable cell and press Enter or F2, or double-click it, to edit. Press Enter to call `.on_edit`, or Escape to discard the draft. Leaving the cell or removing its row also discards the draft. If the callback returns an error, the grid shows the application's message and keeps the editor open.

```sh
cargo run -p vitral --example inventory
```

## Trees, tabs and split panes

- `tree_view` accepts nested `TreeItem` values with stable keys, a single selection binding, and a binding for the expanded keys. Use Right and Left to expand, collapse, or move between parent and child. Up, Down, Home and End move through the visible rows.
- `tabs` displays one panel based on a zero-based selection binding. A `Tab` takes a label and a factory for its panel. Left and Right activate and focus the previous or next tab, with wraparound. Store any state that must persist when switching tabs outside the panel factory. `Tab::closable(label, on_close)` adds a close button, named `label` for assistive technologies, and makes Delete on the tab close it; `on_close` removes the tab from the application's list. `Tab::focus(handle)` gives the tab's header a `FocusHandle`, so the application can move focus to it. `Tab::header(change)` changes the header element as it is built, for example to make it a drag source or give it a context menu; the header already handles clicks and keys, so leave those handlers alone.
- `split_pane` binds the first pane's share of the available space to a number from 0 to 1. Horizontal panes sit side by side. Drag the divider or adjust it with the arrow keys. Home and End move the divider to the limits set by the pane minimums.

These widgets support the default Vitral look and `Look::unstyled()`. Use `with_grid_cell`, `with_tree_item`, `with_tab` and `with_splitter` to customize their skins.

## Inspector and software rendering

Enable the inspector with `App::inspector()`. Press F12 to open it in the current window. Click an element outside the inspector or choose an item in its tree. Use the arrow keys to navigate the tree and Escape to close it. The inspector displays element IDs, layout, geometry and accessibility roles. It omits names, text and values.

With the `software-renderer` feature, the default `RendererPreference::Auto` tries GPU initialization first. If it fails, an opaque window can use CPU rendering. Choose `RendererPreference::Software` to force CPU rendering or `RendererPreference::Gpu` to require GPU. Transparent native windows and embedded `wgpu` surfaces require GPU rendering. The application's error hook receives a notice for each embedded GPU surface omitted in CPU mode.

```sh
cargo run -p vitral --example outline_browser --features software-renderer -- --software
```

# Popovers, Menus, Dialogs and Toasts

These float over the interface, inside the window: a menu near an edge moves or shrinks to fit rather than leaving the window. Each has keyboard support, semantics for screen readers, Vitral's look and an [unstyled form](custom-looks.md). Every text comes from the application.

## Popover

```rust
let open = signal(false);
popover(
    open,
    button("Filter").on_click(move || open.update(|open| *open = !*open)),
    move || switch(only_favorites, "Only favorites"),
)
.accessible_label("Filter")
```

It opens beside the anchor (`.placement(...)`), takes focus, keeps Tab inside and gives focus back. Escape or a press outside closes it.

## Menus

```rust
menu_button("View", move || {
    Menu::new()
        .item(MenuItem::new("Refresh").shortcut("F5").on_select(refresh))
        .item(MenuItem::new("Export").disabled(true))
        .separator()
        .item(MenuItem::checkbox("Grid", grid))
        .item(MenuItem::submenu("Zoom", move || {
            Menu::new()
                .item(MenuItem::radio("100%", zoom, 100))
                .item(MenuItem::radio("200%", zoom, 200))
        }))
})
```

The menu is built each time it opens. A click, Space, Enter or Down opens it; arrows, Home, End and typing move; Right and Left open and leave submenus; Escape closes one menu at a time; Tab or a press outside closes them all. Choosing closes the menu and gives focus back before `on_select` runs. `.shortcut(...)` only shows the keys: bind them with `Element::bind` or a keymap.

`context_menu(content, menu)` opens a menu with the right button, or with the Menu key or Shift+F10 under the element that has focus. For your own elements, `Element::on_context_menu` receives the point.

`menu_popup(open, anchor, menu)` is for menus the application opens itself, such as after finding what is under the pointer in a canvas it draws: set `open` to `true` and the menu shows beside `anchor`, or at `.at_point(...)` in window coordinates. The menu sets `open` back to `false` when it closes, so the application can tell it was dismissed.

## Dialogs

```rust
dialog(confirm, "Delete this photo?", move || {
    column((
        text("This cannot be undone."),
        row((
            button("Cancel").on_click(move || confirm.set(false)),
            button("Delete").emphasis(Emphasis::Danger).on_click(delete),
        )),
    ))
})
.alert()
```

A dialog is modal: while it is open, nothing else in the window takes the pointer or focus, and screen readers are given only the dialog and what is above it. It takes no space, so put it anywhere in the view. Focus goes to the first control (`.initial_focus(...)` chooses another, such as the safe answer), Tab stays inside, and focus goes back when it closes. Content that moves focus into itself as it is built, such as a calendar focusing its selected day, keeps that focus, and focus still goes back to where it was when the overlay closes. Escape closes it (`.close_on_escape(false)` keeps it) and a press outside does not (`.close_on_outside_press(true)` lets it). `.on_dismiss(...)` tells why it closed itself.

Window-wide shortcuts bound with `App::bind` or `App::keymap` still work while a dialog is open.

## Toasts

```rust
let toasts = toaster();
// Anywhere in the view; it takes no space.
toast_host(toasts).corner(Corner::BottomRight)
// Later, from a handler:
toasts.show(
    Toast::new("Photo deleted")
        .duration(Duration::from_secs(8))
        .action("Undo", undo),
);
```

Toasts never take focus and stay above dialogs. They last five seconds unless `.duration` or `.persistent` says otherwise, and time does not pass while the pointer or focus is on one. `.close_button(label)` adds a button to close it. `Info` and `Success` are marked to be announced politely, and `Warning` and `Error` at once. The host shows five at a time (`.max_visible`); the others wait. Something that matters should also be reachable another way, since a toast leaves.

## Your own floating content

`Element::overlay` is the primitive behind all of these. An `Overlay` can be anchored, `.centered()`, `.in_corner(...)` or `.at_point(...)`, `.modal(scrim)` and `.topmost()`. See [controls and overlays](../architecture/controls-and-overlays.md).

Content that only shows something over what is under it, such as a hover card describing the text beneath the pointer, can be made `.pointer_transparent()`: presses, hovering and the wheel pass through it and its children to what is below, as if it were not there.

# Custom Looks

Every component has two layers. Its **behavior** handles state, input, focus and accessibility, and never draws. Its **look** is a *skin*: a function from the component's parts to elements. Changing the look never means rewriting a component.

## Looks

A `Look` holds one skin for each component.

- `Look::vitral()` is the default: Vitral's own look, following the theme.
- `Look::unstyled()` draws nothing but the application's content. Keyboard and screen reader support work the same.

```rust
pub fn menu() -> impl View {
    provide_look(Look::unstyled().with_button(menu_button));
    column((button("Continue"), button("New game")))
}
```

`provide_look` applies to the components built from then on in the running scope; call it at the start of the view function, or inside a `dynamic` closure for that part. A component keeps the look it was built with, so switching looks at run time means building it again, as `dynamic` does. Applications that never use Vitral's look can turn off the `vitral-look` feature of `vitral`; the default is then unstyled.

## Writing a skin

A skin receives the parts of its component, such as `ButtonParts { content, state, emphasis }`, and returns elements. It runs once; what changes goes in closure properties reading the state:

```rust
fn menu_button(parts: ButtonParts) -> Element {
    let state = parts.state;
    row(parts.content)
        .padding(Edges::symmetric(12.0, 24.0))
        .background(move || if state.is_hovered() { lit } else { dim })
        .outline(move || state.is_focus_visible().then(|| ring))
}
```

Remember to show every state: hover, pressed, keyboard focus and disabled. A skin only draws: the component attaches its focus, input and semantics to the element returned. Decorative text, such as a drawn indicator, should be `.semantics_hidden()` so it does not join the component's name.

Some parts ask the skin to tag elements: a slider's skin attaches `parts.track` and `parts.thumb` with `.element_ref(...)`, so dragging maps the pointer to what is drawn.

`.skin(...)` on a builder changes one instance; select also has `.list_skin` and `.option_skin`. Popovers, menus, menu items and separators, dialogs, toasts and the stack of toasts have skins too. A look also decides how those layers appear (`with_layer_motion`) and the color a dialog draws behind it (`with_scrim`); the unstyled look shows them at once, with nothing behind.

## Adjusting Vitral's look

With the `vitral-look` feature, each skin comes from a plain style value built from the theme, such as `ButtonStyle`, `ToggleStyle`, `SliderStyle`, `ProgressStyle`, `FieldStyle`, `SelectStyle`, `PanelStyle`, `MenuStyle`, `DialogStyle`, `ToastStyle`, `ItemStyle`, `TabStyle` or `SplitterStyle`, in `vitral::widgets::vitral_look`. Change the fields you want (including optional properties like `ButtonStyle::shadow`, `FieldStyle::focus_bottom_bar`, `MenuStyle::highlight_text` or `TabStyle::indicator`) and use the matching constructor (`*_with`, including `menu_separator_with`, `toast_stack_with`, `grid_cell_with`, `tree_item_with`, `tab_with` and `splitter_with`):

```rust
let rounder = Look::vitral().with_button(vitral_look::button_with(|theme, emphasis| {
    let mut style = ButtonStyle::from_theme(theme, emphasis);
    style.radius = 999.0;
    style
}));
```

See the `custom_look` example for a game menu built on the unstyled look.

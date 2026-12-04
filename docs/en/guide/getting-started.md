# Getting Started

This guide builds a counter: a label and a button that adds one each time it is clicked.

## Add Vitral

```sh
cargo add vitral
```

Vitral needs Rust 1.89 or newer and runs on Windows, Linux and macOS.

## Open a window

```rust
use vitral::prelude::*;

fn main() -> vitral::Result {
    App::new()
        .window(WindowOptions::new("Counter").size(360.0, 240.0), counter)
        .run()
}
```

`App::window` takes the window options and a **view function**. The function runs once, when the window opens, and returns what the window shows. `run` returns when the last window closes, or an error if the window could not be shown.

## Describe the interface

```rust
fn counter() -> impl View {
    let count = signal(0);
    column((
        text(move || format!("Clicks: {}", count.get())).font_size(22.0),
        container(text("Add").color(Color::WHITE))
            .padding(Edges::symmetric(10.0, 20.0))
            .background(Color::from_hex("#3366ff").unwrap())
            .corner_radius(8.0)
            .on_click(move |_| count.update(|count| *count += 1)),
    ))
    .gap(16.0)
    .grow(1.0)
    .center()
}
```

- `signal(0)` creates the state. It is a `Copy` handle, so the closures below can each capture it.
- `column(( ... ))` stacks its children vertically. `row` places them side by side, and `container` wraps one or more children in a box.
- `text(move || ...)` is a **reactive** text: the closure runs again whenever `count` changes, and only this text is updated.
- `.padding`, `.background`, `.corner_radius` and the other methods style the element. Any of the appearance methods accepts a value or a closure.
- `.on_click` runs when the button is pressed and released over it.
- `.grow(1.0).center()` makes the column fill the window and centers its content.

## Use components

[The basic components](components.md) come with Vitral's look and full keyboard and screen reader support:

```rust
button("Add")
    .emphasis(Emphasis::Primary)
    .on_click(move || count.update(|count| *count += 1))
```

## Make it react to the pointer

Properties given as closures follow signals, so hover effects need no special support:

```rust
let hovered = signal(false);
container(text("Add"))
    .background(move || if hovered.get() { dark_blue } else { blue })
    .on_pointer_enter(move |_| hovered.set(true))
    .on_pointer_leave(move |_| hovered.set(false))
```

## Test it without a window

`vitral-testing` builds the view in a pretend window and drives it like a user:

```rust
let mut ui = TestHarness::new(360.0, 240.0, counter);
ui.click_text("Add");
assert!(ui.has_text("Clicks: 1"));
```

It measures text with an embedded font, so tests give the same results on every machine. `render_image` also draws the frame on a GPU to check pixels when one is available.

## Run the examples

```sh
cargo run -p vitral --example hello
cargo run -p vitral --example counter
cargo run -p vitral --example form
cargo run -p vitral --example notes
cargo run -p vitral --example log_viewer
cargo run -p vitral --example themes
cargo run -p vitral --example gallery
cargo run -p vitral --example preferences
cargo run -p vitral --example order_form
cargo run -p vitral --example dashboard
cargo run -p vitral --example custom_look
cargo run -p vitral --example photo_library --features file-dialogs
```

- `hello` and `counter`: the basics above, in the theme's colors.
- `form`: a sign-up form with fields, Tab order, Enter to send and validation.
- `notes`: a list of notes and a multiline editor, with undo, the clipboard and shortcuts.
- `log_viewer`: 100,000 lines in a virtual list with a filter.
- `themes`: the theme's variants and modes, switched at run time.
- `gallery`: every component and state, switching style and mode.
- `preferences`: a media player's settings.
- `order_form`: a business form with validation and a total.
- `dashboard`: progress bars and charts drawn into images.
- `custom_look`: a game menu with its own look on the unstyled components.
- `photo_library`: a photo library in the Glass variant, with menus, dialogs, toasts, several windows and the file dialog.

## Next

- [Architecture overview](../architecture/overview.md): the crates and what happens in a frame.
- [Reactivity](../architecture/reactivity.md): signals, effects, memos and scopes in detail.
- [Rendering](../architecture/rendering.md): how boxes, shadows and text are drawn.
- [Focus, keyboard and shortcuts](focus-and-keyboard.md), [text editing](text-editing.md), [scrolling and lists](scrolling-and-lists.md) and [theming](theming.md).
- [Advanced components](advanced-components.md): editable grids, trees, tabs, split panes, the inspector and CPU rendering.
- [Roadmap](../roadmap/roadmap.md): completed stages and what comes next.

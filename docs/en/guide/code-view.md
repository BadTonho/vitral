# Code View

The `code-view` feature adds `vitral-code-view`, re-exported as `vitral::code_view`. It provides a read-only view of code, logs or any other monospaced text:

```toml
vitral = { version = "0.0.6", features = ["code-view"] }
# Or, to highlight many languages with full grammars:
vitral = { version = "0.0.6", features = ["syntect"] }
```

```rust
use vitral::code_view::{CodeViewHandle, KeywordHighlighter, code_view};

let handle = CodeViewHandle::new();
code_view(source)
    .highlighter(KeywordHighlighter::new(["fn", "let", "pub"]).line_comment("//"))
    .tab_width(4)
    .handle(handle)
    .accessible_label("main.rs")
```

The text can be a `&str`, a `String`, an `Rc<str>`, a `Signal<String>` or a closure that returns a `String`. With a signal or a closure, the view follows changes, and the selection stays inside the new text.

## Long texts

Only the lines in view are built, so a log of a million lines opens as fast as a short file. Line numbers sit in a gutter. Long lines scroll sideways: there is no line wrap yet. Each character takes one cell, as wide as the font's `0`, and tabs fill up to the next stop. Characters that fonts draw wider, such as many East Asian ones, are not measured, so the text after them on that line drifts.

## Selecting and copying

| Input | Does |
| --- | --- |
| Click, drag | Place the caret, select |
| Double-click / triple-click | Select a word / a line, with its line break |
| Arrows, Home, End, Page Up, Page Down | Move the caret; up and down keep the column |
| Mod+Home / Mod+End | Go to the start / end of the text |
| Shift with any move | Extend the selection |
| Mod+A | Select everything |
| Mod+C | Copy, with the original line breaks |
| Escape | Clear the selection |

`Mod` is Ctrl on Windows and Linux, and Command on macOS. A Shift-click does not extend the selection yet, because pointer events do not carry modifier keys. When copying fails, `on_error` receives the reason.

`CodeViewHandle` lets the application read and set the selection (`selection`, `select`, `selected_text`) and scroll (`scroll_to_line`, `scroll`).

## Highlighting

A `Highlighter` turns the whole text into tokens: byte ranges, each with a `TokenKind`, such as keyword, string, number, comment, function or type. Anything not covered by a token is plain. Colors come from the theme's `data` colors, which keep their contrast in every mode; `token_colors` replaces them.

- **`KeywordHighlighter`** knows keywords, types, constants, line and block comments, quoted strings and numbers. That is enough for configuration files and simple languages.
- **`SyntectHighlighter`** (feature `syntect`) uses the Sublime Text grammars that `syntect` ships, for Rust, Python, C, Go, JavaScript, HTML, JSON, YAML and many more: `SyntectHighlighter::for_extension("rs")` or `for_name("Python")`. `languages()` lists them all.
- **Your own:** any `Fn(&str) -> Vec<Token>` is a highlighter, for example one backed by a language server.

## Decorations

`decorations` marks stretches of text, such as search matches or errors, with the theme's warning color, faded, or a color of their own (`Decoration::color`):

```rust
let query = signal(String::new());
code_view(source).decorations(move || {
    find_all(source, &query.get())
        .map(|(start, end)| Decoration::new(start, end))
        .collect()
})
```

Positions are `TextPos { line, column }`, counted from zero, with columns in characters.

## Accessibility

The view is one focusable `Document`, named by `accessible_label`. Assistive technologies find the lines in view as text inside it; the selection is not exposed to them yet.

## Example

```sh
cargo run -p vitral --example source_browser --features code-view,dock
```

A source browser with code views in [docking panels](docking.md), and a find panel that marks every match.

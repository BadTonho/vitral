# Text Editing

`text_edit` is editable text bound to a signal. It provides the behavior of a text field; frames and labels come from the application or from the [text and number fields](components.md).

```rust
let name = signal(String::new());
text_edit(name)
    .width(240.0)
    .on_submit(|text| println!("submitted {text}"))
```

Typing changes the signal, and setting the signal replaces the text (moving the caret to the end and clearing undo).

## Options

- `.multiline()` accepts line breaks: Enter inserts one and long lines wrap. Without it, Enter calls `.on_submit`, and line breaks in pasted text become spaces.
- `.read_only(prop)` lets the text be selected and copied but not changed.
- `.placeholder(text)` shows a hint while empty; it is never the value.
- `.max_length(n)` limits what the user can enter, counted in characters as seen (graphemes), and `.input_filter(f)` changes what is typed or pasted before it is inserted. Neither limits what the application sets.
- `.password(prop)` shows dots, does not let the text be copied or cut, treats it as one word and asks the system to treat it as a password.
- `.on_change(f)` runs after each change the user makes, once the signal holds the new text.
- Text style methods (`font_size`, `family`, `weight`, `color`, `text_style`) apply to the edited text.

## What it handles

- **Caret and selection** on grapheme boundaries, so accented letters, emoji and combined characters move as one.
- **Keyboard**: movement by character, word, line, page and document, with Shift to select; delete by character, word or to the line's edge; select all; undo and redo; copy, cut and paste. The keys follow each system's conventions (for example Ctrl+Left on Windows and Linux, Option+Left on macOS) and can be rebound, since they are `EditAction`s.
- **Mouse**: a click places the caret, a drag selects, a double click selects a word, a triple click a paragraph, and Shift+click extends the selection.
- **Undo** groups typing into word-sized steps; a paste, a cut or a deletion after moving is its own step.
- **Clipboard** through the system clipboard. Failures are reported through `App::on_error`.
- **Input methods** for languages such as Chinese, Japanese and Korean: the text being composed is shown underlined at the caret, the system's candidate window is placed next to the caret, and the result is inserted as one undo step. While a composition is in progress, keys belong to the input method.
- **Long lines** scroll sideways to keep the caret visible; multiline text grows the element, and an enclosing scroll container follows the caret.

The caret blinks at the theme's `motion.caret_blink` rate, and stays shown when the system asks to reduce motion.

## The engine underneath

`vitral-text` holds the parts that need no window:

- `EditBuffer`: content, selection, movement, deletion, undo with word grouping, and composition. It can be used on its own, for example by a custom editor.
- `TextLayout::hit`, `caret_rect`, `selection_rects`, `offset_above`, `offset_below` and `line_range`: the geometry of shaped text.

## Testing

```rust
let mut ui = TestHarness::new(400.0, 200.0, view);
ui.tab();
ui.type_text("Hello");
ui.press("Mod+A");
ui.press("Mod+C");
assert_eq!(ui.clipboard().contents().as_deref(), Some("Hello"));
ui.ime_preedit("にほ");
ui.ime_commit("日本");
```

`focused_editor` and `focused_text` return the content and selection of the focused editor.

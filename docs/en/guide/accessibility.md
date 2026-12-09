# Accessibility

Vitral tells screen readers about the interface through the system's accessibility interfaces, with [AccessKit](https://accesskit.dev). Components do it on their own; applications provide the names.

## What is described automatically

Text, editable text (with its caret and selection, line by line), scroll containers and every component, with their role, name, state and value. Containers that mean nothing by themselves are left out. Passwords are described only by their length.

## What the application provides

- **Names** for what shows no text of its own: icon buttons, sliders, fields, selects, progress bars and images. Use `.accessible_label(...)` in the user's language, or `.labelled_by(element_ref)` to use a visible label.
- **Descriptions** with `.accessible_description(...)`, such as the reason a field is invalid.
- **Decoration** hidden with `.semantics_hidden()`, or `.decorative()` for images.

```rust
let caption = ElementRef::new();
column((
    text("Email").element_ref(caption),
    text_field(email).labelled_by(caption),
))
```

## Your own components

Describe an element with `.semantics(Semantics::new(Role::...))`, with reactive properties such as `.toggled(...)`, `.value(...)` or `.numeric(...)`. Requests from assistive technology reach the element's `Control` as `ControlEvent::Assistive`; focus, clicks, scrolling into view and editing text are handled by the tree.

An element that draws editable text itself, such as a code editor on a canvas, describes it with `.text(...)`: a `TextContent` with the text, the caret and selection as byte offsets, and each visual line with its bounds and characters. Screen readers then read it line by line like a text field, and their requests to move the selection or change the text (`SetTextSelection`, `ReplaceSelectedText`, `SetValue`) reach the element's `Control`. For a long document, describe the lines on screen.

```rust
let editor = canvas(draw)
    .focusable()
    .semantics(
        Semantics::new(Role::MultilineTextInput)
            .label("main.rs")
            .text(move || visible_text(document.get())),
    )
    .control(EditorRequests);
```

## Checking

- `TestHarness::assert_accessible()` fails when a control or image has no name.
- Use the interface with only the keyboard: Tab, Shift+Tab, Space, Enter, arrows and Escape.
- Try a screen reader: Narrator on Windows (Win+Ctrl+Enter), VoiceOver on macOS (Cmd+F5) or Orca on Linux.

**Status:** on Windows, the tree and actions have been checked through UI Automation, the interface Narrator uses. A check with Narrator found problems, listed as [technical debt](../roadmap/roadmap.md#technical-debt). VoiceOver on macOS and Orca on Linux have not been verified yet.

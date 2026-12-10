# Focus, Keyboard and Shortcuts

Keyboard input goes to the element that has **focus**. This page covers making elements focusable, moving focus, handling keys and binding shortcuts to actions.

## Focus

```rust
let search = FocusHandle::new();
column((
    container(text("Profile")).focusable(),
    text_edit(query).focus(search),
    container(text("Advanced")).focusable().tab_stop(false),
))
```

- `.focusable()` lets an element take focus, by Tab or by a click. Editable text (`text_edit`) is focusable on its own.
- `.focus(handle)` connects an element to a `FocusHandle`. `handle.focus()` and `handle.blur()` move focus from code, for example from a shortcut handler. `handle.is_focused()` and `handle.is_focus_visible()` are reactive, so closure properties can draw a focus ring:

  ```rust
  .border(move || if search.is_focus_visible() { ring } else { plain })
  ```

  `is_focus_visible` is true only when focus came from the keyboard (Tab or `FocusHandle::focus`), as with focus rings in browsers: a click focuses without a ring.
- `.tab_stop(false)` keeps a focusable element out of the Tab order; it still takes focus from clicks and code.
- `.focus_on_click(false)` makes a click on the element, or on anything inside it, leave the focus where it was, as the buttons of a toolbar do: the text being edited keeps receiving the keys. Tab and `FocusHandle::focus` still focus it.
- `.on_focus(...)` and `.on_blur(...)` run when the element gains or loses focus.
- `.disabled(prop)` ignores the pointer, the keyboard and focus for the element and everything inside it. An element that becomes disabled loses focus.
- `.focus_trap()` keeps Tab and Shift+Tab inside the element while focus is in it, which dialogs need.
- `.focus_group()` makes the focusable elements inside one Tab stop, as radio buttons are.
- `.outline(prop)` draws a ring around the element, taking no space, for focus indicators.

Tab and Shift+Tab move through focusable elements in the order they appear in the tree, wrapping around at the ends. Focusing an element with the keyboard scrolls it into view.

Clicking moves focus to the nearest focusable element under the pointer; clicking where nothing is focusable removes focus.

## Styling by state

`Interaction` reports whether an element is hovered, pressed, focused or disabled:

```rust
let state = Interaction::new();
container(text("Save"))
    .focusable()
    .interaction(state)
    .background(move || if state.is_pressed() { dark } else if state.is_hovered() { hover } else { normal })
```

The theme crate's `StateStyle` picks a value for a whole `InteractionState`, in the order disabled, pressed, hovered, focused, normal.

## Keys

Key events start at the focused element and go up to the root. With nothing focused they start at the view's top element.

```rust
.on_key_down(|event: &KeyEvent| {
    if event.key == Key::Named(NamedKey::Escape) {
        close();
        Propagation::Stop
    } else {
        Propagation::Continue
    }
})
```

`KeyEvent` holds the logical `key` (what the key means with the current layout, such as `"a"` or `"é"`), the physical `code` (where it is on the keyboard), the `modifiers`, whether it is a `repeat`, and the `text` it types. Returning `Propagation::Stop` ends the event: the parents, shortcuts and text input do not see it.

`.on_text_input(...)` receives typed text and text committed by an input method, for elements that edit text their own way. `.on_ime_preedit(...)` receives the text an input method is still composing, with its caret, so the element can draw it; an empty text ends the composition. `.ime_area(...)` tells where the element's caret is, relative to the element, so the input method opens its candidate list next to it instead of at the element's corner.

## Actions and shortcuts

An **action** is any type the application defines. Shortcuts trigger actions; elements handle them:

```rust
#[derive(Clone, Copy)]
enum Command { Save, Find }

column(content)
    .bind("Mod+S", Command::Save)
    .bind("Mod+F", Command::Find)
    .on_action(|command: &Command| match command {
        Command::Save => save(),
        Command::Find => search.focus(),
    })
```

- An action travels from the focused element (or, with nothing focused, the element under the pointer, or the view's top element) up to the root. The first element with an `on_action` handler for its type runs it.
- Bindings of elements closer to the focus win over those further up. `App::bind` and `App::keymap` add bindings for every window, searched after the elements' bindings.
- `ViewTree::dispatch(action)` sends an action from code, for example from a menu.

### Writing shortcuts

`Shortcut::parse` reads `Ctrl`, `Alt`, `Shift`, `Meta` (also `Cmd`, `Super`, `Win`) and `Mod`, which is Command on macOS and Control elsewhere, joined with `+`. Keys are a single character or a name such as `Enter`, `Tab`, `Space`, `Backspace`, `Delete`, `Escape`, `Left`, `PageDown`, `Home` or `F1` to `F35`; `Plus` is the `+` key. Keystrokes separated by spaces form a **chord**: `"Mod+K Mod+S"`.

- A key that starts a chord waits for the next key, even when it is also bound on its own. A second key that completes nothing drops the chord and is used up.
- Letters match the character typed, so shortcuts follow the keyboard layout. On layouts that type another script, such as Cyrillic or Greek, they also match the key in the same place on a US keyboard, so `Ctrl+C` still copies.
- Shortcuts that cannot be parsed do not stop the application: the binding is skipped and the problem is reported through `App::on_error` (`ViewTree::take_errors` in tests).

`Shortcut::label(platform, name)` writes a shortcut for menus. The application names the modifiers and keys, so labels can be translated; `LabelPart::mac_symbol` gives the macOS symbols such as `⌘` and `⇧`.

### Vitral's own keys

Tab, the editing keys of text fields, the keys of components and the scrolling keys are actions too: `FocusAction`, `EditAction`, `ControlAction` and `ScrollAction`, bound by `Keymap::platform_defaults` with each system's conventions. An application can bind the same shortcuts to its own actions, which take precedence. One key can trigger several actions in turn: the arrow keys move the caret in a text field, else act on the focused component (such as a slider), else scroll.

### Typing and shortcuts

When an editable text element has focus, a key that types text (without Control or Command; AltGr still types) goes to the text before any shortcut, so single-key shortcuts such as `J` do not get in the way of typing.

## Testing

`TestHarness` presses shortcuts with `press("Mod+S")`, types with `type_text`, moves focus with `tab` and `shift_tab`, and reports the focused element with `focused`. `HarnessOptions::platform` chooses whose conventions `Mod` and the default keys follow.

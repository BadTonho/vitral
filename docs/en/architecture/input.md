# Input

How the tree turns pointer, wheel, keyboard and input method events into handlers, actions and text. The platform layer converts system events and feeds them to the `ViewTree`; the tree knows nothing about windows, which is how `vitral-testing` drives it.

## The tree is never borrowed while application code runs

Handlers are taken out of their element, called, and put back. Signal changes the tree makes itself, such as an editor writing its value or a scroll container reporting its offset, are queued and run once the tree is released. Every public `ViewTree` method ends by running that queue. A handler can therefore change signals whose effects update the tree that called it.

## Pointer

1. The tree finds the element under the pointer and its ancestors, deepest first: the hit chain. Children are tested before their parent, the last drawn first, and only inside a parent that clips. Disabled elements and everything inside them are left out of the chain for presses, clicks and moves; hover still sees them.
2. A press outside an open overlay closes it, and by default goes no further. A press on a scrollbar grabs the thumb or pages, and goes no further.
3. Otherwise focus moves to the nearest focusable element in the chain, or leaves when there is none. With the left button, the elements with an `Interaction` handle are marked pressed, only while the pointer stays over them, and [controls](controls-and-overlays.md) get the press, from the deepest until one uses it.
4. A press on an editor places the caret or selects, by word on a double press and by paragraph on a triple press (presses count as repeated within 500 ms and 4 pixels).
5. The nearest `on_pointer_down` handler runs. On release, `on_pointer_up` runs, and the element pressed with the left button is clicked if the pointer is over it.

Drags of a scrollbar thumb, of a text selection or of a control that captured the pointer follow it until the button is released, wherever it goes.

Releasing the right button asks the nearest element with `on_context_menu` for a menu at the pointer.

The wheel goes to the innermost scroll container under the pointer that can still move in its direction.

## Keyboard

A key press goes through these steps until one uses it:

1. `on_key_down` handlers, from the focused element up to the root (from the view's top element when nothing has focus). `Propagation::Stop` ends the event.
2. Text typed into the focused editor, when the key types printable text without Control or Command.
3. Shortcuts: the key, after any keys of a chord typed before it, is matched against the bindings of the focused element and its ancestors, nearest first, then the application's keymap, then Vitral's defaults. A key that starts a longer chord waits for the next one. A complete match triggers its actions in order until an element handles one; if none does, the key goes on.
4. Text for elements with `on_text_input`, or else the focused element's control.

Releases go to `on_key_up` handlers, then to the focused element's control.

## Actions

An action is a value of any type. It is sent from the focused element, or the element under the pointer when nothing has focus, or the view's top element, up to the root. At each element, in order:

1. an `on_action` handler for the action's type, which handles it;
2. for a `ControlAction`, the element's control;
3. for an `EditAction`, the element's own editing if it is editable text;
4. for a `ScrollAction`, the element's own scrolling if it scrolls along that axis.

A `FocusAction` that nothing handles moves focus to the next or previous Tab stop. A `ControlAction::Cancel` that nothing handles closes the topmost overlay.

## Input methods

The platform tells the input method whether the focused element takes text (`ViewTree::ime_allowed`) and where its caret is (`ViewTree::ime_cursor_area`), so the candidate window appears next to it. Compositions arrive as `ime_preedit` (shown at the caret, not yet part of the content) and `ime_commit` (inserted as one undo step). A click ends a composition without inserting it.

## Time

The tree reads time from a `Clock`, the real one in applications and a `ManualClock` in tests, for double clicks, the caret blink, [animations and timers](animation.md). `ViewTree::next_deadline` tells the platform when to draw again although nothing changed, such as the caret's next blink; the event loop sleeps until then.

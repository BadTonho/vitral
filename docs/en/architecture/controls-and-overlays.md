# Controls and Overlays

The primitives components are built from. They are public, so other crates can build components the same way.

## Controls

A `Control` is behavior attached to an element, in a slot separate from the application's handlers, so neither replaces the other. It is shared and takes `&self`: it may move focus from inside a call and be called again. It receives:

- presses, and with `ControlCx::capture_pointer`, drags wherever the pointer goes, ending with a release or a cancel (window focus lost, element disabled or removed);
- `Click`, before the application's click handler;
- `ControlAction`s (`Press`, `Confirm`, arrows, `PageUp`, `PageDown`, `Home`, `End`, `Open`, `Cancel`, `ContextMenu`), bound by the default keymap and rebindable. A key bound to several things tries editing, then the focused control, then scrolling;
- the pointer coming over it;
- key releases, typed text no shortcut used, focus changes, moves within a focus group and requests from assistive technology.

A control updates its own state before calling application code, which may remove the element. `ElementRef` lets a control find parts of what it drew, such as a slider's thumb.

## Focus groups

`.focus_group()` makes the focusable elements inside one Tab stop: the one with focus, or the `.group_current` one, or the first that can take focus. `ControlCx::focus_in_group` moves among them, skipping disabled and hidden ones.

## Input rules

Only the left button clicks and shows elements pressed; the pressed look follows the pointer in and out of the element. Disabled state reaches the `Interaction` of everything inside a disabled element, and disabled elements do not set the pointer shape.

## Overlays

`Element::overlay` attaches content shown while a signal is true. The overlay's root has the owner as its logical parent, so keys, actions, disabled state and context follow it, but it is laid out under the window and painted and hit tested above everything, in the order overlays opened, without the clips of the owner's ancestors. Pointer events, the wheel and scrolling into view stop at its root.

It is placed next to its anchor (the owner, or `anchor_to`), on the preferred side or the other when that one has more room, shifted to stay in the window and limited to the room there; the limit depends only on the anchor and the window, so placing never oscillates.

It closes on Escape (the topmost), a press outside it and its anchor (consumed by default), Tab (or traps Tab), the window losing focus, and the owner being hidden, disabled or removed or the anchor scrolling out of sight. It takes focus when asked (`initial_focus`, `focus_first`) and gives it back when closed while holding it. Where focus was is recorded before the content is built, so content that focuses one of its own elements as it is built keeps that focus, and closing still returns focus to where it was. Overlays nest; closing one closes those it owns.

Besides beside an anchor, an overlay can be placed in the middle or a corner of the window, or beside a point. Only anchored ones close when their anchor scrolls out of sight. A **modal** overlay draws a scrim over what is under it; while it is open, hit testing, focus, assistive actions and the semantic tree stop at it and what is above it, and the window losing focus does not close it. A **topmost** overlay stays above the others, even those opened later, such as toasts. What a press outside does (`OutsidePress::Consume`, `PassThrough` or `Ignore`), and whether Escape and the window losing focus close it, are options. Escape goes past topmost overlays it does not close, and a modal one that it does not close keeps the key.

## What is built on this

Popovers, menus, dialogs and toasts in `vitral-widgets` use only this public API. A submenu is an overlay of its item, which is why closing a menu closes its submenus; a press outside a submenu passes through to close the menus around it. A context menu is placed at a point and opened by `Element::on_context_menu`, which the right button and the Menu key or Shift+F10 reach. Everything floats inside the window: there are no popup windows.

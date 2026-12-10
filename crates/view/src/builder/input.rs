//! Pointer, keyboard, focus and action handlers.

use super::Element;
use crate::{
    action::{KeyBinding, Keymap},
    control::{Control, ElementRef},
    event::{
        DragEndEvent, DragEvent, DragStart, DropEffect, FileDropEvent, KeyEvent, PointerEvent,
        Propagation, WheelEvent,
    },
    handles::{FocusHandle, Interaction},
    overlay::Overlay,
    prop::{IntoProp, IntoText},
    semantics::{self, Semantics},
    shortcut::IntoShortcut,
};
use std::{any::TypeId, rc::Rc};
use vitral_core::Point;

impl Element {
    // ---- pointer ------------------------------------------------------------------------

    /// Runs when a button is pressed and released over this element. The nearest element with
    /// a click handler, from the one under the pointer up through its ancestors, receives it.
    pub fn on_click(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.click = Some(Box::new(handler));
        self
    }

    pub fn on_pointer_down(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.down = Some(Box::new(handler));
        self
    }

    pub fn on_pointer_up(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.up = Some(Box::new(handler));
        self
    }

    pub fn on_pointer_move(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.moved = Some(Box::new(handler));
        self
    }

    /// Runs when the pointer moves over this element or one of its children.
    pub fn on_pointer_enter(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.enter = Some(Box::new(handler));
        self
    }

    /// Runs when the pointer leaves this element and its children.
    pub fn on_pointer_leave(mut self, handler: impl FnMut(&PointerEvent) + 'static) -> Self {
        self.handlers.leave = Some(Box::new(handler));
        self
    }

    /// Runs when the mouse wheel turns or a touchpad scrolls over this element or one of its
    /// children. Returning [`Propagation::Stop`] consumes the scroll before ancestor wheel
    /// handlers and scroll containers receive it.
    pub fn on_wheel(mut self, handler: impl FnMut(&WheelEvent) -> Propagation + 'static) -> Self {
        self.handlers.wheel = Some(Box::new(handler));
        self
    }

    /// Runs when a context menu is asked for on this element or inside it: with the right
    /// button, at the pointer, or with the keyboard (the Menu key or Shift+F10), under the
    /// element that has focus. The nearest element with a handler receives the point, in
    /// window coordinates.
    pub fn on_context_menu(mut self, handler: impl FnMut(Point) + 'static) -> Self {
        self.input.context_menu = Some(Box::new(handler));
        self
    }

    // ---- drag and drop ------------------------------------------------------------------

    /// Makes this element a drag source. Called once the pointer moves past the drag
    /// threshold while the left button is held; return `Some(DragStart)` to start dragging.
    pub fn on_drag_start(
        mut self,
        handler: impl FnMut(&PointerEvent) -> Option<DragStart> + 'static,
    ) -> Self {
        self.drag.drag_start = Some(Box::new(handler));
        self
    }

    /// Runs on the drag source when a drag finishes or is cancelled.
    pub fn on_drag_end(mut self, handler: impl FnMut(&DragEndEvent) + 'static) -> Self {
        self.drag.drag_end = Some(Box::new(handler));
        self
    }

    /// Runs on a drop target when a dragged payload first enters it.
    pub fn on_drag_enter(mut self, handler: impl FnMut(&DragEvent) + 'static) -> Self {
        self.drag.drag_enter = Some(Box::new(handler));
        self
    }

    /// Runs while a dragged payload moves over this element. Return [`DropEffect::Move`] or
    /// [`DropEffect::Copy`] to accept the payload, or [`DropEffect::None`] to reject it.
    pub fn on_drag_over(mut self, handler: impl FnMut(&DragEvent) -> DropEffect + 'static) -> Self {
        self.drag.drag_over = Some(Box::new(handler));
        self
    }

    /// Runs on a drop target when a dragged payload leaves it without dropping.
    pub fn on_drag_leave(mut self, handler: impl FnMut() + 'static) -> Self {
        self.drag.drag_leave = Some(Box::new(handler));
        self
    }

    /// Runs when a dragged payload is released over this element and was accepted.
    pub fn on_drop(mut self, handler: impl FnMut(&DragEvent) -> DropEffect + 'static) -> Self {
        self.drag.drop = Some(Box::new(handler));
        self
    }

    /// Runs when files from the operating system are hovered over this element. Return
    /// `true` if this element accepts the files.
    pub fn on_file_hover(mut self, handler: impl FnMut(&FileDropEvent) -> bool + 'static) -> Self {
        self.drag.file_hover = Some(Box::new(handler));
        self
    }

    /// Runs when hovered OS files leave this element or the drag is cancelled.
    pub fn on_file_leave(mut self, handler: impl FnMut() + 'static) -> Self {
        self.drag.file_leave = Some(Box::new(handler));
        self
    }

    /// Runs when files from the operating system are dropped onto this element.
    pub fn on_file_drop(mut self, handler: impl FnMut(&FileDropEvent) + 'static) -> Self {
        self.drag.file_drop = Some(Box::new(handler));
        self
    }

    /// Ignores pointer, keyboard and focus while `disabled` is true, for this element and its
    /// children. Disabled elements are skipped by Tab.
    pub fn disabled(mut self, disabled: impl IntoProp<bool>) -> Self {
        self.disabled = Some(disabled.into_prop());
        self
    }

    /// Reports whether the element is hovered, pressed, focused or disabled to `interaction`.
    pub fn interaction(mut self, interaction: Interaction) -> Self {
        self.interaction = Some(interaction);
        self
    }

    // ---- controls -----------------------------------------------------------------------

    /// Attaches the behavior of a component. An element has one control; setting another
    /// replaces it.
    pub fn control(mut self, control: impl Control) -> Self {
        self.control = Some(Rc::new(control));
        self
    }

    /// Lets code find this element through `element_ref`.
    pub fn element_ref(mut self, element_ref: ElementRef) -> Self {
        self.element_ref = Some(element_ref);
        self
    }

    // ---- floating content ---------------------------------------------------------------

    /// Attaches an [`Overlay`](crate::Overlay), content that floats over the interface
    /// while its signal is true. An element has one; setting another replaces it.
    pub fn overlay(mut self, overlay: Overlay) -> Self {
        self.overlay = Some(Box::new(overlay));
        self
    }

    // ---- semantics ------------------------------------------------------------------------

    /// What assistive technologies are told this element is.
    pub fn semantics(mut self, semantics: Semantics) -> Self {
        self.semantic_role = Some(semantics.role);
        self.semantic_properties.extend(semantics.properties);
        self
    }

    /// The name assistive technologies give this element, instead of its text. The
    /// application provides it in the user's language. On components, it names elements
    /// that show no text, such as a button with only an icon.
    pub fn accessible_label(mut self, label: impl IntoText) -> Self {
        self.semantic_properties
            .push(semantics::edit(label.into_text(), |data, text| {
                data.label = semantics::non_empty(text);
            }));
        self
    }

    /// More about the element than its name, read after it.
    pub fn accessible_description(mut self, description: impl IntoText) -> Self {
        self.semantic_properties
            .push(semantics::edit(description.into_text(), |data, text| {
                data.description = semantics::non_empty(text);
            }));
        self
    }

    /// Hides the element and its children from assistive technologies, for decoration that
    /// carries no meaning.
    pub fn semantics_hidden(mut self) -> Self {
        self.semantics_hidden = true;
        self
    }

    /// Lets the pointer through the element and its children to what is under them, for
    /// content that only shows something, such as a tooltip over a text it describes. The
    /// pointer neither hovers nor presses what is inside.
    pub fn pointer_transparent(mut self) -> Self {
        self.pointer_transparent = true;
        self
    }

    // ---- focus --------------------------------------------------------------------------

    /// Makes the focusable elements inside one Tab stop, as the buttons of a radio group
    /// are: Tab goes to the one with focus, or else the current one (see
    /// [`Element::group_current`]), or else the first that can take focus. Controls move
    /// between them with [`ControlCx::focus_in_group`](crate::ControlCx::focus_in_group).
    pub fn focus_group(mut self) -> Self {
        self.focus.group = true;
        self
    }

    /// While `current` is true, makes this the element of its focus group Tab stops at.
    pub fn group_current(mut self, current: impl IntoProp<bool>) -> Self {
        self.group_current = Some(current.into_prop());
        self
    }

    /// Lets the element take keyboard focus, by Tab or by clicking it.
    pub fn focusable(mut self) -> Self {
        self.focus.focusable = true;
        self
    }

    /// Makes the element focusable and connects its focus to `handle`.
    pub fn focus(mut self, handle: FocusHandle) -> Self {
        self.focus.focusable = true;
        self.focus.handle = Some(handle);
        self
    }

    /// Whether Tab stops at this focusable element. When false, it still takes focus from a
    /// click or from [`FocusHandle::focus`].
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.focus.skip_tab = !tab_stop;
        self
    }

    /// Whether a click moves the keyboard focus to this element. When false, a click on the
    /// element or one of its children leaves the focus where it was, as the buttons of a
    /// toolbar do: a text being edited keeps receiving the keys. Tab and
    /// [`FocusHandle::focus`] still focus the element if it is focusable. True by default.
    pub fn focus_on_click(mut self, focus_on_click: bool) -> Self {
        self.focus.keep_on_click = !focus_on_click;
        self
    }

    /// Keeps Tab and Shift+Tab inside this element while focus is in it, cycling from the
    /// last focusable child to the first. Used by dialogs.
    pub fn focus_trap(mut self) -> Self {
        self.focus.trap = true;
        self
    }

    pub fn on_focus(mut self, handler: impl FnMut() + 'static) -> Self {
        self.input.focus = Some(Box::new(handler));
        self
    }

    pub fn on_blur(mut self, handler: impl FnMut() + 'static) -> Self {
        self.input.blur = Some(Box::new(handler));
        self
    }

    // ---- keyboard -----------------------------------------------------------------------

    /// Runs when a key is pressed while this element or one of its children has focus. Key
    /// events go from the focused element up to the root; returning
    /// [`Propagation::Stop`] ends that, and also skips shortcuts and text input.
    pub fn on_key_down(mut self, handler: impl FnMut(&KeyEvent) -> Propagation + 'static) -> Self {
        self.input.key_down = Some(Box::new(handler));
        self
    }

    pub fn on_key_up(mut self, handler: impl FnMut(&KeyEvent) -> Propagation + 'static) -> Self {
        self.input.key_up = Some(Box::new(handler));
        self
    }

    /// Receives the text typed or composed with an input method while this element has
    /// focus, for elements that edit text their own way. Editable text elements handle
    /// their own input.
    pub fn on_text_input(mut self, handler: impl FnMut(&str) + 'static) -> Self {
        self.input.text_input = Some(Box::new(handler));
        self
    }

    /// Receives the text an input method is composing while this element has focus, with
    /// the composition's caret as a byte range in it, for elements that draw their own
    /// text. An empty text ends the composition; the result arrives through
    /// [`Element::on_text_input`].
    pub fn on_ime_preedit(
        mut self,
        handler: impl FnMut(&str, Option<std::ops::Range<usize>>) + 'static,
    ) -> Self {
        self.input.ime_preedit = Some(Box::new(handler));
        self
    }

    /// Where the caret is inside this element, relative to its top-left corner, so input
    /// methods place their candidate list next to it. Without it, or when it returns
    /// `None`, they use the whole element.
    pub fn ime_area(mut self, area: impl Fn() -> Option<vitral_core::Rect> + 'static) -> Self {
        self.input.ime_area = Some(Rc::new(area));
        self
    }

    // ---- actions ------------------------------------------------------------------------

    /// Triggers `action` when `shortcut` is pressed while focus is in this element. Bindings
    /// of elements closer to the focused one win over those further up. A shortcut that
    /// cannot be parsed is reported to the tree's error hook when the element is built.
    ///
    /// ```
    /// use vitral_view::{column, text};
    ///
    /// #[derive(Clone, Copy)]
    /// struct Save;
    ///
    /// let editor = column(text("Untitled"))
    ///     .bind("Mod+S", Save)
    ///     .on_action(|_: &Save| println!("saving"));
    /// ```
    pub fn bind<A: 'static>(mut self, shortcut: impl IntoShortcut, action: A) -> Self {
        match shortcut.into_shortcut() {
            Ok(shortcut) => self.bindings.push(KeyBinding::new(shortcut, action)),
            Err(error) => self.binding_errors.push(error),
        }
        self
    }

    /// Adds every binding of `keymap`, as [`Element::bind`] does.
    pub fn keymap(mut self, keymap: Keymap) -> Self {
        self.bindings.extend(keymap.bindings);
        self.binding_errors.extend(keymap.errors);
        self
    }

    /// Runs `handler` for actions of type `A` that reach this element: triggered by a
    /// shortcut while focus is in it, or dispatched with
    /// [`ViewTree::dispatch`](crate::ViewTree::dispatch). The action stops here.
    pub fn on_action<A: 'static>(mut self, mut handler: impl FnMut(&A) + 'static) -> Self {
        self.input.actions.push((
            TypeId::of::<A>(),
            Box::new(move |action| {
                if let Some(action) = action.downcast_ref::<A>() {
                    handler(action);
                }
            }),
        ));
        self
    }
}

//! Conversions from `winit` input and geometry to Vitral types.

use vitral_core::{Color, Point, Size};
use vitral_view::{Code, CursorIcon, Key, KeyEvent, Modifiers, MouseButton, NamedKey, ScrollDelta};
use winit::{
    dpi::{PhysicalPosition, PhysicalSize},
    event::MouseScrollDelta,
    keyboard::{self, KeyCode, ModifiersState, PhysicalKey},
    window::CursorIcon as WinitCursor,
};

pub(crate) fn mouse_button(button: winit::event::MouseButton) -> MouseButton {
    match button {
        winit::event::MouseButton::Left => MouseButton::Left,
        winit::event::MouseButton::Right => MouseButton::Right,
        winit::event::MouseButton::Middle => MouseButton::Middle,
        winit::event::MouseButton::Back => MouseButton::Back,
        winit::event::MouseButton::Forward => MouseButton::Forward,
        winit::event::MouseButton::Other(code) => MouseButton::Other(code),
    }
}

/// A position in physical pixels, as logical pixels.
pub(crate) fn logical_point(position: PhysicalPosition<f64>, scale: f64) -> Point {
    let scale = valid_scale(scale);
    Point::new((position.x / scale) as f32, (position.y / scale) as f32)
}

/// A window size in physical pixels, as logical pixels.
pub(crate) fn logical_size(size: PhysicalSize<u32>, scale: f64) -> Size {
    let scale = valid_scale(scale);
    Size::new(
        (f64::from(size.width) / scale) as f32,
        (f64::from(size.height) / scale) as f32,
    )
}

/// A scale factor that is safe to divide by.
pub(crate) fn valid_scale(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// Opaque colors make an opaque window; the clear color keeps its alpha otherwise.
pub(crate) fn is_opaque(color: Color) -> bool {
    color.a >= 1.0
}

pub(crate) fn modifiers(state: ModifiersState) -> Modifiers {
    Modifiers {
        shift: state.shift_key(),
        control: state.control_key(),
        alt: state.alt_key(),
        meta: state.super_key(),
    }
}

/// A wheel or touchpad movement. `winit` reports how far the content should move, the
/// opposite of Vitral's "how far to scroll".
pub(crate) fn scroll_delta(delta: MouseScrollDelta, scale: f64) -> ScrollDelta {
    match delta {
        MouseScrollDelta::LineDelta(x, y) => ScrollDelta::Lines { x: -x, y: -y },
        MouseScrollDelta::PixelDelta(position) => {
            let logical = logical_point(position, scale);
            ScrollDelta::Pixels {
                x: -logical.x,
                y: -logical.y,
            }
        }
    }
}

fn named_key(key: keyboard::NamedKey) -> Option<NamedKey> {
    use keyboard::NamedKey as W;
    Some(match key {
        W::Enter => NamedKey::Enter,
        W::Tab => NamedKey::Tab,
        W::Space => NamedKey::Space,
        W::Backspace => NamedKey::Backspace,
        W::Delete => NamedKey::Delete,
        W::Escape => NamedKey::Escape,
        W::Insert => NamedKey::Insert,
        W::ArrowLeft => NamedKey::ArrowLeft,
        W::ArrowRight => NamedKey::ArrowRight,
        W::ArrowUp => NamedKey::ArrowUp,
        W::ArrowDown => NamedKey::ArrowDown,
        W::Home => NamedKey::Home,
        W::End => NamedKey::End,
        W::PageUp => NamedKey::PageUp,
        W::PageDown => NamedKey::PageDown,
        W::Shift => NamedKey::Shift,
        W::Control => NamedKey::Control,
        W::Alt | W::AltGraph => NamedKey::Alt,
        W::Super | W::Meta => NamedKey::Meta,
        W::CapsLock => NamedKey::CapsLock,
        W::NumLock => NamedKey::NumLock,
        W::ScrollLock => NamedKey::ScrollLock,
        W::ContextMenu => NamedKey::ContextMenu,
        W::PrintScreen => NamedKey::PrintScreen,
        W::Pause => NamedKey::Pause,
        W::F1 => NamedKey::F(1),
        W::F2 => NamedKey::F(2),
        W::F3 => NamedKey::F(3),
        W::F4 => NamedKey::F(4),
        W::F5 => NamedKey::F(5),
        W::F6 => NamedKey::F(6),
        W::F7 => NamedKey::F(7),
        W::F8 => NamedKey::F(8),
        W::F9 => NamedKey::F(9),
        W::F10 => NamedKey::F(10),
        W::F11 => NamedKey::F(11),
        W::F12 => NamedKey::F(12),
        W::F13 => NamedKey::F(13),
        W::F14 => NamedKey::F(14),
        W::F15 => NamedKey::F(15),
        W::F16 => NamedKey::F(16),
        W::F17 => NamedKey::F(17),
        W::F18 => NamedKey::F(18),
        W::F19 => NamedKey::F(19),
        W::F20 => NamedKey::F(20),
        W::F21 => NamedKey::F(21),
        W::F22 => NamedKey::F(22),
        W::F23 => NamedKey::F(23),
        W::F24 => NamedKey::F(24),
        _ => return None,
    })
}

pub(crate) fn key(key: &keyboard::Key) -> Key {
    match key {
        keyboard::Key::Character(text) => Key::Character(text.to_string()),
        keyboard::Key::Named(named) => named_key(*named).map_or(Key::Unidentified, Key::Named),
        keyboard::Key::Dead(_) | keyboard::Key::Unidentified(_) => Key::Unidentified,
    }
}

pub(crate) fn code(key: PhysicalKey) -> Code {
    let PhysicalKey::Code(code) = key else {
        return Code::Other(0);
    };
    use KeyCode as K;
    let letter = |letter: char| Code::Letter(letter);
    let digit = |digit: char| Code::Digit(digit);
    match code {
        K::KeyA => letter('A'),
        K::KeyB => letter('B'),
        K::KeyC => letter('C'),
        K::KeyD => letter('D'),
        K::KeyE => letter('E'),
        K::KeyF => letter('F'),
        K::KeyG => letter('G'),
        K::KeyH => letter('H'),
        K::KeyI => letter('I'),
        K::KeyJ => letter('J'),
        K::KeyK => letter('K'),
        K::KeyL => letter('L'),
        K::KeyM => letter('M'),
        K::KeyN => letter('N'),
        K::KeyO => letter('O'),
        K::KeyP => letter('P'),
        K::KeyQ => letter('Q'),
        K::KeyR => letter('R'),
        K::KeyS => letter('S'),
        K::KeyT => letter('T'),
        K::KeyU => letter('U'),
        K::KeyV => letter('V'),
        K::KeyW => letter('W'),
        K::KeyX => letter('X'),
        K::KeyY => letter('Y'),
        K::KeyZ => letter('Z'),
        K::Digit0 => digit('0'),
        K::Digit1 => digit('1'),
        K::Digit2 => digit('2'),
        K::Digit3 => digit('3'),
        K::Digit4 => digit('4'),
        K::Digit5 => digit('5'),
        K::Digit6 => digit('6'),
        K::Digit7 => digit('7'),
        K::Digit8 => digit('8'),
        K::Digit9 => digit('9'),
        K::Minus => Code::Minus,
        K::Equal => Code::Equal,
        K::BracketLeft => Code::BracketLeft,
        K::BracketRight => Code::BracketRight,
        K::Backslash => Code::Backslash,
        K::Semicolon => Code::Semicolon,
        K::Quote => Code::Quote,
        K::Backquote => Code::Backquote,
        K::Comma => Code::Comma,
        K::Period => Code::Period,
        K::Slash => Code::Slash,
        K::Enter | K::NumpadEnter => Code::Named(NamedKey::Enter),
        K::Tab => Code::Named(NamedKey::Tab),
        K::Space => Code::Named(NamedKey::Space),
        K::Backspace => Code::Named(NamedKey::Backspace),
        K::Delete => Code::Named(NamedKey::Delete),
        K::Escape => Code::Named(NamedKey::Escape),
        K::Insert => Code::Named(NamedKey::Insert),
        K::ArrowLeft => Code::Named(NamedKey::ArrowLeft),
        K::ArrowRight => Code::Named(NamedKey::ArrowRight),
        K::ArrowUp => Code::Named(NamedKey::ArrowUp),
        K::ArrowDown => Code::Named(NamedKey::ArrowDown),
        K::Home => Code::Named(NamedKey::Home),
        K::End => Code::Named(NamedKey::End),
        K::PageUp => Code::Named(NamedKey::PageUp),
        K::PageDown => Code::Named(NamedKey::PageDown),
        K::ShiftLeft | K::ShiftRight => Code::Named(NamedKey::Shift),
        K::ControlLeft | K::ControlRight => Code::Named(NamedKey::Control),
        K::AltLeft | K::AltRight => Code::Named(NamedKey::Alt),
        K::SuperLeft | K::SuperRight => Code::Named(NamedKey::Meta),
        K::Numpad0
        | K::Numpad1
        | K::Numpad2
        | K::Numpad3
        | K::Numpad4
        | K::Numpad5
        | K::Numpad6
        | K::Numpad7
        | K::Numpad8
        | K::Numpad9
        | K::NumpadAdd
        | K::NumpadSubtract
        | K::NumpadMultiply
        | K::NumpadDivide
        | K::NumpadDecimal => Code::Numpad,
        other => Code::Other(other as u32),
    }
}

/// A `winit` key event as Vitral sees it.
pub(crate) fn key_event(event: &winit::event::KeyEvent, held: Modifiers) -> KeyEvent {
    KeyEvent {
        key: key(&event.logical_key),
        code: code(event.physical_key),
        modifiers: held,
        repeat: event.repeat,
        text: event.text.as_ref().map(|text| text.to_string()),
    }
}

pub(crate) fn cursor_icon(icon: CursorIcon) -> WinitCursor {
    match icon {
        CursorIcon::Default => WinitCursor::Default,
        CursorIcon::Pointer => WinitCursor::Pointer,
        CursorIcon::Text => WinitCursor::Text,
        CursorIcon::Crosshair => WinitCursor::Crosshair,
        CursorIcon::Move => WinitCursor::Move,
        CursorIcon::Copy => WinitCursor::Copy,
        CursorIcon::Grab => WinitCursor::Grab,
        CursorIcon::Grabbing => WinitCursor::Grabbing,
        CursorIcon::NotAllowed => WinitCursor::NotAllowed,
        CursorIcon::Wait => WinitCursor::Wait,
        CursorIcon::Progress => WinitCursor::Progress,
        CursorIcon::Help => WinitCursor::Help,
        CursorIcon::ResizeHorizontal => WinitCursor::EwResize,
        CursorIcon::ResizeVertical => WinitCursor::NsResize,
        CursorIcon::ResizeDiagonalUp => WinitCursor::NeswResize,
        CursorIcon::ResizeDiagonalDown => WinitCursor::NwseResize,
    }
}

/// Byte offsets of an input method's caret, made safe to use as a range of `text`.
pub(crate) fn preedit_cursor(
    text: &str,
    cursor: Option<(usize, usize)>,
) -> Option<std::ops::Range<usize>> {
    let (start, end) = cursor?;
    let (start, end) = (start.min(end), start.max(end));
    (end <= text.len() && text.is_char_boundary(start) && text.is_char_boundary(end))
        .then_some(start..end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_map_one_to_one() {
        use winit::event::MouseButton as W;
        assert_eq!(mouse_button(W::Left), MouseButton::Left);
        assert_eq!(mouse_button(W::Right), MouseButton::Right);
        assert_eq!(mouse_button(W::Middle), MouseButton::Middle);
        assert_eq!(mouse_button(W::Back), MouseButton::Back);
        assert_eq!(mouse_button(W::Forward), MouseButton::Forward);
        assert_eq!(mouse_button(W::Other(9)), MouseButton::Other(9));
    }

    #[test]
    fn physical_values_become_logical() {
        assert_eq!(
            logical_point(PhysicalPosition::new(150.0, 75.0), 1.5),
            Point::new(100.0, 50.0)
        );
        assert_eq!(
            logical_size(PhysicalSize::new(800, 600), 2.0),
            Size::new(400.0, 300.0)
        );
        // A broken scale factor is treated as 1 instead of dividing by zero.
        assert_eq!(
            logical_point(PhysicalPosition::new(10.0, 20.0), 0.0),
            Point::new(10.0, 20.0)
        );
        assert_eq!(valid_scale(f64::NAN), 1.0);
        assert!(is_opaque(Color::WHITE));
        assert!(!is_opaque(Color::TRANSPARENT));
    }

    #[test]
    fn keys_and_codes_convert() {
        assert_eq!(
            key(&keyboard::Key::Character("é".into())),
            Key::Character("é".into())
        );
        assert_eq!(
            key(&keyboard::Key::Named(keyboard::NamedKey::F12)),
            Key::Named(NamedKey::F(12))
        );
        assert_eq!(
            key(&keyboard::Key::Named(keyboard::NamedKey::AltGraph)),
            Key::Named(NamedKey::Alt)
        );
        assert_eq!(key(&keyboard::Key::Dead(Some('^'))), Key::Unidentified);
        assert_eq!(code(PhysicalKey::Code(KeyCode::KeyQ)), Code::Letter('Q'));
        assert_eq!(code(PhysicalKey::Code(KeyCode::Digit7)), Code::Digit('7'));
        assert_eq!(
            code(PhysicalKey::Code(KeyCode::NumpadEnter)),
            Code::Named(NamedKey::Enter)
        );
        assert_eq!(code(PhysicalKey::Code(KeyCode::Numpad3)), Code::Numpad);
    }

    #[test]
    fn modifiers_and_wheel_directions() {
        let state = ModifiersState::SHIFT | ModifiersState::SUPER;
        let converted = modifiers(state);
        assert!(converted.shift && converted.meta && !converted.control && !converted.alt);
        // Turning the wheel toward the user reports a negative line delta: scroll down.
        assert_eq!(
            scroll_delta(MouseScrollDelta::LineDelta(0.0, -1.0), 1.0),
            ScrollDelta::Lines { x: -0.0, y: 1.0 }
        );
        assert_eq!(
            scroll_delta(
                MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, 20.0)),
                2.0
            ),
            ScrollDelta::Pixels { x: -0.0, y: -10.0 }
        );
    }

    #[test]
    fn preedit_cursors_are_checked() {
        assert_eq!(preedit_cursor("にほ", Some((3, 3))), Some(3..3));
        assert_eq!(preedit_cursor("にほ", Some((6, 0))), Some(0..6));
        assert_eq!(preedit_cursor("にほ", Some((1, 2))), None);
        assert_eq!(preedit_cursor("ab", Some((1, 9))), None);
        assert_eq!(preedit_cursor("ab", None), None);
        assert_eq!(cursor_icon(CursorIcon::Text), WinitCursor::Text);
    }
}

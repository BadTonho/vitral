//! Keyboard input.

/// A key that does not produce text, or whose meaning is not its text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NamedKey {
    Enter,
    Tab,
    Space,
    Backspace,
    Delete,
    Escape,
    Insert,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Home,
    End,
    PageUp,
    PageDown,
    Shift,
    Control,
    Alt,
    /// The Windows or Command key.
    Meta,
    CapsLock,
    NumLock,
    ScrollLock,
    ContextMenu,
    PrintScreen,
    Pause,
    /// A function key, from F1 to F35.
    F(u8),
}

impl NamedKey {
    /// Whether the key only modifies other keys.
    pub fn is_modifier(self) -> bool {
        matches!(
            self,
            NamedKey::Shift | NamedKey::Control | NamedKey::Alt | NamedKey::Meta
        )
    }
}

/// What a key means with the current keyboard layout and modifiers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A key that types a character, such as `"a"`, `"A"` with Shift, or `"é"`.
    Character(String),
    Named(NamedKey),
    /// A key the system could not identify.
    Unidentified,
}

impl Key {
    /// A character key.
    pub fn character(text: impl Into<String>) -> Self {
        Key::Character(text.into())
    }
}

/// Where a key is on the keyboard, regardless of the layout, named after its place on a US
/// keyboard. Useful for shortcuts that must stay in the same place on every layout, such as
/// movement keys in a game.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Code {
    /// A letter key, `'A'` to `'Z'`.
    Letter(char),
    /// A digit key on the main block, `'0'` to `'9'`.
    Digit(char),
    Named(NamedKey),
    Minus,
    Equal,
    BracketLeft,
    BracketRight,
    Backslash,
    Semicolon,
    Quote,
    Backquote,
    Comma,
    Period,
    Slash,
    /// A key on the numeric keypad.
    Numpad,
    /// Any other key, with a platform-specific number.
    Other(u32),
}

impl Code {
    /// The character this key types on a US keyboard, for matching shortcuts written with
    /// Latin letters on layouts that type other scripts.
    pub fn us_character(self) -> Option<char> {
        Some(match self {
            Code::Letter(letter) => letter.to_ascii_lowercase(),
            Code::Digit(digit) => digit,
            Code::Minus => '-',
            Code::Equal => '=',
            Code::BracketLeft => '[',
            Code::BracketRight => ']',
            Code::Backslash => '\\',
            Code::Semicolon => ';',
            Code::Quote => '\'',
            Code::Backquote => '`',
            Code::Comma => ',',
            Code::Period => '.',
            Code::Slash => '/',
            _ => return None,
        })
    }
}

/// The modifier keys held during a key or pointer event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub shift: bool,
    pub control: bool,
    pub alt: bool,
    /// The Windows key, or Command on macOS.
    pub meta: bool,
}

impl Modifiers {
    pub const NONE: Modifiers = Modifiers {
        shift: false,
        control: false,
        alt: false,
        meta: false,
    };

    pub fn is_empty(self) -> bool {
        self == Modifiers::NONE
    }
}

/// What a key handler receives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Key,
    pub code: Code,
    pub modifiers: Modifiers,
    /// Whether the key is held down and the system is repeating it.
    pub repeat: bool,
    /// The text the key types, if any. Absent while an input method composes text.
    pub text: Option<String>,
}

impl KeyEvent {
    /// A key press with no modifiers whose text is the key's character, if it has one.
    pub fn new(key: Key, code: Code) -> Self {
        let text = match &key {
            Key::Character(text) => Some(text.clone()),
            Key::Named(NamedKey::Space) => Some(" ".to_owned()),
            _ => None,
        };
        Self {
            key,
            code,
            modifiers: Modifiers::NONE,
            repeat: false,
            text,
        }
    }

    pub fn with_modifiers(mut self, modifiers: Modifiers) -> Self {
        self.modifiers = modifiers;
        self
    }
}

/// Whether an event goes on to the elements around the one that received it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Propagation {
    /// The element handled the event; nothing else sees it.
    Stop,
    /// The event goes on to the parent, then to shortcuts and text input.
    Continue,
}

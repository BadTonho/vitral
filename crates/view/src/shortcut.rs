//! Keyboard shortcuts: parsing, matching and labels.

use crate::event::{Code, Key, KeyEvent, Modifiers, NamedKey};
use std::fmt;

/// The operating system whose conventions a shortcut follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Platform {
    Windows,
    Linux,
    MacOs,
}

impl Platform {
    /// The system the application was built for.
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Platform::MacOs
        } else if cfg!(target_os = "windows") {
            Platform::Windows
        } else {
            Platform::Linux
        }
    }

    /// The modifier most shortcuts use: Command on macOS, Control elsewhere.
    pub fn command_modifier(self) -> Modifier {
        match self {
            Platform::MacOs => Modifier::Meta,
            Platform::Windows | Platform::Linux => Modifier::Control,
        }
    }
}

/// One modifier key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Modifier {
    Control,
    Alt,
    Shift,
    /// The Windows or Command key.
    Meta,
}

/// The key of a keystroke, without modifiers. Characters are stored in lowercase.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ShortcutKey {
    Character(char),
    Named(NamedKey),
}

/// One key with its modifiers, such as Ctrl+S.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Keystroke {
    pub modifiers: Modifiers,
    pub key: ShortcutKey,
}

impl Keystroke {
    /// Whether `event` is this keystroke. Character keys match the character typed; on
    /// layouts whose character is not Latin, they also match the key in that place on a US
    /// keyboard, so Ctrl+C works with a Cyrillic or Greek layout.
    pub fn matches(&self, event: &KeyEvent) -> bool {
        let Some(key) = event_key(event) else {
            return false;
        };
        let modifiers = event.modifiers;
        match (&self.key, key) {
            (ShortcutKey::Named(expected), ShortcutKey::Named(actual)) => {
                *expected == actual && self.modifiers == modifiers
            }
            (ShortcutKey::Character(expected), ShortcutKey::Character(actual)) => {
                let same = *expected == actual
                    || (!actual.is_ascii() && event.code.us_character() == Some(*expected));
                if !same {
                    return false;
                }
                // Shift may be what produced the character (such as `?`), so it only has to
                // match when the shortcut asks for it or the character is a letter.
                let shift_matters = self.modifiers.shift || expected.is_alphabetic();
                self.modifiers.control == modifiers.control
                    && self.modifiers.alt == modifiers.alt
                    && self.modifiers.meta == modifiers.meta
                    && (!shift_matters || self.modifiers.shift == modifiers.shift)
            }
            _ => false,
        }
    }
}

/// The key of an event, ready for matching, or `None` for keys a shortcut never uses alone,
/// such as modifiers.
fn event_key(event: &KeyEvent) -> Option<ShortcutKey> {
    match &event.key {
        Key::Named(NamedKey::Space) => Some(ShortcutKey::Named(NamedKey::Space)),
        Key::Named(named) if named.is_modifier() => None,
        Key::Named(named) => Some(ShortcutKey::Named(*named)),
        Key::Character(text) => {
            let mut chars = text.chars();
            let first = chars.next()?;
            if chars.next().is_some() {
                // Dead keys and composed sequences are not shortcuts.
                return event.code.us_character().map(ShortcutKey::Character);
            }
            if first == ' ' {
                return Some(ShortcutKey::Named(NamedKey::Space));
            }
            Some(ShortcutKey::Character(lowercase(first)))
        }
        Key::Unidentified => match event.code {
            Code::Named(named) if !named.is_modifier() => Some(ShortcutKey::Named(named)),
            code => code.us_character().map(ShortcutKey::Character),
        },
    }
}

fn lowercase(character: char) -> char {
    let mut lower = character.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(single), None) => single,
        _ => character,
    }
}

/// One or more keystrokes pressed one after the other, such as `Ctrl+K Ctrl+S`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    strokes: Vec<Keystroke>,
}

/// Why a shortcut could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseShortcutError {
    /// The text that was given.
    pub input: String,
    /// The part that could not be understood.
    pub part: String,
}

impl fmt::Display for ParseShortcutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.part.is_empty() {
            write!(f, "the shortcut {:?} is empty or incomplete", self.input)
        } else {
            write!(
                f,
                "{:?} in the shortcut {:?} is not a key",
                self.part, self.input
            )
        }
    }
}

impl std::error::Error for ParseShortcutError {}

impl Shortcut {
    /// Reads a shortcut such as `"Mod+S"`, `"Ctrl+Shift+P"` or `"Mod+K Mod+S"` for the
    /// current platform. `Mod` is Command on macOS and Control elsewhere.
    ///
    /// Modifiers: `Ctrl` (or `Control`), `Alt` (or `Option`), `Shift`, `Meta` (or `Cmd`,
    /// `Command`, `Super`, `Win`) and `Mod`. Keys: a single character, `Plus` for `+`, or a
    /// name: `Enter`, `Tab`, `Space`, `Backspace`, `Delete`, `Escape`, `Insert`, `Left`,
    /// `Right`, `Up`, `Down`, `Home`, `End`, `PageUp`, `PageDown` and `F1` to `F35`. Names
    /// ignore case.
    pub fn parse(text: &str) -> Result<Self, ParseShortcutError> {
        Self::parse_for(text, Platform::current())
    }

    /// Like [`Shortcut::parse`], for the conventions of `platform`.
    pub fn parse_for(text: &str, platform: Platform) -> Result<Self, ParseShortcutError> {
        let error = |part: &str| ParseShortcutError {
            input: text.to_owned(),
            part: part.to_owned(),
        };
        let strokes = text
            .split_whitespace()
            .map(|stroke| parse_stroke(stroke, platform).map_err(|part| error(&part)))
            .collect::<Result<Vec<_>, _>>()?;
        if strokes.is_empty() {
            return Err(error(""));
        }
        Ok(Self { strokes })
    }

    /// A shortcut of a single keystroke.
    pub fn new(modifiers: Modifiers, key: ShortcutKey) -> Self {
        Self {
            strokes: vec![Keystroke {
                modifiers,
                key: normalize(key),
            }],
        }
    }

    /// The keystrokes, in the order they are pressed.
    pub fn strokes(&self) -> &[Keystroke] {
        &self.strokes
    }

    /// Writes the shortcut for menus and tooltips. `name` gives the text of each modifier
    /// and named key, so the application can use its own words and translations; characters
    /// are shown in uppercase. Modifiers come first, in the order Control, Alt (Option),
    /// Shift, Meta (Command); on macOS they are written with no separator, elsewhere joined
    /// with `+`. Keystrokes are separated by a space.
    pub fn label(&self, platform: Platform, name: impl Fn(LabelPart) -> String) -> String {
        let mac = platform == Platform::MacOs;
        let strokes: Vec<String> = self
            .strokes
            .iter()
            .map(|stroke| {
                // macOS menus and the usual order elsewhere agree.
                let order = [
                    (stroke.modifiers.control, Modifier::Control),
                    (stroke.modifiers.alt, Modifier::Alt),
                    (stroke.modifiers.shift, Modifier::Shift),
                    (stroke.modifiers.meta, Modifier::Meta),
                ];
                let mut parts: Vec<String> = order
                    .iter()
                    .filter(|(held, _)| *held)
                    .map(|(_, modifier)| name(LabelPart::Modifier(*modifier)))
                    .collect();
                parts.push(match &stroke.key {
                    ShortcutKey::Character(character) => character.to_uppercase().collect(),
                    ShortcutKey::Named(named) => name(LabelPart::Key(*named)),
                });
                parts.join(if mac { "" } else { "+" })
            })
            .collect();
        strokes.join(" ")
    }
}

/// A part of a shortcut label that the application names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelPart {
    Modifier(Modifier),
    Key(NamedKey),
}

impl LabelPart {
    /// The symbol macOS menus use for this part, such as `⌘` for Command, if there is one.
    /// Symbols are the same in every language.
    pub fn mac_symbol(self) -> Option<&'static str> {
        Some(match self {
            LabelPart::Modifier(Modifier::Control) => "⌃",
            LabelPart::Modifier(Modifier::Alt) => "⌥",
            LabelPart::Modifier(Modifier::Shift) => "⇧",
            LabelPart::Modifier(Modifier::Meta) => "⌘",
            LabelPart::Key(NamedKey::Enter) => "↩",
            LabelPart::Key(NamedKey::Tab) => "⇥",
            LabelPart::Key(NamedKey::Backspace) => "⌫",
            LabelPart::Key(NamedKey::Delete) => "⌦",
            LabelPart::Key(NamedKey::Escape) => "⎋",
            LabelPart::Key(NamedKey::ArrowLeft) => "←",
            LabelPart::Key(NamedKey::ArrowRight) => "→",
            LabelPart::Key(NamedKey::ArrowUp) => "↑",
            LabelPart::Key(NamedKey::ArrowDown) => "↓",
            LabelPart::Key(NamedKey::Home) => "↖",
            LabelPart::Key(NamedKey::End) => "↘",
            LabelPart::Key(NamedKey::PageUp) => "⇞",
            LabelPart::Key(NamedKey::PageDown) => "⇟",
            _ => return None,
        })
    }
}

fn normalize(key: ShortcutKey) -> ShortcutKey {
    match key {
        ShortcutKey::Character(' ') => ShortcutKey::Named(NamedKey::Space),
        ShortcutKey::Character(character) => ShortcutKey::Character(lowercase(character)),
        named => named,
    }
}

/// Reads one keystroke, or returns the part that is not understood.
fn parse_stroke(stroke: &str, platform: Platform) -> Result<Keystroke, String> {
    // `+` separates parts, so "Ctrl++" means Ctrl and the plus key.
    let (body, plus_key) = match stroke.strip_suffix("++") {
        Some(body) => (body, true),
        None if stroke == "+" => ("", true),
        None => (stroke, false),
    };
    let mut parts: Vec<&str> = if body.is_empty() {
        Vec::new()
    } else {
        body.split('+').collect()
    };
    let key_text = if plus_key {
        "+"
    } else {
        parts.pop().ok_or_else(String::new)?
    };
    let mut modifiers = Modifiers::NONE;
    for part in parts {
        let modifier = match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => Modifier::Control,
            "alt" | "option" | "opt" => Modifier::Alt,
            "shift" => Modifier::Shift,
            "meta" | "cmd" | "command" | "super" | "win" | "windows" => Modifier::Meta,
            "mod" | "cmdorctrl" => platform.command_modifier(),
            _ => return Err(part.to_owned()),
        };
        match modifier {
            Modifier::Control => modifiers.control = true,
            Modifier::Alt => modifiers.alt = true,
            Modifier::Shift => modifiers.shift = true,
            Modifier::Meta => modifiers.meta = true,
        }
    }
    let key = parse_key(key_text).ok_or_else(|| key_text.to_owned())?;
    Ok(Keystroke {
        modifiers,
        key: normalize(key),
    })
}

fn parse_key(text: &str) -> Option<ShortcutKey> {
    let mut chars = text.chars();
    if let (Some(single), None) = (chars.next(), chars.next()) {
        return Some(ShortcutKey::Character(single));
    }
    let named = match text.to_ascii_lowercase().as_str() {
        "plus" => return Some(ShortcutKey::Character('+')),
        "enter" | "return" => NamedKey::Enter,
        "tab" => NamedKey::Tab,
        "space" => NamedKey::Space,
        "backspace" => NamedKey::Backspace,
        "delete" | "del" => NamedKey::Delete,
        "escape" | "esc" => NamedKey::Escape,
        "insert" | "ins" => NamedKey::Insert,
        "left" | "arrowleft" => NamedKey::ArrowLeft,
        "right" | "arrowright" => NamedKey::ArrowRight,
        "up" | "arrowup" => NamedKey::ArrowUp,
        "down" | "arrowdown" => NamedKey::ArrowDown,
        "home" => NamedKey::Home,
        "end" => NamedKey::End,
        "pageup" => NamedKey::PageUp,
        "pagedown" => NamedKey::PageDown,
        "contextmenu" | "menu" => NamedKey::ContextMenu,
        other => {
            let number: u8 = other.strip_prefix('f')?.parse().ok()?;
            if !(1..=35).contains(&number) {
                return None;
            }
            NamedKey::F(number)
        }
    };
    Some(ShortcutKey::Named(named))
}

/// Accepted where a shortcut is expected: a [`Shortcut`], or text that parses into one.
pub trait IntoShortcut {
    fn into_shortcut(self) -> Result<Shortcut, ParseShortcutError>;
}

impl IntoShortcut for Shortcut {
    fn into_shortcut(self) -> Result<Shortcut, ParseShortcutError> {
        Ok(self)
    }
}

impl IntoShortcut for &str {
    fn into_shortcut(self) -> Result<Shortcut, ParseShortcutError> {
        Shortcut::parse(self)
    }
}

impl IntoShortcut for String {
    fn into_shortcut(self) -> Result<Shortcut, ParseShortcutError> {
        Shortcut::parse(&self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, code: Code, modifiers: Modifiers) -> KeyEvent {
        KeyEvent::new(key, code).with_modifiers(modifiers)
    }

    fn ctrl() -> Modifiers {
        Modifiers {
            control: true,
            ..Modifiers::NONE
        }
    }

    #[test]
    fn mod_follows_the_platform() {
        let mac = Shortcut::parse_for("Mod+S", Platform::MacOs).unwrap();
        let windows = Shortcut::parse_for("Mod+S", Platform::Windows).unwrap();
        assert!(mac.strokes()[0].modifiers.meta && !mac.strokes()[0].modifiers.control);
        assert!(windows.strokes()[0].modifiers.control);
        assert_eq!(
            windows,
            Shortcut::parse_for("ctrl+s", Platform::Linux).unwrap()
        );
    }

    #[test]
    fn chords_named_keys_and_plus() {
        let chord = Shortcut::parse_for("Ctrl+K Ctrl+Shift+F12", Platform::Linux).unwrap();
        assert_eq!(chord.strokes().len(), 2);
        assert_eq!(chord.strokes()[1].key, ShortcutKey::Named(NamedKey::F(12)));
        assert!(chord.strokes()[1].modifiers.shift);
        let plus = Shortcut::parse_for("Ctrl++", Platform::Linux).unwrap();
        assert_eq!(plus.strokes()[0].key, ShortcutKey::Character('+'));
        assert_eq!(
            plus,
            Shortcut::parse_for("Ctrl+Plus", Platform::Linux).unwrap()
        );
        let space = Shortcut::parse_for("Alt+Space", Platform::Linux).unwrap();
        assert_eq!(space.strokes()[0].key, ShortcutKey::Named(NamedKey::Space));
    }

    #[test]
    fn bad_shortcuts_are_errors() {
        for (text, part) in [
            ("", ""),
            ("   ", ""),
            ("Hyper+S", "Hyper"),
            ("Ctrl+Banana", "Banana"),
            ("Ctrl+", ""),
            ("F99", "F99"),
        ] {
            let error = Shortcut::parse_for(text, Platform::Linux).unwrap_err();
            assert_eq!(error.part, part, "{text:?}");
            assert!(!error.to_string().is_empty());
        }
    }

    #[test]
    fn keystrokes_match_events() {
        let save = Shortcut::parse_for("Ctrl+S", Platform::Linux).unwrap();
        let stroke = &save.strokes()[0];
        assert!(stroke.matches(&press(Key::character("s"), Code::Letter('S'), ctrl())));
        // Caps Lock gives an uppercase character; it is the same key.
        assert!(stroke.matches(&press(Key::character("S"), Code::Letter('S'), ctrl())));
        assert!(!stroke.matches(&press(
            Key::character("s"),
            Code::Letter('S'),
            Modifiers::NONE
        )));
        let shifted = Modifiers {
            shift: true,
            ..ctrl()
        };
        assert!(!stroke.matches(&press(Key::character("S"), Code::Letter('S'), shifted)));
        // A Cyrillic layout types "ы" on the S key.
        assert!(stroke.matches(&press(Key::character("ы"), Code::Letter('S'), ctrl())));
        // On a French layout the key typing "a" sits where Q is; the character wins.
        let all = Shortcut::parse_for("Ctrl+A", Platform::Linux).unwrap();
        assert!(all.strokes()[0].matches(&press(Key::character("a"), Code::Letter('Q'), ctrl())));
    }

    #[test]
    fn shift_produced_symbols_match_without_naming_shift() {
        let help = Shortcut::parse_for("Ctrl+?", Platform::Linux).unwrap();
        let shifted = Modifiers {
            shift: true,
            ..ctrl()
        };
        assert!(help.strokes()[0].matches(&press(Key::character("?"), Code::Slash, shifted)));
        let enter = Shortcut::parse_for("Enter", Platform::Linux).unwrap();
        assert!(enter.strokes()[0].matches(&press(
            Key::Named(NamedKey::Enter),
            Code::Named(NamedKey::Enter),
            Modifiers::NONE
        )));
        assert!(!enter.strokes()[0].matches(&press(
            Key::Named(NamedKey::Shift),
            Code::Named(NamedKey::Shift),
            Modifiers::NONE
        )));
    }

    #[test]
    fn labels_follow_the_platform_and_use_the_applications_names() {
        let shortcut = Shortcut::parse_for("Mod+Shift+P Mod+Enter", Platform::MacOs).unwrap();
        let mac = shortcut.label(Platform::MacOs, |part| {
            part.mac_symbol().unwrap_or("?").to_owned()
        });
        assert_eq!(mac, "⇧⌘P ⌘↩");
        let windows = Shortcut::parse_for("Mod+Shift+P", Platform::Windows).unwrap();
        let label = windows.label(Platform::Windows, |part| match part {
            LabelPart::Modifier(Modifier::Control) => "Strg".to_owned(),
            LabelPart::Modifier(Modifier::Shift) => "Umschalt".to_owned(),
            _ => String::new(),
        });
        assert_eq!(label, "Strg+Umschalt+P");
    }
}

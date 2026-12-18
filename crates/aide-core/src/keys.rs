//! Key chords and sequences, their text form and the matching of key presses.

use std::{fmt, str::FromStr};

use thiserror::Error;

const CHORD_SEPARATOR: &str = ", ";
const LIST_SEPARATOR: &str = "; ";
/// The most chords a sequence can have.
pub const MAX_CHORDS: usize = 4;

const NAMED_KEYS: &[(&str, &[&str])] = &[
    ("Esc", &["escape"]),
    ("Tab", &[]),
    ("Backspace", &[]),
    ("Return", &[]),
    ("Enter", &[]),
    ("Ins", &["insert"]),
    ("Del", &["delete"]),
    ("Pause", &[]),
    ("Print", &["printscreen"]),
    ("Home", &[]),
    ("End", &[]),
    ("Left", &["arrowleft"]),
    ("Up", &["arrowup"]),
    ("Right", &["arrowright"]),
    ("Down", &["arrowdown"]),
    ("PgUp", &["pageup"]),
    ("PgDown", &["pagedown"]),
    ("Space", &[" "]),
    ("Menu", &["contextmenu"]),
    ("Help", &[]),
];

#[derive(Debug, Error, PartialEq, Eq)]
#[error("\"{0}\" is not a key sequence")]
pub struct ParseKeyError(String);

/// One key with its modifiers, e.g. `Ctrl+Shift+F12`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeyChord {
    pub meta: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    key: String,
}

impl KeyChord {
    /// The chords a DOM `KeyboardEvent` can stand for, the preferred one first.
    /// Empty for a press of a bare modifier.
    ///
    /// A shifted or Alt-modified key can report another character than the one
    /// printed on it (Shift+' is " on a US keyboard), so the physical key
    /// counts as well.
    pub fn from_dom(key: &str, code: &str, [ctrl, alt, shift, meta]: [bool; 4]) -> Vec<Self> {
        if matches!(
            key,
            "Control"
                | "Shift"
                | "Alt"
                | "AltGraph"
                | "Meta"
                | "CapsLock"
                | "Dead"
                | "Process"
                | "Unidentified"
                | "OS"
                | "Fn"
                | "NumLock"
                | "ScrollLock"
        ) {
            return Vec::new();
        }
        let chord = |key| Self {
            meta,
            ctrl,
            alt,
            shift,
            key,
        };
        let typed = normalize_key(key);
        let physical = physical_key(code);
        let typed_is_plain = typed.as_ref().is_some_and(|key| {
            key.chars().count() > 1 || key.chars().all(|c| c.is_ascii_alphabetic())
        });
        let mut keys = Vec::new();
        if (shift || alt) && !typed_is_plain {
            keys.extend(physical.into_iter().chain(typed));
        } else {
            keys.extend(typed.into_iter().chain(physical));
        }
        keys.dedup();
        keys.into_iter().map(chord).collect()
    }

    pub fn key(&self) -> &str {
        &self.key
    }
}

fn physical_key(code: &str) -> Option<String> {
    if let Some(key) = code
        .strip_prefix("Key")
        .or_else(|| code.strip_prefix("Digit"))
    {
        return Some(key.to_owned());
    }
    let key = match code {
        "Quote" => "'",
        "Backquote" => "`",
        "Minus" => "-",
        "Equal" => "=",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Semicolon" => ";",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "Backslash" => "\\",
        _ => return None,
    };
    Some(key.to_owned())
}

fn normalize_key(key: &str) -> Option<String> {
    let mut chars = key.chars();
    if let (Some(c), None) = (chars.next(), chars.next())
        && !c.is_whitespace()
        && !c.is_control()
    {
        return Some(c.to_uppercase().collect());
    }
    let lower = key.to_lowercase();
    if let Some(number) = lower.strip_prefix('f')
        && let Ok(number @ 1..=35) = number.parse::<u8>()
    {
        return Some(format!("F{number}"));
    }
    NAMED_KEYS
        .iter()
        .find(|(name, aliases)| name.to_lowercase() == lower || aliases.contains(&lower.as_str()))
        .map(|(name, _)| (*name).to_owned())
}

impl FromStr for KeyChord {
    type Err = ParseKeyError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let mut chord = Self {
            meta: false,
            ctrl: false,
            alt: false,
            shift: false,
            key: String::new(),
        };
        let mut rest = text.trim();
        // The key itself may be '+', so a modifier only ends at a '+' that
        // something follows.
        while let Some((modifier, after)) = rest.split_once('+') {
            let after = after.trim_start();
            if after.is_empty() {
                break;
            }
            match modifier.trim().to_lowercase().as_str() {
                "ctrl" | "control" => chord.ctrl = true,
                "alt" => chord.alt = true,
                "shift" => chord.shift = true,
                "meta" => chord.meta = true,
                _ => return Err(ParseKeyError(text.to_owned())),
            }
            rest = after;
        }
        chord.key = normalize_key(rest).ok_or_else(|| ParseKeyError(text.to_owned()))?;
        Ok(chord)
    }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (set, name) in [
            (self.meta, "Meta+"),
            (self.ctrl, "Ctrl+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if set {
                f.write_str(name)?;
            }
        }
        f.write_str(&self.key)
    }
}

/// One to [`MAX_CHORDS`] chords pressed one after the other, e.g.
/// `Ctrl+K, Ctrl+C`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeySequence(Vec<KeyChord>);

impl KeySequence {
    /// `None` for no chords or more than [`MAX_CHORDS`].
    pub fn new(chords: Vec<KeyChord>) -> Option<Self> {
        (1..=MAX_CHORDS)
            .contains(&chords.len())
            .then_some(Self(chords))
    }

    pub fn chords(&self) -> &[KeyChord] {
        &self.0
    }

    /// Parses a list as [`list_to_string`](Self::list_to_string) writes it,
    /// skipping unreadable entries.
    pub fn list_from_str(text: &str) -> Vec<Self> {
        text.split(LIST_SEPARATOR)
            .filter(|entry| !entry.trim().is_empty())
            .filter_map(|entry| {
                entry
                    .parse()
                    .inspect_err(|error| log::warn!("Ignoring a shortcut: {error}"))
                    .ok()
            })
            .collect()
    }

    pub fn list_to_string(list: &[Self]) -> String {
        list.iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(LIST_SEPARATOR)
    }
}

impl FromStr for KeySequence {
    type Err = ParseKeyError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let chords = text
            .split(CHORD_SEPARATOR)
            .map(str::parse)
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(chords).ok_or_else(|| ParseKeyError(text.to_owned()))
    }
}

impl fmt::Display for KeySequence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, chord) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(CHORD_SEPARATOR)?;
            }
            chord.fmt(f)?;
        }
        Ok(())
    }
}

/// What a key press did; see [`ShortcutMatcher::press`].
#[derive(Debug, PartialEq, Eq)]
pub enum ShortcutMatch<T> {
    /// No shortcut starts like this.
    None,
    /// The chords so far start a longer sequence.
    Partial,
    Triggered(T),
}

/// Follows key presses and tells when they complete a shortcut.
#[derive(Debug, Default)]
pub struct ShortcutMatcher {
    /// The candidates of each chord pressed so far.
    pressed: Vec<Vec<KeyChord>>,
}

impl ShortcutMatcher {
    /// Feeds one key press, given as its [candidates](KeyChord::from_dom). When
    /// several bindings have the same sequence the first one wins.
    pub fn press<T>(
        &mut self,
        candidates: Vec<KeyChord>,
        bindings: impl IntoIterator<Item = (KeySequence, T)>,
    ) -> ShortcutMatch<T> {
        if candidates.is_empty() {
            return if self.pressed.is_empty() {
                ShortcutMatch::None
            } else {
                ShortcutMatch::Partial
            };
        }
        self.pressed.push(candidates);
        let mut partial = false;
        for (sequence, target) in bindings {
            let chords = sequence.chords();
            let starts = chords.len() >= self.pressed.len()
                && self
                    .pressed
                    .iter()
                    .zip(chords)
                    .all(|(keys, chord)| keys.contains(chord));
            if starts && chords.len() == self.pressed.len() {
                self.pressed.clear();
                return ShortcutMatch::Triggered(target);
            }
            partial |= starts;
        }
        if partial {
            return ShortcutMatch::Partial;
        }
        self.pressed.clear();
        ShortcutMatch::None
    }
}

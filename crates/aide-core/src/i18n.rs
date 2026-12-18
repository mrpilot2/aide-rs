//! Translations.
//!
//! A catalog maps `context → source text → translation` for one language. The
//! source text is English and doubles as the fallback.

use std::{cell::RefCell, collections::HashMap};

type Entries = HashMap<String, HashMap<String, String>>;

/// The languages aIDE itself is translated to, besides English.
const BUILT_IN: &[(&str, &str)] = &[
    ("ar", include_str!("../i18n/ar.json")),
    ("de", include_str!("../i18n/de.json")),
    ("es", include_str!("../i18n/es.json")),
    ("fr", include_str!("../i18n/fr.json")),
    ("hi", include_str!("../i18n/hi.json")),
    ("zh", include_str!("../i18n/zh.json")),
];

#[derive(Default)]
struct State {
    language: String,
    /// Searched back to front, so clients can override aIDE's texts.
    catalogs: Vec<Entries>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

/// Selects the language of a locale such as `de-AT` or `de_DE.UTF-8` and loads
/// aIDE's catalog for it. Drops the catalogs added for the previous language.
pub fn set_locale(locale: &str) {
    let language = locale
        .split(['-', '_', '.'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    let catalogs = BUILT_IN
        .iter()
        .filter(|(name, _)| *name == language)
        .filter_map(|(_, json)| parse(&language, json))
        .collect();
    STATE.with_borrow_mut(|state| *state = State { language, catalogs });
}

/// The current language, e.g. `de`.
pub fn language() -> String {
    STATE.with_borrow(|state| state.language.clone())
}

/// The languages aIDE is available in.
pub fn available_languages() -> Vec<&'static str> {
    std::iter::once("en")
        .chain(BUILT_IN.iter().map(|(name, _)| *name))
        .collect()
}

/// Adds the client's catalogs, given as `(language, JSON)`; only the one for
/// the current language is read.
pub fn add_catalogs(catalogs: &[(&str, &str)]) {
    STATE.with_borrow_mut(|state| {
        let matching = catalogs.iter().filter(|(name, _)| *name == state.language);
        state
            .catalogs
            .extend(matching.filter_map(|(name, json)| parse(name, json)));
    });
}

fn parse(language: &str, json: &str) -> Option<Entries> {
    serde_json::from_str(json)
        .inspect_err(|error| log::error!("Ignoring an unreadable \"{language}\" catalog: {error}"))
        .ok()
}

/// The translation of `source` in `context`, or `source` itself.
pub fn tr(context: &str, source: &str) -> String {
    STATE.with_borrow(|state| {
        state
            .catalogs
            .iter()
            .rev()
            .find_map(|catalog| catalog.get(context)?.get(source))
            .map_or_else(|| source.to_owned(), Clone::clone)
    })
}

/// Replaces `%1`, `%2`, … in `text` in one pass.
pub fn args(text: &str, values: &[&str]) -> String {
    let mut result = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let value = (c == '%')
            .then(|| chars.peek()?.to_digit(10)?.checked_sub(1))
            .flatten()
            .and_then(|index| values.get(index as usize));
        if let Some(value) = value {
            result.push_str(value);
            chars.next();
        } else {
            result.push(c);
        }
    }
    result
}

//! Reading the name out of a freedesktop.org `.desktop` file.

use std::collections::HashMap;

/// The `Name` of the desktop entry for a locale such as `de_DE`: the exact
/// translation, else the one for the language, else the untranslated name.
pub fn resolve_name(content: &str, locale: &str) -> Option<String> {
    let mut default = None;
    let mut localized = HashMap::new();
    let mut in_section = false;
    for line in content.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_section = line == "[Desktop Entry]";
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| in_section) else {
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        if key == "Name" {
            default = Some(value);
        } else if let Some(locale) = key.strip_prefix("Name[").and_then(|k| k.strip_suffix(']')) {
            localized.insert(locale, value);
        }
    }
    let language = locale.split('_').next().unwrap_or(locale);
    localized
        .get(locale)
        .or_else(|| localized.get(language))
        .copied()
        .or(default)
        .map(Into::into)
}

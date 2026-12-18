//! Searching the settings: words, scores and the search history.

use crate::settings::{Settings, keys};

/// The most recent searches that are kept.
pub const MAX_HISTORY: usize = 5;

pub fn tokenize(pattern: &str) -> Vec<&str> {
    pattern.split_whitespace().collect()
}

/// Whether `text` contains any of `words`, ignoring case.
pub fn matches_any_word(text: &str, words: &[&str]) -> bool {
    let text = text.to_lowercase();
    words.iter().any(|word| text.contains(&word.to_lowercase()))
}

/// How much of `text` the word covers: 1 for the whole text, 0 for no match.
pub fn score(text: &str, word: &str) -> f64 {
    let (text, word) = (text.to_lowercase(), word.to_lowercase());
    if text.is_empty() || !text.contains(&word) {
        return 0.0;
    }
    word.chars().count() as f64 / text.chars().count() as f64
}

/// The sum over `words` of the best score any of `texts` has.
pub fn score_all<T: AsRef<str>>(texts: &[T], words: &[&str]) -> f64 {
    words
        .iter()
        .map(|word| {
            texts
                .iter()
                .map(|text| score(text.as_ref(), word))
                .fold(0.0, f64::max)
        })
        .sum()
}

/// The page to select for a search: the `current` one as long as it matches
/// at all, else the first with the highest score.
pub fn best_page(scores: &[f64], current: Option<usize>) -> Option<usize> {
    if let Some(current) = current
        && scores.get(current).is_some_and(|score| *score > 0.0)
    {
        return Some(current);
    }
    scores
        .iter()
        .enumerate()
        .reduce(|best, next| if next.1 > best.1 { next } else { best })
        .map(|(index, _)| index)
}

/// The recent settings searches, newest first.
pub fn history(settings: &dyn Settings) -> Vec<String> {
    settings
        .get(&keys::settings_dialog_search_history())
        .unwrap_or_default()
}

/// Puts a search at the top of the history; blank ones are ignored.
pub fn commit_to_history(settings: &mut dyn Settings, pattern: &str) {
    if pattern.trim().is_empty() {
        return;
    }
    let mut entries = history(settings);
    entries.retain(|entry| entry != pattern);
    entries.insert(0, pattern.to_owned());
    entries.truncate(MAX_HISTORY);
    settings.set(&keys::settings_dialog_search_history(), &entries);
}

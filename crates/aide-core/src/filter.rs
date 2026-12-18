//! Filtering table rows by a search text such as `red name: apple`.

use std::collections::BTreeMap;

use regex::{Regex, RegexBuilder};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FilterOptions {
    pub match_case: bool,
    /// Whether words are regular expressions; otherwise `*` and `?` are
    /// wildcards and a word has to match a whole cell.
    pub regex: bool,
}

/// A filter over the columns of a table.
#[derive(Clone, Debug, Default)]
pub struct MultiColumnFilter {
    any_column: Option<Regex>,
    columns: BTreeMap<usize, Regex>,
    tags: Vec<String>,
}

impl MultiColumnFilter {
    /// Reads a search text. `header: word` looks for the word in that column,
    /// any other word in all columns. Words for the same column are
    /// alternatives; conditions on different columns must all hold.
    ///
    /// A word that is no regular expression is searched for literally.
    pub fn parse(text: &str, headers: &[String], options: FilterOptions) -> Self {
        let mut any_column = Vec::new();
        let mut columns: BTreeMap<usize, Vec<&str>> = BTreeMap::new();
        let mut tags = Vec::new();
        let mut words = text.split_whitespace().peekable();
        while let Some(word) = words.next() {
            let Some(name) = word.strip_suffix(':') else {
                any_column.push(word);
                continue;
            };
            let column = headers
                .iter()
                .position(|h| h.to_lowercase() == name.to_lowercase());
            if let Some(column) = column {
                tags.push(word.to_owned());
                if let Some(value) = words.next() {
                    columns.entry(column).or_default().push(value);
                }
            }
        }
        Self {
            any_column: build(&any_column, options),
            columns: columns
                .into_iter()
                .filter_map(|(column, words)| Some((column, build(&words, options)?)))
                .collect(),
            tags,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.any_column.is_none() && self.columns.is_empty()
    }

    /// The `header:` words that named a column.
    pub fn tags(&self) -> &[String] {
        &self.tags
    }

    pub fn accepts(&self, row: &[String]) -> bool {
        self.any_column
            .as_ref()
            .is_none_or(|regex| row.iter().any(|cell| regex.is_match(cell)))
            && self
                .columns
                .iter()
                .all(|(column, regex)| row.get(*column).is_some_and(|cell| regex.is_match(cell)))
    }

    /// The byte ranges of `cell` in `column` to highlight, in order and
    /// without overlaps.
    pub fn highlights(&self, column: usize, cell: &str) -> Vec<(usize, usize)> {
        let mut ranges: Vec<_> = self
            .any_column
            .iter()
            .chain(self.columns.get(&column))
            .flat_map(|regex| regex.find_iter(cell))
            .map(|found| (found.start(), found.end()))
            .filter(|(start, end)| start < end)
            .collect();
        ranges.sort_unstable();
        let mut merged: Vec<(usize, usize)> = Vec::new();
        for (start, end) in ranges {
            match merged.last_mut() {
                Some(last) if start <= last.1 => last.1 = last.1.max(end),
                _ => merged.push((start, end)),
            }
        }
        merged
    }
}

fn build(words: &[&str], options: FilterOptions) -> Option<Regex> {
    if words.is_empty() {
        return None;
    }
    let compile = |pattern: &str| {
        RegexBuilder::new(pattern)
            .case_insensitive(!options.match_case)
            .build()
    };
    let alternatives: Vec<_> = words
        .iter()
        .map(|word| {
            if !options.regex {
                let wildcard = regex::escape(word).replace(r"\*", ".*").replace(r"\?", ".");
                format!("^(?:{wildcard})$")
            } else if compile(word).is_ok() {
                format!("(?:{word})")
            } else {
                regex::escape(word)
            }
        })
        .collect();
    compile(&alternatives.join("|")).ok()
}

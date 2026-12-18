//! Hierarchical identifiers for actions, menus, settings and tool windows.

use std::{cmp::Ordering, fmt, hash};

use serde::{Deserialize, Serialize};

const DELIMITER: &str = "/";

/// An identifier made of levels, e.g. `Main Menu/File/Quit`.
///
/// Two ids are equal when their [names](HierarchicalId::name) are.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HierarchicalId(Vec<String>);

impl HierarchicalId {
    pub fn new(level: impl Into<String>) -> Self {
        Self(vec![level.into()])
    }

    /// A copy of this id with one more level.
    #[must_use]
    pub fn level(&self, level: impl Into<String>) -> Self {
        let mut levels = self.0.clone();
        levels.push(level.into());
        Self(levels)
    }

    /// A copy of this id with all levels of `other` appended.
    #[must_use]
    pub fn join(&self, other: &Self) -> Self {
        Self(self.0.iter().chain(&other.0).cloned().collect())
    }

    pub fn levels(&self) -> &[String] {
        &self.0
    }

    /// The id made of the first `count` levels (at least one).
    #[must_use]
    pub fn prefix(&self, count: usize) -> Self {
        Self(self.0[..count.clamp(1, self.0.len())].to_vec())
    }

    /// All levels, separated by `/`.
    pub fn name(&self) -> String {
        self.0.join(DELIMITER)
    }
}

impl<L: Into<String>, const N: usize> From<[L; N]> for HierarchicalId {
    fn from(levels: [L; N]) -> Self {
        const { assert!(N > 0, "a HierarchicalId needs at least one level") };
        Self(levels.into_iter().map(Into::into).collect())
    }
}

impl From<&str> for HierarchicalId {
    fn from(level: &str) -> Self {
        Self::new(level)
    }
}

impl fmt::Display for HierarchicalId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name())
    }
}

impl PartialEq for HierarchicalId {
    fn eq(&self, other: &Self) -> bool {
        self.name() == other.name()
    }
}

impl Eq for HierarchicalId {}

impl Ord for HierarchicalId {
    fn cmp(&self, other: &Self) -> Ordering {
        self.name().cmp(&other.name())
    }
}

impl PartialOrd for HierarchicalId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl hash::Hash for HierarchicalId {
    fn hash<H: hash::Hasher>(&self, state: &mut H) {
        self.name().hash(state);
    }
}

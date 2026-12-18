//! The pages of the settings dialog and the tree they form.

use thiserror::Error;

use crate::{help::HelpTopicId, id::HierarchicalId, search};

/// The part of a settings page that does not draw.
///
/// A page edits a draft: [`reset`](Self::reset) loads it from the settings,
/// [`apply`](Self::apply) stores it.
pub trait SettingsPageModel {
    /// Where the page is in the tree; unique among all pages.
    fn group(&self) -> HierarchicalId;

    /// The translated names of the [group](Self::group)'s levels.
    fn group_titles(&self) -> Vec<String> {
        self.group().levels().to_vec()
    }

    fn help_topic(&self) -> HelpTopicId {
        HelpTopicId::default()
    }

    /// What the search finds besides the texts visible on the page.
    fn extra_search_texts(&self) -> Vec<String> {
        Vec::new()
    }

    /// Whether the draft differs from the settings.
    fn is_modified(&self) -> bool;
    fn reset(&self);
    fn apply(&self);
}

#[derive(Debug, Error, PartialEq, Eq)]
#[error("there already is a settings page for the group \"{0}\"")]
pub struct DuplicatePageError(pub String);

/// The registered settings pages, in registration order.
pub struct SettingsPageRegistry<P>(Vec<(HierarchicalId, P)>);

impl<P> Default for SettingsPageRegistry<P> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<P> SettingsPageRegistry<P> {
    pub fn add(&mut self, group: HierarchicalId, page: P) -> Result<(), DuplicatePageError> {
        if self.0.iter().any(|(other, _)| *other == group) {
            return Err(DuplicatePageError(group.name()));
        }
        self.0.push((group, page));
        Ok(())
    }

    pub fn pages(&self) -> impl Iterator<Item = &P> {
        self.0.iter().map(|(_, page)| page)
    }
}

/// What the tree needs to know about a page.
#[derive(Clone, Debug, PartialEq)]
pub struct PageInfo {
    pub group: HierarchicalId,
    pub titles: Vec<String>,
}

/// A line of the settings tree.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupNode {
    pub id: HierarchicalId,
    pub title: String,
    /// The index of the page with exactly this group, if there is one.
    pub page: Option<usize>,
    pub children: Vec<GroupNode>,
}

pub fn group_tree(pages: &[PageInfo]) -> Vec<GroupNode> {
    let mut roots = Vec::new();
    for (page_index, page) in pages.iter().enumerate() {
        let levels = page.group.levels();
        let mut siblings = &mut roots;
        for depth in 1..=levels.len() {
            let id = page.group.prefix(depth);
            let index = siblings.iter().position(|node: &GroupNode| node.id == id);
            let index = index.unwrap_or_else(|| {
                let title = page
                    .titles
                    .get(depth - 1)
                    .unwrap_or(&levels[depth - 1])
                    .clone();
                siblings.push(GroupNode {
                    id,
                    title,
                    page: None,
                    children: Vec::new(),
                });
                siblings.len() - 1
            });
            if depth == levels.len() {
                siblings[index].page = Some(page_index);
            }
            siblings = &mut siblings[index].children;
        }
    }
    roots
}

/// The nodes a search keeps: those whose title matches or whose page does
/// (asked through `page_matches`), and the groups leading to them.
pub fn filter_tree(
    nodes: &[GroupNode],
    pattern: &str,
    page_matches: &dyn Fn(usize) -> bool,
) -> Vec<GroupNode> {
    let words = search::tokenize(pattern);
    if words.is_empty() {
        return nodes.to_vec();
    }
    nodes
        .iter()
        .filter_map(|node| {
            let children = filter_tree(&node.children, pattern, page_matches);
            let matches = search::matches_any_word(&node.title, &words)
                || node.page.is_some_and(page_matches);
            (matches || !children.is_empty()).then(|| GroupNode {
                children,
                ..node.clone()
            })
        })
        .collect()
}

/// The pages of the tree from top to bottom.
pub fn pages_in_order(nodes: &[GroupNode]) -> Vec<usize> {
    nodes
        .iter()
        .flat_map(|n| n.page.into_iter().chain(pages_in_order(&n.children)))
        .collect()
}

/// The titles from the root to node `id`; empty when it is not in the tree.
pub fn title_path(nodes: &[GroupNode], id: &HierarchicalId) -> Vec<String> {
    for node in nodes {
        if node.id == *id {
            return vec![node.title.clone()];
        }
        let mut path = title_path(&node.children, id);
        if !path.is_empty() {
            path.insert(0, node.title.clone());
            return path;
        }
    }
    Vec::new()
}

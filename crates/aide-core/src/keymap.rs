//! Editing shortcuts: pending changes and the tree the keymap page shows.

use std::collections::BTreeMap;

use crate::{
    actions::{ActionRegistry, strip_mnemonic},
    constants,
    i18n::tr,
    id::HierarchicalId,
    keys::KeySequence,
    settings::Settings,
};

/// Shortcut changes the user has made but not applied yet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingKeymap {
    baseline: BTreeMap<HierarchicalId, Vec<KeySequence>>,
    pending: BTreeMap<HierarchicalId, Vec<KeySequence>>,
}

impl PendingKeymap {
    pub fn new(registry: &ActionRegistry) -> Self {
        let baseline: BTreeMap<_, _> = registry
            .actions()
            .iter()
            .map(|(id, action)| (id.clone(), action.shortcuts().to_vec()))
            .collect();
        Self {
            pending: baseline.clone(),
            baseline,
        }
    }

    pub fn shortcuts(&self, id: &HierarchicalId) -> &[KeySequence] {
        self.pending.get(id).map_or(&[], Vec::as_slice)
    }

    pub fn set(&mut self, id: &HierarchicalId, shortcuts: Vec<KeySequence>) {
        if let Some(pending) = self.pending.get_mut(id) {
            *pending = shortcuts;
        }
    }

    /// Adds a shortcut unless the action already has it.
    pub fn add(&mut self, id: &HierarchicalId, keys: KeySequence) {
        if let Some(pending) = self.pending.get_mut(id)
            && !pending.contains(&keys)
        {
            pending.push(keys);
        }
    }

    pub fn remove(&mut self, id: &HierarchicalId, keys: &KeySequence) {
        if let Some(pending) = self.pending.get_mut(id) {
            pending.retain(|other| other != keys);
        }
    }

    pub fn is_dirty(&self, id: &HierarchicalId) -> bool {
        self.pending.get(id) != self.baseline.get(id)
    }

    pub fn is_any_dirty(&self) -> bool {
        self.pending != self.baseline
    }

    /// The other actions that would have the shortcut `keys`.
    pub fn assigned_to(&self, keys: &KeySequence, except: &HierarchicalId) -> Vec<HierarchicalId> {
        self.pending
            .iter()
            .filter(|(id, shortcuts)| *id != except && shortcuts.contains(keys))
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Hands the changes to the registry and starts over from there.
    pub fn commit(&mut self, registry: &mut ActionRegistry, settings: &mut dyn Settings) {
        for (id, shortcuts) in &self.pending {
            if self.is_dirty(id) {
                registry.set_shortcuts(id, shortcuts.clone(), settings);
            }
        }
        *self = Self::new(registry);
    }
}

/// A line of the keymap tree: a group of actions, or an action.
#[derive(Clone, Debug, PartialEq)]
pub struct KeymapNode {
    pub id: HierarchicalId,
    pub label: String,
    pub description: String,
    pub icon: Option<String>,
    /// `None` for groups.
    pub shortcuts: Option<Vec<KeySequence>>,
    /// The action, or any action in the group, differs from its defaults.
    pub customized: bool,
    pub children: Vec<KeymapNode>,
}

/// The tree of all registered actions with their pending shortcuts.
pub fn keymap_tree(registry: &ActionRegistry, pending: &PendingKeymap) -> Vec<KeymapNode> {
    let mut roots = Vec::new();
    for id in registry.actions().keys() {
        let mut siblings = &mut roots;
        for depth in 1..=id.levels().len() {
            let node_id = id.prefix(depth);
            let index = siblings
                .iter()
                .position(|node: &KeymapNode| node.id == node_id);
            let index = index.unwrap_or_else(|| {
                siblings.push(keymap_node(registry, pending, node_id));
                siblings.len() - 1
            });
            siblings = &mut siblings[index].children;
        }
    }
    roots.iter_mut().for_each(mark_customized_groups);
    roots
}

fn keymap_node(
    registry: &ActionRegistry,
    pending: &PendingKeymap,
    id: HierarchicalId,
) -> KeymapNode {
    let own_level = id.levels().last().cloned().unwrap_or_default();
    let non_empty = |text: &str| (!text.is_empty()).then(|| strip_mnemonic(text));
    if let Some(action) = registry.action(&id) {
        let shortcuts = pending.shortcuts(&id).to_vec();
        return KeymapNode {
            label: non_empty(&action.text).unwrap_or(own_level),
            description: action.description.clone(),
            icon: action.icon.clone(),
            customized: shortcuts != action.default_shortcuts,
            shortcuts: Some(shortcuts),
            children: Vec::new(),
            id,
        };
    }
    let label = registry
        .menu(&id)
        .and_then(|menu| non_empty(&menu.title))
        .unwrap_or_else(|| {
            if id == constants::main_menu() {
                tr("KeyMapTreeModel", "Main Menu")
            } else {
                own_level
            }
        });
    KeymapNode {
        id,
        label,
        description: String::new(),
        icon: Some("folder".into()),
        shortcuts: None,
        customized: false,
        children: Vec::new(),
    }
}

fn mark_customized_groups(node: &mut KeymapNode) {
    for child in &mut node.children {
        mark_customized_groups(child);
        node.customized |= child.customized;
    }
}

impl KeymapNode {
    /// The nodes whose label, description or shortcuts contain `pattern`,
    /// with the groups leading to them. An empty pattern keeps everything.
    pub fn filter(nodes: &[Self], pattern: &str) -> Vec<Self> {
        let pattern = pattern.trim().to_lowercase();
        if pattern.is_empty() {
            return nodes.to_vec();
        }
        nodes
            .iter()
            .filter_map(|node| node.filtered(&pattern))
            .collect()
    }

    fn filtered(&self, pattern: &str) -> Option<Self> {
        let contains = |text: &str| text.to_lowercase().contains(pattern);
        if contains(&self.label)
            || contains(&self.description)
            || self
                .shortcuts
                .iter()
                .flatten()
                .any(|keys| contains(&keys.to_string()))
        {
            return Some(self.clone());
        }
        let children: Vec<_> = self
            .children
            .iter()
            .filter_map(|child| child.filtered(pattern))
            .collect();
        (!children.is_empty()).then(|| Self {
            children,
            ..self.clone()
        })
    }
}

/// What the context menu of a keymap action offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeymapMenuEntry {
    AddShortcut,
    Separator,
    RemoveShortcut(KeySequence),
    ResetToDefault,
}

/// The context menu of action `id`; empty when there is no such action.
pub fn keymap_context_menu(
    registry: &ActionRegistry,
    pending: &PendingKeymap,
    id: &HierarchicalId,
) -> Vec<KeymapMenuEntry> {
    let Some(action) = registry.action(id) else {
        return Vec::new();
    };
    let shortcuts = pending.shortcuts(id);
    let mut entries = vec![KeymapMenuEntry::AddShortcut];
    if !shortcuts.is_empty() {
        entries.push(KeymapMenuEntry::Separator);
        entries.extend(
            shortcuts
                .iter()
                .cloned()
                .map(KeymapMenuEntry::RemoveShortcut),
        );
    }
    if shortcuts != action.default_shortcuts {
        entries.extend([KeymapMenuEntry::Separator, KeymapMenuEntry::ResetToDefault]);
    }
    entries
}

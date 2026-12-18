//! The action registry: every command with its shortcuts, and the menus.

use std::{collections::BTreeMap, rc::Rc};

use crate::{id::HierarchicalId, keys::KeySequence, settings::Settings};

pub type Handler = Rc<dyn Fn()>;

/// A command the user can run from menus, buttons or shortcuts.
#[derive(Clone)]
pub struct Action {
    /// The label; `&` marks the mnemonic.
    pub text: String,
    /// What the action does, shown in the keymap.
    pub description: String,
    pub icon: Option<String>,
    /// `None` for actions that cannot be checked.
    pub checked: Option<bool>,
    pub enabled: bool,
    pub default_shortcuts: Vec<KeySequence>,
    /// The user's choice, if it differs from the default. May be empty: the
    /// user removed every shortcut.
    user_shortcuts: Option<Vec<KeySequence>>,
    pub handler: Handler,
}

impl Action {
    pub fn new(text: impl Into<String>, handler: impl Fn() + 'static) -> Self {
        Self {
            text: text.into(),
            description: String::new(),
            icon: None,
            checked: None,
            enabled: true,
            default_shortcuts: Vec::new(),
            user_shortcuts: None,
            handler: Rc::new(handler),
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    #[must_use]
    pub fn icon(mut self, name: impl Into<String>) -> Self {
        self.icon = Some(name.into());
        self
    }

    /// Makes the action checkable.
    #[must_use]
    pub fn checkable(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// Adds a default shortcut, e.g. `"Ctrl+Alt+S"`. An unreadable one logs a
    /// warning and is skipped.
    #[must_use]
    pub fn shortcut(mut self, keys: &str) -> Self {
        self.default_shortcuts
            .extend(KeySequence::list_from_str(keys));
        self
    }

    /// The shortcuts in effect: the user's, or else the defaults.
    pub fn shortcuts(&self) -> &[KeySequence] {
        self.user_shortcuts
            .as_deref()
            .unwrap_or(&self.default_shortcuts)
    }

    pub fn user_shortcuts(&self) -> Option<&[KeySequence]> {
        self.user_shortcuts.as_deref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuEntry {
    Action(HierarchicalId),
    Submenu(HierarchicalId),
    Separator,
    /// A disabled line of text, such as "No saved layouts".
    Placeholder(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Menu {
    /// The label; `&` marks the mnemonic.
    pub title: String,
    pub entries: Vec<MenuEntry>,
}

impl Menu {
    /// Inserts `entry` before the entry of action or submenu `before`; at the
    /// end when the menu does not contain it.
    pub fn insert_before(&mut self, before: &HierarchicalId, entry: MenuEntry) {
        let index = self
            .entries
            .iter()
            .position(
                |e| matches!(e, MenuEntry::Action(id) | MenuEntry::Submenu(id) if id == before),
            )
            .unwrap_or(self.entries.len());
        self.entries.insert(index, entry);
    }
}

fn settings_key(id: &HierarchicalId) -> HierarchicalId {
    HierarchicalId::new("Keymap").join(id)
}

#[derive(Default)]
pub struct ActionRegistry {
    actions: BTreeMap<HierarchicalId, Action>,
    menus: BTreeMap<HierarchicalId, Menu>,
    /// The menus of the menu bar, left to right.
    menu_bar: Vec<HierarchicalId>,
}

impl ActionRegistry {
    /// Registers an action and loads the user's shortcuts for it. A second
    /// action with the same id is refused with a warning.
    pub fn register(
        &mut self,
        id: HierarchicalId,
        mut action: Action,
        settings: &dyn Settings,
    ) -> bool {
        if self.actions.contains_key(&id) {
            log::warn!(
                "Action with id \"{id}\" is already registered. This is either a programming error \
                 or results from conflicting plugins. This action will not be displayed in the keymap."
            );
            return false;
        }
        action.user_shortcuts = settings
            .get::<String>(&settings_key(&id))
            .map(|keys| KeySequence::list_from_str(&keys));
        log::trace!(
            "Register new action \"{id}\" with description \"{}\" and default sequence \"{}\"",
            action.description,
            KeySequence::list_to_string(&action.default_shortcuts)
        );
        self.actions.insert(id, action);
        true
    }

    /// Removes an action; the user's shortcuts for it stay stored.
    pub fn unregister(&mut self, id: &HierarchicalId) -> Option<Action> {
        self.actions.remove(id)
    }

    pub fn actions(&self) -> &BTreeMap<HierarchicalId, Action> {
        &self.actions
    }

    pub fn action(&self, id: &HierarchicalId) -> Option<&Action> {
        self.actions.get(id)
    }

    pub fn action_mut(&mut self, id: &HierarchicalId) -> Option<&mut Action> {
        self.actions.get_mut(id)
    }

    /// Gives an action new shortcuts and stores them; storing nothing when
    /// they equal the defaults.
    pub fn set_shortcuts(
        &mut self,
        id: &HierarchicalId,
        shortcuts: Vec<KeySequence>,
        settings: &mut dyn Settings,
    ) {
        let Some(action) = self.actions.get_mut(id) else {
            return;
        };
        if shortcuts == action.default_shortcuts {
            action.user_shortcuts = None;
            settings.remove(&settings_key(id));
        } else {
            settings.set(&settings_key(id), &KeySequence::list_to_string(&shortcuts));
            action.user_shortcuts = Some(shortcuts);
        }
    }

    /// Every shortcut of every enabled action, in id order.
    pub fn bindings(&self) -> impl Iterator<Item = (KeySequence, HierarchicalId)> + '_ {
        self.actions
            .iter()
            .filter(|(_, action)| action.enabled)
            .flat_map(|(id, action)| {
                action
                    .shortcuts()
                    .iter()
                    .map(move |keys| (keys.clone(), id.clone()))
            })
    }

    /// The actions other than `except` that have the shortcut `keys`.
    pub fn assigned_to(&self, keys: &KeySequence, except: &HierarchicalId) -> Vec<&HierarchicalId> {
        self.actions
            .iter()
            .filter(|(id, action)| *id != except && action.shortcuts().contains(keys))
            .map(|(id, _)| id)
            .collect()
    }

    /// The menu `id`, created empty if there is none yet.
    pub fn menu_mut(&mut self, id: &HierarchicalId) -> &mut Menu {
        self.menus.entry(id.clone()).or_default()
    }

    pub fn menu(&self, id: &HierarchicalId) -> Option<&Menu> {
        self.menus.get(id)
    }

    pub fn menu_bar(&self) -> &[HierarchicalId] {
        &self.menu_bar
    }

    /// Adds menu `id` to the menu bar, before menu `before` if that is there.
    pub fn add_to_menu_bar(&mut self, id: HierarchicalId, before: Option<&HierarchicalId>) {
        if self.menu_bar.contains(&id) {
            return;
        }
        let index = before
            .and_then(|before| self.menu_bar.iter().position(|menu| menu == before))
            .unwrap_or(self.menu_bar.len());
        self.menu_bar.insert(index, id);
    }
}

/// A label split at its mnemonic: `"&File"` is `("", Some('F'), "ile")` and
/// `"&&"` a literal ampersand.
pub fn split_mnemonic(text: &str) -> (String, Option<char>, String) {
    let (mut before, mut mnemonic, mut after) = (String::new(), None, String::new());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        let c = if c == '&' {
            match chars.next() {
                Some('&') => '&',
                Some(marked) if mnemonic.is_none() => {
                    mnemonic = Some(marked);
                    continue;
                }
                Some(other) => other,
                None => break,
            }
        } else {
            c
        };
        if mnemonic.is_none() {
            before.push(c)
        } else {
            after.push(c)
        }
    }
    (before, mnemonic, after)
}

/// The label without its mnemonic marker.
pub fn strip_mnemonic(text: &str) -> String {
    let (before, mnemonic, after) = split_mnemonic(text);
    before
        .chars()
        .chain(mnemonic)
        .chain(after.chars())
        .collect()
}

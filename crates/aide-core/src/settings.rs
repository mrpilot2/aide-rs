//! Settings storage.
//!
//! Values are JSON, addressed by the [name](HierarchicalId::name) of a
//! [`HierarchicalId`]. Every application has two stores: *versionable* settings a
//! user may want to share between machines (keymap, appearance, …) and
//! *unversionable* ones that only make sense on one machine (window geometry,
//! layouts, search history).

use std::collections::BTreeMap;

use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::id::HierarchicalId;

pub trait Settings {
    fn value(&self, key: &HierarchicalId) -> Option<Value>;
    fn set_value(&mut self, key: &HierarchicalId, value: Value);
    fn remove(&mut self, key: &HierarchicalId);
}

impl dyn Settings + '_ {
    /// The value of `key` as a `T`; `None` when unset or of another type.
    pub fn get<T: DeserializeOwned>(&self, key: &HierarchicalId) -> Option<T> {
        get(self, key)
    }

    pub fn set<T: Serialize>(&mut self, key: &HierarchicalId, value: &T) {
        set(self, key, value);
    }
}

/// The value of `key` as a `T`; `None` when unset or of another type.
pub fn get<T: DeserializeOwned>(
    settings: &(impl Settings + ?Sized),
    key: &HierarchicalId,
) -> Option<T> {
    serde_json::from_value(settings.value(key)?)
        .inspect_err(|error| log::warn!("Ignoring the unreadable setting \"{key}\": {error}"))
        .ok()
}

pub fn set<T: Serialize>(settings: &mut (impl Settings + ?Sized), key: &HierarchicalId, value: &T) {
    match serde_json::to_value(value) {
        Ok(value) => settings.set_value(key, value),
        Err(error) => log::error!("Could not store the setting \"{key}\": {error}"),
    }
}

/// Settings kept in memory; also the cache in front of every persistent store.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MemorySettings(pub BTreeMap<String, Value>);

impl Settings for MemorySettings {
    fn value(&self, key: &HierarchicalId) -> Option<Value> {
        self.0.get(&key.name()).cloned()
    }

    fn set_value(&mut self, key: &HierarchicalId, value: Value) {
        self.0.insert(key.name(), value);
    }

    fn remove(&mut self, key: &HierarchicalId) {
        self.0.remove(&key.name());
    }
}

/// Keys shared by aIDE's own components.
pub mod keys {
    use crate::id::HierarchicalId;

    pub fn ask_exit_confirmation() -> HierarchicalId {
        ["System", "Behavior", "AskExitConfirmation"].into()
    }
    pub fn main_window_geometry() -> HierarchicalId {
        ["Geometry", "MainWindow"].into()
    }
    pub fn tool_windows_state() -> HierarchicalId {
        ["State", "ToolWindows"].into()
    }
    pub fn tool_window_layouts() -> HierarchicalId {
        ["State", "ToolWindowLayouts"].into()
    }
    pub fn settings_dialog_geometry() -> HierarchicalId {
        ["Geometry", "SettingsDialog"].into()
    }
    pub fn settings_dialog_selected_group() -> HierarchicalId {
        ["State", "SettingsDialog", "TreeView", "SelectedItem"].into()
    }
    pub fn settings_dialog_search_history() -> HierarchicalId {
        ["State", "SettingsDialog", "SearchHistory"].into()
    }
}

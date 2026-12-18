//! Showing "Got it" hints only as often as they should be.

use crate::{id::HierarchicalId, settings::Settings};

fn key(id: &str) -> HierarchicalId {
    ["aide", "gotit", id].into()
}

fn previous_run_key() -> HierarchicalId {
    ["aide", "gotit", "previous", "run"].into()
}

/// How often the user has dismissed hint `id`.
pub fn show_count(settings: &dyn Settings, id: &str) -> u32 {
    settings.get(&key(id)).unwrap_or(0)
}

pub fn can_show(settings: &dyn Settings, id: &str, max_count: u32) -> bool {
    show_count(settings, id) < max_count
}

pub fn record_shown(settings: &mut dyn Settings, id: &str, max_count: u32) {
    let count = (show_count(settings, id) + 1).min(max_count);
    settings.set(&key(id), &count);
}

/// Makes hint `id` appear again.
pub fn forget(settings: &mut dyn Settings, id: &str) {
    settings.remove(&key(id));
}

/// Whether this is the first run of `version`; remembers it, so the next call
/// says no.
pub fn is_first_run_after_upgrade(settings: &mut dyn Settings, version: &str) -> bool {
    let first = settings.get::<String>(&previous_run_key()).as_deref() != Some(version);
    settings.set(&previous_run_key(), &version);
    first
}

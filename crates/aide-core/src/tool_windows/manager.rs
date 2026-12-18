use std::collections::BTreeMap;

use serde_json::Value;
use thiserror::Error;

use super::{
    Anchor, Place, State, Stretch, ToolWindowAppearance, ToolWindowDescriptor, ViewMode,
    arrangement::{self, Arrangement},
    layout::{DEFAULT_SIZE, MIN_SIZE},
    layouts::{Applied, Layouts},
    model::Model,
};
use crate::{
    help::HelpTopicId,
    id::HierarchicalId,
    settings::{Settings, keys},
};

/// How far one Stretch command moves a border, in pixels.
const STRETCH_STEP: i32 = 20;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RegisterError {
    #[error("Tool Windows are off; enable Feature::ToolWindows")]
    Disabled,
    #[error("the Tool Window \"{0}\" is already registered")]
    AlreadyRegistered(String),
}

/// Something that happened to the Tool Windows, by the user or from code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToolWindowEvent {
    Shown(HierarchicalId),
    Hidden(HierarchicalId),
    /// The anchor or split changed.
    Moved(HierarchicalId),
    ViewModeChanged(HierarchicalId),
    ActiveChanged,
    /// A layout was saved, renamed or deleted.
    LayoutsChanged,
    /// The user interface should give this Tool Window the keyboard focus.
    FocusRequested(HierarchicalId),
}

/// Registers Tool Windows and knows where each one is and whether it is shown.
///
/// Functions taking the id of an unregistered Tool Window do nothing. After a
/// change, fetch [what happened](Self::take_events) and [`save`](Self::save).
#[derive(Debug, Default)]
pub struct ToolWindowManager {
    enabled: bool,
    model: Model,
    descriptors: BTreeMap<String, ToolWindowDescriptor>,
    layouts: Layouts,
    appearance: ToolWindowAppearance,
    /// The last size at each place, used unless every window has its own.
    place_sizes: [Option<u32>; 6],
    /// The share of the primary half of each anchor when both are visible.
    split_ratios: [Option<f64>; 3],
    /// Width and height of the area the Tool Windows are in.
    dock_size: (i32, i32),
    maximized: Option<String>,
    focused: Option<String>,
    last_active: Option<String>,
    events: Vec<ToolWindowEvent>,
    arrangement_changed: bool,
    layouts_changed: bool,
}

impl ToolWindowManager {
    /// Restores the arrangement and the layouts saved by an earlier session.
    /// A manager that is not `enabled` refuses every registration.
    pub fn new(enabled: bool, versionable: &dyn Settings, unversionable: &dyn Settings) -> Self {
        let mut manager = Self {
            enabled,
            appearance: ToolWindowAppearance::load(versionable),
            ..Self::default()
        };
        if let Some(stored) = unversionable.value(&keys::tool_windows_state()) {
            match arrangement::from_json(&stored) {
                Ok(arrangement) => manager.model.set_remembered(arrangement),
                Err(error) => log::warn!(
                    "Ignoring the stored Tool Window arrangement because {error}; starting with the \
                     Default arrangement"
                ),
            }
        }
        if let Some(stored) = unversionable.value(&keys::tool_window_layouts()) {
            match Layouts::from_json(&stored) {
                Ok(layouts) => manager.layouts = layouts,
                Err(error) => log::warn!(
                    "Ignoring the stored Tool Window Layouts because {error}; starting without \
                     saved layouts"
                ),
            }
        }
        manager
    }

    /// Registers a Tool Window. If its id was known before, its last state is
    /// restored instead of the descriptor's defaults.
    pub fn register(&mut self, descriptor: ToolWindowDescriptor) -> Result<(), RegisterError> {
        let name = descriptor.id.name();
        if !self.enabled {
            return Err(RegisterError::Disabled);
        }
        if self.model.contains(&name) {
            return Err(RegisterError::AlreadyRegistered(name));
        }
        let initial = self.model.add(&name, descriptor.default_state());
        let id = descriptor.id.clone();
        self.descriptors.insert(name, descriptor);
        self.arrangement_changed = true;
        if initial.visible {
            self.show(&id);
        }
        Ok(())
    }

    /// Removes a Tool Window; its state is remembered.
    pub fn unregister(&mut self, id: &HierarchicalId) -> bool {
        let name = id.name();
        if self.descriptors.remove(&name).is_none() {
            return false;
        }
        let was_visible = self.is_visible(id);
        let was_active = self.model.active() == Some(&name);
        self.model.remove(&name);
        self.maximized.take_if(|maximized| *maximized == name);
        self.focused.take_if(|focused| *focused == name);
        self.arrangement_changed = true;
        if was_visible {
            self.events.push(ToolWindowEvent::Hidden(id.clone()));
        }
        if was_active {
            self.events.push(ToolWindowEvent::ActiveChanged);
        }
        true
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn is_registered(&self, id: &HierarchicalId) -> bool {
        self.model.contains(&id.name())
    }

    /// The registered Tool Windows in registration order.
    pub fn descriptors(&self) -> impl Iterator<Item = &ToolWindowDescriptor> {
        self.model
            .ids()
            .iter()
            .filter_map(|name| self.descriptors.get(name))
    }

    pub fn descriptor(&self, id: &HierarchicalId) -> Option<&ToolWindowDescriptor> {
        self.descriptors.get(&id.name())
    }

    pub fn help_topics(&self) -> impl Iterator<Item = &HelpTopicId> {
        self.descriptors()
            .map(|descriptor| &descriptor.help_topic)
            .filter(|t| !t.is_empty())
    }

    pub fn state(&self, id: &HierarchicalId) -> Option<&State> {
        self.model.state(&id.name())
    }

    pub fn is_visible(&self, id: &HierarchicalId) -> bool {
        self.state(id).is_some_and(|state| state.visible)
    }

    /// The visible Tool Windows and their states.
    pub fn visible(&self) -> impl Iterator<Item = (&str, &State)> {
        self.model
            .ids()
            .iter()
            .filter_map(|id| Some((id.as_str(), self.model.state(id)?)))
            .filter(|(_, state)| state.visible)
    }

    /// The visible Tool Window that has the keyboard focus, or last had it.
    pub fn active(&self) -> Option<&HierarchicalId> {
        Some(&self.descriptors.get(self.model.active()?)?.id)
    }

    /// What the activate action and its shortcut do: shows and focuses a
    /// hidden Tool Window, focuses a visible one, hides a focused one.
    pub fn activate(&mut self, id: &HierarchicalId) {
        if !self.is_registered(id) {
            return;
        }
        self.set_removed_from_bar(id, false);
        if !self.is_visible(id) {
            self.show(id);
        } else if self.has_focus(id) {
            self.hide(id);
            return;
        }
        self.request_focus(id);
    }

    /// What a click on the bar button does: hides a visible Tool Window, shows
    /// and focuses a hidden one.
    pub fn toggle(&mut self, id: &HierarchicalId) {
        if self.is_visible(id) {
            self.hide(id)
        } else {
            self.activate(id)
        }
    }

    /// Shows a Tool Window without focusing it, hiding the one at its place.
    pub fn show(&mut self, id: &HierarchicalId) {
        let name = id.name();
        let Some(state) = self
            .model
            .state(&name)
            .copied()
            .filter(|state| !state.visible)
        else {
            return;
        };
        self.clear_maximized();
        if let Some(replaced) = self.model.visible_at(state.place).map(str::to_owned) {
            self.hide_by_name(&replaced);
        }
        self.take_size_at(&name, state.place);
        if let Some(state) = self.model.state_mut(&name) {
            state.visible = true;
        }
        self.arrangement_changed = true;
        self.events.push(ToolWindowEvent::Shown(id.clone()));
    }

    /// Settles the size a window gets when it appears at `place`.
    fn take_size_at(&mut self, name: &str, place: Place) {
        let own = self.model.state(name).and_then(|state| state.size);
        let stacked_sibling = self.stacked_sibling(place);
        let sibling_size = stacked_sibling
            .as_deref()
            .and_then(|sibling| self.model.state(sibling))
            .and_then(|state| state.size);
        let size = if self.appearance.size_per_tool_window {
            own.or(sibling_size)
        } else {
            self.place_sizes[place.index()].or(own).or(sibling_size)
        };
        for name in stacked_sibling.iter().map(String::as_str).chain([name]) {
            if let Some(state) = self.model.state_mut(name) {
                state.size = size;
            }
        }
    }

    /// The docked window that shares its size with the one at `place`.
    fn stacked_sibling(&self, place: Place) -> Option<String> {
        if self.appearance.side_by_side(place.anchor) {
            return None;
        }
        let sibling = self.model.visible_at(place.sibling())?;
        let pinned = self.model.state(sibling)?.view_mode == ViewMode::DockPinned;
        pinned.then(|| sibling.to_owned())
    }

    pub fn hide(&mut self, id: &HierarchicalId) {
        self.hide_by_name(&id.name());
    }

    fn hide_by_name(&mut self, name: &str) {
        let was_active = self.model.active() == Some(name);
        if !self.model.hide(name) {
            return;
        }
        self.remember_place_size(name);
        if self.maximized.as_deref() == Some(name) {
            self.maximized = None;
        }
        self.focused.take_if(|focused| focused == name);
        self.arrangement_changed = true;
        if let Some(descriptor) = self.descriptors.get(name) {
            self.events
                .push(ToolWindowEvent::Hidden(descriptor.id.clone()));
        }
        if was_active {
            self.events.push(ToolWindowEvent::ActiveChanged);
        }
    }

    fn remember_place_size(&mut self, name: &str) {
        if let Some(state) = self.model.state(name) {
            self.place_sizes[state.place.index()] = state.size;
        }
    }

    /// Hides every visible Tool Window whose anchor `matches`.
    pub fn hide_where(&mut self, matches: impl Fn(Anchor) -> bool) {
        let names: Vec<_> = self
            .visible()
            .filter(|(_, state)| matches(state.place.anchor))
            .map(|(name, _)| name.to_owned())
            .collect();
        for name in names {
            self.hide_by_name(&name);
        }
    }

    pub fn any_visible_where(&self, matches: impl Fn(Anchor) -> bool) -> bool {
        self.visible().any(|(_, state)| matches(state.place.anchor))
    }

    /// Moves a Tool Window. A visible one stays visible and hides the one at
    /// its new place.
    pub fn move_to(&mut self, id: &HierarchicalId, place: Place) {
        let name = id.name();
        let Some(state) = self
            .model
            .state(&name)
            .copied()
            .filter(|state| state.place != place)
        else {
            return;
        };
        if self.maximized.as_deref() == Some(&name) {
            self.maximized = None;
        }
        if state.visible
            && let Some(replaced) = self.model.visible_at(place).map(str::to_owned)
        {
            self.hide_by_name(&replaced);
        }
        let turned = (state.place.anchor == Anchor::Bottom) != (place.anchor == Anchor::Bottom);
        if let Some(state) = self.model.state_mut(&name) {
            state.place = place;
            if turned {
                state.size = None;
            }
        }
        if state.visible {
            self.take_size_at(&name, place);
        }
        self.arrangement_changed = true;
        self.events.push(ToolWindowEvent::Moved(id.clone()));
    }

    /// What dropping a dragged Tool Window does: moves it and focuses it.
    pub fn drop_at(&mut self, id: &HierarchicalId, place: Place) {
        self.move_to(id, place);
        if self.is_visible(id) {
            self.request_focus(id);
        }
    }

    pub fn set_view_mode(&mut self, id: &HierarchicalId, mode: ViewMode) {
        let name = id.name();
        let Some(state) = self
            .model
            .state_mut(&name)
            .filter(|state| state.view_mode != mode)
        else {
            return;
        };
        state.view_mode = mode;
        if self.maximized.as_deref() == Some(&name) {
            self.maximized = None;
        }
        self.arrangement_changed = true;
        self.events
            .push(ToolWindowEvent::ViewModeChanged(id.clone()));
        if self.has_focus(id) {
            self.events
                .push(ToolWindowEvent::FocusRequested(id.clone()));
        }
    }

    /// What "Remove from Sidebar" does: hides the window and its bar button.
    /// [Activating](Self::activate) it brings the button back.
    pub fn remove_from_bar(&mut self, id: &HierarchicalId) {
        self.hide(id);
        self.set_removed_from_bar(id, true);
    }

    fn set_removed_from_bar(&mut self, id: &HierarchicalId, removed: bool) {
        if let Some(state) = self.model.state_mut(&id.name())
            && state.removed_from_bar != removed
        {
            state.removed_from_bar = removed;
            self.arrangement_changed = true;
        }
    }

    // Focus

    fn request_focus(&mut self, id: &HierarchicalId) {
        self.set_active(&id.name());
        self.events
            .push(ToolWindowEvent::FocusRequested(id.clone()));
    }

    fn set_active(&mut self, name: &str) {
        if self.model.set_active(name) {
            self.last_active = Some(name.to_owned());
            self.events.push(ToolWindowEvent::ActiveChanged);
        }
    }

    /// The name of the Tool Window that has the keyboard focus right now.
    pub fn focused(&self) -> Option<&str> {
        self.focused.as_deref()
    }

    pub fn has_focus(&self, id: &HierarchicalId) -> bool {
        self.focused.as_deref() == Some(id.name().as_str())
    }

    /// To be called when the keyboard focus moves: into Tool Window `id`, or
    /// to something else. Hides an unpinned Tool Window that lost it.
    pub fn focus_changed(&mut self, id: Option<&HierarchicalId>) {
        let name = id.map(HierarchicalId::name);
        if self.focused == name {
            return;
        }
        let left = std::mem::replace(&mut self.focused, name.clone());
        if let Some(name) = name {
            self.set_active(&name);
        }
        if let Some(left) = left
            && self
                .model
                .state(&left)
                .is_some_and(|s| s.view_mode == ViewMode::DockUnpinned)
        {
            self.hide_by_name(&left);
        }
    }

    /// The Tool Window that was active last, whether it is still visible or
    /// not.
    pub fn last_active(&self) -> Option<&HierarchicalId> {
        Some(&self.descriptors.get(self.last_active.as_deref()?)?.id)
    }

    pub fn jump_to_last(&mut self) {
        if let Some(last) = self.last_active().cloned()
            && !(self.is_visible(&last) && self.has_focus(&last))
        {
            self.activate(&last);
        }
    }

    // Sizes

    pub fn appearance(&self) -> &ToolWindowAppearance {
        &self.appearance
    }

    pub fn set_appearance(
        &mut self,
        appearance: ToolWindowAppearance,
        settings: &mut dyn Settings,
    ) {
        appearance.store(settings);
        self.clear_maximized();
        self.appearance = appearance;
    }

    /// Tells the size of the dock, which limits what Stretch can do.
    pub fn set_dock_size(&mut self, size: (i32, i32)) {
        self.dock_size = size;
    }

    pub fn dock_size(&self) -> (i32, i32) {
        self.dock_size
    }

    /// Sets the width (at the sides) or height (at the bottom) of a visible
    /// Tool Window, and of the one it is stacked with.
    pub fn resize(&mut self, id: &HierarchicalId, size: i32) {
        let name = id.name();
        let Some(state) = self.model.state(&name).filter(|state| state.visible) else {
            return;
        };
        let place = state.place;
        let (width, height) = self.dock_size;
        let limit = if place.anchor == Anchor::Bottom {
            height
        } else {
            width
        };
        let size = size.min(limit).max(MIN_SIZE).cast_unsigned();
        let pinned = state.view_mode == ViewMode::DockPinned;
        let sibling = if pinned {
            self.stacked_sibling(place)
        } else {
            None
        };
        for name in sibling.iter().map(String::as_str).chain([name.as_str()]) {
            if let Some(state) = self.model.state_mut(name) {
                state.size = Some(size);
                self.place_sizes[state.place.index()] = Some(size);
            }
        }
        self.arrangement_changed = true;
    }

    /// The share of the anchor the primary half gets when both are visible.
    pub fn split_ratio(&self, anchor: Anchor) -> f64 {
        self.split_ratios[anchor as usize].unwrap_or(0.5)
    }

    pub fn set_split_ratio(&mut self, anchor: Anchor, ratio: f64) {
        self.split_ratios[anchor as usize] = Some(ratio.clamp(0.1, 0.9));
    }

    /// Moves the border of a docked, visible Tool Window by one step.
    pub fn stretch(&mut self, id: &HierarchicalId, direction: Stretch) {
        let Some(state) = self
            .state(id)
            .copied()
            .filter(|state| state.visible && state.view_mode == ViewMode::DockPinned)
        else {
            return;
        };
        if self.maximized.is_some() {
            return;
        }
        let Place { anchor, split } = state.place;
        let grows = match (anchor, direction) {
            (Anchor::Left, Stretch::Right)
            | (Anchor::Right, Stretch::Left)
            | (Anchor::Bottom, Stretch::Top) => Some(true),
            (Anchor::Left, Stretch::Left)
            | (Anchor::Right, Stretch::Right)
            | (Anchor::Bottom, Stretch::Bottom) => Some(false),
            _ => None,
        };
        if let Some(grows) = grows {
            let size = state.size.unwrap_or(DEFAULT_SIZE).cast_signed();
            self.resize(id, size + if grows { STRETCH_STEP } else { -STRETCH_STEP });
        } else if self.stacked_sibling(Place::new(anchor, split)).is_some() {
            // Along the anchor, the border between its halves moves.
            let (width, height) = self.dock_size;
            let length = if anchor == Anchor::Bottom {
                width
            } else {
                height
            }
            .max(1);
            let step = f64::from(STRETCH_STEP) / f64::from(length);
            let forward = matches!(direction, Stretch::Right | Stretch::Bottom);
            let ratio = self.split_ratio(anchor) + if forward { step } else { -step };
            self.set_split_ratio(anchor, ratio);
        }
    }

    /// The docked Tool Window that covers the whole dock.
    pub fn maximized(&self) -> Option<&str> {
        self.maximized.as_deref()
    }

    /// Maximizes a docked, visible Tool Window, or restores it.
    pub fn toggle_maximized(&mut self, id: &HierarchicalId) {
        let name = id.name();
        let docked = self
            .state(id)
            .is_some_and(|s| s.visible && s.view_mode == ViewMode::DockPinned);
        self.maximized = (docked && self.maximized.as_deref() != Some(&name)).then_some(name);
    }

    fn clear_maximized(&mut self) {
        self.maximized = None;
    }

    // Layouts

    pub fn layouts(&self) -> &Layouts {
        &self.layouts
    }

    /// Saves the current arrangement under a new name; false when the name is
    /// empty or taken.
    pub fn save_layout_as(&mut self, name: &str) -> bool {
        let saved = self.enabled && self.layouts.add(name, self.model.known());
        self.note_layouts_change(saved)
    }

    pub fn rename_layout(&mut self, name: &str, new_name: &str) -> bool {
        let renamed = self.layouts.rename(name, new_name);
        self.note_layouts_change(renamed)
    }

    pub fn delete_layout(&mut self, name: &str) -> bool {
        let deleted = self.layouts.remove(name);
        self.note_layouts_change(deleted)
    }

    fn note_layouts_change(&mut self, changed: bool) -> bool {
        if changed {
            self.layouts_changed = true;
            self.events.push(ToolWindowEvent::LayoutsChanged);
        }
        changed
    }

    /// Arranges all Tool Windows as the layout says; those it does not know
    /// get their defaults.
    pub fn apply_layout(&mut self, name: &str) -> bool {
        let Some(arrangement) = self.layouts.find(name).cloned().filter(|_| self.enabled) else {
            return false;
        };
        self.apply_arrangement(&arrangement);
        self.layouts.set_applied(Applied::Layout(name.to_owned()));
        self.layouts_changed = true;
        true
    }

    /// Arranges all Tool Windows as they were registered.
    pub fn apply_default_layout(&mut self) {
        self.apply_arrangement(&Arrangement::new());
        self.layouts.set_applied(Applied::Default);
        self.layouts_changed = true;
    }

    fn apply_arrangement(&mut self, target: &Arrangement) {
        self.clear_maximized();
        self.model.set_remembered(target.clone());
        let targets: Vec<_> = self
            .descriptors()
            .map(|descriptor| {
                let state = target.get(&descriptor.id.name()).copied();
                (
                    descriptor.id.clone(),
                    state.unwrap_or_else(|| descriptor.default_state()),
                )
            })
            .collect();
        // Hide first what has to go, so nothing pushes out a window that stays.
        for (id, target) in &targets {
            if self
                .state(id)
                .is_some_and(|now| now.visible && (!target.visible || now.place != target.place))
            {
                self.hide(id);
            }
        }
        for (id, target) in &targets {
            self.set_removed_from_bar(id, target.removed_from_bar);
            self.move_to(id, target.place);
            self.set_view_mode(id, target.view_mode);
            if let Some(state) = self.model.state_mut(&id.name()) {
                state.size = target.size;
            }
            self.place_sizes[target.place.index()] = target.size;
        }
        for (id, _) in targets.iter().filter(|(_, target)| target.visible) {
            self.show(id);
        }
        self.arrangement_changed = true;
    }

    // Changes

    /// What happened since the last call, in order.
    pub fn take_events(&mut self) -> Vec<ToolWindowEvent> {
        std::mem::take(&mut self.events)
    }

    /// Stores the arrangement and the layouts if they changed.
    pub fn save(&mut self, unversionable: &mut dyn Settings) {
        if !self.enabled {
            return;
        }
        if std::mem::take(&mut self.arrangement_changed) {
            unversionable.set_value(&keys::tool_windows_state(), self.arrangement_json());
        }
        if std::mem::take(&mut self.layouts_changed) {
            unversionable.set_value(&keys::tool_window_layouts(), self.layouts.to_json());
        }
    }

    fn arrangement_json(&self) -> Value {
        arrangement::to_json(&self.model.known())
    }
}

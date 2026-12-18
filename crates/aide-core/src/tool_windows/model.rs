//! Which Tool Windows there are, where they live and which one is active.

use std::collections::BTreeMap;

use super::{Place, ViewMode};

/// What is saved about a Tool Window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub place: Place,
    pub visible: bool,
    /// Width at the sides, height at the bottom; `None` for the default.
    pub size: Option<u32>,
    pub removed_from_bar: bool,
    pub view_mode: ViewMode,
}

#[derive(Debug, Default)]
pub struct Model {
    order: Vec<String>,
    states: BTreeMap<String, State>,
    /// States of Tool Windows that are not registered (any more, or yet).
    remembered: BTreeMap<String, State>,
    active: Option<String>,
}

impl Model {
    /// Adds a hidden Tool Window and returns the state it should get: the
    /// remembered one, or else `defaults`.
    pub fn add(&mut self, id: &str, defaults: State) -> State {
        let initial = self.remembered.remove(id).unwrap_or(defaults);
        self.order.push(id.to_owned());
        self.states.insert(
            id.to_owned(),
            State {
                visible: false,
                ..initial
            },
        );
        initial
    }

    /// Removes a Tool Window and remembers its state.
    pub fn remove(&mut self, id: &str) {
        if let Some(state) = self.states.remove(id) {
            self.remembered.insert(id.to_owned(), state);
            self.order.retain(|other| other != id);
            self.active.take_if(|active| active == id);
        }
    }

    pub fn contains(&self, id: &str) -> bool {
        self.states.contains_key(id)
    }

    /// Replaces what is remembered about unregistered Tool Windows.
    pub fn set_remembered(&mut self, states: impl IntoIterator<Item = (String, State)>) {
        self.remembered = states
            .into_iter()
            .filter(|(id, _)| !self.contains(id))
            .collect();
    }

    /// The states of all Tool Windows, registered or remembered.
    pub fn known(&self) -> BTreeMap<String, State> {
        let mut known = self.remembered.clone();
        known.extend(self.states.iter().map(|(id, state)| (id.clone(), *state)));
        known
    }

    /// The registered Tool Windows in registration order.
    pub fn ids(&self) -> &[String] {
        &self.order
    }

    pub fn state(&self, id: &str) -> Option<&State> {
        self.states.get(id)
    }

    pub fn state_mut(&mut self, id: &str) -> Option<&mut State> {
        self.states.get_mut(id)
    }

    /// The visible Tool Window at `place`.
    pub fn visible_at(&self, place: Place) -> Option<&str> {
        self.states
            .iter()
            .find(|(_, state)| state.visible && state.place == place)
            .map(|(id, _)| id.as_str())
    }

    /// Hides a Tool Window; false when it was not visible.
    pub fn hide(&mut self, id: &str) -> bool {
        let Some(state) = self.states.get_mut(id).filter(|state| state.visible) else {
            return false;
        };
        state.visible = false;
        self.active.take_if(|active| active == id);
        true
    }

    pub fn active(&self) -> Option<&str> {
        self.active.as_deref()
    }

    /// Makes a visible Tool Window the active one; false when nothing changed.
    pub fn set_active(&mut self, id: &str) -> bool {
        let visible = self.states.get(id).is_some_and(|state| state.visible);
        if !visible || self.active() == Some(id) {
            return false;
        }
        self.active = Some(id.to_owned());
        true
    }
}

//! The saved form of where all Tool Windows are.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use super::{Anchor, Place, Split, State, ViewMode};

pub(super) const VERSION: u64 = 1;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ReadError {
    #[error("the version is not {VERSION}")]
    Version,
    #[error("it is not readable: {0}")]
    Unreadable(String),
    #[error("the layout name \"{0}\" is empty or not unique")]
    LayoutName(String),
}

/// The states of all known Tool Windows by the names of their ids.
pub type Arrangement = BTreeMap<String, State>;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedState {
    anchor: Anchor,
    split: Split,
    visible: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<std::num::NonZeroU32>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    removed_from_bar: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    view_mode: ViewMode,
}

fn is_default(mode: &ViewMode) -> bool {
    *mode == ViewMode::default()
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    version: u64,
    tool_windows: BTreeMap<String, SavedState>,
}

pub(super) fn check_version(json: &Value) -> Result<(), ReadError> {
    let version = json.get("version").and_then(Value::as_u64);
    if version == Some(VERSION) {
        Ok(())
    } else {
        Err(ReadError::Version)
    }
}

pub fn to_json(arrangement: &Arrangement) -> Value {
    let tool_windows = arrangement
        .iter()
        .map(|(id, state)| {
            let saved = SavedState {
                anchor: state.place.anchor,
                split: state.place.split,
                visible: state.visible,
                size: state.size.and_then(std::num::NonZeroU32::new),
                removed_from_bar: state.removed_from_bar,
                view_mode: state.view_mode,
            };
            (id.clone(), saved)
        })
        .collect();
    serde_json::to_value(Saved {
        version: VERSION,
        tool_windows,
    })
    .unwrap_or_default()
}

pub fn from_json(json: &Value) -> Result<Arrangement, ReadError> {
    check_version(json)?;
    let saved =
        Saved::deserialize(json).map_err(|error| ReadError::Unreadable(error.to_string()))?;
    let states = saved.tool_windows.into_iter().map(|(id, saved)| {
        let state = State {
            place: Place::new(saved.anchor, saved.split),
            visible: saved.visible,
            size: saved.size.map(Into::into),
            removed_from_bar: saved.removed_from_bar,
            view_mode: saved.view_mode,
        };
        (id, state)
    });
    Ok(states.collect())
}

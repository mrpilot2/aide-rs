//! What the native side and the user interface send each other.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    about::{AideInformation, SystemInformation},
    logging::LogRecord,
};

/// Event with a [`LogRecord`]: something was logged.
pub const EVENT_LOG: &str = "aide://log";
/// Event without payload: the user wants to close the main window.
pub const EVENT_CLOSE_REQUESTED: &str = "aide://close-requested";
/// Event with a `bool`: the main window entered or left full screen.
pub const EVENT_FULLSCREEN: &str = "aide://fullscreen";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsScope {
    Versionable,
    Unversionable,
}

/// Everything the user interface needs before it can start.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bootstrap {
    pub versionable: BTreeMap<String, Value>,
    pub unversionable: BTreeMap<String, Value>,
    pub log_records: Vec<LogRecord>,
    pub information: AideInformation,
    pub system: SystemInformation,
    pub file_manager: String,
    pub fullscreen: bool,
}

/// Changed settings; `None` removes the key.
pub type SettingsChanges = BTreeMap<String, Option<Value>>;

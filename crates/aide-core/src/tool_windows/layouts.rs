//! Tool Window Layouts: named, saved arrangements.

use serde_json::{Value, json};

use super::arrangement::{self, Arrangement, ReadError, VERSION, check_version};

/// The layout that was applied last.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Applied {
    /// None so far, or one that was deleted since.
    #[default]
    Nothing,
    Default,
    Layout(String),
}

/// The saved layouts in the order they were saved. Names are trimmed, not
/// empty and unique.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layouts {
    layouts: Vec<(String, Arrangement)>,
    applied: Applied,
}

impl Layouts {
    pub fn names(&self) -> Vec<String> {
        self.layouts.iter().map(|(name, _)| name.clone()).collect()
    }

    pub fn find(&self, name: &str) -> Option<&Arrangement> {
        self.layouts
            .iter()
            .find(|(other, _)| other == name)
            .map(|(_, arrangement)| arrangement)
    }

    pub fn is_available(&self, name: &str) -> bool {
        let name = name.trim();
        !name.is_empty() && self.find(name).is_none()
    }

    pub fn add(&mut self, name: &str, arrangement: Arrangement) -> bool {
        let available = self.is_available(name);
        if available {
            self.layouts.push((name.trim().to_owned(), arrangement));
        }
        available
    }

    pub fn rename(&mut self, name: &str, new_name: &str) -> bool {
        let new_name = new_name.trim();
        if new_name != name && !self.is_available(new_name) {
            return false;
        }
        let Some((current, _)) = self.layouts.iter_mut().find(|(other, _)| other == name) else {
            return false;
        };
        *current = new_name.to_owned();
        if self.applied == Applied::Layout(name.to_owned()) {
            self.applied = Applied::Layout(new_name.to_owned());
        }
        true
    }

    pub fn remove(&mut self, name: &str) -> bool {
        let count = self.layouts.len();
        self.layouts.retain(|(other, _)| other != name);
        if self.applied == Applied::Layout(name.to_owned()) {
            self.applied = Applied::Nothing;
        }
        self.layouts.len() < count
    }

    pub fn applied(&self) -> &Applied {
        &self.applied
    }

    pub fn set_applied(&mut self, applied: Applied) {
        self.applied = applied;
    }

    pub fn to_json(&self) -> Value {
        let layouts: Vec<_> = self
            .layouts
            .iter()
            .map(
                |(name, states)| json!({"name": name, "arrangement": arrangement::to_json(states)}),
            )
            .collect();
        let mut root = json!({"version": VERSION, "layouts": layouts});
        match &self.applied {
            Applied::Nothing => {}
            Applied::Default => root["applied"] = json!("default"),
            Applied::Layout(name) => root["applied"] = json!({"layout": name}),
        }
        root
    }

    pub fn from_json(json: &Value) -> Result<Self, ReadError> {
        check_version(json)?;
        let saved = json["layouts"]
            .as_array()
            .ok_or_else(|| ReadError::Unreadable("there are no layouts".into()))?;
        let mut layouts = Self::default();
        for layout in saved {
            let name = layout["name"].as_str().unwrap_or_default();
            if !layouts.add(name, arrangement::from_json(&layout["arrangement"])?) {
                return Err(ReadError::LayoutName(name.to_owned()));
            }
        }
        if json["applied"] == "default" {
            layouts.applied = Applied::Default;
        } else if let Some(name) = json["applied"]["layout"].as_str()
            && layouts.find(name).is_some()
        {
            layouts.applied = Applied::Layout(name.to_owned());
        }
        Ok(layouts)
    }
}

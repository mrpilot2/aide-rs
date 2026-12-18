//! Help Topics and the URLs they resolve to.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use url::Url;

use crate::config::{ApplicationConfig, Feature};

/// Identifies a Help Topic by a relative path, e.g. `keymap` or `settings/keymap`.
///
/// The default value is the empty topic: "no help here".
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HelpTopicId(String);

impl HelpTopicId {
    /// An invalid id (absolute, with `..` segments, `?` or `#`) logs a warning and
    /// yields the empty topic.
    pub fn new(id: impl Into<String>) -> Self {
        let id = id.into();
        if id.starts_with('/') || id.contains(['?', '#']) || id.split('/').any(|s| s == "..") {
            log::warn!(
                "Ignoring invalid help topic id \"{id}\": it must be a relative path without a \
                 leading '/', '..' segments, '?' or '#'"
            );
            return Self::default();
        }
        Self(id)
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for HelpTopicId {
    fn from(id: &str) -> Self {
        Self::new(id)
    }
}

/// Resolves Help Topics to URLs according to an [`ApplicationConfig`].
#[derive(Default)]
pub struct HelpResolver {
    warned_undeclared: BTreeSet<HelpTopicId>,
}

impl HelpResolver {
    /// Whether the help system is on: enabled and with a Help Base URL.
    pub fn is_active(config: &ApplicationConfig) -> bool {
        config.is_enabled(Feature::Help) && config.help_base_url().is_some()
    }

    /// Whether [`topic_url`](Self::topic_url) has a URL for `id`.
    pub fn is_available(config: &ApplicationConfig, id: &HelpTopicId) -> bool {
        Self::topic_url(config, id).is_some()
    }

    /// `<Help Base URL>/<topic id>/` after any remap; `None` when help is
    /// inactive or the topic is empty or disabled.
    pub fn topic_url(config: &ApplicationConfig, id: &HelpTopicId) -> Option<Url> {
        let mut url = Self::contents_url(config)?;
        let topic = Self::resolve(config, id)?;
        let path = format!("{}{}/", url.path(), topic.as_str());
        url.set_path(&path);
        Some(url)
    }

    /// The Help Base URL itself; `None` when help is inactive.
    pub fn contents_url(config: &ApplicationConfig) -> Option<Url> {
        if !config.is_enabled(Feature::Help) {
            return None;
        }
        let mut url = config.help_base_url()?.clone();
        if !url.path().ends_with('/') {
            let path = format!("{}/", url.path());
            url.set_path(&path);
        }
        Some(url)
    }

    /// The URL Context Help opens: the topic's page, or else Help Contents.
    /// Warns once about each topic missing from `declared`.
    pub fn context_url(
        &mut self,
        config: &ApplicationConfig,
        id: &HelpTopicId,
        declared: &[HelpTopicId],
    ) -> Option<Url> {
        if !id.is_empty() && !declared.contains(id) && self.warned_undeclared.insert(id.clone()) {
            log::warn!(
                "Context Help resolved to the Help Topic '{}', which was never declared; declare \
                 it with ApplicationConfig::declare_help_topic() so declared_help_topics() lists it",
                id.as_str()
            );
        }
        Self::topic_url(config, id).or_else(|| Self::contents_url(config))
    }

    /// Every topic in `declared` the application can open: disabled ones dropped,
    /// remaps applied, sorted and without duplicates.
    pub fn reachable(config: &ApplicationConfig, declared: &[HelpTopicId]) -> Vec<HelpTopicId> {
        let topics: BTreeSet<_> = declared
            .iter()
            .filter_map(|id| Self::resolve(config, id))
            .collect();
        topics.into_iter().collect()
    }

    fn resolve(config: &ApplicationConfig, id: &HelpTopicId) -> Option<HelpTopicId> {
        if id.is_empty() || config.is_help_topic_disabled(id) {
            return None;
        }
        Some(config.remapped_help_topic(id))
    }
}

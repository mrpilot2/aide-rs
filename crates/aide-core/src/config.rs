//! What an application switches on and configures before it starts.

use std::collections::{BTreeMap, BTreeSet};

use url::Url;

use crate::help::HelpTopicId;

/// Built-in features a client can switch on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Feature {
    /// View → Full Screen, bound to F11. On by default.
    ViewFullscreenAction,
    /// Help → "Show Log in <File Manager>". Off by default: only useful in
    /// applications for developers.
    ShowLogInFileManagerAction,
    /// Help → "Report Bug in aIDE". Off by default, for the same reason.
    ReportBugAction,
    /// The web-based help system. On by default, but only active once a Help
    /// Base URL is set.
    Help,
    /// Tool Windows around the central area. Off by default.
    ToolWindows,
}

impl Feature {
    const fn default_enabled(self) -> bool {
        matches!(self, Self::ViewFullscreenAction | Self::Help)
    }
}

/// The client's configuration of aIDE; a plain value with chainable setters.
#[derive(Clone, Debug, Default)]
pub struct ApplicationConfig {
    name: String,
    version: String,
    overrides: BTreeMap<Feature, bool>,
    help_base_url: Option<Url>,
    remaps: BTreeMap<HelpTopicId, HelpTopicId>,
    disabled: BTreeSet<HelpTopicId>,
    declared: BTreeSet<HelpTopicId>,
}

impl ApplicationConfig {
    /// `name` and `version` of the client application; the version tells
    /// [first runs after an upgrade](crate::got_it::is_first_run_after_upgrade).
    pub fn new(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: version.into(),
            ..Self::default()
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    #[must_use]
    pub fn enable(mut self, feature: Feature, enabled: bool) -> Self {
        self.overrides.insert(feature, enabled);
        self
    }

    pub fn is_enabled(&self, feature: Feature) -> bool {
        self.overrides
            .get(&feature)
            .copied()
            .unwrap_or(feature.default_enabled())
    }

    /// Sets the root of the client's web help. An unusable URL logs a warning
    /// and leaves help inactive.
    #[must_use]
    pub fn with_help_base_url(mut self, base: &str) -> Self {
        self.help_base_url = Url::parse(base)
            .inspect_err(|error| log::warn!("Ignoring the Help Base URL \"{base}\": {error}"))
            .ok()
            .filter(|url| !url.cannot_be_a_base());
        self
    }

    pub fn help_base_url(&self) -> Option<&Url> {
        self.help_base_url.as_ref()
    }

    /// Sends `source` to the page of `target`. Remaps apply one step only, and the
    /// last one for a source wins. An empty target is ignored with a warning.
    #[must_use]
    pub fn remap_help_topic(mut self, source: HelpTopicId, target: HelpTopicId) -> Self {
        if target.is_empty() {
            log::warn!(
                "Ignoring remap of help topic '{}' onto an empty id: a remap only redirects a \
                 topic; use disable_help_topic() to turn its help off",
                source.as_str()
            );
        } else {
            self.remaps.insert(source, target);
        }
        self
    }

    pub fn remapped_help_topic(&self, id: &HelpTopicId) -> HelpTopicId {
        self.remaps.get(id).unwrap_or(id).clone()
    }

    /// Turns help off for `id`, checked before any remap.
    #[must_use]
    pub fn disable_help_topic(mut self, id: HelpTopicId) -> Self {
        self.disabled.insert(id);
        self
    }

    pub fn is_help_topic_disabled(&self, id: &HelpTopicId) -> bool {
        self.disabled.contains(id)
    }

    /// Declares a topic that only a view carries, so it is listed even before
    /// the view exists. Settings pages and tool windows declare their own.
    #[must_use]
    pub fn declare_help_topic(mut self, id: HelpTopicId) -> Self {
        if !id.is_empty() {
            self.declared.insert(id);
        }
        self
    }

    pub fn declared_help_topics(&self) -> impl Iterator<Item = &HelpTopicId> {
        self.declared.iter()
    }
}

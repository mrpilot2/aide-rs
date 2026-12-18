//! Tool Windows: dockable panels around the central area.
//!
//! Each Tool Window lives at one of six [places](Place) and only one per place
//! is visible. [`ToolWindowManager`] holds all state; [`layout::compute`] turns
//! it into rectangles, so a user interface only has to draw them.

pub mod appearance;
pub mod arrangement;
pub mod drop;
pub mod layout;
pub mod layouts;
mod manager;
mod model;

use serde::{Deserialize, Serialize};

use crate::{help::HelpTopicId, i18n::tr, id::HierarchicalId};

pub use appearance::ToolWindowAppearance;
pub use manager::{RegisterError, ToolWindowEvent, ToolWindowManager};
pub use model::State;

/// The main-window edge a Tool Window belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Anchor {
    Left,
    Right,
    Bottom,
}

impl Anchor {
    pub const ALL: [Self; 3] = [Self::Left, Self::Right, Self::Bottom];
}

/// The half of an [`Anchor`]: top or bottom at the sides, left or right at the
/// bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Split {
    Primary,
    Secondary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Place {
    pub anchor: Anchor,
    pub split: Split,
}

impl Place {
    pub const ALL: [Self; 6] = [
        Self::new(Anchor::Left, Split::Primary),
        Self::new(Anchor::Left, Split::Secondary),
        Self::new(Anchor::Right, Split::Primary),
        Self::new(Anchor::Right, Split::Secondary),
        Self::new(Anchor::Bottom, Split::Primary),
        Self::new(Anchor::Bottom, Split::Secondary),
    ];

    pub const fn new(anchor: Anchor, split: Split) -> Self {
        Self { anchor, split }
    }

    /// The other half of the same anchor.
    #[must_use]
    pub const fn sibling(self) -> Self {
        let split = match self.split {
            Split::Primary => Split::Secondary,
            Split::Secondary => Split::Primary,
        };
        Self { split, ..self }
    }

    pub(crate) const fn index(self) -> usize {
        2 * self.anchor as usize + self.split as usize
    }

    /// The untranslated name, e.g. `Left Top`; also used in action ids.
    pub const fn name(self) -> &'static str {
        match (self.anchor, self.split) {
            (Anchor::Left, Split::Primary) => "Left Top",
            (Anchor::Left, Split::Secondary) => "Left Bottom",
            (Anchor::Right, Split::Primary) => "Right Top",
            (Anchor::Right, Split::Secondary) => "Right Bottom",
            (Anchor::Bottom, Split::Primary) => "Bottom Left",
            (Anchor::Bottom, Split::Secondary) => "Bottom Right",
        }
    }

    pub fn label(self) -> String {
        tr("ToolWindowLabels", self.name())
    }
}

/// How a Tool Window is presented relative to the central area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ViewMode {
    /// Docked; stays open until hidden.
    #[default]
    DockPinned,
    /// Covers the central area and hides when it loses the focus.
    DockUnpinned,
    /// Floats above the docked windows.
    Float,
    /// Like `Float`, but may be covered by floating windows.
    Window,
}

impl ViewMode {
    pub const ALL: [Self; 4] = [
        Self::DockPinned,
        Self::DockUnpinned,
        Self::Float,
        Self::Window,
    ];

    pub const fn is_floating(self) -> bool {
        matches!(self, Self::Float | Self::Window)
    }

    /// The untranslated name; also used in action ids.
    pub const fn name(self) -> &'static str {
        match self {
            Self::DockPinned => "Dock Pinned",
            Self::DockUnpinned => "Dock Unpinned",
            Self::Float => "Float",
            Self::Window => "Window",
        }
    }

    pub fn label(self) -> String {
        tr("ToolWindowLabels", self.name())
    }
}

/// The direction the Stretch commands move a Tool Window's border.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stretch {
    Left,
    Right,
    Top,
    Bottom,
}

impl Stretch {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Top, Self::Bottom];

    /// The untranslated name; also used in action ids.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Left => "Stretch to Left",
            Self::Right => "Stretch to Right",
            Self::Top => "Stretch to Top",
            Self::Bottom => "Stretch to Bottom",
        }
    }

    pub fn label(self) -> String {
        tr("ToolWindowLabels", self.name())
    }

    pub const fn default_shortcut(self) -> &'static str {
        match self {
            Self::Left => "Ctrl+Shift+Left",
            Self::Right => "Ctrl+Shift+Right",
            Self::Top => "Ctrl+Shift+Up",
            Self::Bottom => "Ctrl+Shift+Down",
        }
    }
}

/// How a Tool Window is registered: its identity and its defaults.
#[derive(Clone, Debug, PartialEq)]
pub struct ToolWindowDescriptor {
    pub id: HierarchicalId,
    pub title: String,
    pub icon: Option<String>,
    pub default_place: Place,
    pub initially_visible: bool,
    /// Width at the sides, height at the bottom, in pixels.
    pub initial_size: Option<u32>,
    /// Shortcut of the activate action, e.g. `Alt+1`.
    pub default_shortcut: Option<String>,
    pub help_topic: HelpTopicId,
}

impl ToolWindowDescriptor {
    /// A Tool Window at Left, Primary, initially hidden.
    pub fn new(id: impl Into<HierarchicalId>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            icon: None,
            default_place: Place::new(Anchor::Left, Split::Primary),
            initially_visible: false,
            initial_size: None,
            default_shortcut: None,
            help_topic: HelpTopicId::default(),
        }
    }

    #[must_use]
    pub fn icon(mut self, name: impl Into<String>) -> Self {
        self.icon = Some(name.into());
        self
    }

    #[must_use]
    pub fn place(mut self, anchor: Anchor, split: Split) -> Self {
        self.default_place = Place::new(anchor, split);
        self
    }

    #[must_use]
    pub fn initially_visible(mut self, visible: bool) -> Self {
        self.initially_visible = visible;
        self
    }

    #[must_use]
    pub fn initial_size(mut self, pixels: u32) -> Self {
        self.initial_size = Some(pixels);
        self
    }

    #[must_use]
    pub fn shortcut(mut self, keys: impl Into<String>) -> Self {
        self.default_shortcut = Some(keys.into());
        self
    }

    #[must_use]
    pub fn help_topic(mut self, topic: impl Into<HelpTopicId>) -> Self {
        self.help_topic = topic.into();
        self
    }

    pub(crate) fn default_state(&self) -> State {
        State {
            place: self.default_place,
            visible: self.initially_visible,
            size: self.initial_size,
            removed_from_bar: false,
            view_mode: ViewMode::DockPinned,
        }
    }
}

/// The id of the action that activates Tool Window `id`.
pub fn activate_action_id(id: &HierarchicalId) -> HierarchicalId {
    crate::constants::window_tool_windows().join(id)
}

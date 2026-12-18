//! Notifications: groups, the log and how each one pops up.

use std::{collections::BTreeMap, rc::Rc};

use chrono::{NaiveDateTime, TimeDelta};
use serde::{Deserialize, Serialize};

use crate::{
    i18n::{args, tr},
    id::HierarchicalId,
    settings::Settings,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NotificationType {
    #[default]
    Information,
    Success,
    Warning,
    Error,
}

/// How a notification pops up; every notification is logged regardless.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayType {
    #[default]
    None,
    /// Closes itself after a while.
    Balloon,
    /// Stays until the user closes it.
    StickyBalloon,
}

impl DisplayType {
    pub const ALL: [Self; 3] = [Self::None, Self::Balloon, Self::StickyBalloon];

    pub fn label(self) -> String {
        let label = match self {
            Self::None => "None",
            Self::Balloon => "Balloon",
            Self::StickyBalloon => "Sticky balloon",
        };
        tr("NotificationGroupTableModel", label)
    }
}

/// The corner of the main window balloons appear in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BalloonPlacement {
    #[default]
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
}

impl BalloonPlacement {
    pub const ALL: [Self; 4] = [
        Self::BottomRight,
        Self::BottomLeft,
        Self::TopRight,
        Self::TopLeft,
    ];

    pub fn label(self) -> String {
        let label = match self {
            Self::BottomRight => "Bottom right",
            Self::BottomLeft => "Bottom left",
            Self::TopRight => "Top right",
            Self::TopLeft => "Top left",
        };
        tr("NotificationsSettingsPage", label)
    }
}

/// Something the user can do about a notification.
#[derive(Clone)]
pub struct NotificationAction {
    pub title: String,
    pub handler: Rc<dyn Fn()>,
}

impl NotificationAction {
    pub fn new(title: impl Into<String>, handler: impl Fn() + 'static) -> Self {
        Self {
            title: title.into(),
            handler: Rc::new(handler),
        }
    }
}

/// A notification to post.
#[derive(Clone)]
pub struct Notification {
    pub group: HierarchicalId,
    pub kind: NotificationType,
    pub title: String,
    pub content: String,
    pub actions: Vec<NotificationAction>,
}

/// Notifications that share settings.
#[derive(Clone, Debug, PartialEq)]
pub struct NotificationGroup {
    pub id: HierarchicalId,
    /// Shown instead of the id when not empty.
    pub display_name: String,
    pub default_display_type: DisplayType,
}

impl NotificationGroup {
    pub fn label(&self) -> String {
        if self.display_name.is_empty() {
            self.id.name()
        } else {
            format!("{} ({})", self.display_name, self.id)
        }
    }
}

pub type NotificationId = u64;

/// A posted notification.
#[derive(Clone)]
pub struct LogEntry {
    pub id: NotificationId,
    pub timestamp: NaiveDateTime,
    pub notification: Notification,
    /// How it popped up, decided when it was posted.
    pub display_type: DisplayType,
    pub read: bool,
}

pub mod keys {
    use crate::id::HierarchicalId;

    pub fn do_not_disturb() -> HierarchicalId {
        ["notifications", "doNotDisturb"].into()
    }
    pub fn balloon_placement() -> HierarchicalId {
        ["notifications", "balloonPlacement"].into()
    }
    pub fn display_type(group: &HierarchicalId) -> HierarchicalId {
        HierarchicalId::new("notifications")
            .join(group)
            .level("displayType")
    }
}

/// How notifications of `group` pop up by the user's settings, ignoring Do Not
/// Disturb.
pub fn configured_display_type(group: &NotificationGroup, settings: &dyn Settings) -> DisplayType {
    settings
        .get(&keys::display_type(&group.id))
        .unwrap_or(group.default_display_type)
}

#[derive(Default)]
pub struct NotificationManager {
    groups: BTreeMap<HierarchicalId, NotificationGroup>,
    log: BTreeMap<NotificationId, LogEntry>,
    last_id: NotificationId,
    has_unread: bool,
}

impl NotificationManager {
    /// Registers a group, replacing one with the same id.
    pub fn register_group(&mut self, group: NotificationGroup) {
        self.groups.insert(group.id.clone(), group);
    }

    pub fn group(&self, id: &HierarchicalId) -> Option<&NotificationGroup> {
        self.groups.get(id)
    }

    pub fn groups(&self) -> impl Iterator<Item = &NotificationGroup> {
        self.groups.values()
    }

    /// Logs a notification and decides how it pops up: not at all in Do Not
    /// Disturb, else as the user set for its group, else by the group's
    /// default.
    pub fn post(
        &mut self,
        notification: Notification,
        now: NaiveDateTime,
        settings: &dyn Settings,
    ) -> NotificationId {
        self.last_id += 1;
        let display_type = self.display_type_of(&notification.group, settings);
        self.log.insert(
            self.last_id,
            LogEntry {
                id: self.last_id,
                timestamp: now,
                notification,
                display_type,
                read: false,
            },
        );
        self.has_unread = true;
        self.last_id
    }

    fn display_type_of(&self, group: &HierarchicalId, settings: &dyn Settings) -> DisplayType {
        if settings.get(&keys::do_not_disturb()).unwrap_or(false) {
            return DisplayType::None;
        }
        settings
            .get(&keys::display_type(group))
            .or_else(|| self.group(group).map(|group| group.default_display_type))
            .unwrap_or_default()
    }

    pub fn remove(&mut self, id: NotificationId) -> bool {
        self.log.remove(&id).is_some()
    }

    pub fn clear(&mut self) {
        self.log.clear();
    }

    pub fn entry(&self, id: NotificationId) -> Option<&LogEntry> {
        self.log.get(&id)
    }

    /// The log, newest first.
    pub fn entries(&self) -> impl Iterator<Item = &LogEntry> {
        self.log.values().rev()
    }

    pub fn mark_read(&mut self, id: NotificationId) {
        if let Some(entry) = self.log.get_mut(&id) {
            entry.read = true;
        }
    }

    /// Whether something was posted since [`acknowledge`](Self::acknowledge).
    pub fn has_unread(&self) -> bool {
        self.has_unread
    }

    /// The user has seen the log.
    pub fn acknowledge(&mut self) {
        self.has_unread = false;
    }
}

/// `3:07 PM` today, `Yesterday 3:07 PM`, or else `Dec 18`.
pub fn format_timestamp(timestamp: NaiveDateTime, now: NaiveDateTime) -> String {
    let time = timestamp.format("%-I:%M %p").to_string();
    if timestamp.date() == now.date() {
        time
    } else if timestamp.date() == (now - TimeDelta::days(1)).date() {
        args(
            &tr("NotificationTimestampFormatter", "Yesterday %1"),
            &[&time],
        )
    } else {
        timestamp.format("%b %-d").to_string()
    }
}

//! Log records and their text form.
//!
//! aIDE logs through the [`log`] crate; the target of a record is the name of
//! its logger.

use std::collections::VecDeque;

use chrono::{DateTime, Local, Utc};
use serde::{Deserialize, Serialize};

use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LogLevel {
    Trace,
    Debug,
    Info,
    Warn,
    Error,
    Critical,
}

impl LogLevel {
    pub const ALL: [Self; 6] = [
        Self::Trace,
        Self::Debug,
        Self::Info,
        Self::Warn,
        Self::Error,
        Self::Critical,
    ];

    /// The translated name, for the user.
    pub fn label(self) -> String {
        let label = match self {
            Self::Trace => "Trace",
            Self::Debug => "Debug",
            Self::Info => "Info",
            Self::Warn => "Warning",
            Self::Error => "Error",
            Self::Critical => "Critical",
        };
        tr("LogRecordModel", label)
    }

    /// The name in log files and CSS classes.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Trace => "trace",
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warning",
            Self::Error => "error",
            Self::Critical => "critical",
        }
    }
}

impl LogLevel {
    /// The level of a record. The [`log`] crate has no critical level; log an
    /// error with the key-value pair `critical = true` instead:
    /// `log::error!(critical = true; "Out of disk space")`.
    pub fn of(record: &log::Record<'_>) -> Self {
        let critical = record
            .key_values()
            .get("critical".into())
            .and_then(|value| value.to_bool());
        if critical == Some(true) {
            Self::Critical
        } else {
            record.level().into()
        }
    }
}

impl From<log::Level> for LogLevel {
    fn from(level: log::Level) -> Self {
        match level {
            log::Level::Trace => Self::Trace,
            log::Level::Debug => Self::Debug,
            log::Level::Info => Self::Info,
            log::Level::Warn => Self::Warn,
            log::Level::Error => Self::Error,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogRecord {
    /// Counts up by one per record.
    pub sequence: u64,
    pub level: LogLevel,
    pub timestamp: DateTime<Utc>,
    pub logger: String,
    pub message: String,
}

impl LogRecord {
    /// `15:07:03.042` in local time.
    pub fn time(&self) -> String {
        self.timestamp
            .with_timezone(&Local)
            .format("%H:%M:%S%.3f")
            .to_string()
    }

    /// The line for log files.
    pub fn to_line(&self) -> String {
        let time = self
            .timestamp
            .with_timezone(&Local)
            .format("%b %d %H:%M:%S%.3f");
        format!(
            "{time} - {:>8} - {:>20} - {}",
            self.level.name(),
            self.logger,
            self.message
        )
    }
}

/// The most recent log records.
#[derive(Clone, Debug, Default)]
pub struct LogBuffer {
    records: VecDeque<LogRecord>,
}

impl LogBuffer {
    pub const CAPACITY: usize = 10_000;

    /// Appends a record, dropping the oldest when full. A record that is not
    /// newer than the last one is ignored, so a buffer can be filled from a
    /// snapshot and a live stream that overlap.
    pub fn push(&mut self, record: LogRecord) -> bool {
        if self
            .records
            .back()
            .is_some_and(|last| record.sequence <= last.sequence)
        {
            return false;
        }
        if self.records.len() == Self::CAPACITY {
            self.records.pop_front();
        }
        self.records.push_back(record);
        true
    }

    pub fn records(&self) -> impl DoubleEndedIterator<Item = &LogRecord> + ExactSizeIterator {
        self.records.iter()
    }
}

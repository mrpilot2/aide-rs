//! The logic of the aIDE application framework, free of any UI or OS code.
//!
//! The crate compiles natively (where its tests run) and to WebAssembly (where
//! `aide-ui` uses it). Nothing in here draws, blocks or touches the file system.

pub mod about;
pub mod actions;
pub mod appearance;
pub mod config;
pub mod constants;
pub mod desktop_entry;
pub mod filter;
pub mod got_it;
pub mod help;
pub mod i18n;
pub mod id;
pub mod keymap;
pub mod keys;
pub mod logging;
pub mod notifications;
pub mod protocol;
pub mod search;
pub mod settings;
pub mod settings_pages;
pub mod tool_windows;

pub use config::{ApplicationConfig, Feature};
pub use help::HelpTopicId;
pub use id::HierarchicalId;
pub use keys::KeySequence;
pub use settings::{MemorySettings, Settings};

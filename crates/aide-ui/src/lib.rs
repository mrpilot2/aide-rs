//! The user interface of aIDE: a main window with menus, Tool Windows, a
//! settings dialog, notifications, a log and more, for Tauri applications
//! written in Rust.
//!
//! [`run`] starts an application. The function it is given receives the
//! [`App`], through which everything is added and changed:
//!
//! ```no_run
//! use aide_ui::{actions::Action, prelude::*};
//!
//! fn main() {
//!     let config = ApplicationConfig::new("My App", env!("CARGO_PKG_VERSION"));
//!     aide_ui::run(config, |app| {
//!         app.set_central_view(|| view! { <p>"Hello"</p> });
//!         let greet = Action::new("&Greet", move || app.show_message("My App", "Hello!"));
//!         app.register_action(["Main Menu", "File", "Greet"], greet.shortcut("Ctrl+G"));
//!         app.insert_into_menu(constants::menu_file(), ["Main Menu", "File", "Greet"], Some(constants::file_settings()));
//!     });
//! }
//! ```

mod about;
mod app;
mod banner;
mod builtin;
mod dialog;
mod got_it;
mod host;
mod icon;
mod keymap_page;
mod log_view;
mod menu;
mod notification_view;
mod pages;
mod settings_dialog;
mod shell;
mod table;
mod tool_windows;
mod tree;
mod util;
mod widgets;

pub use aide_core::{
    ApplicationConfig, Feature, HelpTopicId, HierarchicalId, KeySequence, Settings, actions,
    appearance, config, constants, filter, i18n, notifications,
    protocol::SettingsScope,
    settings_pages::{DuplicatePageError, SettingsPageModel},
    tool_windows as tool_window,
};
pub use app::{App, run};
pub use banner::{BannerId, BannerStack};
pub use dialog::{DialogHandle, DialogOptions};
pub use got_it::{GotIt, GotItPosition};
pub use icon::Icon;
pub use log_view::LogView;
pub use menu::MenuItem;
pub use notification_view::NotificationView;
pub use settings_dialog::{Draft, SettingsPage};
pub use table::DataTable;
pub use tool_windows::{TitleAction, ToolWindowContent};
pub use tree::{TreeNode, TreeView};
pub use widgets::{GroupBox, KeySequenceEdit, SearchField};

/// What most applications need, including all of Leptos.
pub mod prelude {
    pub use crate::{
        App, ApplicationConfig, Feature, GroupBox, HelpTopicId, HierarchicalId, SettingsScope,
        ToolWindowContent, constants,
        tool_window::{Anchor, Split, ToolWindowDescriptor},
    };
    pub use leptos::prelude::*;
}

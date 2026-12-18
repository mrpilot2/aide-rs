//! The native side of aIDE: settings files, logging, the main window's
//! geometry, system information and opening things outside the application.
//!
//! The user interface lives in `aide-ui`, which talks to this plugin.
//!
//! ```no_run
//! # fn run(context: tauri::Context) -> tauri::Result<()> {
//! tauri::Builder::default()
//!     .plugin(tauri_plugin_aide::Builder::new("My Company", "My App").build())
//!     .run(context)
//! # }
//! ```
//!
//! The application needs `withGlobalTauri` in its `tauri.conf.json`, a window
//! labelled `main`, and the permissions `core:default` and `aide:default`.

mod commands;
mod logger;
mod stores;
mod system;
mod window;

use log::LevelFilter;
use tauri::{
    Manager, Runtime,
    plugin::{self, TauriPlugin},
};

/// The label of the window aIDE manages.
pub const MAIN_WINDOW: &str = "main";

/// Configures the plugin.
#[derive(Clone, Debug)]
pub struct Builder {
    organization: String,
    application: String,
    level: LevelFilter,
    console: bool,
}

impl Builder {
    /// Both names become part of the paths of settings and log files.
    pub fn new(organization: impl Into<String>, application: impl Into<String>) -> Self {
        Self {
            organization: organization.into(),
            application: application.into(),
            level: LevelFilter::Trace,
            console: true,
        }
    }

    /// The least severe level to log; everything by default.
    #[must_use]
    pub fn log_level(mut self, level: LevelFilter) -> Self {
        self.level = level;
        self
    }

    /// Whether to log to the console as well as to the file; on by default.
    #[must_use]
    pub fn console_log(mut self, enabled: bool) -> Self {
        self.console = enabled;
        self
    }

    /// # Panics
    ///
    /// If one of the names is empty or not usable in a path.
    pub fn build<R: Runtime>(self) -> TauriPlugin<R> {
        for name in [&self.organization, &self.application] {
            let usable = !name.trim().is_empty() && name != ".." && !name.contains(['/', '\\']);
            assert!(
                usable,
                "aIDE needs organization and application names usable in paths"
            );
        }
        plugin::Builder::new("aide")
            .invoke_handler(tauri::generate_handler![
                commands::bootstrap,
                commands::ready,
                commands::save_settings,
                commands::write_log,
                commands::open_url,
                commands::show_log_in_file_manager,
                commands::set_fullscreen,
                commands::set_title,
                commands::acknowledge_close,
                commands::close_window,
            ])
            .setup(move |app, _| {
                let temp = std::env::temp_dir();
                let cache = app.path().cache_dir().unwrap_or(temp);
                let logs = cache.join(&self.organization).join(&self.application);
                app.manage(logger::init(
                    app,
                    &logs,
                    &self.application,
                    self.level,
                    self.console,
                ));
                let config = app.path().config_dir()?.join(&self.organization);
                app.manage(stores::Stores::load(&config, &self.application));
                app.manage(window::WindowState::default());
                Ok(())
            })
            .on_window_ready(|window| {
                if window.label() == MAIN_WINDOW {
                    window::manage(&window);
                }
            })
            .build()
    }
}

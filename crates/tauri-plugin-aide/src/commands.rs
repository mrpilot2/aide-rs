//! What the user interface can ask for.

use std::sync::atomic::Ordering;

use aide_core::{
    logging::LogLevel,
    protocol::{Bootstrap, SettingsChanges, SettingsScope},
};
use tauri::{AppHandle, Runtime, State, Window};

use crate::{
    logger::Logger,
    stores::Stores,
    system,
    window::{self, WindowState},
};

type Result<T> = std::result::Result<T, String>;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

// Async commands run off the main thread, so that asking the system about
// itself does not delay the window.
#[tauri::command]
pub async fn bootstrap<R: Runtime>(
    window: Window<R>,
    stores: State<'_, Stores>,
    logger: State<'_, Logger>,
) -> Result<Bootstrap> {
    let system = system::system_information();
    Ok(Bootstrap {
        versionable: stores.values(SettingsScope::Versionable),
        unversionable: stores.values(SettingsScope::Unversionable),
        log_records: logger.records(),
        information: system::aide_information(),
        file_manager: system::file_manager_name(&system.locale),
        system,
        fullscreen: window.is_fullscreen().map_err(text)?,
    })
}

#[tauri::command]
pub fn ready(state: State<'_, WindowState>) {
    state.ready.store(true, Ordering::Relaxed);
}

#[tauri::command]
pub fn save_settings(
    scope: SettingsScope,
    changes: SettingsChanges,
    stores: State<'_, Stores>,
) -> Result<()> {
    stores.change(scope, changes).map_err(text)
}

#[tauri::command]
pub fn write_log(level: LogLevel, target: String, message: String, logger: State<'_, Logger>) {
    logger.write(level, &target, message);
}

#[tauri::command]
pub async fn open_url(url: String) -> Result<()> {
    // Nothing but web pages: other schemes can start programs.
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err(format!("not a web page: {url}"));
    }
    tauri_plugin_opener::open_url(url, None::<&str>).map_err(text)
}

#[tauri::command]
pub async fn show_log_in_file_manager(logger: State<'_, Logger>) -> Result<()> {
    let path = logger.path().ok_or("there is no log file")?;
    tauri_plugin_opener::reveal_item_in_dir(path).map_err(text)
}

#[tauri::command]
pub fn set_fullscreen<R: Runtime>(fullscreen: bool, window: Window<R>) -> Result<()> {
    window.set_fullscreen(fullscreen).map_err(text)
}

#[tauri::command]
pub fn set_title<R: Runtime>(title: &str, window: Window<R>) -> Result<()> {
    window.set_title(title).map_err(text)
}

/// The user interface has received the close request and deals with it.
#[tauri::command]
pub fn acknowledge_close(state: State<'_, WindowState>) {
    state.close_pending.store(false, Ordering::Relaxed);
}

/// Closes the window for good.
#[tauri::command]
pub fn close_window<R: Runtime>(window: Window<R>, app: AppHandle<R>) -> Result<()> {
    window::save(&window);
    log::info!("Closing {}", app.package_info().name);
    window.destroy().map_err(text)
}

// Without this, Windows opens a console next to the window.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_aide::Builder::new("aide_company", "Fancy_Aide_Demo").build())
        .run(tauri::generate_context!())
}

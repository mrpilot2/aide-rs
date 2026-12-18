//! The ids of aIDE's built-in menus, actions and settings pages.

use crate::id::HierarchicalId;

pub const GITHUB_REPO_URL: &str = "https://github.com/mrpilot2/aide";
pub const HELP_TOPIC_APPEARANCE: &str = "appearance";
pub const HELP_TOPIC_KEYMAP: &str = "keymap";
pub const HELP_TOPIC_NOTIFICATIONS: &str = "notifications";
pub const HELP_TOPIC_NOTIFICATIONS_TOOL_WINDOW: &str = "notifications-tool-window";
pub const HELP_TOPIC_LOG_TOOL_WINDOW: &str = "log-tool-window";

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident = [$($level:literal),+];)*) => {
        $($(#[$doc])* pub fn $name() -> HierarchicalId {
            HierarchicalId::from([$($level),+])
        })*
    };
}

ids! {
    main_menu = ["Main Menu"];
    menu_file = ["Main Menu", "File"];
    menu_view = ["Main Menu", "View"];
    menu_window = ["Main Menu", "Window"];
    menu_help = ["Main Menu", "Help"];
    file_settings = ["Main Menu", "File", "Settings"];
    file_quit = ["Main Menu", "File", "Quit"];
    view_fullscreen = ["Main Menu", "View", "Full Screen"];
    window_layouts = ["Main Menu", "Window", "Layouts"];
    layouts_default = ["Main Menu", "Window", "Layouts", "Default"];
    layouts_custom = ["Main Menu", "Window", "Layouts", "Custom"];
    layouts_custom_rename = ["Main Menu", "Window", "Layouts", "Custom", "Rename"];
    layouts_custom_delete = ["Main Menu", "Window", "Layouts", "Custom", "Delete"];
    layouts_save_as_new = ["Main Menu", "Window", "Layouts", "Save Current Layout as New"];
    window_tool_windows = ["Main Menu", "Window", "Tool Windows"];
    window_active_tool_window = ["Main Menu", "Window", "Active Tool Window"];
    active_hide = ["Main Menu", "Window", "Active Tool Window", "Hide Active Tool Window"];
    active_hide_side = ["Main Menu", "Window", "Active Tool Window", "Hide Side Tool Windows"];
    active_hide_bottom = ["Main Menu", "Window", "Active Tool Window", "Hide Bottom Tool Windows"];
    active_hide_all = ["Main Menu", "Window", "Active Tool Window", "Hide All Windows"];
    active_jump_to_last = ["Main Menu", "Window", "Active Tool Window", "Jump to Last Tool Window"];
    active_maximize = ["Main Menu", "Window", "Active Tool Window", "Maximize Tool Window"];
    active_view_mode = ["Main Menu", "Window", "Active Tool Window", "View Mode"];
    active_move_to = ["Main Menu", "Window", "Active Tool Window", "Move To"];
    active_resize = ["Main Menu", "Window", "Active Tool Window", "Resize"];
    help_contents = ["Main Menu", "Help", "Help Contents"];
    help_context_help = ["Main Menu", "Help", "Context Help"];
    help_show_log = ["Main Menu", "Help", "Show Log in File Manager"];
    help_report_bug = ["Main Menu", "Help", "Report Bug in aIDE"];
    help_about_aide = ["Main Menu", "Help", "About Aide"];
    help_about_tauri = ["Main Menu", "Help", "About Tauri"];
    settings_appearance = ["Appearance & Behavior", "Appearance"];
    settings_notifications = ["Appearance & Behavior", "Notifications"];
    settings_keymap = ["Keymap"];
    /// The built-in Notifications Tool Window.
    notifications_tool_window = ["Notifications"];
    /// The built-in Log Tool Window.
    log_tool_window = ["Log"];
}

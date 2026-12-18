//! aIDE's own menus, actions, settings pages and Tool Windows.

use aide_core::{
    Feature,
    about::report_bug_url,
    actions::{Action, Menu, MenuEntry},
    constants,
    i18n::{args, tr},
    tool_windows::{Anchor, RegisterError, Split, ToolWindowDescriptor},
};
use leptos::prelude::*;

use crate::{
    about,
    app::App,
    keymap_page::KeymapPage,
    log_view::LogView,
    menu::MenuItem,
    notification_view::NotificationView,
    pages::{AppearancePage, NotificationsPage},
    tool_windows::{ToolWindowContent, commands},
};

fn text(text: &str) -> String {
    tr("MainWindow", text)
}

pub fn register(app: App) {
    let title = |title| tr("QApplication", title);
    let menu = |title, entries| Menu { title, entries };
    let action = MenuEntry::Action;

    let settings = Action::new(text("Settings"), move || app.show_settings(None))
        .description(text("Edit application settings"))
        .shortcut("Ctrl+Alt+S");
    app.register_action(constants::file_settings(), settings);
    let quit = Action::new(text("Quit"), move || app.request_close())
        .description(text("Quits the application"))
        .icon("application-exit")
        .shortcut("Ctrl+Q; Alt+F4");
    app.register_action(constants::file_quit(), quit);
    let entries = vec![
        action(constants::file_settings()),
        MenuEntry::Separator,
        action(constants::file_quit()),
    ];
    app.add_menu(constants::menu_file(), menu(title("&File"), entries), None);

    if app.is_enabled(Feature::ViewFullscreenAction) {
        let fullscreen = Action::new(text("Full Screen"), move || app.toggle_fullscreen())
            .description(text("Toggle full screen mode"))
            .checkable(app.fullscreen.get_untracked())
            .shortcut("F11");
        app.register_action(constants::view_fullscreen(), fullscreen);
        let entries = vec![action(constants::view_fullscreen())];
        app.add_menu(constants::menu_view(), menu(title("&View"), entries), None);
    }
    if app.is_enabled(Feature::ToolWindows) {
        commands::register(app);
        let entries = vec![
            MenuEntry::Submenu(constants::window_layouts()),
            MenuEntry::Submenu(constants::window_active_tool_window()),
            MenuEntry::Submenu(constants::window_tool_windows()),
        ];
        app.add_menu(
            constants::menu_window(),
            menu(title("&Window"), entries),
            None,
        );
        app.update_menu(&constants::window_tool_windows(), |m| {
            m.title = text("Tool Windows")
        });
    }
    app.add_menu(
        constants::menu_help(),
        menu(title("&Help"), help_actions(app)),
        None,
    );

    for added in [
        app.add_settings_page(AppearancePage::new(app)),
        app.add_settings_page(NotificationsPage::new(app)),
        app.add_settings_page(KeymapPage::new(app)),
    ] {
        debug_assert!(added.is_ok());
    }
}

/// Registers the actions of the Help menu and returns its entries.
fn help_actions(app: App) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    if app.is_help_active() {
        let contents = Action::new(text("Help Contents"), move || {
            app.show_help_contents();
        })
        .description(text("Open the help contents in the browser"));
        app.register_action(constants::help_contents(), contents);
        entries.extend([
            MenuEntry::Action(constants::help_contents()),
            MenuEntry::Separator,
        ]);
        // In no menu: opening one would change what has the focus.
        let context = Action::new(text("Context Help"), move || app.show_context_help())
            .description(text("Open help for the focused widget in the browser"))
            .shortcut("F1");
        app.register_action(constants::help_context_help(), context);
    }
    let before = entries.len();
    if app.is_enabled(Feature::ShowLogInFileManagerAction) {
        let label = args(
            &text("Show Log in %1"),
            &[&app.file_manager().replace('&', "&&")],
        );
        let action = Action::new(label, move || app.host.show_log_in_file_manager());
        app.register_action(constants::help_show_log(), action);
        entries.push(MenuEntry::Action(constants::help_show_log()));
    }
    if app.is_enabled(Feature::ReportBugAction) {
        let action = Action::new(text("Report Bug in aIDE"), move || {
            app.open_url(&report_bug_url(&app.information(), &app.system()));
        });
        app.register_action(constants::help_report_bug(), action);
        entries.push(MenuEntry::Action(constants::help_report_bug()));
    }
    if entries.len() > before {
        entries.push(MenuEntry::Separator);
    }
    let about = Action::new(tr("AboutAideDialog", "About aIDE"), move || {
        about::show(app)
    });
    app.register_action(constants::help_about_aide(), about);
    let about_tauri = Action::new(text("About Tauri"), move || about::show_tauri(app));
    app.register_action(constants::help_about_tauri(), about_tauri);
    entries.extend(
        [constants::help_about_aide(), constants::help_about_tauri()].map(MenuEntry::Action),
    );
    entries
}

pub fn enable_notifications_tool_window(
    app: App,
    customize: impl FnOnce(ToolWindowDescriptor) -> ToolWindowDescriptor,
) -> Result<(), RegisterError> {
    let title = tr("NotificationsToolWindow", "Notifications");
    let descriptor = ToolWindowDescriptor::new(constants::notifications_tool_window(), title)
        .icon("notifications")
        .place(Anchor::Right, Split::Primary)
        .help_topic(constants::HELP_TOPIC_NOTIFICATIONS_TOOL_WINDOW);
    let content = ToolWindowContent::new(|| view! { <NotificationView /> }).options(move || {
        vec![MenuItem::new(
            tr("NotificationView", "Notification Settings…"),
            move || {
                app.show_settings(Some(constants::settings_notifications()));
            },
        )]
    });
    app.register_tool_window(customize(descriptor), content)?;
    // Whatever is in sight has been read.
    Effect::new(move |_| {
        let visible = app
            .tool_windows
            .with(|manager| manager.is_visible(&constants::notifications_tool_window()));
        if visible && app.has_unread_notifications() {
            app.notifications.update(|manager| manager.acknowledge());
        }
    });
    Ok(())
}

pub fn enable_log_tool_window(
    app: App,
    customize: impl FnOnce(ToolWindowDescriptor) -> ToolWindowDescriptor,
) -> Result<(), RegisterError> {
    let descriptor =
        ToolWindowDescriptor::new(constants::log_tool_window(), tr("LogToolWindow", "Log"))
            .icon("log")
            .place(Anchor::Bottom, Split::Primary)
            .help_topic(constants::HELP_TOPIC_LOG_TOOL_WINDOW);
    app.register_tool_window(
        customize(descriptor),
        ToolWindowContent::new(|| view! { <LogView /> }),
    )
}

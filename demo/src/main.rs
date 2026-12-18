//! The aIDE demo: one of everything.

mod launcher;
mod settings_page;

use aide_ui::{
    Feature, HelpTopicId, TreeNode, TreeView,
    actions::{Action, Menu, MenuEntry},
    appearance::{Color, Palette, Theme},
    i18n::{args, tr},
    notifications::DisplayType,
    prelude::*,
};

const HELP_BASE_URL: &str = "https://mrpilot2.github.io/aide/demo-help/";
const WORKSPACE_TOPIC: &str = "demo-workspace";
const PROJECT_TOPIC: &str = "demo-project";

const TRANSLATIONS: &[(&str, &str)] = &[
    ("ar", include_str!("../i18n/ar.json")),
    ("de", include_str!("../i18n/de.json")),
    ("es", include_str!("../i18n/es.json")),
    ("fr", include_str!("../i18n/fr.json")),
    ("hi", include_str!("../i18n/hi.json")),
    ("zh", include_str!("../i18n/zh.json")),
];

const BLUE_ICONS: &[(&str, &str)] = &[
    (
        "application-exit",
        include_str!("../assets/icons/demo-blue/scalable/actions/application-exit.svg"),
    ),
    (
        "edit-find",
        include_str!("../assets/icons/demo-blue/scalable/actions/edit-find.svg"),
    ),
    (
        "notifications",
        include_str!("../assets/icons/demo-blue/scalable/actions/notifications.svg"),
    ),
    (
        "folder",
        include_str!("../assets/icons/demo-blue/scalable/places/folder.svg"),
    ),
];

fn main() {
    // Showing the log and reporting bugs only make sense in applications for
    // developers, so they are off unless asked for.
    let config = ApplicationConfig::new("Fancy Aide Demo", env!("CARGO_PKG_VERSION"))
        .enable(Feature::ShowLogInFileManagerAction, true)
        .enable(Feature::ReportBugAction, true)
        .enable(Feature::ToolWindows, true)
        .with_help_base_url(HELP_BASE_URL)
        .declare_help_topic(HelpTopicId::new(WORKSPACE_TOPIC));
    aide_ui::run(config, set_up);
}

fn text(text: &str) -> String {
    tr("QApplication", text)
}

fn set_up(app: App) {
    app.add_translations(TRANSLATIONS);
    preview_bug_reports(app);
    register_theme(app);
    app.set_central_view(|| {
        let description = "This text uses the translation system of aIDE library within the demo application";
        view! { <div tabindex="0" data-help-topic=WORKSPACE_TOPIC style="height: 100%">{tr("", description)}</div> }
    });
    register_tool_windows(app);
    for page in ["Demo Subpage 1.1", "Demo Subpage 1.2"] {
        // Only fails when there already is such a page, which aIDE logs.
        let _ = app.add_settings_page(settings_page::DemoSettingsPage::new(app, page));
    }
    extend_file_menu(app);
    add_demo_menu(app);
    log::info!("The demo is ready");
}

/// Shows what would be reported instead of filing real issues.
fn preview_bug_reports(app: App) {
    app.set_url_filter(move |url| {
        let Some((repository, query)) = url.split_once("/issues/new?") else { return false };
        let message = text(
            "The demo app does not file real GitHub issues. This would have opened a new issue against aIDE's own repository (%1) with:\n\n%2",
        );
        let report = query.replace('&', "\n").replace('+', " ");
        let report = js_sys::decode_uri_component(&report).map_or(report, String::from);
        app.show_message(text("Report Bug in aIDE (preview)"), args(&message, &[repository, &report]));
        true
    });
}

fn register_theme(app: App) {
    let window = Color(220, 235, 255);
    let palette = Palette {
        window,
        alternate_base: window,
        tooltip_base: Color(255, 255, 255),
        button: Color(200, 220, 255),
        ..Palette::light()
    };
    app.add_icons("demo-blue", BLUE_ICONS);
    let name = "Demo Blue".to_owned();
    // Only fails when there already is such a theme, which aIDE logs.
    let _ = app.register_theme(Theme {
        name,
        palette: Some(palette),
        icon_theme: Some("demo-blue".into()),
    });
}

/// A made-up project: the demo only shows where a project view would be.
fn project_tree() -> impl IntoView {
    let file = |path: &str| TreeNode::new(path, path.rsplit('/').next().unwrap_or(path));
    let nodes = vec![file("demo-project").children([
        file("src").children([
            file("src/main.rs"),
            file("src/launcher.rs"),
            file("src/settings_page.rs"),
        ]),
        file("help").children([file("help/index.md")]),
        file("Cargo.toml"),
        file("README.md"),
    ])];
    view! { <TreeView nodes=Signal::stored(nodes) selected=RwSignal::new(None) label=text("Project") /> }
}

fn register_tool_windows(app: App) {
    let project = ToolWindowDescriptor::new("Project", text("Project"))
        .icon("folder")
        .place(Anchor::Left, Split::Primary)
        .initially_visible(true)
        .initial_size(260)
        .shortcut("Alt+1")
        .help_topic(PROJECT_TOPIC);
    for result in [
        app.register_tool_window(project, ToolWindowContent::new(project_tree)),
        // aIDE's own Tool Windows come without shortcuts.
        app.enable_notifications_tool_window(|window| window.shortcut("Alt+2")),
        app.enable_log_tool_window(|window| window.initially_visible(true).shortcut("Alt+3")),
    ] {
        if let Err(error) = result {
            log::error!("The demo lacks a Tool Window: {error}");
        }
    }
}

fn extend_file_menu(app: App) {
    let new_project = HierarchicalId::from(["Main Menu", "File", "New"]);
    let action = Action::new(text("New project ..."), move || {
        app.show_message(
            text("Menu Extension"),
            text("This action shows the menu extension capabilities of aIDE."),
        );
    });
    app.register_action(new_project.clone(), action);
    app.insert_into_menu(
        constants::menu_file(),
        new_project,
        Some(constants::file_settings()),
    );
    app.update_menu(&constants::menu_file(), |menu| {
        menu.insert_before(&constants::file_settings(), MenuEntry::Separator);
    });
}

fn add_demo_menu(app: App) {
    let balloons = HierarchicalId::from(["Demo", "Balloon"]);
    let sticky = HierarchicalId::from(["Demo", "Sticky Balloon"]);
    app.register_notification_group(balloons.clone(), text("Demo Balloon"), DisplayType::Balloon);
    app.register_notification_group(
        sticky.clone(),
        text("Demo Sticky Balloon"),
        DisplayType::StickyBalloon,
    );

    let menu = HierarchicalId::from(["Main Menu", "Demo"]);
    let open = menu.level("Notifications");
    let action = Action::new(text("Notifications"), move || {
        launcher::show(app, &balloons, &sticky)
    });
    app.register_action(open.clone(), action.icon("notifications"));
    let entries = vec![MenuEntry::Action(open)];
    app.add_menu(
        menu,
        Menu {
            title: text("&Demo"),
            entries,
        },
        Some(&constants::menu_help()),
    );
}

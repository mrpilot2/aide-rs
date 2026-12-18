//! aIDE's own settings pages for the appearance and notifications.

use std::collections::BTreeMap;

use aide_core::{
    HelpTopicId, HierarchicalId,
    appearance::{Appearance, MAX_FONT_SIZE, MIN_FONT_SIZE},
    constants,
    i18n::tr,
    notifications::{
        BalloonPlacement, DisplayType, NotificationGroup, configured_display_type, keys,
    },
    protocol::SettingsScope,
    settings_pages::SettingsPageModel,
    tool_windows::ToolWindowAppearance,
};
use leptos::prelude::*;

use crate::{
    app::App,
    settings_dialog::{Draft, SettingsPage},
    widgets::GroupBox,
};

/// Font families to offer; those that are not installed are left out.
const FONTS: &[&str] = &[
    "Arial",
    "Cantarell",
    "Courier New",
    "DejaVu Sans",
    "DejaVu Sans Mono",
    "DejaVu Serif",
    "Fira Code",
    "Fira Sans",
    "Georgia",
    "Helvetica",
    "Inter",
    "JetBrains Mono",
    "Liberation Mono",
    "Liberation Sans",
    "Liberation Serif",
    "Menlo",
    "Noto Sans",
    "Noto Sans Mono",
    "Noto Serif",
    "Open Sans",
    "Roboto",
    "San Francisco",
    "Segoe UI",
    "Source Code Pro",
    "Tahoma",
    "Times New Roman",
    "Trebuchet MS",
    "Ubuntu",
    "Ubuntu Mono",
    "Ubuntu Sans",
    "Verdana",
];

/// The installed ones of some well-known font families. Web views cannot list
/// all fonts, but a missing one gives itself away: text is as wide as in the
/// fallback font.
fn installed_fonts() -> Vec<String> {
    let Some(body) = document().body() else {
        return Vec::new();
    };
    let Ok(probe) = document().create_element("span") else {
        return Vec::new();
    };
    let style = "position:absolute;visibility:hidden;font-size:72px;white-space:nowrap";
    probe.set_text_content(Some("mmmmmmmmmmlli1WQ@"));
    if body.append_child(&probe).is_err() {
        return Vec::new();
    }
    let width = |family: &str| {
        let _ = probe.set_attribute("style", &format!("{style};font-family:{family}"));
        probe.get_bounding_client_rect().width()
    };
    let fallbacks = ["monospace", "sans-serif", "serif"].map(|name| (name, width(name)));
    let installed = FONTS.iter().filter(|font| {
        fallbacks
            .iter()
            .any(|(name, usual)| (width(&format!("'{font}',{name}")) - usual).abs() > 0.1)
    });
    let installed = installed.map(|font| (*font).to_owned()).collect();
    probe.remove();
    installed
}

fn group_titles(context: &str, page: &str) -> Vec<String> {
    vec![tr(context, "Appearance & Behavior"), tr(context, page)]
}

#[derive(Clone, Debug, PartialEq)]
struct AppearanceDraft {
    appearance: Appearance,
    tool_windows: ToolWindowAppearance,
}

pub struct AppearancePage {
    app: App,
    draft: Draft<AppearanceDraft>,
}

impl AppearancePage {
    pub fn new(app: App) -> Self {
        Self {
            app,
            draft: Draft::new(Self::stored(app)),
        }
    }

    fn stored(app: App) -> AppearanceDraft {
        AppearanceDraft {
            appearance: app
                .appearance
                .with_untracked(|manager| manager.current().clone()),
            tool_windows: app
                .tool_windows
                .with_untracked(|manager| *manager.appearance()),
        }
    }
}

impl SettingsPageModel for AppearancePage {
    fn group(&self) -> HierarchicalId {
        constants::settings_appearance()
    }

    fn group_titles(&self) -> Vec<String> {
        group_titles("AppearancePage", "Appearance")
    }

    fn help_topic(&self) -> HelpTopicId {
        HelpTopicId::new(constants::HELP_TOPIC_APPEARANCE)
    }

    fn is_modified(&self) -> bool {
        self.draft.is_modified()
    }

    fn reset(&self) {
        self.draft.load(Self::stored(self.app));
    }

    fn apply(&self) {
        let AppearanceDraft {
            appearance,
            tool_windows,
        } = self.draft.commit();
        let app = self.app;
        let applied = app.with_settings(SettingsScope::Versionable, |settings| {
            app.appearance
                .try_update(|manager| manager.apply(appearance, settings))
        });
        if let Some(Err(error)) = applied {
            log::error!("Could not change the appearance: {error}");
        }
        let current = app
            .tool_windows
            .with_untracked(|manager| *manager.appearance());
        if current != tool_windows {
            app.update_tool_windows(|manager| {
                app.with_settings(SettingsScope::Versionable, |settings| {
                    manager.set_appearance(tool_windows, settings);
                });
            });
        }
    }
}

type Switch = (&'static str, fn(&mut ToolWindowAppearance) -> &mut bool);

const TOOL_WINDOW_OPTIONS: [Switch; 6] = [
    ("Show tool window bars", |a| &mut a.show_bars),
    ("Show tool window names", |a| &mut a.show_names),
    ("Side-by-side layout on the left", |a| {
        &mut a.side_by_side_left
    }),
    ("Side-by-side layout on the right", |a| {
        &mut a.side_by_side_right
    }),
    ("Widescreen tool window layout", |a| &mut a.widescreen),
    ("Remember size for each tool window", |a| {
        &mut a.size_per_tool_window
    }),
];

impl SettingsPage for AppearancePage {
    fn view(&self) -> AnyView {
        let text = |text| tr("AppearancePage", text);
        let draft = self.draft.value;
        let app = self.app;
        let themes = app
            .appearance
            .with_untracked(|manager| manager.theme_names());
        let theme_options = themes
            .into_iter()
            .map(|name| {
                let this = name.clone();
                let chosen = move || draft.with(|draft| draft.appearance.theme == this);
                view! { <option value=name.clone() selected=chosen>{name.clone()}</option> }
            })
            .collect_view();
        // A font that is not installed here stays chosen.
        let mut fonts = installed_fonts();
        let current = draft.with_untracked(|draft| draft.appearance.font_family.clone());
        if !current.is_empty() && !fonts.contains(&current) {
            fonts.insert(0, current);
        }
        fonts.insert(0, String::new());
        let font_options = fonts
            .into_iter()
            .map(|name| {
                let this = name.clone();
                let chosen = move || draft.with(|draft| draft.appearance.font_family == this);
                let label = if name.is_empty() {
                    tr("AppearancePage", "System")
                } else {
                    name.clone()
                };
                view! { <option value=name selected=chosen>{label}</option> }
            })
            .collect_view();
        let set_size = move |value: String| {
            if let Ok(size) = value.parse::<u32>() {
                draft.update(|draft| {
                    draft.appearance.font_size = size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
                });
            }
        };
        let options = TOOL_WINDOW_OPTIONS.map(|(label, option)| {
            let checked = move || draft.with(|draft| *option(&mut draft.tool_windows.clone()));
            view! {
                <label>
                    <input
                        type="checkbox"
                        prop:checked=checked
                        on:change:target=move |event| {
                            let checked = event.target().checked();
                            draft.update(|draft| *option(&mut draft.tool_windows) = checked);
                        }
                    />
                    <span>{text(label)}</span>
                </label>
            }
        });
        let tool_windows = app
            .tool_windows
            .with_untracked(|manager| manager.is_enabled());
        view! {
            <label class="aide-field">
                <span>{text("Theme:")}</span>
                <select on:change:target=move |event| {
                    let theme = event.target().value();
                    draft.update(|draft| draft.appearance.theme = theme);
                }>{theme_options}</select>
            </label>
            <label class="aide-field">
                <span>{text("Font:")}</span>
                <select on:change:target=move |event| {
                    let font = event.target().value();
                    draft.update(|draft| draft.appearance.font_family = font);
                }>{font_options}</select>
            </label>
            <label class="aide-field">
                <span>{text("Size:")}</span>
                <input
                    type="number"
                    min=MIN_FONT_SIZE
                    max=MAX_FONT_SIZE
                    prop:value=move || draft.with(|draft| draft.appearance.font_size.to_string())
                    on:change:target=move |event| set_size(event.target().value())
                />
            </label>
            {tool_windows.then(|| view! { <GroupBox title=text("Tool Windows")>{options}</GroupBox> })}
        }
        .into_any()
    }
}

#[derive(Clone, Debug, PartialEq)]
struct NotificationsDraft {
    do_not_disturb: bool,
    placement: BalloonPlacement,
    groups: BTreeMap<HierarchicalId, DisplayType>,
}

pub struct NotificationsPage {
    app: App,
    draft: Draft<NotificationsDraft>,
}

impl NotificationsPage {
    pub fn new(app: App) -> Self {
        Self {
            app,
            draft: Draft::new(Self::stored(app)),
        }
    }

    fn groups(app: App) -> Vec<NotificationGroup> {
        app.notifications
            .with_untracked(|manager| manager.groups().cloned().collect())
    }

    fn stored(app: App) -> NotificationsDraft {
        let groups = Self::groups(app);
        app.with_settings(SettingsScope::Versionable, |settings| NotificationsDraft {
            do_not_disturb: settings.get(&keys::do_not_disturb()).unwrap_or(false),
            placement: settings.get(&keys::balloon_placement()).unwrap_or_default(),
            groups: groups
                .into_iter()
                .map(|group| (group.id.clone(), configured_display_type(&group, settings)))
                .collect(),
        })
    }
}

impl SettingsPageModel for NotificationsPage {
    fn group(&self) -> HierarchicalId {
        constants::settings_notifications()
    }

    fn group_titles(&self) -> Vec<String> {
        group_titles("NotificationsSettingsPage", "Notifications")
    }

    fn help_topic(&self) -> HelpTopicId {
        HelpTopicId::new(constants::HELP_TOPIC_NOTIFICATIONS)
    }

    fn is_modified(&self) -> bool {
        self.draft.is_modified()
    }

    fn reset(&self) {
        self.draft.load(Self::stored(self.app));
    }

    fn apply(&self) {
        let before = Self::stored(self.app);
        let now = self.draft.commit();
        self.app
            .with_settings(SettingsScope::Versionable, |settings| {
                settings.set(&keys::do_not_disturb(), &now.do_not_disturb);
                settings.set(&keys::balloon_placement(), &now.placement);
                for (group, display_type) in &now.groups {
                    // A group the user never touched keeps following its default.
                    if before.groups.get(group) != Some(display_type) {
                        settings.set(&keys::display_type(group), display_type);
                    }
                }
            });
    }
}

impl SettingsPage for NotificationsPage {
    fn view(&self) -> AnyView {
        let text = |text| tr("NotificationsSettingsPage", text);
        let column = |text| tr("NotificationGroupTableModel", text);
        let draft = self.draft.value;
        let placements = BalloonPlacement::ALL.map(|placement| {
            let chosen = move || draft.with(|draft| draft.placement == placement);
            view! { <option selected=chosen>{placement.label()}</option> }
        });
        let rows = Self::groups(self.app)
            .into_iter()
            .map(|group| {
                let id = StoredValue::new(group.id.clone());
                let current = move || {
                    draft.with(|draft| id.with_value(|id| draft.groups.get(id).copied())).unwrap_or_default()
                };
                let choices = DisplayType::ALL
                    .map(|choice| view! { <option selected=move || current() == choice>{choice.label()}</option> });
                let label = group.label();
                view! {
                    <tr>
                        <td>{label.clone()}</td>
                        <td>
                            <select
                                aria-label=label
                                on:change:target=move |event| {
                                    let index = event.target().selected_index().cast_unsigned() as usize;
                                    if let Some(choice) = DisplayType::ALL.get(index) {
                                        draft.update(|draft| {
                                            draft.groups.insert(id.get_value(), *choice);
                                        });
                                    }
                                }
                            >
                                {choices}
                            </select>
                        </td>
                        <td>{column("On")}</td>
                    </tr>
                }
            })
            .collect_view();
        view! {
            <label>
                <input
                    type="checkbox"
                    prop:checked=move || draft.with(|draft| draft.do_not_disturb)
                    on:change:target=move |event| {
                        let checked = event.target().checked();
                        draft.update(|draft| draft.do_not_disturb = checked);
                    }
                />
                <span>{text("Do Not Disturb")}</span>
            </label>
            <label class="aide-field">
                <span>{text("Balloon placement:")}</span>
                <select on:change:target=move |event| {
                    let index = event.target().selected_index().cast_unsigned() as usize;
                    if let Some(placement) = BalloonPlacement::ALL.get(index) {
                        draft.update(|draft| draft.placement = *placement);
                    }
                }>{placements}</select>
            </label>
            <table class="aide-grid">
                <thead>
                    <tr>{["Group", "Popup type", "Log"].map(|title| view! { <th>{column(title)}</th> })}</tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
        }
        .into_any()
    }
}

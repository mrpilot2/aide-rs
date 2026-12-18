//! The actions and menus for Tool Windows and their layouts.

use aide_core::{
    HierarchicalId,
    actions::{Action, MenuEntry},
    constants::*,
    i18n::tr,
    protocol::SettingsScope,
    tool_windows::{
        Anchor, Place, Stretch, ToolWindowManager, ViewMode, activate_action_id, layouts::Applied,
    },
};
use leptos::prelude::*;

use crate::{app::App, dialog::ask_for_text, menu::MenuItem};

fn text(text: &str) -> String {
    tr("ToolWindowCommands", text)
}

fn layout_text(text: &str) -> String {
    tr("ToolWindowLayoutCommands", text)
}

pub fn register(app: App) {
    let update = move |change: fn(&mut ToolWindowManager)| move || app.update_tool_windows(change);
    let on_active = move |change: fn(&mut ToolWindowManager, &HierarchicalId)| {
        move || {
            app.update_tool_windows(|manager| {
                if let Some(id) = manager.active().cloned() {
                    change(manager, &id);
                }
            });
        }
    };
    let add = |id: HierarchicalId, action: Action| {
        app.register_action(id, action.description(String::new()));
    };

    let menu = window_active_tool_window();
    let labels = [
        "Hide Active Tool Window",
        "Hide Side Tool Windows",
        "Hide Bottom Tool Windows",
        "Hide All Windows",
        "Jump to Last Tool Window",
        "Maximize Tool Window",
    ];
    let [hide, side, bottom, all, jump, maximize] = labels.map(text);
    add(
        active_hide(),
        Action::new(hide, on_active(ToolWindowManager::hide)).shortcut("Shift+Esc"),
    );
    add(
        active_hide_side(),
        Action::new(side, update(|m| m.hide_where(|a| a != Anchor::Bottom))),
    );
    add(
        active_hide_bottom(),
        Action::new(bottom, update(|m| m.hide_where(|a| a == Anchor::Bottom))),
    );
    add(
        active_hide_all(),
        Action::new(all, update(|m| m.hide_where(|_| true))).shortcut("Ctrl+Shift+F12"),
    );
    add(
        active_jump_to_last(),
        Action::new(jump, update(ToolWindowManager::jump_to_last)).shortcut("F12"),
    );
    let maximize =
        Action::new(maximize, on_active(ToolWindowManager::toggle_maximized)).checkable(false);
    add(active_maximize(), maximize.shortcut("Ctrl+Shift+'"));

    for mode in ViewMode::ALL {
        let run = move || {
            app.update_tool_windows(|manager| {
                if let Some(id) = manager.active().cloned() {
                    manager.set_view_mode(&id, mode);
                }
            });
        };
        add(
            active_view_mode().level(mode.name()),
            Action::new(mode.label(), run).checkable(false),
        );
    }
    for place in Place::ALL {
        let run = move || {
            app.update_tool_windows(|manager| {
                if let Some(id) = manager.active().cloned() {
                    manager.move_to(&id, place);
                }
            });
        };
        add(
            active_move_to().level(place.name()),
            Action::new(place.label(), run),
        );
    }
    for stretch in Stretch::ALL {
        let run = move || {
            app.update_tool_windows(|manager| {
                if let Some(id) = manager.active().cloned() {
                    manager.stretch(&id, stretch);
                }
            });
        };
        let action = Action::new(stretch.label(), run).shortcut(stretch.default_shortcut());
        add(active_resize().level(stretch.name()), action);
    }

    let fill = |id: HierarchicalId, title: String, entries: Vec<MenuEntry>| {
        app.update_menu(&id, |menu| {
            menu.title = title;
            menu.entries = entries;
        });
    };
    let actions = |menu: HierarchicalId, names: Vec<&str>| {
        names
            .into_iter()
            .map(|name| MenuEntry::Action(menu.level(name)))
            .collect::<Vec<_>>()
    };
    let modes = ViewMode::ALL.map(ViewMode::name).to_vec();
    fill(
        active_view_mode(),
        text("View Mode"),
        actions(active_view_mode(), modes),
    );
    let places = Place::ALL.map(Place::name).to_vec();
    fill(
        active_move_to(),
        text("Move To"),
        actions(active_move_to(), places),
    );
    let mut resize = actions(active_resize(), Stretch::ALL.map(Stretch::name).to_vec());
    resize.extend([MenuEntry::Separator, MenuEntry::Action(active_maximize())]);
    fill(active_resize(), text("Resize"), resize);
    let entries = vec![
        MenuEntry::Action(active_hide()),
        MenuEntry::Action(active_hide_side()),
        MenuEntry::Action(active_hide_bottom()),
        MenuEntry::Action(active_hide_all()),
        MenuEntry::Separator,
        MenuEntry::Action(active_jump_to_last()),
        MenuEntry::Separator,
        MenuEntry::Submenu(active_view_mode()),
        MenuEntry::Submenu(active_move_to()),
        MenuEntry::Submenu(active_resize()),
    ];
    fill(menu, tr("MainWindow", "Active Tool Window"), entries);

    let default = Action::new(
        layout_text("Default"),
        update(ToolWindowManager::apply_default_layout),
    );
    add(layouts_default(), default.checkable(false));
    let save = Action::new(layout_text("Save Current Layout as New…"), move || {
        save_layout(app)
    });
    add(layouts_save_as_new(), save);
    let entries = vec![
        MenuEntry::Action(layouts_default()),
        MenuEntry::Submenu(layouts_custom()),
        MenuEntry::Separator,
        MenuEntry::Action(layouts_save_as_new()),
    ];
    fill(window_layouts(), tr("MainWindow", "Layouts"), entries);
    sync_layouts(app);
    sync(app);
}

/// What is wrong with a name for a layout called `current` so far.
fn name_problem(app: App, name: &str, current: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some(layout_text("Enter a name for the layout."));
    }
    let available = app
        .tool_windows
        .with(|manager| manager.layouts().is_available(name));
    (name != current && !available).then(|| layout_text("A layout with this name already exists."))
}

fn save_layout(app: App) {
    ask_for_text(
        app,
        layout_text("Save Current Layout as New"),
        tr("ToolWindowLayoutNameDialog", "Layout name:"),
        String::new(),
        move |name| name_problem(app, name, ""),
        move |name| {
            app.update_tool_windows(|manager| manager.save_layout_as(&name));
        },
    );
}

fn rename_layout(app: App, name: String) {
    let current = name.clone();
    ask_for_text(
        app,
        layout_text("Rename Layout"),
        tr("ToolWindowLayoutNameDialog", "Layout name:"),
        name.clone(),
        move |candidate| name_problem(app, candidate, &current),
        move |new_name| {
            app.update_tool_windows(|manager| manager.rename_layout(&name, &new_name));
        },
    );
}

/// The menus that have an action per layout: apply, rename, delete.
fn layout_menus() -> [HierarchicalId; 3] {
    [
        layouts_custom(),
        layouts_custom_rename(),
        layouts_custom_delete(),
    ]
}

fn layout_action(menu: &HierarchicalId, name: &str) -> HierarchicalId {
    // A slash would begin another level.
    menu.level(name.replace('/', "∕"))
}

/// Brings the actions and menus for the saved layouts up to date.
pub fn sync_layouts(app: App) {
    let names = app
        .tool_windows
        .with_untracked(|manager| manager.layouts().names());
    let menus = layout_menus();
    let reserved = [layouts_custom_rename(), layouts_custom_delete()];
    let registered: Vec<HierarchicalId> = app.actions.with_untracked(|registry| {
        let is_layout = |id: &&HierarchicalId| {
            menus.iter().any(|menu| {
                let depth = menu.levels().len();
                id.levels().len() == depth + 1 && id.prefix(depth) == *menu
            })
        };
        registry
            .actions()
            .keys()
            .filter(is_layout)
            .cloned()
            .collect()
    });
    let wanted: Vec<HierarchicalId> = names
        .iter()
        .flat_map(|name| menus.iter().map(move |menu| layout_action(menu, name)))
        .collect();
    let removed: Vec<_> = registered
        .iter()
        .filter(|id| !wanted.contains(id))
        .collect();
    let added = names
        .iter()
        .filter(|name| !registered.contains(&layout_action(&menus[0], name)));
    let added: Vec<_> = added.collect();

    // One layout gone and a new one there is a renamed layout, which keeps its
    // shortcuts.
    let renamed = removed.len() == menus.len() && added.len() == 1;
    let shortcuts = removed
        .iter()
        .find(|id| id.prefix(id.levels().len() - 1) == menus[0])
        .and_then(|id| {
            app.actions
                .with_untracked(|r| r.action(id)?.user_shortcuts().map(<[_]>::to_vec))
        });
    app.with_settings(SettingsScope::Versionable, |settings| {
        app.actions.update(|registry| {
            for id in removed {
                // A layout saved under this name later starts without them.
                registry.set_shortcuts(id, Vec::new(), settings);
                registry.unregister(id);
            }
        });
    });
    for name in added {
        let label = name.replace('&', "&&");
        let (apply, rename, delete) = (name.clone(), name.clone(), name.clone());
        let apply = Action::new(label.clone(), move || {
            app.update_tool_windows(|manager| manager.apply_layout(&apply));
        });
        let rename = Action::new(label.clone(), move || rename_layout(app, rename.clone()));
        let delete = Action::new(label, move || {
            app.update_tool_windows(|manager| manager.delete_layout(&delete));
        });
        for (menu, action) in menus.iter().zip([apply.checkable(false), rename, delete]) {
            app.register_action(layout_action(menu, name), action);
        }
        if let (true, Some(shortcuts)) = (renamed, &shortcuts) {
            let id = layout_action(&menus[0], name);
            app.with_settings(SettingsScope::Versionable, |settings| {
                app.actions.update(|registry| {
                    registry.set_shortcuts(&id, shortcuts.clone(), settings);
                });
            });
        }
    }

    let titles = ["Custom", "Rename", "Delete"].map(layout_text);
    for (menu_id, title) in menus.iter().zip(titles) {
        app.update_menu(menu_id, |menu| {
            menu.title = title;
            menu.entries = names
                .iter()
                .map(|name| MenuEntry::Action(layout_action(menu_id, name)))
                .collect();
        });
    }
    app.update_menu(&menus[0], |menu| {
        if names.is_empty() {
            menu.entries = vec![MenuEntry::Placeholder(layout_text("No saved layouts"))];
        } else {
            menu.entries.push(MenuEntry::Separator);
            menu.entries.extend(reserved.map(MenuEntry::Submenu));
        }
    });
}

/// Brings the enabled and checked states of all actions up to date.
pub fn sync(app: App) {
    let states = app.tool_windows.with_untracked(|manager| {
        let active = manager.active().cloned();
        let state = active.as_ref().and_then(|id| manager.state(id)).copied();
        let pinned = state.is_some_and(|state| state.view_mode == ViewMode::DockPinned);
        let is_maximized = active
            .as_ref()
            .is_some_and(|id| manager.maximized() == Some(id.name().as_str()));
        let side = manager.any_visible_where(|anchor| anchor != Anchor::Bottom);
        let bottom = manager.any_visible_where(|anchor| anchor == Anchor::Bottom);
        let mut states = vec![
            (active_hide(), active.is_some(), None),
            (active_hide_side(), side, None),
            (active_hide_bottom(), bottom, None),
            (active_hide_all(), side || bottom, None),
            (active_jump_to_last(), manager.last_active().is_some(), None),
            (active_maximize(), pinned, Some(is_maximized)),
        ];
        for mode in ViewMode::ALL {
            let checked = state.is_some_and(|state| state.view_mode == mode);
            states.push((
                active_view_mode().level(mode.name()),
                state.is_some(),
                Some(checked),
            ));
        }
        for place in Place::ALL {
            let enabled = state.is_some_and(|state| state.place != place);
            states.push((active_move_to().level(place.name()), enabled, None));
        }
        for stretch in Stretch::ALL {
            states.push((active_resize().level(stretch.name()), pinned, None));
        }
        let applied = manager.layouts().applied();
        states.push((layouts_default(), true, Some(*applied == Applied::Default)));
        for name in manager.layouts().names() {
            let id = layout_action(&layouts_custom(), &name);
            states.push((id, true, Some(*applied == Applied::Layout(name))));
        }
        states
    });
    let changed = |registry: &aide_core::actions::ActionRegistry| {
        states.iter().any(|(id, enabled, checked)| {
            registry
                .action(id)
                .is_some_and(|a| a.enabled != *enabled || a.checked != *checked)
        })
    };
    if app.actions.with_untracked(changed) {
        app.actions.update(|registry| {
            for (id, enabled, checked) in states {
                if let Some(action) = registry.action_mut(&id) {
                    action.enabled = enabled;
                    action.checked = checked;
                }
            }
        });
    }
}

// The options menu of a Tool Window works on that window, active or not.

pub fn view_mode_items(app: App, id: &HierarchicalId) -> Vec<MenuItem> {
    let current = app
        .tool_windows
        .with_untracked(|m| m.state(id).map(|state| state.view_mode));
    let item = |mode: ViewMode| {
        let target = id.clone();
        let run = move || app.update_tool_windows(|manager| manager.set_view_mode(&target, mode));
        with_state(
            MenuItem::new(mode.label(), run),
            true,
            Some(current == Some(mode)),
        )
    };
    ViewMode::ALL.map(item).to_vec()
}

pub fn move_to_items(app: App, id: &HierarchicalId) -> Vec<MenuItem> {
    let current = app
        .tool_windows
        .with_untracked(|m| m.state(id).map(|state| state.place));
    let item = |place: Place| {
        let target = id.clone();
        MenuItem::new(place.label(), move || {
            app.update_tool_windows(|manager| manager.move_to(&target, place));
        })
    };
    Place::ALL
        .into_iter()
        .filter(|place| Some(*place) != current)
        .map(item)
        .collect()
}

pub fn resize_items(app: App, id: &HierarchicalId) -> Vec<MenuItem> {
    let (pinned, is_maximized) = app.tool_windows.with_untracked(|manager| {
        let pinned = manager
            .state(id)
            .is_some_and(|s| s.view_mode == ViewMode::DockPinned);
        (pinned, manager.maximized() == Some(id.name().as_str()))
    });
    let item = |stretch: Stretch| {
        let target = id.clone();
        let run = move || app.update_tool_windows(|manager| manager.stretch(&target, stretch));
        with_state(MenuItem::new(stretch.label(), run), pinned, None)
    };
    let mut items = Stretch::ALL.map(item).to_vec();
    let target = id.clone();
    let maximize = MenuItem::new(text("Maximize Tool Window"), move || {
        app.update_tool_windows(|manager| manager.toggle_maximized(&target));
    });
    items.extend([
        MenuItem::Separator,
        with_state(maximize, pinned, Some(is_maximized)),
    ]);
    items
}

fn with_state(item: MenuItem, enable: bool, check: Option<bool>) -> MenuItem {
    match item {
        MenuItem::Command {
            text,
            shortcut,
            icon,
            run,
            ..
        } => MenuItem::Command {
            text,
            shortcut,
            icon,
            run,
            enabled: enable,
            checked: check,
        },
        other => other,
    }
}

/// The activate entries of the Tool Windows without a button on a bar.
pub fn removed_items(app: App) -> Vec<MenuItem> {
    let mut removed = app.tool_windows.with_untracked(|manager| {
        manager
            .descriptors()
            .filter(|d| {
                manager
                    .state(&d.id)
                    .is_some_and(|state| state.removed_from_bar)
            })
            .map(|d| (d.title.to_lowercase(), activate_action_id(&d.id)))
            .collect::<Vec<_>>()
    });
    removed.sort();
    let items: Vec<_> = removed
        .iter()
        .filter_map(|(_, id)| untrack(|| MenuItem::action(app, id)))
        .collect();
    if items.is_empty() {
        return vec![MenuItem::Note(tr(
            "ToolWindowBarButtons",
            "No hidden tool windows",
        ))];
    }
    items
}

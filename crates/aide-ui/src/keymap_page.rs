//! The Keymap settings page.

use aide_core::{
    HelpTopicId, HierarchicalId, KeySequence,
    actions::strip_mnemonic,
    constants,
    i18n::{args, tr},
    keymap::{KeymapMenuEntry, KeymapNode, PendingKeymap, keymap_context_menu, keymap_tree},
    protocol::SettingsScope,
    settings_pages::SettingsPageModel,
};
use leptos::prelude::*;

use crate::{
    app::App,
    dialog::{DialogOptions, cancel, ok},
    menu::MenuItem,
    settings_dialog::SettingsPage,
    tree::{TreeNode, TreeView},
    util::Local,
    widgets::{KeySequenceEdit, SearchField},
};

pub struct KeymapPage {
    app: App,
    pending: Local<PendingKeymap>,
}

impl KeymapPage {
    pub fn new(app: App) -> Self {
        let pending = app.actions.with_untracked(PendingKeymap::new);
        Self {
            app,
            pending: RwSignal::new_local(pending),
        }
    }
}

impl SettingsPageModel for KeymapPage {
    fn group(&self) -> HierarchicalId {
        constants::settings_keymap()
    }

    fn group_titles(&self) -> Vec<String> {
        vec![tr("QApplication", "Keymap")]
    }

    fn help_topic(&self) -> HelpTopicId {
        HelpTopicId::new(constants::HELP_TOPIC_KEYMAP)
    }

    fn extra_search_texts(&self) -> Vec<String> {
        self.app.actions.with_untracked(|registry| {
            registry
                .actions()
                .values()
                .map(|action| strip_mnemonic(&action.text))
                .collect()
        })
    }

    fn is_modified(&self) -> bool {
        self.pending.with(PendingKeymap::is_any_dirty)
    }

    fn reset(&self) {
        self.pending
            .set(self.app.actions.with_untracked(PendingKeymap::new));
    }

    fn apply(&self) {
        self.app
            .with_settings(SettingsScope::Versionable, |settings| {
                self.app.actions.update(|registry| {
                    self.pending
                        .update(|pending| pending.commit(registry, settings));
                });
            });
    }
}

fn to_tree(nodes: Vec<KeymapNode>) -> Vec<TreeNode> {
    nodes
        .into_iter()
        .map(|node| TreeNode {
            key: node.id.name(),
            label: node.label,
            detail: node
                .shortcuts
                .as_deref()
                .map(KeySequence::list_to_string)
                .unwrap_or_default(),
            tooltip: node.description,
            icon: node.icon,
            modified: node.customized,
            children: to_tree(node.children),
        })
        .collect()
}

impl SettingsPage for KeymapPage {
    fn view(&self) -> AnyView {
        let Self { app, pending } = *self;
        let column = |text| tr("KeyMapTreeModel", text);
        let pattern = RwSignal::new(String::new());
        let nodes = Signal::derive(move || {
            let tree = app
                .actions
                .with(|registry| pending.with(|p| keymap_tree(registry, p)));
            to_tree(KeymapNode::filter(&tree, &pattern.get()))
        });
        let selected = RwSignal::new(None);
        let open_menu = move |(key, x, y): (String, i32, i32)| {
            let items = menu_items(app, pending, &key);
            if !items.is_empty() {
                app.show_menu(items, x, y);
            }
        };
        let activate = move |key: String| {
            if let Some(id) = find_action(app, &key) {
                add_shortcut(app, pending, id);
            }
        };
        view! {
            <div class="aide-keymap">
                <SearchField value=pattern placeholder=tr("SearchFilterWidget", "Search ...") />
                <TreeView
                    nodes=nodes
                    selected=selected
                    label=tr("QApplication", "Keymap")
                    headers=(column("Action"), column("Shortcuts"))
                    on_activate=activate
                    on_context_menu=open_menu
                />
            </div>
        }
        .into_any()
    }
}

fn find_action(app: App, name: &str) -> Option<HierarchicalId> {
    app.actions.with_untracked(|registry| {
        registry
            .actions()
            .keys()
            .find(|id| id.name() == name)
            .cloned()
    })
}

fn menu_items(app: App, pending: Local<PendingKeymap>, name: &str) -> Vec<MenuItem> {
    let text = |text| tr("KeymapContextMenuProvider", text);
    let Some(id) = find_action(app, name) else {
        return Vec::new();
    };
    let entries = app.actions.with_untracked(|registry| {
        pending.with_untracked(|pending| keymap_context_menu(registry, pending, &id))
    });
    entries
        .into_iter()
        .map(|entry| {
            let id = id.clone();
            match entry {
                KeymapMenuEntry::Separator => MenuItem::Separator,
                KeymapMenuEntry::AddShortcut => {
                    MenuItem::new(text("Add keyboard shortcut"), move || {
                        add_shortcut(app, pending, id.clone());
                    })
                }
                KeymapMenuEntry::RemoveShortcut(keys) => {
                    let label = args(&text("Remove %1"), &[&keys.to_string().replace('&', "&&")]);
                    MenuItem::new(label, move || {
                        pending.update(|pending| pending.remove(&id, &keys))
                    })
                }
                KeymapMenuEntry::ResetToDefault => {
                    MenuItem::new(text("Reset to default"), move || {
                        let defaults = app.actions.with_untracked(|registry| {
                            registry
                                .action(&id)
                                .map(|action| action.default_shortcuts.clone())
                        });
                        pending.update(|pending| pending.set(&id, defaults.unwrap_or_default()));
                    })
                }
            }
        })
        .collect()
}

fn add_shortcut(app: App, pending: Local<PendingKeymap>, id: HierarchicalId) {
    let text = |text| tr("AddShortcutDialog", text);
    app.open_dialog(DialogOptions::new(text("Add Keyboard Shortcut")), move |dialog| {
        let keys = RwSignal::new(None::<KeySequence>);
        let id = StoredValue::new(id.clone());
        let conflicts = move || {
            let Some(keys) = keys.get() else { return Vec::new() };
            let ids = pending.with(|pending| id.with_value(|id| pending.assigned_to(&keys, id)));
            let name = |id: &HierarchicalId| {
                app.actions.with(|registry| registry.action(id).map(|a| strip_mnemonic(&a.text)))
            };
            ids.iter().map(|id| name(id).unwrap_or_else(|| id.name())).collect()
        };
        let accept = move |_| {
            if let Some(keys) = keys.get_untracked() {
                pending.update(|pending| id.with_value(|id| pending.add(id, keys)));
            }
            dialog.close();
        };
        view! {
            <KeySequenceEdit value=keys autofocus=true />
            <fieldset class="aide-group aide-conflicts">
                <legend>{text("Already assigned to:")}</legend>
                <ul role="status">
                    {move || {
                        conflicts().into_iter().map(|name: String| view! { <li>{name}</li> }).collect_view()
                    }}
                </ul>
            </fieldset>
            <footer>
                <button class="aide-primary" disabled=move || keys.with(Option::is_none) on:click=accept>
                    {ok()}
                </button>
                <button on:click=move |_| dialog.close()>{cancel()}</button>
            </footer>
        }
    });
}

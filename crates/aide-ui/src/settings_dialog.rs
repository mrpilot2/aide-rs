//! The settings dialog.

use std::collections::HashMap;

use aide_core::{
    HierarchicalId,
    i18n::tr,
    protocol::SettingsScope,
    search,
    settings::keys,
    settings_pages::{
        GroupNode, PageInfo, SettingsPageModel, filter_tree, group_tree, pages_in_order, title_path,
    },
};
use leptos::{html, prelude::*};
use serde_json::json;
use web_sys::{Element, HtmlElement};

use crate::{
    app::App,
    dialog::{DialogHandle, DialogOptions, cancel, ok},
    menu::MenuItem,
    tree::{TreeNode, TreeView},
    util::{Shared, query},
    widgets::SearchField,
};

const DEFAULT_SIZE: (i32, i32) = (900, 620);

/// A page of the settings dialog.
pub trait SettingsPage: SettingsPageModel {
    /// The fields of the page, which edit its draft.
    fn view(&self) -> AnyView;
}

/// What a settings page edits, next to what is stored.
pub struct Draft<T: Send + Sync + 'static> {
    /// What the fields of the page show and change.
    pub value: RwSignal<T>,
    saved: RwSignal<T>,
}

impl<T: Send + Sync> Clone for Draft<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Send + Sync> Copy for Draft<T> {}

impl<T: Clone + PartialEq + Send + Sync> Draft<T> {
    pub fn new(value: T) -> Self {
        Self {
            value: RwSignal::new(value.clone()),
            saved: RwSignal::new(value),
        }
    }

    /// Takes over what is stored.
    pub fn load(&self, stored: T) {
        self.saved.set(stored.clone());
        self.value.set(stored);
    }

    /// The draft, which counts as stored from now on.
    pub fn commit(&self) -> T {
        let value = self.value.get_untracked();
        self.saved.set(value.clone());
        value
    }

    pub fn is_modified(&self) -> bool {
        self.value
            .with(|value| self.saved.with(|saved| value != saved))
    }

    /// A signal for one field of the draft, to bind an input to.
    pub fn field<F>(&self, read: fn(&T) -> &F, write: fn(&mut T) -> &mut F) -> Field<F>
    where
        F: Clone + PartialEq + Send + Sync + 'static,
    {
        let value = self.value;
        (
            Signal::derive(move || value.with(|value| read(value).clone())),
            Callback::new(move |new| value.update(|value| *write(value) = new)),
        )
    }
}

/// How to read and how to change one field of a [`Draft`].
pub type Field<F> = (Signal<F>, Callback<F>);

type Pages = Vec<Shared<dyn SettingsPage>>;

pub fn show(app: App, group: Option<HierarchicalId>) {
    if app.settings_page.with_untracked(Option::is_some) {
        if let Some(group) = group {
            app.settings_page.set(Some(group));
        }
        return;
    }
    let pages: Pages = app
        .pages
        .with_value(|pages| pages.pages().cloned().collect());
    if pages.is_empty() {
        return;
    }
    pages.iter().for_each(|page| page.reset());
    let info = pages
        .iter()
        .map(|page| PageInfo {
            group: page.group(),
            titles: page.group_titles(),
        })
        .collect::<Vec<_>>();
    let tree = group_tree(&info);
    let (last, geometry) = app.with_settings(SettingsScope::Unversionable, |settings| {
        let last = settings.get::<String>(&keys::settings_dialog_selected_group());
        (
            last,
            settings
                .value(&keys::settings_dialog_geometry())
                .unwrap_or_default(),
        )
    });
    let first = || {
        pages_in_order(&tree)
            .first()
            .map(|index| info[*index].group.clone())
    };
    let last = || {
        info.iter()
            .map(|page| &page.group)
            .find(|g| Some(g.name()) == last)
            .cloned()
    };
    app.settings_page.set(group.or_else(last).or_else(first));

    let number = |key: &str| {
        geometry[key]
            .as_i64()
            .and_then(|value| i32::try_from(value).ok())
    };
    let size = number("width")
        .zip(number("height"))
        .unwrap_or(DEFAULT_SIZE);
    let tree_width = number("tree");
    let on_close = move || {
        let selected = app.settings_page.try_update(Option::take).flatten();
        let width_of = |selector| document().query_selector(selector).ok().flatten();
        let sizes =
            width_of(".aide-dialog:has(.aide-settings)").zip(width_of(".aide-settings-tree"));
        app.with_settings(SettingsScope::Unversionable, |settings| {
            if let Some(selected) = selected {
                settings.set(&keys::settings_dialog_selected_group(), &selected.name());
            }
            if let Some((dialog, tree)) = sizes {
                let (dialog, tree) = (
                    dialog.get_bounding_client_rect(),
                    tree.get_bounding_client_rect(),
                );
                let geometry = json!({
                    "width": dialog.width() as i32,
                    "height": dialog.height() as i32,
                    "tree": tree.width() as i32,
                });
                settings.set_value(&keys::settings_dialog_geometry(), geometry);
            }
        });
    };
    let options = DialogOptions::new(tr("SettingsDialog", "Settings"))
        .resizable(size)
        .on_close(on_close);
    app.open_dialog(options, move |dialog| {
        settings_view(app, dialog, pages.clone(), &tree, tree_width)
    });
}

/// The elements of a page that have a text of their own.
fn text_elements(page: &Element) -> Vec<(HtmlElement, String)> {
    let mut found = Vec::new();
    for element in query(page, "*") {
        let children = element.child_nodes();
        let own: String = (0..children.length())
            .filter_map(|index| children.item(index))
            .filter(|node| node.node_type() == web_sys::Node::TEXT_NODE)
            .filter_map(|node| node.text_content())
            .collect();
        let own = own.trim();
        if !own.is_empty() {
            found.push((element, own.to_owned()));
        }
    }
    found
}

fn page_element(index: usize) -> Option<Element> {
    document().get_element_by_id(&format!("aide-settings-page-{index}"))
}

fn page_texts(index: usize, page: &dyn SettingsPage) -> Vec<String> {
    let elements = page_element(index)
        .map(|page| text_elements(&page))
        .unwrap_or_default();
    elements
        .into_iter()
        .map(|(_, text)| text)
        .chain(page.extra_search_texts())
        .collect()
}

/// Frames what matches a search and dims the rest of the page.
fn mark_matches(index: usize, words: &[&str]) {
    let Some(page) = page_element(index) else {
        return;
    };
    let elements = text_elements(&page);
    let any = elements
        .iter()
        .any(|(_, text)| search::matches_any_word(text, words));
    for (element, text) in elements {
        // An option of a list is marked by marking the list.
        let target = element
            .closest("select")
            .ok()
            .flatten()
            .unwrap_or_else(|| element.clone().into());
        let hit = any && search::matches_any_word(&text, words);
        let classes = target.class_list();
        let is_option = element.tag_name().eq_ignore_ascii_case("option");
        let _ = classes.toggle_with_force(
            "aide-hit",
            hit || (is_option && classes.contains("aide-hit") && any),
        );
        if !is_option {
            let contains_hit = || {
                text_elements(&element)
                    .iter()
                    .any(|(_, text)| search::matches_any_word(text, words))
            };
            let _ = classes.toggle_with_force("aide-miss", any && !hit && !contains_hit());
        }
    }
}

fn to_tree(nodes: &[GroupNode], pages: &Pages) -> Vec<TreeNode> {
    nodes
        .iter()
        .map(|node| TreeNode {
            modified: node.page.is_some_and(|page| pages[page].is_modified()),
            ..TreeNode::new(node.id.name(), node.title.clone())
                .children(to_tree(&node.children, pages))
        })
        .collect()
}

fn find_id(nodes: &[GroupNode], name: &str) -> Option<HierarchicalId> {
    nodes.iter().find_map(|node| {
        if node.id.name() == name {
            Some(node.id.clone())
        } else {
            find_id(&node.children, name)
        }
    })
}

fn settings_view(
    app: App,
    dialog: DialogHandle,
    pages: Pages,
    tree: &[GroupNode],
    tree_width: Option<i32>,
) -> impl IntoView + use<> {
    let tree = StoredValue::new(tree.to_vec());
    let pages = StoredValue::new_local(pages);
    let text = |text| tr("SettingsDialog", text);
    let button = |text| tr("QPlatformTheme", text);
    let index_of: HashMap<HierarchicalId, usize> = pages.with_value(|pages| {
        pages
            .iter()
            .enumerate()
            .map(|(i, page)| (page.group(), i))
            .collect()
    });
    // `None` while a group without a page is selected.
    let current = Memo::new(move |_| {
        app.settings_page
            .with(|id| id.as_ref().and_then(|id| index_of.get(id).copied()))
    });
    let with_current = move |run: &dyn Fn(&dyn SettingsPage)| {
        if let Some(index) = current.get_untracked() {
            pages.with_value(|pages| run(&**pages[index]));
        }
    };
    let modified = Memo::new(move |_| {
        pages.with_value(|pages| {
            pages
                .iter()
                .map(|page| page.is_modified())
                .collect::<Vec<_>>()
        })
    });

    // Search
    let pattern = RwSignal::new(String::new());
    let filtered = RwSignal::new(tree.get_value());
    Effect::new(move |_| {
        let pattern = pattern.get();
        let words = search::tokenize(&pattern);
        let texts = pages.with_value(|pages| {
            pages
                .iter()
                .enumerate()
                .map(|(i, page)| page_texts(i, &***page))
                .collect::<Vec<_>>()
        });
        let matches = |page: usize| {
            texts[page]
                .iter()
                .any(|text| search::matches_any_word(text, &words))
        };
        let nodes = tree.with_value(|tree| filter_tree(tree, &pattern, &matches));
        if !words.is_empty() {
            let order = pages_in_order(&nodes);
            let scores: Vec<_> = order
                .iter()
                .map(|index| {
                    let titles = pages.with_value(|pages| pages[*index].group_titles());
                    let title = titles.last().cloned();
                    let all: Vec<_> = texts[*index].iter().cloned().chain(title).collect();
                    search::score_all(&all, &words)
                })
                .collect();
            let shown = current.get_untracked();
            let position = order.iter().position(|index| Some(*index) == shown);
            if let Some(best) = search::best_page(&scores, position) {
                let group = pages.with_value(|pages| pages[order[best]].group());
                app.settings_page.set(Some(group));
            }
        }
        filtered.set(nodes);
    });
    Effect::new(move |_| {
        let pattern = pattern.get();
        let count = pages.with_value(Vec::len);
        // The pages have to be there.
        request_animation_frame(move || {
            let words = search::tokenize(&pattern);
            (0..count).for_each(|index| mark_matches(index, &words));
        });
    });
    let commit_search = Callback::new(move |()| {
        app.with_settings(SettingsScope::Unversionable, |settings| {
            search::commit_to_history(settings, &pattern.get_untracked());
        });
    });
    let show_history = move |event: web_sys::MouseEvent| {
        let history = app.with_settings(SettingsScope::Unversionable, |settings| {
            search::history(settings)
        });
        let items: Vec<_> = history
            .into_iter()
            .map(|entry| {
                MenuItem::new(entry.replace('&', "&&"), move || pattern.set(entry.clone()))
            })
            .collect();
        if !items.is_empty() {
            app.show_menu(items, event.client_x(), event.client_y());
        }
    };

    // Tree and page
    let nodes = Signal::derive_local(move || {
        filtered.with(|nodes| pages.with_value(|pages| to_tree(nodes, pages)))
    });
    let nodes = Memo::new(move |_| nodes.get());
    let selected = RwSignal::new(app.settings_page.get_untracked().map(|id| id.name()));
    Effect::new(move |_| {
        let name = app
            .settings_page
            .with(|id| id.as_ref().map(HierarchicalId::name));
        if name.is_some() && selected.get_untracked() != name {
            selected.set(name);
        }
    });
    Effect::new(move |_| {
        let id = selected
            .get()
            .and_then(|name| tree.with_value(|tree| find_id(tree, &name)));
        if id.is_some() && app.settings_page.get_untracked() != id {
            commit_search.run(());
            app.settings_page.set(id);
        }
    });
    let breadcrumb = move || {
        let id = app.settings_page.get();
        id.map(|id| tree.with_value(|tree| title_path(tree, &id)).join(" › "))
    };
    let page_views = pages.with_value(|pages| {
        pages
            .iter()
            .enumerate()
            .map(|(index, page)| {
                view! {
                    <div
                        id=format!("aide-settings-page-{index}")
                        class="aide-settings-page"
                        data-help-topic=page.help_topic().as_str().to_owned()
                        style:display=move || if current.get() == Some(index) { "" } else { "none" }
                    >
                        {page.view()}
                    </div>
                }
            })
            .collect_view()
    });

    // Buttons
    let current_modified = move || {
        current
            .get()
            .is_some_and(|index| modified.with(|m| m[index]))
    };
    let apply = move || {
        pages.with_value(|pages| {
            pages
                .iter()
                .filter(|page| untrack(|| page.is_modified()))
                .for_each(|page| page.apply());
        });
    };
    let help_available = move || {
        current.get().is_some_and(|index| {
            pages.with_value(|pages| app.is_help_available(&pages[index].help_topic()))
        })
    };
    let help = app.is_help_active().then(|| {
        view! {
            <button
                class="aide-help-button"
                disabled=move || !help_available()
                on:click=move |_| {
                    with_current(
                        &|page| {
                            app.show_help(&page.help_topic());
                        },
                    );
                }
            >
                {button("Help")}
            </button>
        }
    });
    let body = NodeRef::<html::Div>::new();
    Effect::new(move |_| {
        // Each page starts at its top.
        current.track();
        if let Some(body) = body.get() {
            body.set_scroll_top(0);
        }
    });
    view! {
        <div class="aide-settings">
            <div class="aide-settings-tree" style:width=tree_width.map(|width| format!("{width}px"))>
                <div class="aide-settings-search">
                    <SearchField value=pattern placeholder=text("Search settings…") on_commit=commit_search />
                    <button
                        class="aide-flat"
                        title=tr("SearchLineEdit", "Show recent searches")
                        aria-label=tr("SearchLineEdit", "Show recent searches")
                        aria-haspopup="menu"
                        on:click=show_history
                    >
                        "▾"
                    </button>
                </div>
                <TreeView nodes=nodes selected=selected label=text("Settings") />
            </div>
            <div class="aide-settings-main">
                <div class="aide-breadcrumb">
                    <strong>{breadcrumb}</strong>
                    <button
                        class="aide-link"
                        style:visibility=move || if current_modified() { "visible" } else { "hidden" }
                        on:click=move |_| with_current(&|page| page.reset())
                    >
                        {text("Reset")}
                    </button>
                </div>
                <div class="aide-settings-body" node_ref=body>
                    {page_views}
                </div>
            </div>
        </div>
        <footer>
            {help}
            <button
                class="aide-primary"
                on:click=move |_| {
                    apply();
                    dialog.close();
                }
            >
                {ok()}
            </button>
            <button on:click=move |_| dialog.close()>{cancel()}</button>
            <button disabled=move || !modified.with(|m| m.contains(&true)) on:click=move |_| apply()>
                {button("Apply")}
            </button>
        </footer>
    }
}

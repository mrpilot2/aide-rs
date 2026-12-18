//! A tree view.

use std::collections::HashSet;

use aide_core::i18n::tr;
use leptos::{ev, html, prelude::*};
use web_sys::MouseEvent;

use crate::{icon::Icon, util::query};

/// A line of a [`TreeView`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct TreeNode {
    /// Identifies the node among all nodes of the tree.
    pub key: String,
    pub label: String,
    /// The text of the second column, if the tree has one.
    pub detail: String,
    pub tooltip: String,
    pub icon: Option<String>,
    /// Whether to show it as changed by the user.
    pub modified: bool,
    pub children: Vec<TreeNode>,
}

impl TreeNode {
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    #[must_use]
    pub fn children(mut self, children: impl IntoIterator<Item = Self>) -> Self {
        self.children = children.into_iter().collect();
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Row {
    /// The node without its children.
    node: TreeNode,
    depth: usize,
    /// `None` for nodes without children.
    expanded: Option<bool>,
}

fn flatten(nodes: &[TreeNode], collapsed: &HashSet<String>, depth: usize, rows: &mut Vec<Row>) {
    for node in nodes {
        let expanded = !collapsed.contains(&node.key);
        rows.push(Row {
            node: TreeNode {
                children: Vec::new(),
                ..node.clone()
            },
            depth,
            expanded: (!node.children.is_empty()).then_some(expanded),
        });
        if expanded {
            flatten(&node.children, collapsed, depth + 1, rows);
        }
    }
}

/// A tree whose nodes can be selected, collapsed and activated, with the mouse
/// or the keyboard. All nodes start expanded.
#[component]
pub fn TreeView(
    #[prop(into)] nodes: Signal<Vec<TreeNode>>,
    /// The key of the selected node.
    selected: RwSignal<Option<String>>,
    #[prop(into)] label: String,
    /// The titles of the two columns; without them there is only one.
    #[prop(optional)]
    headers: Option<(String, String)>,
    /// Runs with the key of a node on a double click or Enter.
    #[prop(optional, into)]
    on_activate: Option<Callback<String>>,
    /// Runs with the key of a node and a position of the window.
    #[prop(optional, into)]
    on_context_menu: Option<Callback<(String, i32, i32)>>,
) -> impl IntoView {
    let collapsed = RwSignal::new(HashSet::new());
    let rows = Memo::new(move |_| {
        let mut rows = Vec::new();
        nodes.with(|nodes| collapsed.with(|collapsed| flatten(nodes, collapsed, 0, &mut rows)));
        rows
    });
    let toggle = move |key: &str, expand: bool| {
        collapsed.update(|collapsed| {
            if expand {
                collapsed.remove(key)
            } else {
                collapsed.insert(key.to_owned())
            };
        });
    };
    let root = NodeRef::<html::Div>::new();
    // Keeps the selection in sight, also when it changes from outside.
    Effect::new(move |_| {
        let key = selected.get();
        let Some(root) = root.get().filter(|_| key.is_some()) else {
            return;
        };
        request_animation_frame(move || {
            if let Some(row) = query(&root, "[aria-selected='true']").first() {
                scroll_into_view(&root, row);
            }
        });
    });
    let on_keydown = move |event: ev::KeyboardEvent| {
        let rows = rows.get_untracked();
        let current = selected.get_untracked();
        let index = rows
            .iter()
            .position(|row| Some(&row.node.key) == current.as_ref());
        let row = index.map(|index| &rows[index]);
        let last = rows.len().saturating_sub(1);
        let target = match event.key().as_str() {
            "ArrowDown" => Some(index.map_or(0, |index| (index + 1).min(last))),
            "ArrowUp" => Some(index.map_or(0, |index| index.saturating_sub(1))),
            "Home" => Some(0),
            "End" => Some(last),
            "ArrowLeft" => match row {
                Some(Row {
                    expanded: Some(true),
                    node,
                    ..
                }) => {
                    toggle(&node.key, false);
                    None
                }
                Some(Row { depth, .. }) => rows[..index.unwrap_or(0)]
                    .iter()
                    .rposition(|parent| parent.depth < *depth),
                None => None,
            },
            "ArrowRight" => match row {
                Some(Row {
                    expanded: Some(false),
                    node,
                    ..
                }) => {
                    toggle(&node.key, true);
                    None
                }
                Some(Row {
                    expanded: Some(true),
                    ..
                }) => index.map(|index| index + 1),
                _ => None,
            },
            "Enter" if on_activate.is_some() => {
                if let (Some(on_activate), Some(row)) = (on_activate, row) {
                    on_activate.run(row.node.key.clone());
                }
                None
            }
            _ => return,
        };
        event.prevent_default();
        if let Some(row) = target.and_then(|target| rows.get(target)) {
            selected.set(Some(row.node.key.clone()));
        }
    };
    let two_columns = headers.is_some();
    let row_view = move |row: Row| {
        let Row {
            node,
            depth,
            expanded,
        } = row;
        let key = StoredValue::new(node.key.clone());
        let is_selected = move || key.with_value(|key| selected.with(|s| s.as_ref() == Some(key)));
        let on_menu = move |event: MouseEvent| {
            event.prevent_default();
            selected.set(Some(key.get_value()));
            if let Some(on_context_menu) = on_context_menu {
                on_context_menu.run((key.get_value(), event.client_x(), event.client_y()));
            }
        };
        view! {
            <div
                class="aide-tree-row"
                class:aide-modified=node.modified
                role="treeitem"
                {..leptos::attr::custom::custom_attribute("aria-level", (depth + 1).to_string())}
                aria-expanded=expanded.map(|expanded| expanded.to_string())
                aria-selected=move || is_selected().to_string()
                title=node.tooltip
                data-key=node.key
                on:click=move |_| selected.set(Some(key.get_value()))
                on:dblclick=move |_| match on_activate {
                    Some(on_activate) if expanded.is_none() => on_activate.run(key.get_value()),
                    _ => key.with_value(|key| toggle(key, expanded == Some(false))),
                }
                on:contextmenu=on_menu
            >
                <span class="aide-tree-label" style:padding-inline-start=format!("{}em", depth)>
                    <span
                        class="aide-tree-toggle"
                        on:click=move |event| {
                            if let Some(expanded) = expanded {
                                event.stop_propagation();
                                key.with_value(|key| toggle(key, !expanded));
                            }
                        }
                        on:dblclick=|event| event.stop_propagation()
                    >
                        {expanded.map(|expanded| if expanded { "▾" } else { "▸" })}
                    </span>
                    {node.icon.map(|icon| view! { <Icon name=icon /> })}
                    <span>{node.label}</span>
                </span>
                {two_columns.then(|| view! { <span class="aide-tree-detail">{node.detail}</span> })}
            </div>
        }
    };
    view! {
        <div class="aide-tree" class:aide-two-columns=two_columns>
            {headers
                .map(|(first, second)| {
                    view! {
                        <div class="aide-tree-header" aria-hidden="true">
                            <span>{first}</span>
                            <span>{second}</span>
                        </div>
                    }
                })}
            <div
                class="aide-tree-rows"
                role="tree"
                tabindex="0"
                aria-label=label
                node_ref=root
                on:keydown=on_keydown
            >
                <For each=move || rows.get() key=Clone::clone children=row_view />
                {move || {
                    rows.with(Vec::is_empty)
                        .then(|| {
                            view! {
                                <p class="aide-placeholder">
                                    {tr("AideTreeView", "There are no elements in this view")}
                                </p>
                            }
                        })
                }}
            </div>
        </div>
    }
}

fn scroll_into_view(container: &web_sys::HtmlElement, row: &web_sys::HtmlElement) {
    let (outer, inner) = (
        container.get_bounding_client_rect(),
        row.get_bounding_client_rect(),
    );
    let above = outer.top() - inner.top();
    let below = inner.bottom() - outer.bottom();
    if above > 0.0 {
        container.set_scroll_top(container.scroll_top() - above.ceil() as i32);
    } else if below > 0.0 {
        container.set_scroll_top(container.scroll_top() + below.ceil() as i32);
    }
}

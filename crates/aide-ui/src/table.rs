//! A table with a search field.

use std::time::Duration;

use aide_core::{
    HierarchicalId,
    filter::{FilterOptions, MultiColumnFilter},
    i18n::{args, tr},
    protocol::SettingsScope,
};
use leptos::{ev, html, prelude::*};

use crate::{app::App, icon::Icon, menu::mnemonic_label, util::focus};

/// How long typing has to pause before the table is filtered.
const TYPING_DELAY: Duration = Duration::from_millis(300);

/// A table the user can search with `Ctrl+F`. `Header: word` searches in one
/// column; see [`MultiColumnFilter`].
#[component]
pub fn DataTable(
    /// What the options of the search are remembered by.
    #[prop(into)]
    id: HierarchicalId,
    headers: Vec<String>,
    #[prop(into)] rows: Signal<Vec<Vec<String>>>,
) -> impl IntoView {
    let app = App::current();
    let option = |name: &str, default: bool| {
        let key = id.level(name);
        let stored = app.with_settings(SettingsScope::Versionable, |s| s.get(&key));
        let value = RwSignal::new(stored.unwrap_or(default));
        Effect::watch(
            move || value.get(),
            move |value, _, _| {
                app.with_settings(SettingsScope::Versionable, |settings| {
                    settings.set(&key, value)
                });
            },
            false,
        );
        value
    };
    let visible = option("isVisible", false);
    let match_case = option("matchCase", false);
    let regex = option("regex", true);

    let text = RwSignal::new(String::new());
    let settled_text = RwSignal::new(String::new());
    Effect::new(move |_| {
        let text = text.get();
        if let Ok(timer) = set_timeout_with_handle(move || settled_text.set(text), TYPING_DELAY) {
            on_cleanup(move || timer.clear());
        }
    });
    let titles = headers.clone();
    let filter = Signal::derive(move || {
        let options = FilterOptions {
            match_case: match_case.get(),
            regex: regex.get(),
        };
        let text = if visible.get() {
            settled_text.get()
        } else {
            String::new()
        };
        MultiColumnFilter::parse(&text, &titles, options)
    });
    let shown = Signal::derive(move || {
        let filter = filter.get();
        let accepted = rows.get().into_iter().filter(|row| filter.accepts(row));
        (accepted.collect::<Vec<_>>(), filter)
    });

    let field = NodeRef::<html::Input>::new();
    let show = move |show: bool| {
        visible.set(show);
        if show {
            request_animation_frame(move || {
                if let Some(field) = field.get_untracked() {
                    focus(&field);
                }
            });
        }
    };
    let on_keydown = move |event: ev::KeyboardEvent| {
        let find = event.ctrl_key() && event.key().eq_ignore_ascii_case("f");
        if find || (event.key() == "Escape" && visible.get_untracked()) {
            event.prevent_default();
            event.stop_propagation();
            show(find);
        }
    };
    let result = move || {
        let (found, all) = (shown.with(|(rows, _)| rows.len()), rows.with(Vec::len));
        (found < all).then(|| {
            let text = tr("SearchFilterWidget", "Found %1 matches out of %2 elements");
            args(&text, &[&found.to_string(), &all.to_string()])
        })
    };
    let body = move || {
        let (rows, filter) = shown.get();
        if rows.is_empty() {
            let mut text = tr("AideTableView", "There are no elements in this view");
            if !filter.is_empty() {
                text.push_str(&tr("AideTableView", " due to active filter"));
            }
            return view! { <tr><td class="aide-placeholder" colspan="100">{text}</td></tr> }
                .into_any();
        }
        rows.into_iter()
            .map(|row| {
                let cells = row.into_iter().enumerate().map(|(column, cell)| {
                    let ranges = filter.highlights(column, &cell);
                    view! { <td>{highlighted(&cell, &ranges)}</td> }
                });
                view! { <tr>{cells.collect_view()}</tr> }
            })
            .collect_view()
            .into_any()
    };
    view! {
        <div class="aide-table" tabindex="0" on:keydown=on_keydown>
            <div class="aide-filter" style:display=move || if visible.get() { "" } else { "none" }>
                <span class="aide-search">
                    <Icon name="edit-find" />
                    <input
                        type="text"
                        node_ref=field
                        placeholder=tr("SearchFilterWidget", "Search ...")
                        bind:value=text
                    />
                </span>
                <label>
                    <input type="checkbox" bind:checked=match_case />
                    {mnemonic_label(&tr("SearchFilterWidget", "Match &Case"))}
                </label>
                <label>
                    <input type="checkbox" bind:checked=regex />
                    {mnemonic_label(&tr("SearchFilterWidget", "Regular E&xpression"))}
                </label>
                <span role="status">{result}</span>
                <button
                    class="aide-flat"
                    title=tr("SearchFilterWidget", "Close")
                    aria-label=tr("SearchFilterWidget", "Close")
                    on:click=move |_| show(false)
                >
                    "✕"
                </button>
            </div>
            <table>
                <thead>
                    <tr>{headers.into_iter().map(|title| view! { <th>{title}</th> }).collect_view()}</tr>
                </thead>
                <tbody>{body}</tbody>
            </table>
        </div>
    }
}

/// `text` with some byte ranges marked.
fn highlighted(text: &str, ranges: &[(usize, usize)]) -> impl IntoView + use<> {
    let mut parts = Vec::new();
    let mut position = 0;
    for (start, end) in ranges {
        parts.push(text[position..*start].to_owned().into_any());
        parts.push(view! { <mark>{text[*start..*end].to_owned()}</mark> }.into_any());
        position = *end;
    }
    parts.push(text[position..].to_owned().into_any());
    parts
}

//! The menu bar and popup menus.

use std::rc::Rc;

use aide_core::{
    HierarchicalId,
    actions::{MenuEntry, split_mnemonic},
};
use leptos::{ev, html, prelude::*};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement};

use crate::{
    app::App,
    icon::Icon,
    util::{Shared, active_element, focus, keep_inside_window, query},
};

/// An entry of a popup menu.
#[derive(Clone)]
pub enum MenuItem {
    Command {
        /// The label; `&` marks the mnemonic.
        text: String,
        shortcut: Option<String>,
        icon: Option<String>,
        /// `None` when it cannot be checked.
        checked: Option<bool>,
        enabled: bool,
        run: Shared<dyn Fn()>,
    },
    Submenu {
        text: String,
        items: Vec<MenuItem>,
    },
    Separator,
    /// A line of text that does nothing.
    Note(String),
}

impl MenuItem {
    pub fn new(text: impl Into<String>, run: impl Fn() + 'static) -> Self {
        let run: Rc<dyn Fn()> = Rc::new(run);
        Self::Command {
            text: text.into(),
            shortcut: None,
            icon: None,
            checked: None,
            enabled: true,
            run: Shared::new(run),
        }
    }

    /// The entry of a registered action; `None` if there is no such action.
    pub fn action(app: App, id: &HierarchicalId) -> Option<Self> {
        app.actions.with(|registry| {
            let action = registry.action(id)?;
            let target = id.clone();
            let run: Rc<dyn Fn()> = Rc::new(move || app.trigger(&target));
            Some(Self::Command {
                text: action.text.clone(),
                shortcut: action.shortcuts().first().map(ToString::to_string),
                icon: action.icon.clone(),
                checked: action.checked,
                enabled: action.enabled,
                run: Shared::new(run),
            })
        })
    }
}

/// The entries of a registered menu.
pub fn menu_items(app: App, id: &HierarchicalId) -> Vec<MenuItem> {
    let entries = app.actions.with(|registry| {
        registry
            .menu(id)
            .map(|menu| menu.entries.clone())
            .unwrap_or_default()
    });
    entries
        .into_iter()
        .filter_map(|entry| match entry {
            MenuEntry::Action(id) => MenuItem::action(app, &id),
            MenuEntry::Submenu(id) => Some(MenuItem::Submenu {
                text: menu_title(app, &id),
                items: menu_items(app, &id),
            }),
            MenuEntry::Separator => Some(MenuItem::Separator),
            MenuEntry::Placeholder(text) => Some(MenuItem::Note(text)),
        })
        .collect()
}

fn menu_title(app: App, id: &HierarchicalId) -> String {
    let title = app
        .actions
        .with(|registry| registry.menu(id).map(|menu| menu.title.clone()));
    title
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| id.levels().last().cloned().unwrap_or_default())
}

/// The menu that is open.
#[derive(Clone)]
pub struct OpenMenu {
    items: Vec<MenuItem>,
    x: i32,
    y: i32,
    /// Its index, for menus of the menu bar.
    bar_index: Option<usize>,
    focus_first: bool,
    return_focus: Option<Shared<HtmlElement>>,
}

impl App {
    /// Opens a menu at a position of the window, e.g. that of the pointer.
    pub fn show_menu(&self, items: Vec<MenuItem>, x: i32, y: i32) {
        self.open_menu_at(items, x, y, None, true);
    }

    fn open_menu_at(
        &self,
        items: Vec<MenuItem>,
        x: i32,
        y: i32,
        bar_index: Option<usize>,
        focus_first: bool,
    ) {
        let return_focus = match self.open_menu.get_untracked() {
            Some(open) => open.return_focus,
            None => active_element().map(|element| Shared::new(Rc::new(element))),
        };
        let menu = OpenMenu {
            items,
            x,
            y,
            bar_index,
            focus_first,
            return_focus,
        };
        self.open_menu.set(Some(menu));
    }

    pub(crate) fn close_menu(&self) {
        if let Some(menu) = self.open_menu.try_update(Option::take).flatten()
            && let Some(element) = menu.return_focus
        {
            focus(&element);
        }
    }

    fn open_bar_menu(&self, index: usize, focus_first: bool) {
        let id = self
            .actions
            .with_untracked(|registry| registry.menu_bar().get(index).cloned());
        let button = document().get_element_by_id(&format!("aide-menu-{index}"));
        if let (Some(id), Some(button)) = (id, button) {
            let rect = button.get_bounding_client_rect();
            let items = untrack(|| menu_items(*self, &id));
            let (x, y) = (rect.left() as i32, rect.bottom() as i32);
            self.open_menu_at(items, x, y, Some(index), focus_first);
        }
    }

    /// Opens the menu whose mnemonic is `key`, if there is one.
    pub(crate) fn open_menu_by_mnemonic(&self, key: &str) -> bool {
        let count = self
            .actions
            .with_untracked(|registry| registry.menu_bar().to_vec());
        let index = count.iter().position(|id| {
            let title = untrack(|| menu_title(*self, id));
            let mnemonic = split_mnemonic(&title).1;
            mnemonic
                .is_some_and(|mnemonic| mnemonic.to_lowercase().to_string() == key.to_lowercase())
        });
        if let Some(index) = index {
            self.open_bar_menu(index, true);
        }
        index.is_some()
    }
}

/// A label with its mnemonic underlined.
pub fn mnemonic_label(text: &str) -> impl IntoView + use<> {
    let (before, mnemonic, after) = split_mnemonic(text);
    view! {
        <span class="aide-menu-text">
            {before} {mnemonic.map(|c| view! { <u>{c.to_string()}</u> })} {after}
        </span>
    }
}

#[component]
pub fn MenuBar() -> impl IntoView {
    let app = App::current();
    let open_index = Memo::new(move |_| {
        app.open_menu
            .with(|menu| menu.as_ref().and_then(|menu| menu.bar_index))
    });
    let entry = move |(index, id): (usize, HierarchicalId)| {
        let title = menu_title(app, &id);
        view! {
            <button
                id=format!("aide-menu-{index}")
                role="menuitem"
                tabindex="-1"
                aria-haspopup="menu"
                class:aide-open=move || open_index.get() == Some(index)
                // The focus stays where it is, as actions may depend on it.
                on:mousedown=|event| event.prevent_default()
                on:click=move |_| {
                    if open_index.get_untracked() == Some(index) {
                        app.close_menu();
                    } else {
                        app.open_bar_menu(index, false);
                    }
                }
                on:pointerenter=move |_| {
                    if open_index.get_untracked().is_some_and(|open| open != index) {
                        app.open_bar_menu(index, false);
                    }
                }
            >
                {mnemonic_label(&title)}
            </button>
        }
    };
    let menus = Memo::new(move |_| app.actions.with(|registry| registry.menu_bar().to_vec()));
    view! {
        <nav class="aide-menubar" role="menubar">
            {move || menus.get().into_iter().enumerate().map(entry).collect_view()}
        </nav>
    }
}

/// Shows the open menu above everything else.
#[component]
pub fn MenuLayer() -> impl IntoView {
    let app = App::current();
    let switch = move |event: ev::KeyboardEvent, step: usize| {
        let count = app
            .actions
            .with_untracked(|registry| registry.menu_bar().len());
        let index = app
            .open_menu
            .with_untracked(|menu| menu.as_ref().and_then(|m| m.bar_index));
        if let Some(index) = index {
            event.prevent_default();
            app.open_bar_menu((index + step) % count, true);
        }
    };
    let on_keydown = move |event: ev::KeyboardEvent| {
        // The shortcuts of the window are off while a menu is open.
        event.stop_propagation();
        let count = app
            .actions
            .with_untracked(|registry| registry.menu_bar().len());
        match event.key().as_str() {
            "Escape" | "Tab" => {
                event.prevent_default();
                app.close_menu();
            }
            "ArrowRight" => switch(event, 1),
            "ArrowLeft" => switch(event, count.saturating_sub(1)),
            _ => {}
        }
    };
    move || {
        app.open_menu.get().map(|menu| {
            view! {
                <div class="aide-menu-layer" on:keydown=on_keydown>
                    <div
                        class="aide-menu-backdrop"
                        on:pointerdown=move |_| app.close_menu()
                        on:contextmenu=|event| event.prevent_default()
                    ></div>
                    <div
                        class="aide-menu-anchor"
                        style:left=format!("{}px", menu.x)
                        style:top=format!("{}px", menu.y)
                    >
                        {menu_list(app, menu.items, menu.focus_first)}
                    </div>
                </div>
            }
        })
    }
}

fn menu_list(app: App, items: Vec<MenuItem>, focus_first: bool) -> AnyView {
    let list = NodeRef::<html::Ul>::new();
    Effect::new(move |_| {
        let Some(element) = list.get() else { return };
        request_animation_frame(move || {
            keep_inside_window(&element);
            if focus_first {
                focus(buttons(&element).first().unwrap_or(&element));
            } else {
                focus(&element);
            }
        });
    });
    view! {
        <ul class="aide-menu" role="menu" tabindex="-1" node_ref=list on:keydown=on_menu_key>
            {items.into_iter().map(|item| menu_entry(app, item)).collect_view()}
        </ul>
    }
    .into_any()
}

fn buttons(list: &Element) -> Vec<HtmlElement> {
    query(list, ":scope > li > button:not(:disabled)")
}

fn on_menu_key(event: ev::KeyboardEvent) {
    let list: HtmlElement = event
        .current_target()
        .expect("a listener has a target")
        .unchecked_into();
    let buttons = buttons(&list);
    if buttons.is_empty() {
        return;
    }
    let current = active_element().and_then(|element| buttons.iter().position(|b| *b == element));
    let last = buttons.len() - 1;
    let target = match event.key().as_str() {
        "ArrowDown" => current.map_or(0, |index| if index == last { 0 } else { index + 1 }),
        "ArrowUp" => current.map_or(last, |index| index.checked_sub(1).unwrap_or(last)),
        "Home" => 0,
        "End" => last,
        key if key.chars().count() == 1 => {
            let key = key.to_lowercase();
            let matching = buttons
                .iter()
                .find(|b| b.get_attribute("data-mnemonic").as_ref() == Some(&key));
            if let Some(button) = matching {
                event.prevent_default();
                event.stop_propagation();
                button.click();
            }
            return;
        }
        _ => return,
    };
    event.prevent_default();
    event.stop_propagation();
    focus(&buttons[target]);
}

fn menu_entry(app: App, item: MenuItem) -> AnyView {
    let mnemonic_of = |text: &str| split_mnemonic(text).1.map(|c| c.to_lowercase().to_string());
    match item {
        MenuItem::Separator => {
            view! { <li class="aide-menu-separator" role="separator"></li> }.into_any()
        }
        MenuItem::Note(text) => view! {
            <li role="none">
                <button role="menuitem" disabled>
                    <span class="aide-menu-mark"></span>
                    <span class="aide-menu-text">{text}</span>
                </button>
            </li>
        }
        .into_any(),
        MenuItem::Command {
            text,
            shortcut,
            icon,
            checked,
            enabled,
            run,
        } => {
            let role = if checked.is_some() {
                "menuitemcheckbox"
            } else {
                "menuitem"
            };
            let mark = match (checked, icon) {
                (Some(true), _) => "✓".into_any(),
                (_, Some(icon)) => view! { <Icon name=icon /> }.into_any(),
                _ => ().into_any(),
            };
            view! {
                <li role="none">
                    <button
                        role=role
                        tabindex="-1"
                        aria-checked=checked.map(|checked| checked.to_string())
                        data-mnemonic=mnemonic_of(&text)
                        disabled=!enabled
                        on:pointerenter=focus_target
                        on:click=move |_| {
                            app.close_menu();
                            app.scoped(&**run);
                        }
                    >
                        <span class="aide-menu-mark">{mark}</span>
                        {mnemonic_label(&text)}
                        <span class="aide-menu-shortcut">{shortcut}</span>
                    </button>
                </li>
            }
            .into_any()
        }
        MenuItem::Submenu { text, items } => {
            // `Some(true)` when opened with the keyboard.
            let open = RwSignal::new(None::<bool>);
            let button = NodeRef::<html::Button>::new();
            let on_keydown = move |event: ev::KeyboardEvent| match event.key().as_str() {
                "ArrowRight" if open.get_untracked() != Some(true) => {
                    event.prevent_default();
                    event.stop_propagation();
                    open.set(Some(true));
                }
                "ArrowLeft" if open.get_untracked().is_some() => {
                    event.prevent_default();
                    event.stop_propagation();
                    open.set(None);
                    if let Some(button) = button.get_untracked() {
                        focus(&button);
                    }
                }
                _ => {}
            };
            view! {
                <li
                    role="none"
                    class="aide-submenu"
                    on:pointerenter=move |_| {
                        if open.get_untracked().is_none() {
                            open.set(Some(false));
                        }
                    }
                    on:pointerleave=move |_| open.set(None)
                    on:keydown=on_keydown
                >
                    <button
                        role="menuitem"
                        tabindex="-1"
                        aria-haspopup="menu"
                        aria-expanded=move || open.get().is_some().to_string()
                        data-mnemonic=mnemonic_of(&text)
                        node_ref=button
                        on:pointerenter=focus_target
                        on:click=move |event| open.set(Some(event.detail() == 0))
                    >
                        <span class="aide-menu-mark"></span>
                        {mnemonic_label(&text)}
                        <span class="aide-menu-arrow">"▸"</span>
                    </button>
                    {move || open.get().map(|by_key| menu_list(app, items.clone(), by_key))}
                </li>
            }
            .into_any()
        }
    }
}

fn focus_target(event: ev::PointerEvent) {
    if let Some(element) = event
        .current_target()
        .and_then(|target| target.dyn_into().ok())
    {
        focus(&element);
    }
}

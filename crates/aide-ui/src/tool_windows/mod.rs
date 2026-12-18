//! Draws the Tool Windows.
//!
//! [`aide_core`] decides where everything is. The panels here are only moved
//! and hidden, never created again, so their contents keep their state.

pub mod commands;
mod dock;

use std::rc::Rc;

use aide_core::{
    HierarchicalId,
    i18n::{args, tr},
    tool_windows::{ToolWindowEvent, activate_action_id, drop, layout::Rect},
};
use leptos::{ev, prelude::*};
use web_sys::PointerEvent;

pub use dock::Dock;

use crate::{
    app::{App, view_fn},
    menu::MenuItem,
    util::{Shared, active_element, focus, focusable, track_pointer},
};

/// How far the pointer has to move until a press becomes a drag.
const DRAG_DISTANCE: i32 = 5;
pub const DOCK_ID: &str = "aide-dock";

/// A button in the title bar of a Tool Window.
#[derive(Clone)]
pub struct TitleAction {
    pub title: String,
    /// The name of an icon; without one the button shows the title.
    pub icon: Option<String>,
    run: Shared<dyn Fn()>,
}

impl TitleAction {
    pub fn new(title: impl Into<String>, icon: Option<&str>, run: impl Fn() + 'static) -> Self {
        let run: Rc<dyn Fn()> = Rc::new(run);
        Self {
            title: title.into(),
            icon: icon.map(Into::into),
            run: Shared::new(run),
        }
    }
}

/// What is inside a Tool Window.
#[derive(Clone)]
pub struct ToolWindowContent {
    view: Shared<dyn Fn() -> AnyView>,
    title_actions: Vec<TitleAction>,
    options: Option<Shared<dyn Fn() -> Vec<MenuItem>>>,
}

impl ToolWindowContent {
    /// `view` is called once, when the Tool Window is shown for the first time.
    pub fn new<V: IntoView + 'static>(view: impl Fn() -> V + 'static) -> Self {
        let view = view_fn(move || view().into_any());
        Self {
            view,
            title_actions: Vec::new(),
            options: None,
        }
    }

    /// Adds buttons to the title bar.
    #[must_use]
    pub fn title_actions(mut self, actions: impl IntoIterator<Item = TitleAction>) -> Self {
        self.title_actions.extend(actions);
        self
    }

    /// Adds entries on top of the options menu.
    #[must_use]
    pub fn options(mut self, items: impl Fn() -> Vec<MenuItem> + 'static) -> Self {
        let items: Rc<dyn Fn() -> Vec<MenuItem>> = Rc::new(items);
        self.options = Some(Shared::new(items));
        self
    }
}

/// A Tool Window on its way to another place.
#[derive(Clone, Debug, PartialEq)]
pub struct Drag {
    pub title: String,
    pub x: i32,
    pub y: i32,
    /// The part of the dock it would land in.
    pub target: Option<Rect>,
}

/// The menu behind "Options" and the right mouse button.
fn options_menu(app: App, id: &HierarchicalId) -> Vec<MenuItem> {
    let text = |text| tr("ToolWindowOptionsMenu", text);
    let content = app
        .contents
        .with_value(|contents| contents.get(&id.name()).cloned());
    let mut items = content
        .and_then(|content| content.options)
        .map(|o| o())
        .unwrap_or_default();
    if !items.is_empty() {
        items.push(MenuItem::Separator);
    }
    items.extend([
        MenuItem::Submenu {
            text: text("View Mode"),
            items: commands::view_mode_items(app, id),
        },
        MenuItem::Submenu {
            text: text("Move To"),
            items: commands::move_to_items(app, id),
        },
        MenuItem::Submenu {
            text: text("Resize"),
            items: commands::resize_items(app, id),
        },
        MenuItem::Separator,
    ]);
    let target = id.clone();
    items.push(MenuItem::new(text("Remove from Sidebar"), move || {
        app.update_tool_windows(|manager| manager.remove_from_bar(&target));
    }));
    let topic = app
        .tool_windows
        .with_untracked(|m| m.descriptor(id).map(|d| d.help_topic.clone()));
    if let Some(topic) = topic.filter(|topic| app.is_help_available(topic)) {
        items.push(MenuItem::Separator);
        items.push(MenuItem::new(text("Help"), move || {
            app.show_help(&topic);
        }));
    }
    items
}

/// The text with the action's shortcut behind it.
fn with_shortcut(app: App, title: &str, action: &HierarchicalId) -> String {
    match app.shortcut_text(action) {
        Some(keys) => format!("{title} ({keys})"),
        None => title.to_owned(),
    }
}

fn hide_tooltip(app: App) -> String {
    match app.shortcut_text(&aide_core::constants::active_hide()) {
        Some(keys) => args(&tr("DockingToolWindowView", "Hide (%1)"), &[&keys]),
        None => tr("DockingToolWindowView", "Hide"),
    }
}

fn bar_tooltip(app: App, id: &HierarchicalId, title: &str) -> String {
    with_shortcut(app, title, &activate_action_id(id))
}

/// Lets the user drag a Tool Window by what was pressed. `on_click` runs when
/// the pointer is released without having moved.
fn start_drag(app: App, id: HierarchicalId, event: &PointerEvent, on_click: impl Fn() + 'static) {
    if event.button() != 0 {
        return;
    }
    let (start_x, start_y) = (event.client_x(), event.client_y());
    let title = app
        .tool_windows
        .with_untracked(|m| m.descriptor(&id).map(|d| d.title.clone()))
        .unwrap_or_default();
    let place = StoredValue::new(None);
    let on_move = move |event: &PointerEvent| {
        let (x, y) = (event.client_x(), event.client_y());
        let moved = (x - start_x).abs().max((y - start_y).abs());
        if app.drag.with_untracked(Option::is_none) && moved < DRAG_DISTANCE {
            return;
        }
        let Some(dock) = document().get_element_by_id(DOCK_ID) else {
            return;
        };
        let bounds = dock.get_bounding_client_rect();
        let size = (bounds.width() as i32, bounds.height() as i32);
        let point = (x - bounds.left() as i32, y - bounds.top() as i32);
        let (found, target) = app.tool_windows.with_untracked(|manager| {
            let appearance = manager.appearance();
            let found = drop::place_at(size, point, appearance);
            (
                found,
                found.map(|place| drop::highlight(size, place, appearance)),
            )
        });
        place.set_value(found);
        app.drag.set(Some(Drag {
            title: title.clone(),
            x,
            y,
            target,
        }));
    };
    track_pointer(on_move, move |finished| {
        if app.drag.try_update(Option::take).flatten().is_none() {
            if finished {
                on_click();
            }
        } else if let (true, Some(place)) = (finished, place.get_value()) {
            app.update_tool_windows(|manager| manager.drop_at(&id, place));
        }
    });
}

fn panel(id: &HierarchicalId) -> Option<web_sys::HtmlElement> {
    let name = id.name();
    let panels = crate::util::query(&document().document_element()?, "[data-tool-window]");
    panels
        .into_iter()
        .find(|panel| panel.get_attribute("data-tool-window").as_ref() == Some(&name))
}

fn has_focus(panel: &web_sys::HtmlElement) -> bool {
    active_element().is_some_and(|element| panel.contains(Some(&element)))
}

/// Moves the keyboard focus the way an event asks for.
pub fn after_event(event: &ToolWindowEvent) {
    match event {
        ToolWindowEvent::FocusRequested(id) => {
            let id = id.clone();
            // The panel is not on the screen yet.
            request_animation_frame(move || {
                let Some(panel) = panel(&id) else { return };
                if has_focus(&panel) {
                    return;
                }
                let content = panel.query_selector(".aide-panel-content").ok().flatten();
                let first = content.and_then(|content| focusable(&content).into_iter().next());
                focus(first.as_ref().unwrap_or(&panel));
            });
        }
        ToolWindowEvent::Hidden(id) if panel(id).is_some_and(|panel| has_focus(&panel)) => {
            let central = document().query_selector(".aide-central").ok().flatten();
            if let Some(central) = central.and_then(|e| wasm_bindgen::JsCast::dyn_into(e).ok()) {
                focus(&central);
            }
        }
        _ => {}
    }
}

/// Tells the manager where the keyboard focus went.
pub fn on_focus_in(app: App, event: &ev::FocusEvent) {
    const ELSEWHERE: &str =
        ".aide-menu-layer, .aide-menubar, .aide-dialog-layer, .aide-balloons, .aide-gotit";
    let Some(target) = event
        .target()
        .and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(t).ok())
    else {
        return;
    };
    // A menu or dialog opened from a Tool Window does not count as leaving it.
    if target.closest(ELSEWHERE).ok().flatten().is_some() {
        return;
    }
    let panel = target.closest("[data-tool-window]").ok().flatten();
    let name = panel.and_then(|panel| panel.get_attribute("data-tool-window"));
    let (unchanged, id) = app.tool_windows.with_untracked(|manager| {
        let id = manager
            .descriptors()
            .map(|d| &d.id)
            .find(|id| Some(id.name()) == name)
            .cloned();
        (manager.focused() == name.as_deref(), id)
    });
    if !unchanged {
        app.update_tool_windows(|manager| manager.focus_changed(id.as_ref()));
    }
}

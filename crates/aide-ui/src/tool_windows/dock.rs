//! The area with the bars, the Tool Windows and the central view.

use std::collections::HashMap;

use aide_core::{
    HierarchicalId, constants,
    i18n::tr,
    tool_windows::{
        Anchor, Place, Split, ToolWindowManager, ViewMode,
        layout::{self, MIN_SIZE, Rect, SPLITTER, Splitter, SplitterTarget},
    },
};
use leptos::{html, prelude::*};
use web_sys::{MouseEvent, PointerEvent};

use super::{DOCK_ID, bar_tooltip, commands, hide_tooltip, options_menu, start_drag};
use crate::{
    app::App,
    banner::BannerStack,
    icon::Icon,
    util::{element_size, track_pointer},
};

const FLOATING_SIZE: (i32, i32) = (400, 300);

fn pixels(value: i32) -> String {
    format!("{value}px")
}

#[component]
pub fn Dock() -> impl IntoView {
    let app = App::current();
    let node = NodeRef::<html::Div>::new();
    let size = element_size(node);
    Effect::new(move |_| {
        let size = size.get();
        app.tool_windows
            .update(|manager| manager.set_dock_size(size));
    });
    let layout = Memo::new(move |_| {
        app.tool_windows
            .with(|manager| layout::compute(manager.dock_size(), manager))
    });
    let ids = Memo::new(move |_| {
        app.tool_windows.with(|manager| {
            manager
                .descriptors()
                .map(|d| d.id.clone())
                .collect::<Vec<_>>()
        })
    });
    let floating = RwSignal::new(HashMap::new());
    let central = Memo::new(move |_| layout.with(|layout| layout.central));
    let place = move |read: fn(&Rect) -> i32| {
        move || pixels(central.get().as_ref().map(read).unwrap_or_default())
    };
    let highlight = move || {
        app.drag
            .with(|drag| drag.as_ref().and_then(|drag| drag.target))
            .map(|rect| {
                view! {
                    <div
                        class="aide-drop-target"
                        style:left=pixels(rect.x)
                        style:top=pixels(rect.y)
                        style:width=pixels(rect.w)
                        style:height=pixels(rect.h)
                    ></div>
                }
            })
    };
    let ghost = move || {
        app.drag.get().map(|drag| {
            view! {
                <div class="aide-drag-ghost" style:left=pixels(drag.x + 12) style:top=pixels(drag.y + 12)>
                    {drag.title}
                </div>
            }
        })
    };
    view! {
        <div class="aide-workspace">
            <Bar anchor=Anchor::Left />
            <div class="aide-dock-column">
                <div id=DOCK_ID class="aide-dock" node_ref=node>
                    <main
                        class="aide-central"
                        tabindex="-1"
                        style:display=move || if central.get().is_some() { "" } else { "none" }
                        style:left=place(|rect| rect.x)
                        style:top=place(|rect| rect.y)
                        style:width=place(|rect| rect.w)
                        style:height=place(|rect| rect.h)
                    >
                        <BannerStack banners=app.banners />
                        <div class="aide-central-content">
                            {move || app.central.get().map(|content| untrack(&**content))}
                        </div>
                    </main>
                    <For
                        each=move || ids.get()
                        key=|id| id.name()
                        children=move |id| view! { <Panel id=id layout=layout floating=floating /> }
                    />
                    <For
                        each=move || layout.get().splitters
                        key=|splitter| format!("{:?}", splitter.target)
                        children=move |splitter| view! { <SplitterHandle splitter=splitter layout=layout /> }
                    />
                    {highlight}
                </div>
                <Bar anchor=Anchor::Bottom />
            </div>
            <Bar anchor=Anchor::Right />
            {ghost}
        </div>
    }
}

#[component]
fn SplitterHandle(splitter: Splitter, layout: Memo<layout::DockLayout>) -> impl IntoView {
    let app = App::current();
    let Splitter {
        horizontal, target, ..
    } = splitter;
    let shown = target.clone();
    let rect = Memo::new(move |_| {
        layout
            .with(|layout| {
                layout
                    .splitters
                    .iter()
                    .find(|s| s.target == shown)
                    .map(|s| s.rect)
            })
            .unwrap_or_default()
    });
    let on_pointer_down = move |event: PointerEvent| {
        event.prevent_default();
        let along = move |event: &PointerEvent| {
            let Some(dock) = document().get_element_by_id(DOCK_ID) else {
                return 0;
            };
            let bounds = dock.get_bounding_client_rect();
            if horizontal {
                event.client_x() - bounds.left() as i32
            } else {
                event.client_y() - bounds.top() as i32
            }
        };
        let target = target.clone();
        let before = rect.get_untracked();
        let grabbed = along(&event) - if horizontal { before.x } else { before.y };
        let id = app.tool_windows.with_untracked(|manager| match &target {
            SplitterTarget::Size { id, .. } => manager
                .descriptors()
                .map(|d| d.id.clone())
                .find(|other| other.name() == *id),
            SplitterTarget::Ratio { .. } => None,
        });
        // The far edge of the window does not move while it is resized.
        let edge = layout.with_untracked(|layout| {
            let rect = match &target {
                SplitterTarget::Size { id, .. } => layout.panel(id).and_then(|panel| panel.rect),
                SplitterTarget::Ratio { .. } => None,
            };
            rect.unwrap_or_default()
        });
        let on_move = move |event: &PointerEvent| {
            let position = along(event) - grabbed;
            app.update_tool_windows(|manager| match (&target, &id) {
                (SplitterTarget::Size { anchor, .. }, Some(id)) => {
                    let size = match anchor {
                        Anchor::Left => position - edge.x,
                        Anchor::Right => edge.x + edge.w - position - SPLITTER,
                        Anchor::Bottom => edge.y + edge.h - position - SPLITTER,
                    };
                    manager.resize(id, size);
                }
                (
                    SplitterTarget::Ratio {
                        anchor,
                        start,
                        length,
                    },
                    _,
                ) if *length > SPLITTER => {
                    let ratio = f64::from(position - start) / f64::from(length - SPLITTER);
                    manager.set_split_ratio(*anchor, ratio);
                }
                _ => {}
            });
        };
        track_pointer(on_move, |_| {});
    };
    let orientation = if horizontal { "vertical" } else { "horizontal" };
    view! {
        <div
            class="aide-splitter"
            class:aide-horizontal=horizontal
            role="separator"
            aria-orientation=orientation
            style:left=move || pixels(rect.get().x)
            style:top=move || pixels(rect.get().y)
            style:width=move || pixels(rect.get().w)
            style:height=move || pixels(rect.get().h)
            on:pointerdown=on_pointer_down
        ></div>
    }
}

#[component]
fn Panel(
    id: HierarchicalId,
    layout: Memo<layout::DockLayout>,
    /// Where the floating windows are, by name.
    floating: RwSignal<HashMap<String, Rect>>,
) -> impl IntoView {
    let app = App::current();
    let name = id.name();
    let content = app
        .contents
        .with_value(|contents| contents.get(&name).cloned());
    let descriptor = app
        .tool_windows
        .with_untracked(|manager| manager.descriptor(&id).cloned());
    let (Some(content), Some(descriptor)) = (content, descriptor) else {
        return ().into_any();
    };

    let key = name.clone();
    let mode = Memo::new(move |_| layout.with(|layout| layout.panel(&key).map(|panel| panel.mode)));
    let floats = move || mode.get().is_some_and(ViewMode::is_floating);
    let key = name.clone();
    let rect = Memo::new(move |_| {
        let docked = layout.with(|layout| layout.panel(&key).map(|panel| panel.rect));
        match docked {
            Some(None) if floats() => {
                let placed = floating.with(|floating| floating.get(&key).copied());
                Some(placed.unwrap_or_else(|| {
                    let (width, height) = app.tool_windows.with(ToolWindowManager::dock_size);
                    let (w, h) = FLOATING_SIZE;
                    Rect::new(((width - w) / 2).max(0), ((height - h) / 2).max(0), w, h)
                }))
            }
            Some(rect) => rect,
            None => None,
        }
    });
    // Created when it is needed for the first time, then kept.
    let created = Memo::new(move |before: Option<&bool>| {
        before.copied().unwrap_or(false) || mode.get().is_some()
    });
    let active = {
        let id = id.clone();
        Memo::new(move |_| {
            app.tool_windows
                .with(|manager| manager.active() == Some(&id))
        })
    };

    // Moves or resizes a floating window.
    let key = name.clone();
    let drag_floating = move |event: &PointerEvent, change: fn(Rect, i32, i32) -> Rect| {
        let Some(before) = rect.get_untracked() else {
            return;
        };
        let (x, y) = (event.client_x(), event.client_y());
        let key = key.clone();
        let on_move = move |event: &PointerEvent| {
            let mut new = change(before, event.client_x() - x, event.client_y() - y);
            let (width, height) = app
                .tool_windows
                .with_untracked(ToolWindowManager::dock_size);
            new.w = new.w.max(MIN_SIZE);
            new.h = new.h.max(MIN_SIZE);
            // The title bar stays reachable.
            new.x = new.x.clamp(MIN_SIZE - new.w, (width - MIN_SIZE).max(0));
            new.y = new.y.clamp(0, (height - MIN_SIZE).max(0));
            floating.update(|floating| {
                floating.insert(key.clone(), new);
            });
        };
        track_pointer(on_move, |_| {});
    };
    let on_title_down = {
        let (id, drag_floating) = (id.clone(), drag_floating.clone());
        move |event: PointerEvent| {
            if event.button() != 0 {
                return;
            }
            if floats() {
                drag_floating(&event, |rect, dx, dy| Rect {
                    x: rect.x + dx,
                    y: rect.y + dy,
                    ..rect
                });
            } else {
                start_drag(app, id.clone(), &event, || {});
            }
        }
    };
    let on_grip_down = move |event: PointerEvent| {
        event.prevent_default();
        drag_floating(&event, |rect, dx, dy| Rect {
            w: rect.w + dx,
            h: rect.h + dy,
            ..rect
        });
    };

    let menu_id = StoredValue::new(id.clone());
    let open_options = move |event: MouseEvent| {
        event.prevent_default();
        event.stop_propagation();
        let items = menu_id.with_value(|id| options_menu(app, id));
        app.show_menu(items, event.client_x(), event.client_y());
    };
    let title_actions = content
        .title_actions
        .iter()
        .cloned()
        .map(|action| {
            let label = match action.icon {
                Some(icon) => view! { <Icon name=icon /> }.into_any(),
                None => action.title.clone().into_any(),
            };
            view! {
                <button class="aide-flat" title=action.title.clone() aria-label=action.title on:click=move |_| app.scoped(|| (action.run)())>
                    {label}
                </button>
            }
        })
        .collect_view();
    let options_label = tr("ToolWindowOptionsMenu", "Options");
    let style = move |read: fn(&Rect) -> i32| {
        move || pixels(rect.get().as_ref().map(read).unwrap_or_default())
    };
    let class = move || match mode.get() {
        Some(ViewMode::DockUnpinned) => "aide-panel aide-unpinned",
        Some(ViewMode::Window) => "aide-panel aide-window",
        Some(ViewMode::Float) => "aide-panel aide-float",
        _ => "aide-panel",
    };
    view! {
        <section
            class=class
            class:aide-active=active
            tabindex="-1"
            data-tool-window=name
            data-help-topic=descriptor.help_topic.as_str().to_owned()
            aria-label=descriptor.title.clone()
            style:display=move || if rect.get().is_some() { "" } else { "none" }
            style:left=style(|rect| rect.x)
            style:top=style(|rect| rect.y)
            style:width=style(|rect| rect.w)
            style:height=style(|rect| rect.h)
        >
            <header on:contextmenu=open_options>
                <h2 on:pointerdown=on_title_down>{descriptor.title.clone()}</h2>
                {title_actions}
                <button
                    class="aide-flat"
                    title=options_label.clone()
                    aria-label=options_label
                    aria-haspopup="menu"
                    on:click=open_options
                >
                    "⋮"
                </button>
                <button
                    class="aide-flat"
                    title=move || hide_tooltip(app)
                    aria-label=tr("DockingToolWindowView", "Hide")
                    on:click=move |_| {
                        app.update_tool_windows(|manager| menu_id.with_value(|id| manager.hide(id)));
                    }
                >
                    "—"
                </button>
            </header>
            <div class="aide-panel-content">
                {move || created.get().then(|| untrack(|| (content.view)()))}
            </div>
            {move || floats().then(|| view! { <div class="aide-grip" on:pointerdown=on_grip_down.clone()></div> })}
        </section>
    }
    .into_any()
}

#[component]
fn Bar(anchor: Anchor) -> impl IntoView {
    let app = App::current();
    let at = move |split: Split| {
        Memo::new(move |_| {
            app.tool_windows.with(|manager| {
                let place = Place::new(anchor, split);
                let on_bar = |id: &HierarchicalId| {
                    manager
                        .state(id)
                        .is_some_and(|s| s.place == place && !s.removed_from_bar)
                };
                manager
                    .descriptors()
                    .map(|d| d.id.clone())
                    .filter(on_bar)
                    .collect::<Vec<_>>()
            })
        })
    };
    let (primary, secondary) = (at(Split::Primary), at(Split::Secondary));
    // The left bar is always there, as it has the button for removed windows.
    let visible = move || {
        app.tool_windows
            .with(|manager| manager.is_enabled() && manager.appearance().show_bars)
            && (anchor == Anchor::Left || !primary.get().is_empty() || !secondary.get().is_empty())
    };
    let buttons = move |ids: Memo<Vec<HierarchicalId>>| {
        view! { <For each=move || ids.get() key=|id| id.name() children=|id| view! { <BarButton id=id /> } /> }
    };
    let more = (anchor == Anchor::Left).then(|| {
        let title = tr("ToolWindowBarButtons", "More Tool Windows");
        view! {
            <button
                class="aide-bar-button"
                title=title.clone()
                aria-label=title
                aria-haspopup="menu"
                on:mousedown=|event| event.prevent_default()
                on:click=move |event| {
                    app.show_menu(commands::removed_items(app), event.client_x(), event.client_y());
                }
            >
                "⋯"
            </button>
        }
    });
    let class = match anchor {
        Anchor::Bottom => "aide-bar aide-bottom",
        Anchor::Left => "aide-bar aide-left",
        Anchor::Right => "aide-bar aide-right",
    };
    view! {
        <div
            class=class
            role="toolbar"
            style:display=move || if visible() { "" } else { "none" }
            on:contextmenu=|event| event.prevent_default()
        >
            {buttons(primary)}
            <hr style:display=move || {
                if primary.get().is_empty() || secondary.get().is_empty() { "none" } else { "" }
            } />
            {buttons(secondary)}
            {more}
        </div>
    }
}

#[component]
fn BarButton(id: HierarchicalId) -> impl IntoView {
    let app = App::current();
    let descriptor = app
        .tool_windows
        .with_untracked(|manager| manager.descriptor(&id).cloned());
    let (title, icon) = descriptor.map(|d| (d.title, d.icon)).unwrap_or_default();
    let id = StoredValue::new(id);
    let visible =
        Memo::new(move |_| id.with_value(|id| app.tool_windows.with(|m| m.is_visible(id))));
    let active = Memo::new(move |_| {
        id.with_value(|id| {
            app.tool_windows
                .with(|manager| manager.active() == Some(id))
        })
    });
    let show_name = move || {
        app.tool_windows
            .with(|manager| manager.appearance().show_names)
    };
    let unread = move || {
        id.with_value(|id| *id == constants::notifications_tool_window())
            && app.has_unread_notifications()
    };
    let toggle = move || app.update_tool_windows(|manager| id.with_value(|id| manager.toggle(id)));
    // Without an icon the first letter stands in for it.
    let has_icon = icon.is_some();
    let (name, letter) = (title.clone(), title.chars().next().map(String::from));
    let tooltip = title.clone();
    view! {
        <button
            class="aide-bar-button"
            class:aide-visible=visible
            class:aide-active=active
            class:aide-unread=unread
            title=move || id.with_value(|id| bar_tooltip(app, id, &tooltip))
            aria-label=title
            aria-pressed=move || visible.get().to_string()
            // Pressing it must not take the focus from a Tool Window.
            on:mousedown=|event| event.prevent_default()
            on:pointerdown=move |event| start_drag(app, id.get_value(), &event, toggle)
            // Enter and Space; clicks of the pointer are dealt with above.
            on:click=move |event| {
                if event.detail() == 0 {
                    toggle();
                }
            }
        >
            {icon.map(|icon| view! { <Icon name=icon /> })}
            {move || {
                if show_name() {
                    Some(name.clone())
                } else if has_icon {
                    None
                } else {
                    letter.clone()
                }
                    .map(|text| view! { <span>{text}</span> })
            }}
        </button>
    }
}

//! Balloons and the log of all notifications.

use std::rc::Rc;

use aide_core::{
    constants,
    i18n::tr,
    notifications::{
        BalloonPlacement, DisplayType, LogEntry, NotificationAction, NotificationId,
        format_timestamp, keys,
    },
    protocol::SettingsScope,
};
use leptos::prelude::*;

use crate::{
    app::App,
    banner::{severity_css, severity_icon},
    icon::Icon,
    menu::MenuItem,
    util::Shared,
};

/// The actions a balloon shows; the rest is in a menu.
const INLINE_ACTIONS: usize = 2;

fn action_view(app: App, action: NotificationAction) -> impl IntoView {
    let run: Shared<dyn Fn()> = Shared::new(Rc::clone(&action.handler));
    view! { <button class="aide-link" on:click=move |_| app.scoped(&**run)>{action.title}</button> }
}

fn actions_view(app: App, context: &'static str, mut actions: Vec<NotificationAction>) -> AnyView {
    let more = actions.split_off(actions.len().min(INLINE_ACTIONS));
    let more: Vec<_> = more
        .into_iter()
        .map(|action| {
            let handler = action.handler;
            MenuItem::new(action.title.replace('&', "&&"), move || handler())
        })
        .collect();
    let more = (!more.is_empty()).then(|| {
        let open = move |event: web_sys::MouseEvent| {
            app.show_menu(more.clone(), event.client_x(), event.client_y());
        };
        view! { <button class="aide-link" on:click=open>{tr(context, "More ▾")}</button> }
    });
    view! { <div class="aide-notification-actions">{actions.into_iter().map(|action| action_view(app, action)).collect_view()} {more}</div> }
        .into_any()
}

/// Shows balloons in a corner of the window.
#[component]
pub fn BalloonLayer() -> impl IntoView {
    let app = App::current();
    let placement = move || {
        app.balloons.track();
        app.with_settings(SettingsScope::Versionable, |settings| {
            settings
                .get::<BalloonPlacement>(&keys::balloon_placement())
                .unwrap_or_default()
        })
    };
    let entry = move |id: NotificationId| {
        app.notifications
            .with_untracked(|manager| manager.entry(id).cloned())
            .map(|entry| balloon(app, entry))
    };
    view! {
        <div class=move || format!("aide-balloons aide-{:?}", placement())>
            <For each=move || app.balloons.get() key=|id| *id children=entry />
        </div>
    }
}

fn balloon(app: App, entry: LogEntry) -> impl IntoView {
    let LogEntry {
        id,
        notification,
        display_type,
        ..
    } = entry;
    let close = move || app.close_balloon(id);
    // The countdown is the animation of the bar, which the style sheet stops
    // while the pointer is over the balloon.
    let countdown = (display_type == DisplayType::Balloon)
        .then(|| view! { <div class="aide-countdown" on:animationend=move |_| close()></div> });
    view! {
        <section
            class="aide-balloon"
            role="status"
            style:border-inline-start-color=severity_css(app, notification.kind)
            on:animationend=|event| event.stop_propagation()
        >
            <header>
                <Icon name=severity_icon(notification.kind) />
                <strong>{notification.title}</strong>
                <button
                    class="aide-flat"
                    title=tr("NotificationBalloon", "Close")
                    aria-label=tr("NotificationBalloon", "Close")
                    on:click=move |_| close()
                >
                    "✕"
                </button>
            </header>
            <p>{notification.content}</p>
            {actions_view(app, "NotificationBalloon", notification.actions)}
            {countdown}
        </section>
    }
}

/// The log of all notifications, newest first. Looking at it counts as reading
/// them.
#[component]
pub fn NotificationView() -> impl IntoView {
    let app = App::current();
    let text = |text| tr("NotificationView", text);
    let ids = Memo::new(move |_| {
        app.notifications
            .with(|manager| manager.entries().map(|entry| entry.id).collect::<Vec<_>>())
    });
    let entry = move |id: NotificationId| {
        app.notifications
            .with_untracked(|manager| manager.entry(id).cloned())
            .map(|entry| log_item(app, entry))
    };
    view! {
        <div class="aide-notifications">
            <div class="aide-notifications-bar">
                <strong>{text("Timeline")}</strong>
                <button
                    class="aide-link"
                    disabled=move || ids.with(Vec::is_empty)
                    on:click=move |_| app.clear_notifications()
                >
                    {text("Clear all")}
                </button>
            </div>
            <div class="aide-notifications-list">
                <For each=move || ids.get() key=|id| *id children=entry />
                {move || {
                    ids.with(Vec::is_empty)
                        .then(|| view! { <p class="aide-placeholder">{text("No notifications yet")}</p> })
                }}
            </div>
        </div>
    }
}

fn log_item(app: App, entry: LogEntry) -> impl IntoView {
    let LogEntry {
        timestamp,
        notification,
        ..
    } = entry;
    let group = notification.group;
    let open_menu = move |event: web_sys::MouseEvent| {
        let text = |text| tr("NotificationLogItemDelegate", text);
        let key = keys::display_type(&group);
        let items = vec![
            MenuItem::new(text("Settings"), move || {
                app.show_settings(Some(constants::settings_notifications()));
            }),
            MenuItem::new(text("Turn off popups for this group"), move || {
                app.with_settings(SettingsScope::Versionable, |settings| {
                    settings.set(&key, &DisplayType::None);
                });
            }),
        ];
        app.show_menu(items, event.client_x(), event.client_y());
    };
    // Yesterday's notifications must not look like today's, so the text is made
    // again whenever the log changes.
    let time = move || {
        app.notifications.track();
        format_timestamp(timestamp, chrono::Local::now().naive_local())
    };
    view! {
        <article style:border-inline-start-color=severity_css(app, notification.kind)>
            <header>
                <Icon name=severity_icon(notification.kind) />
                <strong>{notification.title}</strong>
                <time>{time}</time>
                <button class="aide-flat" aria-haspopup="menu" aria-label="⋮" on:click=open_menu>"⋮"</button>
            </header>
            <p>{notification.content}</p>
            {actions_view(app, "NotificationLogItemDelegate", notification.actions)}
        </article>
    }
}

//! Banners: messages on top of the main window's content or a dialog.

use std::rc::Rc;

use aide_core::{
    appearance::{ColorScheme, banner_color, severity_color},
    i18n::tr,
    notifications::{NotificationAction, NotificationType},
};
use leptos::prelude::*;

use crate::{
    app::App,
    icon::Icon,
    util::{Local, Shared},
};

pub type BannerId = u64;

#[derive(Clone)]
pub struct Banner {
    pub id: BannerId,
    pub kind: NotificationType,
    pub message: String,
    pub actions: Vec<NotificationAction>,
}

impl App {
    /// Shows a banner above the main window's content until the user closes it.
    pub fn add_banner(
        &self,
        kind: NotificationType,
        message: impl Into<String>,
        actions: Vec<NotificationAction>,
    ) -> BannerId {
        let id = self.new_id();
        let banner = Banner {
            id,
            kind,
            message: message.into(),
            actions,
        };
        self.banners.update(|banners| banners.push(banner));
        id
    }

    pub fn remove_banner(&self, id: BannerId) {
        self.banners
            .update(|banners| banners.retain(|banner| banner.id != id));
    }
}

pub const fn severity_icon(kind: NotificationType) -> &'static str {
    match kind {
        NotificationType::Information => "dialog-information",
        NotificationType::Success => "emblem-success",
        NotificationType::Warning => "dialog-warning",
        NotificationType::Error => "dialog-error",
    }
}

pub fn severity_css(app: App, kind: NotificationType) -> Signal<String> {
    Signal::derive(move || severity_color(kind, app.color_scheme()).to_string())
}

/// All banners of a list, with a way to close each.
#[component]
pub fn BannerStack(banners: Local<Vec<Banner>>) -> impl IntoView {
    let children = move |id: BannerId| {
        let app = App::current();
        let find = |all: &Vec<Banner>| all.iter().find(|banner| banner.id == id).cloned();
        let Banner {
            kind,
            message,
            actions,
            ..
        } = banners.with_untracked(find)?;
        let actions = actions
            .into_iter()
            .map(|action| {
                let run: Shared<dyn Fn()> = Shared::new(Rc::clone(&action.handler));
                view! { <button class="aide-link" on:click=move |_| app.scoped(&**run)>{action.title}</button> }
            })
            .collect_view();
        // aIDE's dark icons and text suit light banners and the other way round.
        let scheme = move || app.color_scheme();
        let view = view! {
            <div
                class="aide-banner"
                role=if matches!(kind, NotificationType::Error | NotificationType::Warning) { "alert" } else { "status" }
                style:background=move || banner_color(kind, scheme()).to_string()
                style:color=move || if scheme() == ColorScheme::Light { "#000" } else { "#fff" }
            >
                <Icon name=severity_icon(kind) />
                <span class="aide-banner-text">{message}</span>
                {actions}
                <button
                    class="aide-flat"
                    title=tr("Banner", "Close")
                    aria-label=tr("Banner", "Close")
                    on:click=move |_| banners.update(|all| all.retain(|banner| banner.id != id))
                >
                    "✕"
                </button>
            </div>
        };
        Some(view)
    };
    let ids = move || banners.with(|all| all.iter().map(|banner| banner.id).collect::<Vec<_>>());
    view! {
        <div class="aide-banners">
            <For each=ids key=|id| *id children=children />
        </div>
    }
}

//! Icons that suit the theme.

use std::collections::HashMap;

use aide_core::appearance::{AppearanceManager, ColorScheme};
use leptos::prelude::*;

use crate::app::App;

/// Data URLs by icon theme and name.
pub type Icons = HashMap<(String, String), String>;

macro_rules! built_in_icons {
    ($theme:literal: $($path:literal => $name:literal),+ $(,)?) => {
        ($theme, &[$(($name, include_str!(concat!("../assets/icons/", $theme, "/scalable/", $path, "/", $name, ".svg")))),+])
    };
}

const BUILT_IN: &[(&str, &[(&str, &str)])] = &[
    built_in_icons!("aide-dark":
        "actions" => "application-exit", "actions" => "edit-find", "actions" => "log",
        "actions" => "notifications", "places" => "folder", "status" => "dialog-error",
        "status" => "dialog-information", "status" => "dialog-warning", "status" => "emblem-success",
    ),
    built_in_icons!("aide-light":
        "actions" => "application-exit", "actions" => "edit-find", "actions" => "log",
        "actions" => "notifications", "places" => "folder", "status" => "dialog-error",
        "status" => "dialog-information", "status" => "dialog-warning", "status" => "emblem-success",
    ),
];

pub fn data_url(svg: &str) -> String {
    format!(
        "data:image/svg+xml,{}",
        String::from(js_sys::encode_uri_component(svg))
    )
}

pub fn add(icons: &mut Icons, theme: &str, new: &[(&str, &str)]) {
    for (name, svg) in new {
        icons.insert((theme.to_owned(), (*name).to_owned()), data_url(svg));
    }
}

pub fn built_in() -> Icons {
    let mut icons = Icons::new();
    for (theme, new) in BUILT_IN {
        add(&mut icons, theme, new);
    }
    icons
}

/// Whether the operating system prefers dark colors, as far as the web view
/// knows.
pub fn os_color_scheme() -> ColorScheme {
    let dark = window()
        .match_media("(prefers-color-scheme: dark)")
        .ok()
        .flatten();
    if dark.is_some_and(|query| query.matches()) {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    }
}

/// The icon `name` of the current icon theme; nothing if there is none.
#[component]
pub fn Icon(#[prop(into)] name: Signal<String>) -> impl IntoView {
    let app = App::current();
    let source = Memo::new(move |_| {
        let themes = app.appearance.with(AppearanceManager::icon_themes);
        let name = name.get();
        app.icons.with_value(|icons| {
            themes
                .into_iter()
                .find_map(|theme| icons.get(&(theme, name.clone())).cloned())
        })
    });
    move || {
        source
            .get()
            .map(|source| view! { <img class="aide-icon" src=source alt="" draggable="false" /> })
    }
}

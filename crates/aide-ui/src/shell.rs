//! The main window's page.

use aide_core::{
    HierarchicalId,
    appearance::{AppearanceManager, ColorScheme},
    constants,
    keys::KeyChord,
};
use leptos::{ev, prelude::*};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{Element, HtmlElement, KeyboardEvent};

use crate::{
    app::App,
    dialog::DialogLayer,
    got_it::GotItLayer,
    icon::os_color_scheme,
    menu::{MenuBar, MenuLayer},
    notification_view::BalloonLayer,
    tool_windows::{Dock, on_focus_in},
    util::modifiers,
};

#[component]
pub fn Shell() -> impl IntoView {
    let app = App::current();
    follow_appearance(app);
    // They stay for as long as the page does.
    window_event_listener(ev::focusin, move |event| on_focus_in(app, &event));
    window_event_listener(ev::keydown, move |event| on_key(app, &event));
    window_event_listener(ev::contextmenu, |event| {
        // The web view's own menu only makes sense for text fields.
        let target = event
            .target()
            .and_then(|target| target.dyn_into::<Element>().ok());
        let editable = target.is_some_and(|target| is_text_field(&target));
        if !editable {
            event.prevent_default();
        }
    });
    view! {
        <style>{include_str!("style.css")}</style>
        <div class="aide-shell">
            <MenuBar />
            <Dock />
        </div>
        <BalloonLayer />
        <DialogLayer />
        <GotItLayer />
        <MenuLayer />
    }
}

fn follow_appearance(app: App) {
    let query = window()
        .match_media("(prefers-color-scheme: dark)")
        .ok()
        .flatten();
    if let Some(query) = query {
        let on_change = Closure::<dyn FnMut()>::new(move || {
            app.appearance
                .update(|manager| manager.set_os_scheme(os_color_scheme()));
        });
        let _ =
            query.add_event_listener_with_callback("change", on_change.as_ref().unchecked_ref());
        on_change.forget();
    }
    Effect::new(move |_| {
        let Some(root) = document()
            .document_element()
            .and_then(|r| r.dyn_into::<HtmlElement>().ok())
        else {
            return;
        };
        let style = HtmlElement::style(&root);
        let set = |name: &str, value: &str| {
            let _ = style.set_property(name, value);
        };
        app.appearance.with(|manager: &AppearanceManager| {
            for (name, value) in manager.palette().css_variables() {
                set(name, &value);
            }
            set(
                "color-scheme",
                match manager.color_scheme() {
                    ColorScheme::Light => "light",
                    ColorScheme::Dark => "dark",
                },
            );
            let current = manager.current();
            let family = current.font_family.replace(['"', '\\'], "");
            let family = if family.is_empty() {
                String::new()
            } else {
                format!("\"{family}\", ")
            };
            set("font-family", &format!("{family}system-ui, sans-serif"));
            set("font-size", &format!("{}pt", current.font_size));
        });
    });
}

fn is_text_field(element: &Element) -> bool {
    match element.tag_name().to_lowercase().as_str() {
        "textarea" => true,
        "input" => element.get_attribute("type").is_none_or(|kind| {
            !matches!(
                kind.as_str(),
                "checkbox" | "radio" | "range" | "button" | "color"
            )
        }),
        _ => element.get_attribute("contenteditable").is_some(),
    }
}

fn on_key(app: App, event: &KeyboardEvent) {
    if event.default_prevented() || app.drag.with_untracked(Option::is_some) {
        return;
    }
    let target = event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok());
    let plain = !event.ctrl_key() && !event.alt_key() && !event.meta_key();
    // Characters belong to the text field they are typed into.
    if plain && event.key().chars().count() == 1 && target.as_ref().is_some_and(is_text_field) {
        return;
    }
    // A dialog blocks the main window, but not help.
    let blocked = app.dialogs.with_untracked(|dialogs| !dialogs.is_empty());
    let allowed = |id: &HierarchicalId| !blocked || *id == constants::help_context_help();
    let chords = KeyChord::from_dom(&event.key(), &event.code(), modifiers(event));
    if app.press_key(chords, allowed) {
        event.prevent_default();
        return;
    }
    let only_alt = event.alt_key() && !event.ctrl_key() && !event.meta_key();
    if only_alt && !blocked && app.open_menu_by_mnemonic(&event.key()) {
        event.prevent_default();
        return;
    }
    // What web views do with these keys makes no sense in an application.
    let ctrl = event.ctrl_key() || event.meta_key();
    let key = event.key().to_lowercase();
    if key == "f5" || key == "f7" || (ctrl && matches!(key.as_str(), "r" | "p" | "j" | "u")) {
        event.prevent_default();
    }
}

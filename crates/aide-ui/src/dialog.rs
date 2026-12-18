//! Modal dialogs.

use std::rc::Rc;

use aide_core::{
    i18n::tr,
    notifications::{NotificationAction, NotificationType},
    protocol::SettingsScope,
    settings::keys,
};
use leptos::{ev, html, prelude::*};
use web_sys::HtmlElement;

use crate::{
    app::{App, view_fn},
    banner::{Banner, BannerStack},
    util::{Local, Shared, active_element, focus, focusable},
};

/// How a dialog looks besides its content.
#[derive(Clone, Default)]
pub struct DialogOptions {
    pub title: String,
    /// The size in pixels at first; as big as the content by default.
    pub size: Option<(i32, i32)>,
    pub resizable: bool,
    on_close: Option<Shared<dyn Fn()>>,
}

impl DialogOptions {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// Makes the dialog resizable, beginning with a size.
    #[must_use]
    pub fn resizable(mut self, size: (i32, i32)) -> Self {
        self.size = Some(size);
        self.resizable = true;
        self
    }

    /// Runs however the dialog is closed, while it is still there.
    #[must_use]
    pub fn on_close(mut self, run: impl Fn() + 'static) -> Self {
        let run: Rc<dyn Fn()> = Rc::new(run);
        self.on_close = Some(Shared::new(run));
        self
    }
}

#[derive(Clone)]
pub struct Dialog {
    handle: DialogHandle,
    options: DialogOptions,
    content: Shared<dyn Fn() -> AnyView>,
    return_focus: Option<Shared<HtmlElement>>,
}

/// An open dialog.
#[derive(Clone, Copy)]
pub struct DialogHandle {
    app: App,
    id: u64,
    banners: Local<Vec<Banner>>,
}

impl DialogHandle {
    pub fn close(&self) {
        let find = |dialogs: &Vec<Dialog>| dialogs.iter().find(|d| d.handle.id == self.id).cloned();
        let Some(dialog) = self.app.dialogs.with_untracked(find) else {
            return;
        };
        if let Some(run) = &dialog.options.on_close {
            run();
        }
        self.app
            .dialogs
            .update(|dialogs| dialogs.retain(|dialog| dialog.handle.id != self.id));
        if let Some(element) = dialog.return_focus {
            focus(&element);
        }
    }

    /// Shows a banner on top of the dialog, instead of the one before.
    pub fn show_banner(
        &self,
        kind: NotificationType,
        message: impl Into<String>,
        actions: Vec<NotificationAction>,
    ) {
        let id = self.app.new_id();
        self.banners.set(vec![Banner {
            id,
            kind,
            message: message.into(),
            actions,
        }]);
    }

    pub fn clear_banner(&self) {
        self.banners.set(Vec::new());
    }
}

impl App {
    /// Opens a modal dialog. Give its main button the attribute `autofocus`.
    pub fn open_dialog<V: IntoView + 'static>(
        &self,
        options: DialogOptions,
        content: impl Fn(DialogHandle) -> V + 'static,
    ) -> DialogHandle {
        let handle = DialogHandle {
            app: *self,
            id: self.new_id(),
            banners: self.scoped(|| RwSignal::new_local(Vec::new())),
        };
        let dialog = Dialog {
            handle,
            options,
            content: view_fn(move || content(handle).into_any()),
            return_focus: active_element().map(|element| Shared::new(Rc::new(element))),
        };
        self.dialogs.update(|dialogs| dialogs.push(dialog));
        handle
    }

    /// Tells the user something.
    pub fn show_message(&self, title: impl Into<String>, text: impl Into<String>) {
        let text = text.into();
        self.open_dialog(DialogOptions::new(title), move |dialog| {
            view! {
                <p class="aide-message">{text.clone()}</p>
                <footer>
                    <button class="aide-primary" autofocus on:click=move |_| dialog.close()>{ok()}</button>
                </footer>
            }
        });
    }
}

pub fn ok() -> String {
    tr("QPlatformTheme", "OK")
}

pub fn cancel() -> String {
    tr("QPlatformTheme", "Cancel")
}

#[component]
pub fn DialogLayer() -> impl IntoView {
    let app = App::current();
    view! { <For each=move || app.dialogs.get() key=|dialog| dialog.handle.id children=dialog_view /> }
}

fn dialog_view(dialog: Dialog) -> impl IntoView {
    let Dialog {
        handle,
        options,
        content,
        ..
    } = dialog;
    let frame = NodeRef::<html::Div>::new();
    Effect::new(move |_| {
        let Some(frame) = frame.get() else { return };
        request_animation_frame(move || {
            let wanted = frame.query_selector("[autofocus]").ok().flatten();
            let first = focusable(&frame)
                .into_iter()
                .find(|e| !e.class_list().contains("aide-flat"));
            let wanted = wanted.and_then(|element| wasm_bindgen::JsCast::dyn_into(element).ok());
            focus(&wanted.or(first).unwrap_or_else(|| frame.into()));
        });
    });
    let on_keydown = move |event: ev::KeyboardEvent| match event.key().as_str() {
        "Escape" if !event.default_prevented() => {
            event.prevent_default();
            event.stop_propagation();
            handle.close();
        }
        "Tab" => {
            // The focus goes round inside the dialog.
            let Some(frame) = frame.get_untracked() else {
                return;
            };
            let stops = focusable(&frame);
            let (Some(first), Some(last)) = (stops.first(), stops.last()) else {
                return;
            };
            let current = active_element();
            if event.shift_key() && current.as_ref() == Some(first) {
                event.prevent_default();
                focus(last);
            } else if !event.shift_key() && current.as_ref() == Some(last) {
                event.prevent_default();
                focus(first);
            }
        }
        _ => {}
    };
    let (width, height) = options.size.unzip();
    let title_id = format!("aide-dialog-{}", handle.id);
    view! {
        <div class="aide-dialog-layer">
            <div
                class="aide-dialog"
                class:aide-resizable=options.resizable
                role="dialog"
                aria-modal="true"
                aria-labelledby=title_id.clone()
                tabindex="-1"
                node_ref=frame
                style:width=width.map(|width| format!("{width}px"))
                style:height=height.map(|height| format!("{height}px"))
                on:keydown=on_keydown
            >
                <header>
                    <h2 id=title_id.clone()>{options.title}</h2>
                    <button
                        class="aide-flat"
                        tabindex="-1"
                        aria-label=tr("Banner", "Close")
                        on:click=move |_| handle.close()
                    >
                        "✕"
                    </button>
                </header>
                <BannerStack banners=handle.banners />
                <div class="aide-dialog-content">{content()}</div>
            </div>
        </div>
    }
}

/// Asks whether to exit; `answer` is always called.
pub fn confirm_exit(app: App, answer: impl Fn(bool) + 'static) {
    let text = |text| tr("MainWindow", text);
    let exit = RwSignal::new(false);
    let do_not_ask = RwSignal::new(false);
    let options = DialogOptions::new(text("Confirm exit")).on_close(move || {
        if do_not_ask.get_untracked() {
            app.with_settings(SettingsScope::Versionable, |settings| {
                settings.set(&keys::ask_exit_confirmation(), &false);
            });
        }
        answer(exit.get_untracked());
    });
    app.open_dialog(options, move |dialog| {
        let yes = move |_| {
            exit.set(true);
            dialog.close();
        };
        view! {
            <p class="aide-message">{text("Are you sure you want to exit?")}</p>
            <label>
                <input type="checkbox" bind:checked=do_not_ask />
                {text("Don't ask again")}
            </label>
            <footer>
                <button class="aide-primary" autofocus on:click=yes>{tr("QPlatformTheme", "Yes")}</button>
                <button on:click=move |_| dialog.close()>{tr("QPlatformTheme", "No")}</button>
            </footer>
        }
    });
}

/// Says what is wrong with an input.
type Validator = Shared<dyn Fn(&str) -> Option<String>>;

/// Asks for a line of text; `problem` tells what is wrong with it, if anything.
pub fn ask_for_text(
    app: App,
    title: String,
    label: String,
    initial: String,
    problem: impl Fn(&str) -> Option<String> + 'static,
    accept: impl Fn(String) + 'static,
) {
    let text = RwSignal::new(initial);
    let problem: Validator = Shared::new(Rc::new(problem));
    let accept: Shared<dyn Fn(String)> = Shared::new(Rc::new(accept));
    app.open_dialog(DialogOptions::new(title), move |dialog| {
        let problem = problem.clone();
        let accept = accept.clone();
        let current_problem = Signal::derive(move || problem(&text.get()));
        let submit = move |event: ev::SubmitEvent| {
            event.prevent_default();
            if current_problem.get_untracked().is_none() {
                dialog.close();
                accept(text.get_untracked());
            }
        };
        view! {
            <form on:submit=submit>
                <label class="aide-field">
                    {label.clone()} <input type="text" autofocus bind:value=text />
                </label>
                <p class="aide-problem" role="status">{move || current_problem.get()}</p>
                <footer>
                    <button class="aide-primary" type="submit" disabled=move || current_problem.get().is_some()>
                        {ok()}
                    </button>
                    <button type="button" on:click=move |_| dialog.close()>{cancel()}</button>
                </footer>
            </form>
        }
    });
}

//! A dialog that shows every kind of notification.

use aide_ui::{
    BannerId, DialogOptions, GotIt, GotItPosition,
    i18n::tr,
    notifications::{Notification, NotificationAction, NotificationType},
    prelude::*,
};
use leptos::html;

const HINT_ID: &str = "demo.launcher.gotit";

/// Type, button label, and the words for titles and messages.
const SEVERITIES: [(NotificationType, &str, &str, &str); 4] = [
    (
        NotificationType::Information,
        "Info",
        "Information",
        "an informational",
    ),
    (NotificationType::Success, "Success", "Success", "a success"),
    (NotificationType::Warning, "Warning", "Warning", "a warning"),
    (NotificationType::Error, "Error", "Error", "an error"),
];

fn text(text: &str) -> String {
    tr("NotificationLauncherDialog", text)
}

/// A button per severity.
fn severity_buttons(
    run: impl Fn(NotificationType, String, &'static str) + Copy + Send + 'static,
) -> impl IntoView {
    SEVERITIES.map(|(kind, label, title, words)| {
        view! { <button on:click=move |_| run(kind, text(title), words)>{text(label)}</button> }
    })
}

pub fn show(app: App, balloons: &HierarchicalId, sticky: &HierarchicalId) {
    let balloons = StoredValue::new(balloons.clone());
    let sticky = StoredValue::new(sticky.clone());
    let banners = StoredValue::new(Vec::<BannerId>::new());
    app.open_dialog(DialogOptions::new(text("Notifications")), move |dialog| {
        let post = move |kind, title, words: &str| {
            let content = text(&format!("This is {words} balloon notification."));
            let group = balloons.get_value();
            app.notify(Notification { group, kind, title, content, actions: vec![] });
        };
        let triggered = move |title: &str, message: &'static str| {
            NotificationAction::new(text(title), move || {
                app.show_message(text("Notifications"), text(message));
            })
        };
        let post_with_actions = move |_| {
            app.notify(Notification {
                group: balloons.get_value(),
                kind: NotificationType::Information,
                title: text("Action required"),
                content: text("This balloon carries two actions."),
                actions: vec![
                    triggered("Retry", "\"Retry\" action triggered."),
                    triggered("View Details", "\"View Details\" action triggered."),
                ],
            });
        };
        let post_sticky = move |_| {
            app.notify(Notification {
                group: sticky.get_value(),
                kind: NotificationType::Information,
                title: text("Sticky"),
                content: text("This balloon has no auto-dismiss timer; close it manually."),
                actions: vec![],
            });
        };
        let anchor = NodeRef::<html::Button>::new();
        let position = NodeRef::<html::Select>::new();
        let show_hint = move |_| {
            let (Some(anchor), Some(position)) = (anchor.get_untracked(), position.get_untracked()) else {
                return;
            };
            let side = match position.selected_index() {
                1 => GotItPosition::Above,
                2 => GotItPosition::Right,
                _ => GotItPosition::Below,
            };
            let message = text("This is a sample \"Got it\" tooltip shown by the demo launcher.");
            app.show_got_it(GotIt::new(HINT_ID, message).position(side), anchor.into());
        };
        let add_banner = move |kind, _, words: &str| {
            let id = app.add_banner(kind, text(&format!("This is {words} editor banner.")), vec![]);
            banners.update_value(|banners| banners.push(id));
        };
        let clear_banners = move |_| {
            let shown = banners.try_update_value(std::mem::take).unwrap_or_default();
            shown.into_iter().for_each(|id| app.remove_banner(id));
        };
        view! {
            <GroupBox title=text("Balloon")>
                <div style=ROW>{severity_buttons(post)}</div>
                <div style=ROW>
                    <button on:click=post_with_actions>{text("With 2 actions")}</button>
                    <button on:click=post_sticky>{text("Sticky")}</button>
                </div>
            </GroupBox>
            <GroupBox title=text("Got it")>
                <div style=ROW>
                    <button node_ref=anchor>{text("Sample anchor")}</button>
                </div>
                <div style=ROW>
                    <select node_ref=position>
                        {["Below", "Above", "Right"].map(|side| view! { <option>{text(side)}</option> })}
                    </select>
                    <button on:click=show_hint>{text("Show")}</button>
                    <button on:click=move |_| app.forget_got_it(HINT_ID)>{text("Reset seen flag")}</button>
                </div>
            </GroupBox>
            <GroupBox title=text("Dialog banner")>
                <div style=ROW>
                    <button on:click=move |_| show_dialog_banners(app)>{text("Open dialog banner demo")}</button>
                </div>
            </GroupBox>
            <GroupBox title=text("Editor banner")>
                <div style=ROW>
                    {severity_buttons(add_banner)}
                    <button on:click=clear_banners>{text("Clear all")}</button>
                </div>
            </GroupBox>
            <footer>
                <button on:click=move |_| dialog.close()>{tr("QPlatformTheme", "Close")}</button>
            </footer>
        }
    });
}

const ROW: &str = "display: flex; gap: 8px";

fn show_dialog_banners(app: App) {
    let text = |text: &str| tr("NotificationDemoDialog", text);
    app.open_dialog(DialogOptions::new(text("Dialog Banner Demo")), move |dialog| {
        let buttons = SEVERITIES.map(|(kind, label, _, words)| {
            let message = text(&format!("This is {words} banner."));
            view! {
                <button on:click=move |_| dialog.show_banner(kind, message.clone(), vec![])>{text(label)}</button>
            }
        });
        view! {
            <div style=ROW>{buttons} <button on:click=move |_| dialog.clear_banner()>{text("Clear")}</button></div>
            <footer>
                <button on:click=move |_| dialog.close()>{tr("QPlatformTheme", "Close")}</button>
            </footer>
        }
    });
}

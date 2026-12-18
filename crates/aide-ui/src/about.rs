//! The About dialog.

use aide_core::{about::diagnostic_text, i18n::tr};
use leptos::prelude::*;

use crate::{app::App, dialog::DialogOptions, icon::data_url, util::copy_to_clipboard};

const LOGO: &str = include_str!("../assets/logo.svg");

pub fn show(app: App) {
    let text = |text| tr("AboutAideDialog", text);
    app.open_dialog(DialogOptions::new(text("About aIDE")), move |dialog| {
        let info = app.information();
        let diagnostics = diagnostic_text(&info, &app.system());
        let url = info.whats_new_url();
        let licenses = info.third_party_licenses.clone();
        view! {
            <div class="aide-about">
                <img src=data_url(LOGO) alt="aIDE" />
                <div>
                    <h3>{format!("aIDE {}", info.version)}</h3>
                    <p>
                        {format!("Build {}, {} {}", info.git_hash, text("built on"), info.build_date)}
                    </p>
                    <pre>{diagnostics.clone()}</pre>
                    <button class="aide-link" on:click=move |_| app.open_url(&url)>{text("What's new")}</button>
                    <button class="aide-link" on:click=move |_| show_licenses(app, licenses.clone())>
                        {tr("ThirdPartyLicensesDialog", "Third-party licenses")}
                    </button>
                </div>
            </div>
            <footer>
                <button on:click=move |_| copy_to_clipboard(diagnostics.clone())>{text("Copy")}</button>
                <button class="aide-primary" autofocus on:click=move |_| dialog.close()>
                    {tr("QPlatformTheme", "Close")}
                </button>
            </footer>
        }
    });
}

fn show_licenses(app: App, licenses: String) {
    let title = tr("ThirdPartyLicensesDialog", "Third-party licenses");
    app.open_dialog(
        DialogOptions::new(title).resizable((640, 480)),
        move |dialog| {
            view! {
                <pre class="aide-licenses" tabindex="0">{licenses.clone()}</pre>
                <footer>
                    <button class="aide-primary" autofocus on:click=move |_| dialog.close()>
                        {tr("QPlatformTheme", "Close")}
                    </button>
                </footer>
            }
        },
    );
}

pub fn show_tauri(app: App) {
    let system = app.system();
    app.show_message(
        tr("MainWindow", "About Tauri"),
        format!(
            "Tauri {}\nWebView {}\n\nhttps://tauri.app",
            system.tauri_version, system.webview_version
        ),
    );
}

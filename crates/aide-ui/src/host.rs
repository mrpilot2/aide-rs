//! What is around the user interface: Tauri with aIDE's plugin, or a plain web
//! browser, which is handy for developing and testing it.

use std::{cell::RefCell, collections::BTreeMap};

use aide_core::{
    about::{AideInformation, SystemInformation},
    logging::{LogLevel, LogRecord},
    protocol::{Bootstrap, EVENT_LOG, SettingsChanges, SettingsScope},
};
use js_sys::{JSON, Reflect};
use leptos::prelude::*;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use wasm_bindgen::{JsValue, closure::Closure, prelude::wasm_bindgen};
use wasm_bindgen_futures::spawn_local;

use crate::app::App;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], catch)]
    async fn invoke(command: &str, arguments: JsValue) -> Result<JsValue, JsValue>;

    /// The same without waiting, which works even after a panic.
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    fn invoke_detached(command: &str, arguments: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], catch)]
    async fn listen(event: &str, handler: &Closure<dyn FnMut(JsValue)>)
    -> Result<JsValue, JsValue>;
}

type Result<T, E = String> = std::result::Result<T, E>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    Tauri,
    Browser,
}

fn describe(error: &JsValue) -> String {
    error.as_string().unwrap_or_else(|| format!("{error:?}"))
}

fn from_js<T: DeserializeOwned>(value: &JsValue) -> Result<T> {
    let text = JSON::stringify(value)
        .ok()
        .and_then(|text| text.as_string());
    serde_json::from_str(text.as_deref().unwrap_or("null")).map_err(|error| error.to_string())
}

impl Host {
    pub fn detect() -> Self {
        let tauri = Reflect::has(&window(), &"__TAURI__".into()).unwrap_or(false);
        if tauri { Self::Tauri } else { Self::Browser }
    }

    async fn call(self, command: &str, arguments: Value) -> Result<JsValue> {
        let arguments = JSON::parse(&arguments.to_string()).map_err(|error| describe(&error))?;
        invoke(&format!("plugin:aide|{command}"), arguments)
            .await
            .map_err(|error| describe(&error))
    }

    /// Runs a command nobody waits for.
    fn send(self, command: &'static str, arguments: Value) {
        spawn_local(async move {
            if let Err(error) = self.call(command, arguments).await {
                log::error!("The command {command} failed: {error}");
            }
        });
    }

    /// Calls `handler` with the payload of every `event` of the native side.
    pub async fn on<T: DeserializeOwned + 'static>(
        self,
        event: &'static str,
        handler: impl Fn(T) + 'static,
    ) {
        if self == Self::Browser {
            return;
        }
        let closure = Closure::new(move |event: JsValue| {
            let payload = Reflect::get(&event, &"payload".into()).unwrap_or(JsValue::NULL);
            if let Ok(payload) = from_js(&payload) {
                handler(payload);
            }
        });
        if let Err(error) = listen(event, &closure).await {
            log::error!("Could not listen to {event}: {}", describe(&error));
        }
        // aIDE listens for as long as the page exists.
        closure.forget();
    }

    pub async fn bootstrap(self, application: &str) -> Result<Bootstrap> {
        match self {
            Self::Tauri => from_js(&self.call("bootstrap", json!({})).await?),
            Self::Browser => Ok(browser::bootstrap(application)),
        }
    }

    pub fn ready(self) {
        if self == Self::Tauri {
            self.send("ready", json!({}));
        }
    }

    pub async fn save_settings(
        self,
        application: &str,
        scope: SettingsScope,
        changes: SettingsChanges,
    ) -> Result<()> {
        match self {
            Self::Tauri => {
                let arguments = json!({"scope": scope, "changes": changes});
                self.call("save_settings", arguments).await.map(|_| ())
            }
            Self::Browser => browser::save_settings(application, scope, changes),
        }
    }

    pub fn open_url(self, url: &str) {
        match self {
            Self::Tauri => self.send("open_url", json!({"url": url})),
            Self::Browser => {
                let _ = window().open_with_url_and_target_and_features(url, "_blank", "noopener");
            }
        }
    }

    pub fn show_log_in_file_manager(self) {
        match self {
            Self::Tauri => self.send("show_log_in_file_manager", json!({})),
            Self::Browser => log::warn!("There is no log file in a browser"),
        }
    }

    pub fn set_fullscreen(self, fullscreen: bool) {
        match self {
            Self::Tauri => self.send("set_fullscreen", json!({"fullscreen": fullscreen})),
            Self::Browser if fullscreen => {
                let _ = document()
                    .document_element()
                    .map(|root| root.request_fullscreen());
            }
            Self::Browser => document().exit_fullscreen(),
        }
    }

    pub fn set_title(self, title: &str) {
        document().set_title(title);
        if self == Self::Tauri {
            self.send("set_title", json!({"title": title}));
        }
    }

    pub fn acknowledge_close(self) {
        if self == Self::Tauri {
            self.send("acknowledge_close", json!({}));
        }
    }

    pub fn close_window(self) {
        match self {
            Self::Tauri => self.send("close_window", json!({})),
            Self::Browser => {
                let _ = window().close();
            }
        }
    }
}

mod browser {
    use super::*;

    fn key(application: &str, scope: SettingsScope) -> String {
        format!("aide:{application}:{scope:?}")
    }

    fn storage() -> Option<web_sys::Storage> {
        window().local_storage().ok().flatten()
    }

    fn load(application: &str, scope: SettingsScope) -> BTreeMap<String, Value> {
        storage()
            .and_then(|storage| storage.get_item(&key(application, scope)).ok().flatten())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(
        application: &str,
        scope: SettingsScope,
        changes: SettingsChanges,
    ) -> Result<()> {
        let mut values = load(application, scope);
        for (name, value) in changes {
            match value {
                Some(value) => values.insert(name, value),
                None => values.remove(&name),
            };
        }
        let text = serde_json::to_string(&values).map_err(|error| error.to_string())?;
        let storage = storage().ok_or("there is no local storage")?;
        storage
            .set_item(&key(application, scope), &text)
            .map_err(|error| describe(&error))
    }

    pub fn bootstrap(application: &str) -> Bootstrap {
        let navigator = window().navigator();
        Bootstrap {
            versionable: load(application, SettingsScope::Versionable),
            unversionable: load(application, SettingsScope::Unversionable),
            information: AideInformation {
                version: env!("CARGO_PKG_VERSION").into(),
                ..AideInformation::default()
            },
            system: SystemInformation {
                locale: navigator.language().unwrap_or_else(|| "en".into()),
                tauri_version: "none".into(),
                webview_version: navigator.user_agent().unwrap_or_default(),
                cores: navigator.hardware_concurrency() as usize,
                ..SystemInformation::default()
            },
            file_manager: "File Manager".into(),
            ..Bootstrap::default()
        }
    }
}

thread_local! {
    static LOG: RefCell<LogSink> = RefCell::default();
}

/// Takes log records until the application exists, then hands them on.
#[derive(Default)]
struct LogSink {
    app: Option<App>,
    waiting: Vec<LogRecord>,
    /// For records made in a browser; the native side counts its own.
    last_sequence: u64,
}

fn deliver(record: LogRecord) {
    let app = LOG.with_borrow_mut(|sink| {
        if sink.app.is_none() {
            sink.waiting.push(record.clone());
        }
        sink.app
    });
    if let Some(app) = app {
        app.log.update(|buffer| {
            buffer.push(record);
        });
    }
}

/// Passes what was logged so far, and everything from now on, to `app`.
pub fn connect_log(app: App) {
    let waiting = LOG.with_borrow_mut(|sink| {
        sink.app = Some(app);
        std::mem::take(&mut sink.waiting)
    });
    app.log.update(|buffer| {
        for record in waiting {
            buffer.push(record);
        }
    });
}

struct UiLogger(Host);

impl log::Log for UiLogger {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        // The libraries below log every single change of a view.
        metadata.level() <= log::Level::Warn || !metadata.target().starts_with("leptos")
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let level = LogLevel::of(record);
        let (logger, message) = (record.target().to_owned(), record.args().to_string());
        match self.0 {
            Host::Tauri => write_log(level, &logger, &message),
            Host::Browser => {
                let sequence = LOG.with_borrow_mut(|sink| {
                    sink.last_sequence += 1;
                    sink.last_sequence
                });
                let timestamp = chrono::Utc::now();
                deliver(LogRecord {
                    sequence,
                    level,
                    timestamp,
                    logger,
                    message,
                });
            }
        }
    }

    fn flush(&self) {}
}

fn write_log(level: LogLevel, logger: &str, message: &str) {
    let arguments = json!({"level": level, "target": logger, "message": message});
    // A failure cannot be logged, for obvious reasons.
    if let Ok(arguments) = JSON::parse(&arguments.to_string()) {
        let _ = invoke_detached("plugin:aide|write_log", arguments);
    }
}

/// Puts panics into the log as well as on the console.
pub fn install_panic_hook(host: Host) {
    std::panic::set_hook(Box::new(move |info| {
        console_error_panic_hook::hook(info);
        if host == Host::Tauri {
            write_log(LogLevel::Critical, "aide_ui", &info.to_string());
        }
    }));
}

/// Connects the [`log`] crate to the host.
pub async fn install_logger(host: Host) {
    if log::set_boxed_logger(Box::new(UiLogger(host))).is_ok() {
        log::set_max_level(log::LevelFilter::Trace);
    }
    host.on(EVENT_LOG, deliver).await;
}

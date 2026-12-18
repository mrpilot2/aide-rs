# aIDE for Rust

An application platform for desktop applications with the look and feel of an IDE, inspired by the IntelliJ Platform. This is the Rust version of [aIDE](https://github.com/mrpilot2/aide), built on [Tauri 2](https://tauri.app) and [Leptos](https://leptos.dev) instead of C++ and Qt.

Applications get these things out of the box:

- **Actions and menus**: actions have a `HierarchicalId`, appear in menus and can have several shortcuts
- **Keymap**: a settings page on which users change shortcuts, with conflict detection
- **Settings dialog**: a searchable tree of pages, to which applications add their own
- **Tool Windows**: panels around the central area that can be moved, resized, floated, maximized and saved as layouts
- **Notifications**: balloons, a timeline, banners and "Got it" tooltips
- **Logging**: the [`log`](https://docs.rs/log) macros write to rotating files, the console and a log view
- **Appearance**: light, dark and custom themes, icons and fonts
- **Help**: Context Help and Help Contents open the application's web help
- **Translations**: Arabic, Chinese, English, French, German, Hindi and Spanish

## Crates

| Crate | Contents | Runs in |
|---|---|---|
| [`aide-core`](crates/aide-core) | All logic that needs neither a window nor a browser | anywhere |
| [`aide-ui`](crates/aide-ui) | The user interface, written with Leptos | the webview, as WebAssembly |
| [`tauri-plugin-aide`](crates/tauri-plugin-aide) | Settings files, log files, window geometry, system information | the native process |
| [`demo`](demo) | An application that shows one of everything | both |

## Prerequisites

- Rust 1.88 or newer with the WebAssembly target: `rustup target add wasm32-unknown-unknown`
- [Trunk](https://trunkrs.dev): `cargo install --locked trunk`
- On Linux, WebKitGTK; on Debian and Ubuntu: `sudo apt install build-essential libwebkit2gtk-4.1-dev`
- On Windows and macOS, what [Tauri asks for](https://tauri.app/start/prerequisites/)

## Run the demo

```sh
(cd demo && trunk build)
cargo run -p aide-demo-app
```

The user interface is embedded into the application, so run `trunk build` again after changing it. To work on the user interface alone, `trunk serve` in `demo` shows it in a browser, where settings go to the browser's local storage.

For optimized builds use `trunk build --release` and `cargo build --release -p aide-demo-app`. `cargo tauri build` (from [`tauri-cli`](https://tauri.app/reference/cli/)) does both and makes installers.

## Use it

An application consists of two crates, like the [demo](demo). The user interface:

```rust
use aide_ui::{actions::Action, prelude::*};

fn main() {
    let config = ApplicationConfig::new("My App", env!("CARGO_PKG_VERSION"));
    aide_ui::run(config, |app| {
        app.set_central_view(|| view! { <p>"Hello"</p> });
        let greet = Action::new("&Greet", move || app.show_message("My App", "Hello!"));
        app.register_action(["Main Menu", "File", "Greet"], greet.shortcut("Ctrl+G"));
        app.insert_into_menu(constants::menu_file(), ["Main Menu", "File", "Greet"], Some(constants::file_settings()));
    });
}
```

And the native process:

```rust
fn main() -> tauri::Result<()> {
    tauri::Builder::default()
        .plugin(tauri_plugin_aide::Builder::new("My Company", "My App").build())
        .run(tauri::generate_context!())
}
```

`tauri.conf.json` needs `"withGlobalTauri": true`, the window needs the label `main` (the default), and its [capability](demo/src-tauri/capabilities/default.json) the permissions `core:default` and `aide:default`.

`cargo doc --open -p aide-ui` shows the whole API.

## Coming from the C++ version

| C++ | Rust |
|---|---|
| `ApplicationBuilder`, `Application` | `ApplicationConfig` and `aide_ui::run`, which hands out the `App` |
| `HierarchicalId("Main Menu")("File")` | `HierarchicalId::from(["Main Menu", "File"])` |
| `QAction`, `ActionRegistryInterface` | `Action`, `App::register_action` |
| `SettingsPage`, `SettingsPageRegistry::addPage` | the trait `SettingsPage`, `App::add_settings_page` |
| `SettingsInterface`, `QSettings` | `App::with_settings`; JSON files instead of INI files |
| `LoggerInterface`, spdlog | the `log` macros |
| `QWidget` | Leptos views |
| `.ts` and `.qm` files | JSON files, see [`crates/aide-core/i18n`](crates/aide-core/i18n) |
| Qt-Advanced-Docking-System | aIDE's own layout, see [ADR 0002](docs/adr/0002-own-tool-window-layout.md) |

Settings of the C++ version are not migrated. Tool Windows in the view modes Float and Window float inside the main window; they are not windows of the operating system.

## Tests

```sh
cargo test                   # logic and native side
cargo test --doc -p aide-ui  # compiles the examples
cargo clippy --workspace --exclude aide-ui --exclude aide-demo --all-targets
cargo clippy -p aide-ui -p aide-demo --target wasm32-unknown-unknown
```

The native crates need `demo/dist`, so run `trunk build` once before checking the whole workspace.

## License

[MIT](LICENSE). The licenses of the packages aIDE uses are in [third-party-licenses.txt](crates/tauri-plugin-aide/third-party-licenses.txt) and in the About dialog. After changing dependencies, regenerate the file:

```sh
cargo run -p aide-core --example third_party_licenses > licenses.txt
mv licenses.txt crates/tauri-plugin-aide/third-party-licenses.txt
```

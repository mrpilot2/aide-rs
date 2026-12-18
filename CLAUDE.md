# CLAUDE.md

aIDE for Rust: an application framework on Tauri 2 (native) and Leptos 0.8 (WebAssembly). See README.md for the crates and commands, GLOSSARY.md for terms, docs/adr for decisions.

## Commands

```sh
(cd demo && trunk build) && cargo run -p aide-demo-app   # the demo
cargo test && cargo test --doc -p aide-ui
cargo clippy --workspace --exclude aide-ui --exclude aide-demo --all-targets -- -D warnings
cargo clippy -p aide-ui -p aide-demo --target wasm32-unknown-unknown -- -D warnings
cargo fmt --all
```

## Pitfalls

- `cargo run -p aide-demo-app` embeds `demo/dist`: without `trunk build` it shows the old user interface.
- Spawn futures with `wasm_bindgen_futures::spawn_local`; the one of Leptos panics before the application is mounted.
- Signals belong to the reactive owner they are made under. Handlers given by applications run inside `App::scoped`; otherwise signals they create vanish with the button that was clicked.
- A panic in the user interface stops it for good. It is logged as critical with the logger `aide_ui`.
- Leptos writes `attr:name` on HTML elements literally. Use `{..custom_attribute("name", value)}` for attributes it does not know.
- Strings for users go through `tr("Context", "English text")`. Add translations to every file in `crates/aide-core/i18n`.
- A new Help Topic of aIDE needs a page in `help/` and a page including it in `demo/help/docs`.

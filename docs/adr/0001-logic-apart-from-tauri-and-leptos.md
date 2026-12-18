# The logic knows neither Tauri nor Leptos

`aide-core` holds everything that can be decided without a window: the action registry, shortcuts, settings, search, notifications and the whole Tool Window model including the geometry of the dock. `aide-ui` only renders that state and passes events on, and `tauri-plugin-aide` only does what a webview may not do.

This keeps the tests fast and native, without a browser, and lets the same types travel between the two processes (`aide_core::protocol`). The price is that rules such as "where does a dragged Tool Window go" must be written without help from the DOM.

The user interface is compiled to WebAssembly rather than written in JavaScript, so applications on aIDE are Rust throughout.

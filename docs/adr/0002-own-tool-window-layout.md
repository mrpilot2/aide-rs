# Tool Windows follow the JetBrains anchor model with a layout of our own

Each Tool Window lives at one of six places: an Anchor of Left, Right or Bottom, combined with a primary or secondary Split. Drag and drop is limited to those targets, and nothing can be docked into the central area. Tool Window Bars, "Move To", "Remove from Sidebar" and the widescreen and side-by-side settings only make sense with fixed anchors.

The C++ version put this model on top of Qt-Advanced-Docking-System. With only six places, computing the rectangles takes less code than adapting a general docking library would, so `aide_core::tool_windows::layout` does it and the view just places the panels. A panel keeps its DOM node wherever it goes, so its content never loses its state.

**Consequence**: the view modes Float and Window are panels that float inside the main window. Windows of the operating system would each be a webview with its own WebAssembly instance, unable to share signals with the rest of the application.

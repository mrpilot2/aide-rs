# aIDE

A Rust framework on Tauri that client applications build on to get IDE-style infrastructure: actions, settings, key bindings, logging, help.

## Language

### Help

**Help Topic**:
A unit of end-user help tied to a part of the UI, such as a settings page.
_Avoid_: Help page (for the identifier), help entry, help section

**Help Topic ID**:
The identifier a subsystem declares for its Help Topic; a relative path that, unless the client remaps it, is the topic's location under the Help Base URL (e.g. `keymap`, `settings/keymap`).
_Avoid_: Help slug, help path, help key

**Help Base URL**:
The root URL of a client application's web help, registered by the client; a Help Topic resolves to this base plus its Help Topic ID.
_Avoid_: Help root, docs URL

**Help Page**:
The rendered web page a resolved Help Topic URL shows in the browser.
_Avoid_: Help Topic (for the page itself)

**Context Help**:
Opening the Help Topic of whatever the user is working in, found from the focused part of the UI outward; falls back to Help Contents when nothing there has a topic.
_Avoid_: F1 help (the key can be remapped), contextual help

**Help Contents**:
The entry point of a client's End-User Help, the page at the Help Base URL itself; not a Help Topic.
_Avoid_: Help index, help home

**End-User Help**:
Help content written for the users of a client application, distinct from the Developer Guide.
_Avoid_: User docs, manual

**Developer Guide**:
Documentation for developers building client applications on aIDE.
_Avoid_: Docs, help

### Tool Windows

**Tool Window**:
A dockable panel with a title bar that surrounds the client's central area, identified by a **Tool Window ID**; contributed by the client or built into aIDE.
_Avoid_: Dock widget, panel, pane, view (for the container)

**Tool Window ID**:
The hierarchical identifier of a **Tool Window** (e.g. `aide.toolwindow.notifications`), stable across sessions so layouts, shortcuts and settings can refer to it.
_Avoid_: Tool window name, dock name

**Tool Window Manager**:
The registry through which a client adds and removes **Tool Windows** and that knows where each one is placed.
_Avoid_: Tool manager, dock manager

**Anchor**:
The main-window edge a **Tool Window** belongs to: Left, Right or Bottom.
_Avoid_: Side, dock area, position

**Split**:
The primary or secondary half of an **Anchor**; together with the **Anchor** it is one of the six places a **Tool Window** can live.
_Avoid_: Slot, group, sub-area

**Tool Window Bar**:
The strip of **Tool Window** buttons along a main-window edge, one per **Anchor**.
_Avoid_: Sidebar, stripe, tool bar

**View Mode**:
How a **Tool Window** is presented relative to the central area, for example docked in its **Anchor** or floating.
_Avoid_: Display mode, dock state

**Tool Window Layout**:
A named, saved arrangement of all **Tool Windows**: their **Anchors**, **Splits**, **View Modes**, visibility and sizes.
_Avoid_: Perspective, workspace, dock state

**Active Tool Window**:
The **Tool Window** that currently has keyboard focus, or last had it.
_Avoid_: Current tool window, focused dock

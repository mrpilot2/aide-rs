# Tool Windows

Tool windows are the panels around the main area of the window, for example a
project view on the left or a log at the bottom. Each tool window has a title
bar with its name, an options button (**⋮**) and a hide button.

## Where tool windows live

Tool windows sit at the left, right or bottom edge of the main window. Each
edge is split into two halves: the top and bottom half on the left and right
edges, and the left and right half on the bottom edge. A half shows one tool
window at a time. Opening another tool window in the same half hides the one
that was there.

## Tool window bars

A tool window bar runs along each edge that has tool windows: the left, the
right and the bottom edge of the main window. It shows a button for every
tool window on that edge. A separator on the bar divides the buttons of the
two halves: on the left and right bars the top half's buttons come first, on
the bottom bar the left half's.

A button shows the tool window's icon, or the first letter of its name if it
has no icon. Hover over a button to see the tool window's name, followed by its shortcut
in parentheses. The tooltip always shows the current shortcut, including one
you assigned in the Keymap.

The button of an open tool window is highlighted, however you opened it. Click
a button to open its tool window, or to hide it if it is already open.
Right-clicking a button does nothing.

## Remove a tool window from its bar

To keep a bar tidy, choose **Remove from Sidebar** in a tool window's options
menu. The tool window is hidden and its button leaves the bar.

The left bar always ends with the **More Tool Windows** button (**⋯**). Click
it to see the tool windows you removed, each with its icon and shortcut. If
you haven't removed any, it shows **No hidden tool windows**. Choose a tool
window there to open it. Its button goes back on its bar, at the place where
the tool window was before.

The shortcut of a removed tool window keeps working: it opens the tool window
and puts its button back on its bar, too. Removed tool windows stay removed
after a restart.

## Open a tool window

Besides its button, every tool window has its own action. You find it in the
menu **Window**, **Tool Windows**, which lists every tool window, even when
the tool window bars are hidden or a tool window has no button. The same
actions are on the **Keymap** page of the Settings dialog under **Main Menu**,
**Window**, **Tool Windows**.
Many applications give these actions a shortcut. The Keymap shows which one,
and you can assign your own there.

The action of a tool window does what you most likely want next:

- If the tool window is hidden, it opens and gets the keyboard focus.
- If it is open but you are working elsewhere, it gets the keyboard focus.
- If you are working in it, it is hidden again, and the keyboard focus goes
  back to the main area.

So the same shortcut takes you into a tool window and back out of it.

## The options menu

Click the options button (**⋮**) in a tool window's title bar, or right-click
the title bar, to open the tool window's options menu. Both open the same
menu.

The tool window can put its own entries at the top of the menu, above a
separator. Some tool windows also put buttons for their most common commands
into the title bar, left of the options button; hover over a button to see
what it does.

Below the separator you find:

- **View Mode**: changes how the tool window is shown (see below).
- **Move To**: moves the tool window to another place (see below).
- **Resize**: makes the tool window wider, narrower, higher or lower (see
  below).
- **Remove from Sidebar**: hides the tool window and removes its button from
  the bar (see above).
- **Help**: opens the help page of the tool window. It appears only when the
  tool window has one.

## View modes

A tool window's view mode decides how it appears. Choose one in the **View
Mode** submenu of its options menu, or in **Window**, **Active Tool Window**,
**View Mode** for the tool window you are working in. The current view mode
is checked.

- **Dock Pinned**: the tool window sits in its half of the edge and stays
  open while you work elsewhere. This is how tool windows start.
- **Dock Unpinned**: the tool window slides out over the main area when you
  open it and hides itself as soon as you click or work somewhere else. Its
  button stays on the bar, so you open it again from there.
- **Float** and **Window**: the tool window floats above the rest of the main
  window. Drag its title bar to move it.

In every view mode the tool window keeps its place, so its button stays on
the bar of its edge, and a half still shows one tool window at a time:
opening another tool window of the same half hides it, even when it floats.
Its action and its button open, focus and hide it as described above.
When you hide a floating tool window and open it again, it appears where it
was. The view mode is kept after a restart, but the position is not.

**Resize** and **Maximize Tool Window** act on a tool window in **Dock
Pinned** mode. Resize a floating tool window by dragging its lower right
corner.

## Move a tool window

You can move a tool window in two ways.

**With the options menu:** choose **Move To** and then one of the other five
places: **Left Top**, **Left Bottom**, **Right Top**, **Right Bottom**,
**Bottom Left** or **Bottom Right**.

**By dragging:** drag a tool window by its title bar to put it in another
half of an edge. While you drag, the half that the tool window would go to is
highlighted. Each edge accepts a drop near it, within about a quarter of the
window's width or height:

- near the left or right edge, the upper half or the lower half;
- near the bottom edge, the left half or the right half.

Release the mouse button to move the tool window there. Tool windows can't go
anywhere else. Releasing the mouse button over the middle of the window or
near the top edge leaves the tool window where it was.

Either way, the tool window stays open at its new place and gets the keyboard
focus. If another tool window was open in that half, it is hidden, because a
half shows one tool window at a time.

## Resize a tool window

Drag the edge between a tool window and the main area to change its size. To
resize it from the keyboard, use the **Resize** submenu, either in the tool
window's options menu or in **Window**, **Active Tool Window**. Each command
moves an edge of the tool window a little in the direction it names:

- **Stretch to Left** and **Stretch to Right** move the edge of a tool window
  at the left or right edge that faces the main area. A tool window at the
  left edge gets wider with **Stretch to Right**, one at the right edge with
  **Stretch to Left**. At the bottom edge, they move the edge between the left
  and the right half.
- **Stretch to Top** and **Stretch to Bottom** move the upper edge of a tool
  window at the bottom edge, so **Stretch to Top** makes it higher. At the
  left and right edges, they move the edge between the upper and the lower
  half.

A command does nothing when there is no such edge to move, for example
**Stretch to Top** for a tool window at the left edge whose other half is
empty.

**Maximize Tool Window** in **Window**, **Active Tool Window** gives the
active tool window most of the main window. Choose it again to give the tool
window back the size it had before. Hiding the tool window gives it back that
size, too.

## Hide a tool window

Click the hide button at the right end of the tool window's title bar. Its
tooltip shows the shortcut of **Hide Active Tool Window**, which hides the
tool window you are working in (see below). Hiding the tool window you are
working in, either way, moves the keyboard focus back to the main area.

## The Window menu

The **Window** menu lets you work with tool windows from the keyboard. Its
**Layouts** submenu saves and restores whole arrangements (see below). Its
**Active Tool Window** submenu acts on the active tool window: the one you are
working in, or the one you worked in last.

- **Hide Active Tool Window**: hides the active tool window.
- **Hide Side Tool Windows**: hides all open tool windows at the left and
  right edges.
- **Hide Bottom Tool Windows**: hides all open tool windows at the bottom
  edge.
- **Hide All Windows**: hides all open tool windows.
- **Jump to Last Tool Window**: takes you back into the tool window you worked
  in last, opening it again if it was hidden. Use it to return to a tool
  window after you worked in the main area.
- **Maximize Tool Window**: gives the active tool window most of the main
  window, or its previous size back (see above).
- **View Mode**: changes the view mode of the active tool window, like
  **View Mode** in its options menu.
- **Move To**: moves the active tool window to one of the six places, like
  **Move To** in its options menu.
- **Resize**: resizes the active tool window, like **Resize** in its options
  menu (see above).

A command is greyed out when it can't do anything, for example **Hide Active
Tool Window** when no tool window is active, or the current place of the
active tool window in **Move To**.

The **Tool Windows** submenu lists every tool window. Choose one to open it
and move the keyboard focus into it.

All these commands are on the **Keymap** page of the Settings dialog under
**Main Menu**, **Window**. Many of them have a shortcut; the Keymap shows
which one, and you can assign your own there.

## Your arrangement is kept

The application saves where each tool window is, whether it is open, its view mode,
whether you removed it from its bar and how wide or high it is, including a
size you gave it with **Resize**, as you change it. A maximized tool window
keeps the size it had before you maximized it. The next start restores this
arrangement, even if the application ended unexpectedly. A tool window that disappears and comes back, for example
because a feature was turned off and on again, returns to its place, even
after a restart.

If the saved arrangement can't be read, for example after an update that
changed its format, the application starts with its original arrangement.

## Layouts

A layout is a saved arrangement of all tool windows: where each one is,
whether it is open, whether you removed it from its bar and how wide or high
it is. Keep one layout per task, for example one for writing and one for
debugging, and switch between them in **Window**, **Layouts**:

- **Default** puts every tool window back where the application placed it
  originally.
- **Save Current Layout as New…** saves the current arrangement under a name
  you enter. The name can't be empty or the name of another layout.
- **Custom** lists your layouts. Choose one to arrange the tool windows as
  it says. Its **Rename** and **Delete** submenus rename or delete a layout.
  If you haven't saved a layout yet, it shows **No saved layouts**.

The layout you applied last is checked. Arranging the tool windows
afterwards doesn't change that layout: it stays as you saved it, and
choosing it again brings it back. To keep a changed arrangement, save it as
a new layout.

A layout also remembers tool windows that aren't there right now, for
example because a feature is turned off. When they come back, they go to the
place the layout gave them. Tool windows the layout doesn't know get their
original place.

Your layouts and the one you applied last are kept after a restart.

Each layout's entries in **Custom**, **Rename** and **Delete** are also on
the **Keymap** page of the Settings dialog, under **Main Menu**, **Window**,
**Layouts**, **Custom**. Give a layout a shortcut there to apply it from the
keyboard; the shortcut stays with the layout when you rename it.

## Settings

The Tool Windows section of the Appearance page in the Settings dialog
hides or shows the tool window bars and the names on their buttons. It also
sets whether the two halves of the left or right edge sit side by side,
whether the side tool windows run the full height of the window (the
widescreen layout), and whether each tool window keeps its own size or
shares one with the other tool windows in its half. See the Appearance page
for details.

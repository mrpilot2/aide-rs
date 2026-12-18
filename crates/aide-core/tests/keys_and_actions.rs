use std::{cell::Cell, rc::Rc};

use aide_core::{
    HierarchicalId, KeySequence, MemorySettings,
    actions::{Action, ActionRegistry, MenuEntry, split_mnemonic, strip_mnemonic},
    keymap::{KeymapMenuEntry, KeymapNode, PendingKeymap, keymap_context_menu, keymap_tree},
    keys::{KeyChord, ShortcutMatch, ShortcutMatcher},
};

fn keys(text: &str) -> KeySequence {
    text.parse().unwrap()
}

fn press(key: &str, code: &str, modifiers: &str) -> Vec<KeyChord> {
    let has = |modifier| modifiers.contains(modifier);
    KeyChord::from_dom(key, code, [has('c'), has('a'), has('s'), has('m')])
}

fn id(name: &str) -> HierarchicalId {
    HierarchicalId::from(["Menu", name])
}

#[test]
fn sequences_round_trip() {
    for text in [
        "Ctrl+S",
        "Ctrl+Alt+Shift+F12",
        "Ctrl+K, Ctrl+C",
        "Ctrl++",
        "+",
        "Alt+1",
        "Ctrl+Shift+'",
        "Esc",
        "PgUp",
    ] {
        assert_eq!(keys(text).to_string(), text);
    }
    assert_eq!(keys("shift+ctrl+a").to_string(), "Ctrl+Shift+A");
    assert_eq!(keys("Shift+Escape").to_string(), "Shift+Esc");
    for text in ["", "Ctrl+", "Hyper+A", "Ctrl+Nonsense", "A, B, C, D, E"] {
        assert!(text.parse::<KeySequence>().is_err(), "{text}");
    }
}

#[test]
fn lists_round_trip_and_skip_garbage() {
    let list = KeySequence::list_from_str("Ctrl+Q; Hyper+X; Alt+F4");
    assert_eq!(KeySequence::list_to_string(&list), "Ctrl+Q; Alt+F4");
    assert!(KeySequence::list_from_str("").is_empty());
}

#[test]
fn dom_events_become_chords() {
    let first = |key, code, modifiers| press(key, code, modifiers).first().map(ToString::to_string);
    assert_eq!(first("s", "KeyS", "ca").as_deref(), Some("Ctrl+Alt+S"));
    assert_eq!(
        first("ArrowUp", "ArrowUp", "cs").as_deref(),
        Some("Ctrl+Shift+Up")
    );
    assert_eq!(first(" ", "Space", "c").as_deref(), Some("Ctrl+Space"));
    assert_eq!(first("Control", "ControlLeft", "c"), None);
    assert!(press("\"", "Quote", "cs").contains(&"Ctrl+Shift+'".parse().unwrap()));
    // A German keyboard: the typed letter counts, not its US position.
    assert_eq!(first("z", "KeyY", "c").as_deref(), Some("Ctrl+Z"));
}

#[test]
fn the_matcher_follows_several_chords() {
    let bindings = || {
        [
            (keys("Ctrl+K, Ctrl+C"), 1),
            (keys("Ctrl+S"), 2),
            (keys("Ctrl+S"), 3),
        ]
    };
    let mut matcher = ShortcutMatcher::default();
    assert_eq!(
        matcher.press(press("k", "KeyK", "c"), bindings()),
        ShortcutMatch::Partial
    );
    assert_eq!(
        matcher.press(press("Control", "", "c"), bindings()),
        ShortcutMatch::Partial
    );
    assert_eq!(
        matcher.press(press("c", "KeyC", "c"), bindings()),
        ShortcutMatch::Triggered(1)
    );
    assert_eq!(
        matcher.press(press("s", "KeyS", "c"), bindings()),
        ShortcutMatch::Triggered(2)
    );
    assert_eq!(
        matcher.press(press("k", "KeyK", "c"), bindings()),
        ShortcutMatch::Partial
    );
    assert_eq!(
        matcher.press(press("x", "KeyX", "c"), bindings()),
        ShortcutMatch::None
    );
    assert_eq!(
        matcher.press(press("c", "KeyC", "c"), bindings()),
        ShortcutMatch::None
    );
}

#[test]
fn a_second_action_with_the_same_id_is_refused() {
    let settings = MemorySettings::default();
    let mut registry = ActionRegistry::default();
    let runs = Rc::new(Cell::new(0));
    let counter = runs.clone();
    let action = Action::new("First", move || counter.set(counter.get() + 1));
    assert!(registry.register(id("A"), action, &settings));
    assert!(!registry.register(id("A"), Action::new("Second", || {}), &settings));
    (registry.action(&id("A")).unwrap().handler)();
    assert_eq!(runs.get(), 1);
}

fn registry(settings: &MemorySettings) -> ActionRegistry {
    let mut registry = ActionRegistry::default();
    let quit = Action::new("&Quit", || {})
        .description("Closes")
        .shortcut("Ctrl+Q; Alt+F4");
    registry.register(id("Quit"), quit, settings);
    registry.register(
        id("Open"),
        Action::new("&Open", || {}).shortcut("Ctrl+O"),
        settings,
    );
    registry
}

#[test]
fn user_shortcuts_are_stored_only_while_they_differ() {
    let mut settings = MemorySettings::default();
    let mut actions = registry(&settings);
    actions.set_shortcuts(&id("Open"), vec![keys("F3")], &mut settings);
    assert_eq!(
        registry(&settings).action(&id("Open")).unwrap().shortcuts(),
        [keys("F3")]
    );
    actions.set_shortcuts(&id("Open"), vec![], &mut settings);
    assert!(
        registry(&settings)
            .action(&id("Open"))
            .unwrap()
            .shortcuts()
            .is_empty()
    );
    actions.set_shortcuts(&id("Open"), vec![keys("Ctrl+O")], &mut settings);
    assert_eq!(settings, MemorySettings::default());
    assert_eq!(actions.action(&id("Open")).unwrap().user_shortcuts(), None);
}

#[test]
fn disabled_actions_have_no_bindings() {
    let mut actions = registry(&MemorySettings::default());
    assert_eq!(actions.bindings().count(), 3);
    actions.action_mut(&id("Quit")).unwrap().enabled = false;
    assert_eq!(
        actions.bindings().collect::<Vec<_>>(),
        [(keys("Ctrl+O"), id("Open"))]
    );
}

#[test]
fn menus_keep_their_order() {
    let mut actions = ActionRegistry::default();
    for menu in ["File", "Help"] {
        actions.add_to_menu_bar(id(menu), None);
    }
    actions.add_to_menu_bar(id("Demo"), Some(&id("Help")));
    actions.add_to_menu_bar(id("Demo"), None);
    assert_eq!(actions.menu_bar(), [id("File"), id("Demo"), id("Help")]);

    let menu = actions.menu_mut(&id("File"));
    menu.entries.push(MenuEntry::Action(id("Quit")));
    menu.insert_before(&id("Quit"), MenuEntry::Action(id("New")));
    menu.insert_before(&id("Missing"), MenuEntry::Separator);
    let expected = [
        MenuEntry::Action(id("New")),
        MenuEntry::Action(id("Quit")),
        MenuEntry::Separator,
    ];
    assert_eq!(actions.menu(&id("File")).unwrap().entries, expected);
}

#[test]
fn mnemonics() {
    assert_eq!(
        split_mnemonic("E&xit"),
        ("E".into(), Some('x'), "it".into())
    );
    assert_eq!(strip_mnemonic("&Save && Close&"), "Save & Close");
}

#[test]
fn pending_shortcuts_commit_to_the_registry() {
    let mut settings = MemorySettings::default();
    let mut actions = registry(&settings);
    let mut pending = PendingKeymap::new(&actions);
    pending.add(&id("Open"), keys("F3"));
    pending.add(&id("Open"), keys("F3"));
    assert_eq!(pending.shortcuts(&id("Open")), [keys("Ctrl+O"), keys("F3")]);
    assert!(pending.is_dirty(&id("Open")) && !pending.is_dirty(&id("Quit")));
    assert_eq!(pending.assigned_to(&keys("F3"), &id("Quit")), [id("Open")]);
    assert!(pending.assigned_to(&keys("F3"), &id("Open")).is_empty());

    pending.commit(&mut actions, &mut settings);
    assert!(!pending.is_any_dirty());
    assert_eq!(
        actions.action(&id("Open")).unwrap().shortcuts(),
        [keys("Ctrl+O"), keys("F3")]
    );
}

#[test]
fn the_keymap_tree_marks_customized_actions_and_their_groups() {
    let actions = registry(&MemorySettings::default());
    let mut pending = PendingKeymap::new(&actions);
    let tree = keymap_tree(&actions, &pending);
    assert_eq!(tree.len(), 1);
    assert!(!tree[0].customized && tree[0].shortcuts.is_none());
    let labels: Vec<_> = tree[0]
        .children
        .iter()
        .map(|node| node.label.as_str())
        .collect();
    assert_eq!(labels, ["Open", "Quit"]);

    pending.remove(&id("Quit"), &keys("Alt+F4"));
    let tree = keymap_tree(&actions, &pending);
    assert!(
        tree[0].customized && tree[0].children[1].customized && !tree[0].children[0].customized
    );

    let found = KeymapNode::filter(&tree, "ctrl+q");
    assert_eq!(found[0].children.len(), 1);
    assert_eq!(KeymapNode::filter(&tree, " "), tree);
    assert!(KeymapNode::filter(&tree, "nothing").is_empty());
}

#[test]
fn the_context_menu_offers_what_is_possible() {
    let actions = registry(&MemorySettings::default());
    let mut pending = PendingKeymap::new(&actions);
    let menu = |pending: &PendingKeymap| keymap_context_menu(&actions, pending, &id("Open"));
    let remove = KeymapMenuEntry::RemoveShortcut(keys("Ctrl+O"));
    assert_eq!(
        menu(&pending),
        [
            KeymapMenuEntry::AddShortcut,
            KeymapMenuEntry::Separator,
            remove
        ]
    );
    pending.set(&id("Open"), vec![]);
    let reset = KeymapMenuEntry::ResetToDefault;
    assert_eq!(
        menu(&pending),
        [
            KeymapMenuEntry::AddShortcut,
            KeymapMenuEntry::Separator,
            reset
        ]
    );
    assert!(keymap_context_menu(&actions, &pending, &id("Nothing")).is_empty());
}

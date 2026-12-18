use aide_core::{
    HierarchicalId, MemorySettings, Settings,
    settings::keys,
    tool_windows::{
        Anchor::{self, *},
        Place, RegisterError,
        Split::{self, *},
        Stretch, ToolWindowAppearance, ToolWindowDescriptor,
        ToolWindowEvent::*,
        ToolWindowManager, ViewMode, drop,
        layout::{self, DEFAULT_SIZE, Rect, SPLITTER, SplitterTarget},
        layouts::Applied,
    },
};
use serde_json::json;

const DOCK: (i32, i32) = (1000, 800);

struct Fixture {
    versionable: MemorySettings,
    unversionable: MemorySettings,
    manager: ToolWindowManager,
}

impl Fixture {
    fn new() -> Self {
        Self::restore(MemorySettings::default())
    }

    fn restore(unversionable: MemorySettings) -> Self {
        let versionable = MemorySettings::default();
        let mut manager = ToolWindowManager::new(true, &versionable, &unversionable);
        manager.set_dock_size(DOCK);
        Self {
            versionable,
            unversionable,
            manager,
        }
    }

    /// A later session with the same settings.
    fn restart(mut self) -> Self {
        self.manager.save(&mut self.unversionable);
        Self::restore(self.unversionable)
    }

    fn add(&mut self, name: &str, anchor: Anchor, split: Split, visible: bool) -> HierarchicalId {
        let window = ToolWindowDescriptor::new(name, name)
            .place(anchor, split)
            .initially_visible(visible);
        self.manager.register(window).unwrap();
        self.manager.take_events();
        name.into()
    }

    fn with_appearance(&mut self, appearance: ToolWindowAppearance) {
        self.manager
            .set_appearance(appearance, &mut self.versionable);
    }

    fn rect(&self, id: &str) -> Option<Rect> {
        layout::compute(DOCK, &self.manager)
            .panel(id)
            .and_then(|panel| panel.rect)
    }
}

#[test]
fn registration_is_checked() {
    let mut fixture = Fixture::new();
    fixture.add("A", Left, Primary, false);
    let again = fixture
        .manager
        .register(ToolWindowDescriptor::new("A", "A"));
    assert_eq!(again, Err(RegisterError::AlreadyRegistered("A".into())));
    let settings = MemorySettings::default();
    let mut off = ToolWindowManager::new(false, &settings, &settings);
    assert_eq!(
        off.register(ToolWindowDescriptor::new("A", "A")),
        Err(RegisterError::Disabled)
    );
}

#[test]
fn only_one_window_is_visible_per_place() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    let b = fixture.add("B", Left, Primary, false);
    let c = fixture.add("C", Left, Secondary, true);
    fixture.manager.activate(&b);
    assert!(!fixture.manager.is_visible(&a));
    assert!(fixture.manager.is_visible(&b) && fixture.manager.is_visible(&c));
    let events = fixture.manager.take_events();
    assert_eq!(
        events,
        [
            Hidden(a),
            Shown(b.clone()),
            ActiveChanged,
            FocusRequested(b)
        ]
    );
}

#[test]
fn activating_shows_focuses_then_hides() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    let manager = &mut fixture.manager;
    manager.activate(&a);
    assert!(manager.is_visible(&a));
    assert_eq!(
        manager.take_events(),
        [ActiveChanged, FocusRequested(a.clone())]
    );
    manager.focus_changed(Some(&a));
    manager.activate(&a);
    assert!(!manager.is_visible(&a));
    assert_eq!(manager.active(), None);
}

#[test]
fn the_active_window_stays_active_when_the_focus_leaves() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    let manager = &mut fixture.manager;
    manager.focus_changed(Some(&a));
    manager.focus_changed(None);
    assert_eq!(manager.active(), Some(&a));
    assert!(!manager.has_focus(&a));
    manager.hide(&a);
    assert_eq!(manager.last_active(), Some(&a));
    manager.jump_to_last();
    assert!(manager.is_visible(&a));
}

#[test]
fn unpinned_windows_hide_when_they_lose_the_focus() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Right, Primary, true);
    fixture.manager.set_view_mode(&a, ViewMode::DockUnpinned);
    fixture.manager.focus_changed(Some(&a));
    assert_eq!(fixture.rect("A"), Some(Rect::new(700, 0, 300, 800)));
    let central = layout::compute(DOCK, &fixture.manager).central;
    assert_eq!(central, Some(Rect::new(0, 0, 1000, 800)));
    fixture.manager.focus_changed(None);
    assert!(!fixture.manager.is_visible(&a));
}

#[test]
fn removed_buttons_come_back_on_activation() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    fixture.manager.remove_from_bar(&a);
    let state = *fixture.manager.state(&a).unwrap();
    assert!(state.removed_from_bar && !state.visible);
    fixture.manager.activate(&a);
    let state = *fixture.manager.state(&a).unwrap();
    assert!(!state.removed_from_bar && state.visible);
}

#[test]
fn moving_replaces_the_occupant_and_forgets_a_turned_size() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    let b = fixture.add("B", Bottom, Primary, true);
    let manager = &mut fixture.manager;
    manager.resize(&a, 420);
    manager.move_to(&a, Place::new(Right, Primary));
    assert_eq!(manager.state(&a).unwrap().size, Some(420));
    manager.move_to(&a, Place::new(Bottom, Primary));
    assert_eq!(manager.state(&a).unwrap().size, None);
    assert!(manager.is_visible(&a) && !manager.is_visible(&b));
}

#[test]
fn the_arrangement_survives_a_restart() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    fixture.manager.move_to(&a, Place::new(Right, Secondary));
    fixture.manager.resize(&a, 222);
    fixture.manager.set_view_mode(&a, ViewMode::Float);
    let before = *fixture.manager.state(&a).unwrap();
    // Not registered in the second session: still there in the third.
    let mut fixture = fixture.restart().restart();
    fixture.add("A", Left, Primary, true);
    assert_eq!(*fixture.manager.state(&a).unwrap(), before);
    assert!(fixture.manager.unregister(&a));
    fixture.add("A", Left, Primary, true);
    assert_eq!(*fixture.manager.state(&a).unwrap(), before);
}

#[test]
fn unreadable_arrangements_are_ignored() {
    for stored in [
        json!("x"),
        json!({"version": 99, "toolWindows": {}}),
        json!({"version": 1}),
        json!({"version": 1, "toolWindows": {"A": {"anchor": "top", "split": "primary", "visible": false}}}),
        json!({"version": 1, "toolWindows": {"A": {"anchor": "left", "split": "primary", "visible": false, "size": 0}}}),
    ] {
        let mut settings = MemorySettings::default();
        settings.set_value(&keys::tool_windows_state(), stored);
        let mut fixture = Fixture::restore(settings);
        let a = fixture.add("A", Right, Primary, true);
        assert!(fixture.manager.is_visible(&a));
        assert_eq!(
            fixture.manager.state(&a).unwrap().place,
            Place::new(Right, Primary)
        );
    }
}

#[test]
fn stacked_windows_share_the_size_and_the_height() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    fixture.add("B", Left, Secondary, true);
    fixture.manager.resize(&a, 250);
    assert_eq!(fixture.rect("A"), Some(Rect::new(0, 0, 250, 398)));
    assert_eq!(fixture.rect("B"), Some(Rect::new(0, 402, 250, 398)));
    fixture.manager.set_split_ratio(Left, 0.25);
    assert_eq!(fixture.rect("A").unwrap().h, 199);
    let layout = layout::compute(DOCK, &fixture.manager);
    assert_eq!(layout.central, Some(Rect::new(254, 0, 746, 800)));
    let ratio = SplitterTarget::Ratio {
        anchor: Left,
        start: 0,
        length: 800,
    };
    assert!(
        layout
            .splitters
            .iter()
            .any(|splitter| splitter.target == ratio)
    );
}

#[test]
fn side_by_side_windows_have_their_own_size() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    let b = fixture.add("B", Left, Secondary, true);
    fixture.with_appearance(ToolWindowAppearance {
        side_by_side_left: true,
        ..Default::default()
    });
    fixture.manager.resize(&a, 100);
    fixture.manager.resize(&b, 200);
    assert_eq!(fixture.rect("A"), Some(Rect::new(0, 0, 100, 800)));
    assert_eq!(
        fixture.rect("B"),
        Some(Rect::new(100 + SPLITTER, 0, 200, 800))
    );
}

#[test]
fn widescreen_puts_the_bottom_between_the_sides() {
    let mut fixture = Fixture::new();
    fixture.add("L", Left, Primary, true);
    fixture.add("B", Bottom, Primary, true);
    assert_eq!(fixture.rect("B"), Some(Rect::new(0, 500, 1000, 300)));
    assert_eq!(fixture.rect("L").unwrap().h, 800 - 300 - SPLITTER);
    fixture.with_appearance(ToolWindowAppearance {
        widescreen: true,
        ..Default::default()
    });
    assert_eq!(fixture.rect("B"), Some(Rect::new(304, 500, 696, 300)));
    assert_eq!(fixture.rect("L").unwrap().h, 800);
}

#[test]
fn nothing_overlaps_in_a_tiny_dock() {
    let mut fixture = Fixture::new();
    for (name, place) in ["A", "B", "C", "D", "E", "F"].iter().zip(Place::ALL) {
        fixture.add(name, place.anchor, place.split, true);
    }
    for size in [(0, 0), (90, 40), (300, 200), (700, 500)] {
        let layout = layout::compute(size, &fixture.manager);
        let rects: Vec<_> = layout
            .panels
            .iter()
            .filter_map(|panel| panel.rect)
            .chain(layout.central)
            .collect();
        for (index, a) in rects.iter().enumerate() {
            assert!(a.w >= 0 && a.h >= 0 && a.x + a.w <= size.0 && a.y + a.h <= size.1);
            for b in &rects[index + 1..] {
                let apart =
                    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(
                    apart || a.w * a.h == 0 || b.w * b.h == 0,
                    "{size:?}: {a:?} {b:?}"
                );
            }
        }
    }
}

#[test]
fn sizes_belong_to_windows_or_to_places() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    let b = fixture.add("B", Left, Primary, false);
    fixture.manager.resize(&a, 400);
    fixture.manager.show(&b);
    assert_eq!(fixture.rect("B").unwrap().w, DEFAULT_SIZE.cast_signed());
    fixture.with_appearance(ToolWindowAppearance {
        size_per_tool_window: false,
        ..Default::default()
    });
    fixture.manager.resize(&b, 350);
    fixture.manager.show(&a);
    assert_eq!(fixture.rect("A").unwrap().w, 350);
}

#[test]
fn stretching_moves_borders() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Right, Primary, true);
    fixture.manager.stretch(&a, Stretch::Left);
    assert_eq!(fixture.rect("A").unwrap().w, 320);
    fixture.manager.stretch(&a, Stretch::Right);
    fixture.manager.stretch(&a, Stretch::Right);
    assert_eq!(fixture.rect("A").unwrap().w, 280);
    fixture.manager.stretch(&a, Stretch::Bottom);
    assert_eq!(fixture.manager.split_ratio(Right), 0.5);
    let b = fixture.add("B", Right, Secondary, true);
    fixture.manager.stretch(&a, Stretch::Bottom);
    assert_eq!(fixture.manager.split_ratio(Right), 0.525);
    fixture.manager.stretch(&b, Stretch::Top);
    assert_eq!(fixture.manager.split_ratio(Right), 0.5);
}

#[test]
fn a_maximized_window_covers_the_dock_until_something_is_shown() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    let b = fixture.add("B", Right, Primary, false);
    fixture.manager.toggle_maximized(&a);
    let layout = layout::compute(DOCK, &fixture.manager);
    assert_eq!(
        (layout.central, fixture.rect("A")),
        (None, Some(Rect::new(0, 0, 1000, 800)))
    );
    fixture.manager.show(&b);
    assert_eq!(fixture.manager.maximized(), None);
    fixture.manager.toggle_maximized(&a);
    fixture.manager.toggle_maximized(&a);
    assert_eq!(fixture.manager.maximized(), None);
    fixture.manager.set_view_mode(&a, ViewMode::Float);
    fixture.manager.toggle_maximized(&a);
    assert_eq!(fixture.manager.maximized(), None);
}

#[test]
fn hiding_by_anchor() {
    let mut fixture = Fixture::new();
    fixture.add("A", Left, Primary, true);
    let b = fixture.add("B", Bottom, Primary, true);
    fixture.manager.hide_where(|anchor| anchor != Bottom);
    assert_eq!(
        fixture
            .manager
            .visible()
            .map(|(id, _)| id)
            .collect::<Vec<_>>(),
        ["B"]
    );
    assert!(fixture.manager.any_visible_where(|anchor| anchor == Bottom));
    fixture.manager.toggle(&b);
    assert!(!fixture.manager.any_visible_where(|_| true));
}

#[test]
fn layouts_bring_back_an_arrangement() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    let b = fixture.add("B", Left, Secondary, true);
    assert!(fixture.manager.save_layout_as(" Mine "));
    assert!(!fixture.manager.save_layout_as("Mine") && !fixture.manager.save_layout_as("  "));
    // Swapping places must not make the windows hide each other.
    fixture.manager.move_to(&a, Place::new(Left, Secondary));
    fixture.manager.move_to(&b, Place::new(Left, Primary));
    fixture.manager.show(&b);
    fixture.manager.show(&a);
    assert!(fixture.manager.apply_layout("Mine"));
    for (id, split) in [(&a, Primary), (&b, Secondary)] {
        let state = fixture.manager.state(id).unwrap();
        assert!(state.visible && state.place == Place::new(Left, split));
    }

    assert!(fixture.manager.rename_layout("Mine", "Ours"));
    assert_eq!(
        fixture.manager.layouts().applied(),
        &Applied::Layout("Ours".into())
    );
    let mut fixture = fixture.restart();
    assert_eq!(fixture.manager.layouts().names(), ["Ours"]);
    assert_eq!(
        fixture.manager.layouts().applied(),
        &Applied::Layout("Ours".into())
    );
    assert!(fixture.manager.delete_layout("Ours") && !fixture.manager.apply_layout("Ours"));
    assert_eq!(fixture.manager.layouts().applied(), &Applied::Nothing);
}

#[test]
fn the_default_layout_restores_the_descriptors() {
    let mut fixture = Fixture::new();
    let a = fixture.add("A", Left, Primary, true);
    fixture.manager.move_to(&a, Place::new(Bottom, Primary));
    fixture.manager.remove_from_bar(&a);
    fixture.manager.apply_default_layout();
    let state = fixture.manager.state(&a).unwrap();
    assert!(state.visible && !state.removed_from_bar);
    assert_eq!(state.place, Place::new(Left, Primary));
}

#[test]
fn dropping_near_an_edge_finds_a_place() {
    let stacked = ToolWindowAppearance::default();
    let at = |point| drop::place_at(DOCK, point, &stacked);
    assert_eq!(at((10, 100)), Some(Place::new(Left, Primary)));
    assert_eq!(at((10, 500)), Some(Place::new(Left, Secondary)));
    assert_eq!(at((990, 100)), Some(Place::new(Right, Primary)));
    assert_eq!(at((400, 790)), Some(Place::new(Bottom, Primary)));
    assert_eq!(at((600, 790)), Some(Place::new(Bottom, Secondary)));
    assert_eq!(at((500, 300)), None);
    assert_eq!(drop::place_at((0, 0), (0, 0), &stacked), None);

    let side_by_side = ToolWindowAppearance {
        side_by_side_right: true,
        ..stacked
    };
    let at = |point| drop::place_at(DOCK, point, &side_by_side);
    assert_eq!(at((990, 500)), Some(Place::new(Right, Primary)));
    assert_eq!(at((800, 500)), Some(Place::new(Right, Secondary)));
    let outer = drop::highlight(DOCK, Place::new(Right, Primary), &side_by_side);
    assert_eq!(outer, Rect::new(875, 0, 125, 800));
}

#[test]
fn the_appearance_is_stored() {
    let mut settings = MemorySettings::default();
    let changed = ToolWindowAppearance {
        show_names: true,
        show_bars: false,
        ..Default::default()
    };
    changed.store(&mut settings);
    assert_eq!(ToolWindowAppearance::load(&settings), changed);
}

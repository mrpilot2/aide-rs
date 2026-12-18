use aide_core::{
    HierarchicalId, MemorySettings, Settings,
    about::{AideInformation, SystemInformation, diagnostic_text, report_bug_url},
    appearance::*,
    desktop_entry::resolve_name,
    filter::{FilterOptions, MultiColumnFilter},
    got_it, i18n,
    logging::{LogBuffer, LogLevel, LogRecord},
    notifications::*,
    search,
    settings_pages::*,
};
use chrono::{DateTime, NaiveDate, NaiveDateTime};

fn at(day: u32, hour: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 5, day)
        .unwrap()
        .and_hms_opt(hour, 7, 0)
        .unwrap()
}

fn notification(group: &str) -> Notification {
    Notification {
        group: group.into(),
        kind: NotificationType::Warning,
        title: "Title".into(),
        content: String::new(),
        actions: vec![],
    }
}

fn manager() -> NotificationManager {
    let mut manager = NotificationManager::default();
    manager.register_group(NotificationGroup {
        id: "Build".into(),
        display_name: String::new(),
        default_display_type: DisplayType::Balloon,
    });
    manager
}

#[test]
fn the_display_type_depends_on_settings_and_group() {
    let mut settings = MemorySettings::default();
    let mut manager = manager();
    let mut display = |settings: &MemorySettings, group| {
        let id = manager.post(notification(group), at(3, 15), settings);
        manager.entry(id).unwrap().display_type
    };
    assert_eq!(display(&settings, "Build"), DisplayType::Balloon);
    assert_eq!(display(&settings, "Unknown"), DisplayType::None);

    let store: &mut dyn Settings = &mut settings;
    store.set(
        &keys::display_type(&"Build".into()),
        &DisplayType::StickyBalloon,
    );
    assert_eq!(display(&settings, "Build"), DisplayType::StickyBalloon);

    let store: &mut dyn Settings = &mut settings;
    store.set(&keys::do_not_disturb(), &true);
    assert_eq!(display(&settings, "Build"), DisplayType::None);
}

#[test]
fn the_notification_log_is_newest_first_and_tracks_unread() {
    let settings = MemorySettings::default();
    let mut manager = manager();
    let first = manager.post(notification("Build"), at(3, 15), &settings);
    let second = manager.post(notification("Build"), at(3, 16), &settings);
    assert_eq!(
        manager.entries().map(|entry| entry.id).collect::<Vec<_>>(),
        [second, first]
    );
    assert!(manager.has_unread());
    manager.acknowledge();
    assert!(!manager.has_unread());
    assert!(manager.remove(first) && !manager.remove(first));
    manager.clear();
    assert_eq!(manager.entries().count(), 0);
    assert!(manager.post(notification("Build"), at(3, 17), &settings) > second);
}

#[test]
fn timestamps_are_relative_to_today() {
    i18n::set_locale("en");
    assert_eq!(format_timestamp(at(3, 15), at(3, 18)), "3:07 PM");
    assert_eq!(format_timestamp(at(2, 9), at(3, 1)), "Yesterday 9:07 AM");
    assert_eq!(format_timestamp(at(1, 9), at(3, 1)), "May 1");
}

#[test]
fn hints_stop_after_their_count() {
    let mut settings = MemorySettings::default();
    assert!(got_it::can_show(&settings, "hint", 2));
    for _ in 0..3 {
        got_it::record_shown(&mut settings, "hint", 2);
    }
    assert_eq!(got_it::show_count(&settings, "hint"), 2);
    assert!(!got_it::can_show(&settings, "hint", 2));
    got_it::forget(&mut settings, "hint");
    assert!(got_it::can_show(&settings, "hint", 2));
}

#[test]
fn the_first_run_after_an_upgrade_is_noticed_once() {
    let mut settings = MemorySettings::default();
    let mut first = |version| got_it::is_first_run_after_upgrade(&mut settings, version);
    assert_eq!(
        [first("1.0"), first("1.0"), first("1.1"), first("1.1")],
        [true, false, true, false]
    );
}

fn filter(text: &str, options: FilterOptions) -> Vec<&'static str> {
    const ROWS: [[&str; 2]; 3] = [["apple", "red"], ["banana", "yellow"], ["cherry", "red"]];
    let headers = ["Name", "Color"].map(String::from);
    let filter = MultiColumnFilter::parse(text, &headers, options);
    ROWS.iter()
        .filter(|row| filter.accepts(&row.map(String::from)))
        .map(|row| row[0])
        .collect()
}

const REGEX: FilterOptions = FilterOptions {
    match_case: false,
    regex: true,
};

#[test]
fn filters_combine_columns() {
    assert_eq!(filter("", REGEX), ["apple", "banana", "cherry"]);
    assert_eq!(filter("red", REGEX), ["apple", "cherry"]);
    assert_eq!(filter("an ch", REGEX), ["banana", "cherry"]);
    assert_eq!(filter("name: an", REGEX), ["banana"]);
    assert_eq!(filter("name: cherry color: RED", REGEX), ["cherry"]);
    assert_eq!(filter("name: apple color: yellow", REGEX), [""; 0]);
    assert_eq!(filter("name:", REGEX), ["apple", "banana", "cherry"]);
    assert_eq!(filter("^a", REGEX), ["apple"]);
    assert_eq!(filter("(", REGEX), [""; 0]);
}

#[test]
fn filters_can_match_case_and_use_wildcards() {
    assert_eq!(
        filter(
            "RED",
            FilterOptions {
                match_case: true,
                regex: true
            }
        ),
        [""; 0]
    );
    let wildcard = FilterOptions {
        match_case: false,
        regex: false,
    };
    assert_eq!(filter("*an*", wildcard), ["banana"]);
    assert_eq!(filter("an", wildcard), [""; 0]);
    assert_eq!(filter("?pple", wildcard), ["apple"]);
}

#[test]
fn highlights_do_not_overlap() {
    let headers = ["Name".to_owned()];
    let filter = MultiColumnFilter::parse("ana nan name: b", &headers, REGEX);
    assert_eq!(filter.highlights(0, "banana"), [(0, 4)]);
    assert_eq!(filter.highlights(1, "xb ana"), [(3, 6)]);
    assert_eq!(filter.tags(), ["name:"]);
}

#[test]
fn search_scores_prefer_the_closest_text() {
    assert_eq!(search::score("Theme", "theme"), 1.0);
    assert_eq!(search::score("Themes are", "them"), 0.4);
    assert_eq!(search::score("Font", "theme"), 0.0);
    assert_eq!(
        search::score_all(&["Font", "Font size"], &["font", "size"]),
        1.0 + 4.0 / 9.0
    );
    assert!(search::matches_any_word(
        "Balloon placement",
        &["xyz", "PLACE"]
    ));
}

#[test]
fn the_current_page_stays_while_it_matches() {
    assert_eq!(search::best_page(&[0.2, 0.9], Some(0)), Some(0));
    assert_eq!(search::best_page(&[0.0, 0.9, 0.9], Some(0)), Some(1));
    assert_eq!(search::best_page(&[], None), None);
}

#[test]
fn the_search_history_is_short_and_unique() {
    let mut settings = MemorySettings::default();
    for pattern in ["1", "2", "3", "4", "5", "6", "3", " "] {
        search::commit_to_history(&mut settings, pattern);
    }
    assert_eq!(search::history(&settings), ["3", "6", "5", "4", "2"]);
}

fn page(levels: &[&str]) -> PageInfo {
    let group = levels[1..]
        .iter()
        .fold(HierarchicalId::new(levels[0]), |id, level| id.level(*level));
    PageInfo {
        group,
        titles: levels.iter().map(|level| level.to_uppercase()).collect(),
    }
}

#[test]
fn pages_form_a_tree() {
    let tree = group_tree(&[
        page(&["a", "x"]),
        page(&["b"]),
        page(&["a", "y", "z"]),
        page(&["a"]),
    ]);
    assert_eq!(pages_in_order(&tree), [3, 0, 2, 1]);
    assert_eq!(tree[0].children[1].page, None);
    let id = HierarchicalId::from(["a", "y", "z"]);
    assert_eq!(title_path(&tree, &id), ["A", "Y", "Z"]);
    assert!(title_path(&tree, &"c".into()).is_empty());

    let found = filter_tree(&tree, "z nothing", &|_| false);
    assert_eq!(found.len(), 1);
    assert_eq!(pages_in_order(&found), [3, 2]);
    assert_eq!(
        pages_in_order(&filter_tree(&tree, "qq", &|page| page == 1)),
        [1]
    );
}

#[test]
fn a_group_has_one_page() {
    let mut registry = SettingsPageRegistry::default();
    assert!(registry.add("a".into(), 1).is_ok());
    assert_eq!(
        registry.add("a".into(), 2),
        Err(DuplicatePageError("a".into()))
    );
    assert_eq!(registry.pages().collect::<Vec<_>>(), [&1]);
}

fn blue() -> Theme {
    let palette = Palette {
        window: Color(220, 235, 255),
        ..Palette::light()
    };
    Theme {
        name: "Blue".into(),
        palette: Some(palette),
        icon_theme: Some("blue-icons".into()),
    }
}

#[test]
fn the_system_theme_follows_the_operating_system() {
    let mut manager = AppearanceManager::new(&MemorySettings::default(), ColorScheme::Light);
    assert_eq!(manager.current().theme, SYSTEM_THEME);
    assert_eq!(manager.color_scheme(), ColorScheme::Light);
    assert_eq!(manager.icon_themes(), [DARK_ICONS]);
    manager.set_os_scheme(ColorScheme::Dark);
    assert_eq!(manager.palette(), Palette::dark());
    assert_eq!(manager.icon_themes(), [LIGHT_ICONS]);
}

#[test]
fn a_stored_theme_is_adopted_once_it_is_registered() {
    let mut settings = MemorySettings::default();
    let mut manager = AppearanceManager::new(&settings, ColorScheme::Dark);
    assert_eq!(manager.register_theme(blue()), Ok(()));
    assert_eq!(
        manager.register_theme(blue()),
        Err(ThemeError::Duplicate("Blue".into()))
    );
    let choice = Appearance {
        theme: "Blue".into(),
        font_family: "Serif".into(),
        font_size: 99,
    };
    manager.apply(choice, &mut settings).unwrap();
    assert_eq!(manager.current().font_size, MAX_FONT_SIZE);
    assert_eq!(manager.icon_themes(), ["blue-icons", DARK_ICONS]);

    let mut restarted = AppearanceManager::new(&settings, ColorScheme::Dark);
    assert_eq!(restarted.current().theme, SYSTEM_THEME);
    restarted.register_theme(blue()).unwrap();
    assert_eq!(restarted.current(), manager.current());

    let unknown = Appearance {
        theme: "Nope".into(),
        ..manager.current().clone()
    };
    assert_eq!(
        manager.apply(unknown, &mut settings),
        Err(ThemeError::Unknown("Nope".into()))
    );
}

fn record(sequence: u64) -> LogRecord {
    LogRecord {
        sequence,
        level: LogLevel::Warn,
        timestamp: DateTime::default(),
        logger: "demo".into(),
        message: "hello".into(),
    }
}

#[test]
fn the_log_buffer_drops_the_oldest_and_ignores_repeats() {
    let mut buffer = LogBuffer::default();
    let capacity = LogBuffer::CAPACITY as u64;
    for sequence in 0..=capacity {
        assert!(buffer.push(record(sequence)));
    }
    assert!(!buffer.push(record(capacity)));
    assert_eq!(buffer.records().len(), LogBuffer::CAPACITY);
    assert_eq!(buffer.records().next().unwrap().sequence, 1);
}

#[test]
fn log_lines_are_aligned() {
    let line = record(1).to_line();
    assert!(
        line.ends_with(" -  warning -                 demo - hello"),
        "{line}"
    );
}

#[test]
fn bug_reports_carry_the_diagnostics() {
    let info = AideInformation {
        version: "1.2".into(),
        ..Default::default()
    };
    let mut system = SystemInformation {
        cores: 8,
        memory_mb: Some(2048),
        ..Default::default()
    };
    let text = diagnostic_text(&info, &system);
    assert!(text.starts_with("aIDE 1.2\n") && text.contains("Memory: 2048 MB\nCores: 8\n"));
    assert!(!text.contains("Desktop environment"));
    system.desktop = Some("GNOME".into());
    assert!(diagnostic_text(&info, &system).ends_with("Desktop environment: GNOME"));

    let url = url::Url::parse(&report_bug_url(&info, &system)).unwrap();
    let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    assert_eq!(url.path(), "/mrpilot2/aide/issues/new");
    assert_eq!(query["version"], "1.2");
    assert!(query["logs"].starts_with("Paste your log here") && query["logs"].contains("aIDE 1.2"));
}

#[test]
fn desktop_entries_have_localized_names() {
    let entry = "[Other]\nName=No\n[Desktop Entry]\n# Name=No\nName=Files\nName[de]=Dateien\n\
                 Name[pt_BR]=Arquivos\n[Action]\nName=New Window\n";
    let name = |locale| resolve_name(entry, locale).unwrap();
    assert_eq!(name("de_AT"), "Dateien");
    assert_eq!(name("pt_BR"), "Arquivos");
    assert_eq!(name("pt_PT"), "Files");
    assert_eq!(resolve_name("[Desktop Entry]\nExec=x", "de"), None);
}

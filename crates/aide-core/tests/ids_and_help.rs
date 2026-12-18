use aide_core::{
    ApplicationConfig, Feature, HelpTopicId, HierarchicalId,
    help::HelpResolver,
    i18n,
    settings::{MemorySettings, Settings},
};

fn topic(id: &str) -> HelpTopicId {
    HelpTopicId::new(id)
}

fn with_base(base: &str) -> ApplicationConfig {
    ApplicationConfig::new("Test", "1.0").with_help_base_url(base)
}

fn url(config: &ApplicationConfig, id: &str) -> Option<String> {
    HelpResolver::topic_url(config, &topic(id)).map(Into::into)
}

#[test]
fn ids_join_their_levels() {
    let id = HierarchicalId::new("Main Menu").level("File").level("Quit");
    assert_eq!(id.name(), "Main Menu/File/Quit");
    assert_eq!(id, HierarchicalId::from(["Main Menu", "File", "Quit"]));
    assert_eq!(id.prefix(2).name(), "Main Menu/File");
    assert_eq!(id.prefix(9), id);
    assert!(HierarchicalId::new("A") < HierarchicalId::new("B"));
}

#[test]
fn typed_settings_ignore_values_of_another_type() {
    let mut store = MemorySettings::default();
    let key = HierarchicalId::from(["Group", "Value"]);
    let settings: &mut dyn Settings = &mut store;
    settings.set(&key, &7);
    assert_eq!(settings.get::<i32>(&key), Some(7));
    assert_eq!(settings.get::<String>(&key), None);
    settings.remove(&key);
    assert_eq!(settings.get::<i32>(&key), None);
}

#[test]
fn features_have_defaults() {
    let config = ApplicationConfig::new("Test", "1.0");
    assert!(config.is_enabled(Feature::ViewFullscreenAction));
    assert!(config.is_enabled(Feature::Help));
    assert!(!config.is_enabled(Feature::ToolWindows));
    assert!(!config.is_enabled(Feature::ReportBugAction));
    assert!(!config.is_enabled(Feature::ShowLogInFileManagerAction));
    assert!(
        config
            .enable(Feature::ToolWindows, true)
            .is_enabled(Feature::ToolWindows)
    );
}

#[test]
fn invalid_topics_become_empty() {
    for id in ["/keymap", "a/../b", "..", "a?b", "a#b"] {
        assert!(topic(id).is_empty(), "{id}");
    }
    assert_eq!(topic("settings/keymap").as_str(), "settings/keymap");
    assert_eq!(topic("a..b").as_str(), "a..b");
}

#[test]
fn topics_resolve_below_the_base_url() {
    for base in ["https://x/help", "https://x/help/"] {
        assert_eq!(
            url(&with_base(base), "keymap").as_deref(),
            Some("https://x/help/keymap/")
        );
    }
    let config = with_base("https://x/help");
    assert_eq!(
        url(&config, "settings/keymap").as_deref(),
        Some("https://x/help/settings/keymap/")
    );
    assert_eq!(url(&config, ""), None);
}

#[test]
fn help_needs_the_feature_and_a_usable_base_url() {
    assert!(!HelpResolver::is_active(&ApplicationConfig::new(
        "Test", "1.0"
    )));
    assert!(!HelpResolver::is_active(&with_base("not a url")));
    let off = with_base("https://x/help").enable(Feature::Help, false);
    assert!(!HelpResolver::is_active(&off));
    assert_eq!(url(&off, "keymap"), None);
    assert!(HelpResolver::is_active(&with_base("https://x")));
}

#[test]
fn remaps_go_one_step_and_the_last_one_wins() {
    let config = with_base("https://x")
        .remap_help_topic(topic("a"), topic("z"))
        .remap_help_topic(topic("a"), topic("b"))
        .remap_help_topic(topic("b"), topic("c"))
        .remap_help_topic(topic("d"), topic(""));
    assert_eq!(url(&config, "a").as_deref(), Some("https://x/b/"));
    assert_eq!(url(&config, "d").as_deref(), Some("https://x/d/"));
}

#[test]
fn disabling_applies_to_the_declared_id() {
    let config = with_base("https://x")
        .remap_help_topic(topic("a"), topic("b"))
        .disable_help_topic(topic("b"));
    assert_eq!(url(&config, "a").as_deref(), Some("https://x/b/"));
    assert_eq!(url(&config, "b"), None);
    assert_eq!(url(&config.disable_help_topic(topic("a")), "a"), None);
}

#[test]
fn context_help_falls_back_to_the_contents() {
    let config = with_base("https://x/help").disable_help_topic(topic("off"));
    let mut resolver = HelpResolver::default();
    let mut context = |id| {
        resolver
            .context_url(&config, &topic(id), &[])
            .map(String::from)
    };
    assert_eq!(context("keymap").as_deref(), Some("https://x/help/keymap/"));
    assert_eq!(context("off").as_deref(), Some("https://x/help/"));
    assert_eq!(context("").as_deref(), Some("https://x/help/"));
}

#[test]
fn reachable_topics_are_resolved_sorted_and_unique() {
    let config = with_base("https://x")
        .remap_help_topic(topic("z"), topic("a"))
        .disable_help_topic(topic("off"));
    let declared = ["z", "m", "off", "a", ""].map(topic);
    assert_eq!(
        HelpResolver::reachable(&config, &declared),
        ["a", "m"].map(topic)
    );
}

#[test]
fn translations_fall_back_to_the_source_text() {
    i18n::set_locale("de_DE.UTF-8");
    assert_eq!(i18n::language(), "de");
    assert_eq!(i18n::tr("NotificationGroupTableModel", "None"), "Keine");
    assert_eq!(i18n::tr("No such context", "Text"), "Text");
    i18n::add_catalogs(&[
        ("fr", r#"{"Demo": {"Text": "Texte"}}"#),
        ("de", r#"{"Demo": {"Text": "Inhalt"}}"#),
    ]);
    assert_eq!(i18n::tr("Demo", "Text"), "Inhalt");
    i18n::set_locale("en-US");
    assert_eq!(i18n::tr("Demo", "Text"), "Text");
}

#[test]
fn every_shipped_catalog_is_readable() {
    for language in i18n::available_languages()
        .into_iter()
        .filter(|name| *name != "en")
    {
        i18n::set_locale(language);
        assert_ne!(i18n::tr("AideSettingsDialog", "Settings"), "", "{language}");
        assert_ne!(
            i18n::tr("NotificationGroupTableModel", "None"),
            "None",
            "{language} has no translations"
        );
    }
}

#[test]
fn arguments_are_replaced_in_one_pass() {
    assert_eq!(i18n::args("%2 of %1, 100%", &["%2", "b"]), "b of %2, 100%");
    assert_eq!(i18n::args("%3", &["a"]), "%3");
}

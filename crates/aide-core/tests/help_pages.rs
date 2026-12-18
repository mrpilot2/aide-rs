//! Every Help Topic has a page, so that help never opens "not found".

use std::{fs, path::PathBuf};

use aide_core::constants::{
    HELP_TOPIC_APPEARANCE, HELP_TOPIC_KEYMAP, HELP_TOPIC_LOG_TOOL_WINDOW, HELP_TOPIC_NOTIFICATIONS,
    HELP_TOPIC_NOTIFICATIONS_TOOL_WINDOW,
};

const BUILT_IN: [&str; 5] = [
    HELP_TOPIC_APPEARANCE,
    HELP_TOPIC_KEYMAP,
    HELP_TOPIC_LOG_TOOL_WINDOW,
    HELP_TOPIC_NOTIFICATIONS,
    HELP_TOPIC_NOTIFICATIONS_TOOL_WINDOW,
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn built_in_topics_have_pages_the_demo_includes() {
    for topic in BUILT_IN {
        let page = root().join(format!("help/{topic}.md"));
        assert!(page.is_file(), "{topic} has no page");
        let included = fs::read_to_string(root().join(format!("demo/help/docs/{topic}.md")));
        assert!(
            included
                .unwrap_or_default()
                .contains(&format!("\"{topic}.md\"")),
            "{topic}"
        );
    }
}

#[test]
fn topics_of_the_demo_have_pages() {
    let sources = ["main.rs", "settings_page.rs"]
        .map(|name| fs::read_to_string(root().join("demo/src").join(name)).unwrap())
        .concat();
    for topic in ["demo-project", "demo-settings", "demo-workspace"] {
        assert!(
            sources.contains(&format!("\"{topic}\"")),
            "{topic} is not used any more"
        );
        assert!(
            root().join(format!("demo/help/docs/{topic}.md")).is_file(),
            "{topic}"
        );
    }
}

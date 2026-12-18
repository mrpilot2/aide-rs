use std::process::Command;

const COMMANDS: &[&str] = &[
    "bootstrap",
    "ready",
    "save_settings",
    "write_log",
    "open_url",
    "show_log_in_file_manager",
    "set_fullscreen",
    "set_title",
    "acknowledge_close",
    "close_window",
];

fn output_of(program: &str, arguments: &[&str]) -> String {
    Command::new(program)
        .args(arguments)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map_or_else(|| "unknown".into(), |text| text.trim().to_owned())
}

fn main() {
    tauri_plugin::Builder::new(COMMANDS).build();

    let variable = |name| std::env::var(name).unwrap_or_else(|_| "unknown".into());
    // Set for reproducible builds, see reproducible-builds.org.
    println!("cargo::rerun-if-env-changed=SOURCE_DATE_EPOCH");
    let date = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|seconds| chrono::DateTime::from_timestamp(seconds.parse().ok()?, 0))
        .unwrap_or_else(chrono::Utc::now);
    for (name, value) in [
        ("AIDE_BUILD_DATE", date.format("%Y-%m-%d").to_string()),
        (
            "AIDE_GIT_HASH",
            output_of("git", &["rev-parse", "--short", "HEAD"]),
        ),
        (
            "AIDE_COMPILER",
            output_of(&variable("RUSTC"), &["--version"]),
        ),
        ("AIDE_BUILD_TYPE", variable("PROFILE")),
        ("AIDE_TARGET", variable("TARGET")),
    ] {
        println!("cargo::rustc-env={name}={value}");
    }
}

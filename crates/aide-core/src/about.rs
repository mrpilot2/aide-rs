//! Version and system information, for the About dialog and bug reports.

use serde::{Deserialize, Serialize};
use url::Url;

use crate::constants::GITHUB_REPO_URL;

const LOGS_PLACEHOLDER: &str = "Paste your log here\n\n---\n\n";

/// How aIDE was built.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AideInformation {
    pub version: String,
    pub git_hash: String,
    pub build_date: String,
    pub compiler: String,
    pub build_type: String,
    pub target: String,
    pub third_party_licenses: String,
}

impl AideInformation {
    pub fn whats_new_url(&self) -> String {
        format!("{GITHUB_REPO_URL}/releases")
    }
}

/// What aIDE runs on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SystemInformation {
    pub locale: String,
    pub tauri_version: String,
    pub webview_version: String,
    pub os: String,
    pub kernel: String,
    pub memory_mb: Option<u64>,
    pub cores: usize,
    /// Linux only.
    pub desktop: Option<String>,
}

/// The text the About dialog copies and bug reports contain.
pub fn diagnostic_text(info: &AideInformation, system: &SystemInformation) -> String {
    let memory = system
        .memory_mb
        .map_or_else(|| "Undefined".to_owned(), |mb| mb.to_string());
    let mut text = format!(
        "aIDE {}\n{} built on {}\n\nCompiler: {}\nBuild Type: {}\nTarget: {}\n\nTauri Version: {}\n\
         WebView Version: {}\nOS: {}\nKernel: {}\nMemory: {memory} MB\nCores: {}\n",
        info.version,
        info.git_hash,
        info.build_date,
        info.compiler,
        info.build_type,
        info.target,
        system.tauri_version,
        system.webview_version,
        system.os,
        system.kernel,
        system.cores,
    );
    if let Some(desktop) = &system.desktop {
        text.push_str(&format!("Desktop environment: {desktop}"));
    }
    text
}

/// The page for a new aIDE issue, filled in with the diagnostic text.
pub fn report_bug_url(info: &AideInformation, system: &SystemInformation) -> String {
    let logs = format!("{LOGS_PLACEHOLDER}{}", diagnostic_text(info, system));
    let query = [
        ("template", "bug.yml"),
        ("version", &info.version),
        ("logs", &logs),
    ];
    Url::parse_with_params(&format!("{GITHUB_REPO_URL}/issues/new"), query)
        .map_or_else(|_| GITHUB_REPO_URL.to_owned(), Into::into)
}

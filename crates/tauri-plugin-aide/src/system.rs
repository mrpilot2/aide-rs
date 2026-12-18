//! What the application was built with and runs on.

use aide_core::about::{AideInformation, SystemInformation};
use sysinfo::{MemoryRefreshKind, RefreshKind, System};

const BYTES_PER_MB: u64 = 1024 * 1024;

pub fn aide_information() -> AideInformation {
    AideInformation {
        version: env!("CARGO_PKG_VERSION").into(),
        git_hash: env!("AIDE_GIT_HASH").into(),
        build_date: env!("AIDE_BUILD_DATE").into(),
        compiler: env!("AIDE_COMPILER").into(),
        build_type: env!("AIDE_BUILD_TYPE").into(),
        target: env!("AIDE_TARGET").into(),
        third_party_licenses: include_str!("../third-party-licenses.txt").into(),
    }
}

pub fn system_information() -> SystemInformation {
    let memory = RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram());
    let total = System::new_with_specifics(memory).total_memory();
    let unknown = || "unknown".to_owned();
    SystemInformation {
        locale: sys_locale::get_locale().unwrap_or_else(|| "en".into()),
        tauri_version: tauri::VERSION.into(),
        webview_version: tauri::webview_version().unwrap_or_else(|_| unknown()),
        os: System::long_os_version().unwrap_or_else(unknown),
        kernel: System::kernel_version().unwrap_or_else(unknown),
        memory_mb: (total > 0).then_some(total / BYTES_PER_MB),
        cores: std::thread::available_parallelism().map_or(1, Into::into),
        desktop: if cfg!(target_os = "linux") {
            std::env::var("XDG_CURRENT_DESKTOP")
                .ok()
                .filter(|desktop| !desktop.is_empty())
        } else {
            None
        },
    }
}

/// The name of the file manager, for menu entries.
pub fn file_manager_name(locale: &str) -> String {
    if cfg!(target_os = "windows") {
        "File Explorer".into()
    } else if cfg!(target_os = "macos") {
        "Finder".into()
    } else {
        default_file_manager(locale).unwrap_or_else(|| "File Manager".into())
    }
}

fn default_file_manager(locale: &str) -> Option<String> {
    let output = std::process::Command::new("xdg-mime")
        .args(["query", "default", "inode/directory"])
        .output()
        .ok()?;
    let entry = String::from_utf8(output.stdout).ok()?;
    let entry = entry.trim();
    if entry.is_empty() || entry.contains('/') {
        return None;
    }
    let directories = std::env::var("XDG_DATA_DIRS").unwrap_or_default();
    let home = std::env::var("XDG_DATA_HOME").ok().or_else(|| {
        std::env::var("HOME")
            .ok()
            .map(|home| format!("{home}/.local/share"))
    });
    home.iter()
        .map(String::as_str)
        .chain(
            directories
                .split(':')
                .filter(|directory| !directory.is_empty()),
        )
        .chain(["/usr/local/share", "/usr/share"])
        .find_map(|directory| {
            let path = std::path::Path::new(directory)
                .join("applications")
                .join(entry);
            std::fs::read_to_string(path).ok()
        })
        .and_then(|content| {
            aide_core::desktop_entry::resolve_name(&content, &locale.replace('-', "_"))
        })
}

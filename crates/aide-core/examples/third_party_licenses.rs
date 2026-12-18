//! Writes the licenses of everything aIDE is built from, for its About dialog:
//!
//! ```sh
//! cargo run -p aide-core --example third_party_licenses > crates/tauri-plugin-aide/third-party-licenses.txt
//! ```

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    error::Error,
    fs,
    path::Path,
    process::Command,
};

use serde_json::Value;

const ROOTS: [&str; 2] = ["aide-ui", "tauri-plugin-aide"];

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

/// The packages the roots need to run, as opposed to build or test.
fn used<'a>(metadata: &'a Value, packages: &HashMap<&'a str, &'a Value>) -> BTreeSet<&'a str> {
    let nodes: HashMap<_, _> = list(&metadata["resolve"], "nodes")
        .iter()
        .map(|node| (text(node, "id"), node))
        .collect();
    let mut open: Vec<_> = nodes
        .keys()
        .copied()
        .filter(|id| ROOTS.contains(&text(packages[id], "name")))
        .collect();
    let mut found = BTreeSet::new();
    while let Some(id) = open.pop() {
        if found.insert(id) {
            let normal = |dependency: &&Value| {
                list(dependency, "dep_kinds")
                    .iter()
                    .any(|kind| kind["kind"].is_null())
            };
            open.extend(
                list(nodes[id], "deps")
                    .iter()
                    .filter(normal)
                    .map(|dep| text(dep, "pkg")),
            );
        }
    }
    found
}

fn license_texts(package: &Value) -> Vec<String> {
    let Some(directory) = Path::new(text(package, "manifest_path")).parent() else {
        return Vec::new();
    };
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    files.sort();
    files
        .iter()
        .filter(|path| {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_uppercase();
            ["LICENSE", "LICENCE", "COPYING", "NOTICE"]
                .iter()
                .any(|start| name.starts_with(start))
        })
        .filter_map(|path| fs::read_to_string(path).ok())
        .map(|text| text.replace("\r\n", "\n").trim().to_owned())
        .collect()
}

fn main() -> Result<(), Box<dyn Error>> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version=1", "--locked"])
        .output()?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into());
    }
    let metadata: Value = serde_json::from_slice(&output.stdout)?;
    let packages: HashMap<_, _> = list(&metadata, "packages")
        .iter()
        .map(|package| (text(package, "id"), package))
        .collect();

    let mut overview = BTreeSet::new();
    let mut texts: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for id in used(&metadata, &packages) {
        let package = packages[id];
        if package["source"].is_null() {
            continue;
        }
        let name = format!("{} {}", text(package, "name"), text(package, "version"));
        let license = package["license"].as_str().unwrap_or("see below");
        overview.insert(format!(
            "{name}: {license} ({})",
            text(package, "repository")
        ));
        for text in license_texts(package) {
            texts.entry(text).or_default().insert(name.clone());
        }
    }
    println!("aIDE uses the following third-party packages:\n");
    for line in overview {
        println!("{line}");
    }
    for (text, users) in texts {
        let users = users.into_iter().collect::<Vec<_>>().join(", ");
        println!("\n{}\n{users}\n\n{text}", "=".repeat(72));
    }
    Ok(())
}

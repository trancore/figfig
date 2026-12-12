use crate::generators::package_manifest;
use globset::{GlobBuilder, GlobSetBuilder};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet, VecDeque},
    path::{Path, PathBuf},
};
use walkdir::WalkDir;

const MAX_WORKSPACE_ENTRIES: usize = 5_000;

pub(super) fn yarn_project_root(cwd: &Path) -> Option<&Path> {
    let mut outermost_package = None;
    for directory in cwd.ancestors() {
        if directory.join("yarn.lock").is_file() {
            return Some(directory);
        }
        if directory.join("package.json").is_file() {
            outermost_package = Some(directory);
        }
    }
    outermost_package
}

pub(super) fn yarn_current_package(cwd: &Path) -> Option<&Path> {
    for directory in cwd.ancestors() {
        if directory.join("package.json").is_file() {
            return Some(directory);
        }
        if directory.join("yarn.lock").is_file() {
            break;
        }
    }
    None
}

pub(super) fn yarn_workspaces(cwd: &Path) -> BTreeMap<String, PathBuf> {
    let Some(root) = yarn_project_root(cwd) else {
        return BTreeMap::new();
    };
    let mut pending = VecDeque::from([root.to_owned()]);
    let mut seen = HashSet::from([root.to_owned()]);
    let mut by_name = BTreeMap::new();
    let mut remaining = MAX_WORKSPACE_ENTRIES;
    while let Some(directory) = pending.pop_front() {
        let Some(manifest) = package_manifest(&directory) else {
            continue;
        };
        if let Some(name) = manifest.get("name").and_then(Value::as_str) {
            if !name.is_empty() && !name.chars().any(char::is_control) {
                by_name
                    .entry(name.to_owned())
                    .and_modify(|path| *path = None)
                    .or_insert_with(|| Some(directory.clone()));
            }
        }
        for child in workspace_directories(&directory, &manifest, &mut remaining) {
            if seen.insert(child.clone()) {
                pending.push_back(child);
            }
        }
    }
    by_name
        .into_iter()
        .filter_map(|(name, directory)| Some((name, directory?)))
        .collect()
}

fn workspace_directories(base: &Path, manifest: &Value, remaining: &mut usize) -> Vec<PathBuf> {
    let Some(definitions) = manifest.get("workspaces").and_then(|value| {
        value
            .as_array()
            .or_else(|| value.get("packages").and_then(Value::as_array))
    }) else {
        return Vec::new();
    };
    if *remaining == 0 {
        return Vec::new();
    }

    let mut include = GlobSetBuilder::new();
    let mut exclude = GlobSetBuilder::new();
    let mut prefixes = Vec::new();
    let mut max_depth = 0;
    for pattern in definitions.iter().filter_map(Value::as_str) {
        let (negative, pattern) = pattern
            .strip_prefix('!')
            .map_or((false, pattern), |pattern| (true, pattern));
        let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
        if pattern.is_empty()
            || Path::new(pattern).is_absolute()
            || pattern.split('/').any(|part| part == "..")
        {
            continue;
        }
        let Ok(glob) = GlobBuilder::new(pattern).literal_separator(true).build() else {
            continue;
        };
        if negative {
            exclude.add(glob);
        } else {
            include.add(glob);
            prefixes.push(
                pattern
                    .split('/')
                    .take_while(|part| !part.contains(['*', '?', '[', '{', '\\']))
                    .collect::<PathBuf>(),
            );
            let depth = if pattern.contains("**") {
                usize::MAX
            } else {
                pattern.split('/').count()
            };
            max_depth = max_depth.max(depth);
        }
    }
    if prefixes.is_empty() {
        return Vec::new();
    }
    let (Ok(include), Ok(exclude)) = (include.build(), exclude.build()) else {
        return Vec::new();
    };

    let mut children = Vec::new();
    let mut entries = WalkDir::new(base)
        .min_depth(1)
        .max_depth(max_depth)
        .follow_links(false)
        .into_iter();
    while *remaining > 0 {
        let Some(entry) = entries.next() else { break };
        *remaining -= 1;
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_dir() {
            continue;
        }
        let Ok(relative) = entry.path().strip_prefix(base) else {
            continue;
        };
        if matches!(
            entry.file_name().to_str(),
            Some("node_modules" | ".git" | ".yarn")
        ) || !prefixes
            .iter()
            .any(|prefix| relative.starts_with(prefix) || prefix.starts_with(relative))
        {
            entries.skip_current_dir();
            continue;
        }
        if include.is_match(relative)
            && !exclude.is_match(relative)
            && entry
                .path()
                .join("package.json")
                .symlink_metadata()
                .is_ok_and(|metadata| metadata.is_file())
        {
            children.push(entry.into_path());
        }
    }
    children
}

use crate::{engine::candidate, Candidate};
use std::{
    fs,
    io::Read,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

pub(super) fn package_manifest(cwd: &Path) -> Option<serde_json::Value> {
    const MAX_BYTES: u64 = 1024 * 1024;
    let path = cwd.join("package.json");
    let metadata = fs::metadata(&path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return None;
    }
    let file = fs::File::open(path).ok()?;
    let mut contents = String::new();
    file.take(MAX_BYTES + 1)
        .read_to_string(&mut contents)
        .ok()?;
    if contents.len() as u64 > MAX_BYTES {
        return None;
    }
    serde_json::from_str(&contents).ok()
}

pub(super) fn package_scripts(cwd: &Path) -> Vec<Candidate> {
    // Do not run package manager commands or lifecycle scripts for completion.
    let Some(value) = package_manifest(cwd) else {
        return Vec::new();
    };
    value
        .get("scripts")
        .and_then(|v| v.as_object())
        .map(|scripts| {
            scripts
                .iter()
                .filter(|(name, _)| !name.chars().any(char::is_control))
                .map(|(name, body)| {
                    candidate(name, body.as_str().unwrap_or("Package script"), "script")
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(super) fn git_branches(cwd: &Path) -> Vec<String> {
    let Ok(mut child) = Command::new("/usr/bin/git")
        .args([
            "--no-optional-locks",
            "for-each-ref",
            "--count=200",
            "--format=%(refname:short)",
            "refs/heads/",
        ])
        .current_dir(cwd)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Vec::new();
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) | Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                return Vec::new();
            }
            Ok(None) if start.elapsed() > Duration::from_millis(150) => {
                let _ = child.kill();
                let _ = child.wait();
                return Vec::new();
            }
            _ => std::thread::sleep(Duration::from_millis(3)),
        }
    }
    let mut output = String::new();
    if let Some(pipe) = child.stdout.take() {
        let _ = pipe.take(64 * 1024).read_to_string(&mut output);
    }
    output
        .lines()
        .filter(|s| !s.chars().any(char::is_control))
        .map(str::to_owned)
        .collect()
}

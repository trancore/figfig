use figfig_core::{CompletionRequest, Engine};
use std::fs;

fn request(cwd: &std::path::Path, buffer: &str) -> CompletionRequest {
    CompletionRequest {
        session_id: "integration".into(),
        revision: 1,
        buffer: buffer.into(),
        cursor: buffer.chars().count(),
        cwd: cwd.to_string_lossy().into(),
        descend_directory: false,
        terminal_pid: 0,
        terminal_size: None,
    }
}

#[test]
fn filesystem_candidates_are_literal_and_directory_names_have_no_trailing_slash() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("日本 語.txt"), "").unwrap();
    fs::create_dir(dir.path().join("日本 folder")).unwrap();
    let response = Engine::new().complete(&request(dir.path(), "cat 日本"), 10);
    let file = response
        .candidates
        .iter()
        .find(|c| c.label == "日本 語.txt")
        .unwrap();
    assert_eq!(file.insert_text, "'日本 語.txt'");
    assert!(file.append_space);
    let cd = Engine::new().complete(&request(dir.path(), "cd 日本"), 10);
    assert_eq!(cd.candidates.len(), 1);
    assert_eq!(cd.candidates[0].label, "日本 folder");
    assert_eq!(cd.candidates[0].insert_text, "'日本 folder'");
    assert!(!cd.candidates[0].append_space);
}

#[test]
fn directory_followup_completes_children_without_a_typed_slash() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().join("日本 folder");
    fs::create_dir_all(parent.join("components")).unwrap();
    fs::write(parent.join("memo.txt"), "").unwrap();
    let engine = Engine::new();
    let mut cd = request(dir.path(), "cd '日本 folder' ; echo keep");
    cd.cursor = "cd '日本 folder'".chars().count();
    cd.descend_directory = true;
    let response = engine.complete(&cd, 10);
    assert_eq!(
        (response.replace_start, response.replace_end),
        (3, cd.cursor)
    );
    assert_eq!(response.candidates.len(), 1);
    let child = &response.candidates[0];
    assert_eq!(child.label, "日本 folder/components");
    assert_eq!(child.insert_text, "'日本 folder/components'");
    assert!(!child.append_space);

    let mut cat = request(dir.path(), "cat '日本 folder'");
    cat.descend_directory = true;
    let response = engine.complete(&cat, 10);
    let file = response
        .candidates
        .iter()
        .find(|candidate| candidate.label == "日本 folder/memo.txt")
        .unwrap();
    assert_eq!(file.insert_text, "'日本 folder/memo.txt'");
    assert!(file.append_space);

    let mut empty = request(dir.path(), "cd '日本 folder/components'");
    empty.descend_directory = true;
    assert!(engine.complete(&empty, 10).candidates.is_empty());
}

#[test]
fn package_scripts_are_read_without_running_them() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("package.json"),
        r#"{"scripts":{"dev":"touch SHOULD_NOT_EXIST","test:unit":"vitest"}}"#,
    )
    .unwrap();
    let response = Engine::new().complete(&request(dir.path(), "pnpm run te"), 10);
    assert_eq!(response.candidates[0].label, "test:unit");
    assert!(!dir.path().join("SHOULD_NOT_EXIST").exists());
}

#[test]
fn yarn_suggests_commands_options_and_local_scripts() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(
        dir.path().join("package.json"),
        r#"{"scripts":{"install":"custom install","dev":"touch SHOULD_NOT_EXIST","test:unit":"vitest"}}"#,
    )
    .unwrap();
    let engine = Engine::new();
    let complete = |buffer| {
        engine
            .complete(&request(dir.path(), buffer), 100)
            .candidates
    };

    assert!(complete("yar").iter().any(|c| c.label == "yarn"));
    let install = complete("yarn inst");
    assert_eq!(install.len(), 1);
    assert_eq!(install[0].label, "install");
    assert_eq!(install[0].kind, "subcommand");
    assert!(complete("yarn install --imm")
        .iter()
        .any(|c| c.label == "--immutable"));
    assert!(complete("yarn add react --d")
        .iter()
        .any(|c| c.label == "--dev"));
    assert!(complete("yarn dlx --package --q").is_empty());
    assert!(complete("yarn dlx --package=react --q")
        .iter()
        .any(|c| c.label == "--quiet"));

    for buffer in ["yarn run de", "yarn de"] {
        let scripts = complete(buffer);
        assert_eq!(scripts[0].label, "dev", "{buffer}");
        assert_eq!(scripts[0].kind, "script");
        assert_eq!(scripts[0].insert_text, "dev");
    }
    assert_eq!(
        complete("yarn run --require module te")[0].label,
        "test:unit"
    );
    assert_eq!(complete("yarn run inst")[0].kind, "script");
    assert!(complete("yarn run --binaries-only de").is_empty());
    assert!(complete("yarn run dev te").is_empty());
    assert!(complete("yarn dev te").is_empty());
    assert!(!dir.path().join("SHOULD_NOT_EXIST").exists());
}

#[test]
fn yarn_discovers_workspaces_and_completes_the_selected_packages_scripts() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    let outside = dir.path().join("outside");
    let write_manifest = |directory: &std::path::Path, contents| {
        fs::create_dir_all(directory).unwrap();
        fs::write(directory.join("package.json"), contents).unwrap();
    };
    write_manifest(
        &root,
        r#"{"name":"monorepo","workspaces":["packages/*","tools/{cli,lint}","!packages/excluded"],"scripts":{"build:root":"root"}}"#,
    );
    fs::write(root.join("yarn.lock"), "").unwrap();
    let ui = root.join("packages/ui");
    write_manifest(
        &ui,
        r#"{"name":"@scope/ui","workspaces":{"packages":["plugins/*"]},"scripts":{"build:ui":"touch SHOULD_NOT_EXIST"}}"#,
    );
    write_manifest(&ui.join("plugins/demo"), r#"{"name":"@scope/demo"}"#);
    write_manifest(
        &root.join("tools/cli"),
        r#"{"name":"@scope/cli","scripts":{"build:cli":"cli"}}"#,
    );
    write_manifest(
        &root.join("packages/excluded"),
        r#"{"name":"@scope/excluded"}"#,
    );
    write_manifest(
        &root.join("packages/node_modules"),
        r#"{"name":"@scope/installed"}"#,
    );
    write_manifest(&root.join("packages/invalid"), "{");
    write_manifest(&outside, r#"{"name":"@scope/outside"}"#);
    std::os::unix::fs::symlink(&outside, root.join("packages/link")).unwrap();
    let cwd = ui.join("src");
    fs::create_dir(&cwd).unwrap();

    let engine = Engine::new();
    let complete = |buffer| engine.complete(&request(&cwd, buffer), 100).candidates;
    let names = complete("yarn workspace @scope/");
    assert_eq!(
        names.iter().map(|c| c.label.as_str()).collect::<Vec<_>>(),
        ["@scope/cli", "@scope/demo", "@scope/ui"]
    );
    assert_eq!(names[2].insert_text, "@scope/ui");
    assert_eq!(complete("yarn workspace @scope/ui ru")[0].label, "run");
    assert_eq!(
        complete("yarn workspace @scope/ui run bu")[0].label,
        "build:ui"
    );
    assert_eq!(
        complete("yarn workspace @scope/cli run bu")[0].label,
        "build:cli"
    );
    assert_eq!(complete("yarn run bu")[0].label, "build:ui");
    assert_eq!(complete("yarn run -T bu")[0].label, "build:root");
    assert!(complete("yarn workspace @scope/ui bu").is_empty());
    assert!(complete("yarn workspace @scope/missing run bu").is_empty());
    assert_eq!(complete("yarn workspaces li")[0].label, "list");
    assert!(complete("yarn workspaces list --j")
        .iter()
        .any(|c| c.label == "--json"));
    assert!(complete("yarn workspaces focus --pr")
        .iter()
        .any(|c| c.label == "--production"));
    assert!(complete("yarn workspaces foreach --par")
        .iter()
        .any(|c| c.label == "--parallel"));
    assert!(complete("yarn workspaces foreach run --par").is_empty());
    assert!(!ui.join("SHOULD_NOT_EXIST").exists());

    fs::remove_file(root.join("yarn.lock")).unwrap();
    assert_eq!(complete("yarn workspace mono")[0].label, "monorepo");
    assert_eq!(
        complete("yarn workspace @scope/ui run bu")[0].label,
        "build:ui"
    );
}

#[test]
fn local_git_branches_are_suggested() {
    let dir = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        assert!(std::process::Command::new("/usr/bin/git")
            .args(args)
            .current_dir(dir.path())
            .status()
            .unwrap()
            .success());
    };
    git(&["init", "-q"]);
    git(&[
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.invalid",
        "-c",
        "commit.gpgsign=false",
        "commit",
        "--allow-empty",
        "-qm",
        "fixture",
    ]);
    git(&["branch", "feature/figfig"]);
    let response = Engine::new().complete(&request(dir.path(), "git switch fe"), 10);
    assert_eq!(response.candidates[0].label, "feature/figfig");
}

//! HOME と作業ディレクトリを子プロセスに閉じ込め、Personal の誤配置を検出する。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

fn cached_plugin(root: &Path) -> PathBuf {
    let cache = root.join("state/.plm/cache/plugins/github/example--demo");
    fs::create_dir_all(cache.join("skills/helper")).unwrap();
    fs::write(
        cache.join("plugin.json"),
        r#"{"name":"demo","version":"1.0.0"}"#,
    )
    .unwrap();
    fs::write(
        cache.join("skills/helper/SKILL.md"),
        "---\nname: helper\ndescription: test\n---\n# Skill\n",
    )
    .unwrap();
    fs::write(cache.join("data.txt"), "resource").unwrap();
    cache
}

fn install(root: &Path, scope: &str, targets: &[&str]) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_plm"));
    cmd.current_dir(root.join("project"))
        .env("PLM_HOME", root.join("state"))
        .env_remove("HOME")
        .env_remove("XDG_CONFIG_HOME")
        .args(["install", "example/demo", "--scope", scope]);
    for target in targets {
        cmd.args(["--target", target]);
    }
    cmd
}

fn run(cmd: &mut Command) {
    let output = cmd.output().unwrap();
    assert!(
        output.status.success(),
        "{cmd:?}\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn unavailable_personal_root_skips_placement_resources_and_project_cleanup() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    let cache = cached_plugin(root);
    let project = root.join("project");
    let legacy = project.join(".codex/skills/github/example--demo");
    fs::create_dir_all(&legacy).unwrap();
    fs::write(legacy.join("keep"), "original").unwrap();

    let targets = [
        "codex",
        "copilot",
        "cursor",
        "antigravity",
        "gemini",
        "opencode",
    ];
    for home in [
        None,
        Some(""),
        Some("   "),
        Some("."),
        Some("  tmp  "),
        Some("~"),
    ] {
        let mut cmd = install(root, "personal", &targets);
        if let Some(path) = home {
            cmd.env("HOME", path);
        }
        run(&mut cmd);

        let files: Vec<_> = walkdir::WalkDir::new(&project)
            .into_iter()
            .map(|entry| entry.unwrap().into_path())
            .filter(|path| path.is_file())
            .collect();
        assert_eq!(files, [legacy.join("keep")], "HOME = {home:?}");
        assert_eq!(fs::read_to_string(legacy.join("keep")).unwrap(), "original");
        assert!(!cache.join(".plm-meta.json").exists());
        assert!(!project.join("~").exists());
        assert!(!project.join("tmp").exists());
    }
}

#[test]
fn project_install_works_without_home() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    cached_plugin(root);
    fs::create_dir(root.join("project")).unwrap();
    run(&mut install(root, "project", &["codex"]));
    let base = root.join("project/.codex");
    assert!(base.join("skills/demo_helper/SKILL.md").is_file());
    assert!(base.join("plugins/demo/data.txt").is_file());
}

#[test]
fn absolute_xdg_root_still_works_without_home_for_opencode_only() {
    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    cached_plugin(root);
    fs::create_dir(root.join("project")).unwrap();
    let mut cmd = install(root, "personal", &["codex", "opencode"]);
    run(cmd.env("XDG_CONFIG_HOME", root.join("xdg")));
    let base = root.join("xdg/opencode");
    assert!(base.join("skills/helper/SKILL.md").is_file());
    assert!(base.join("plugins/demo/data.txt").is_file());
    assert!(fs::read_dir(root.join("project")).unwrap().next().is_none());
}

#[cfg(unix)]
#[test]
fn non_utf8_home_uses_only_the_original_absolute_path() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let tmp = TempDir::new().unwrap();
    let root = tmp.path();
    cached_plugin(root);
    fs::create_dir(root.join("project")).unwrap();
    let raw = OsStr::from_bytes(b"user-\xff");
    let mut cmd = install(root, "personal", &["codex"]);
    run(cmd.env("HOME", raw));
    let home = root.join(raw);
    run(cmd.env("HOME", &home));
    assert!(home.join(".codex/skills/demo_helper/SKILL.md").is_file());
    assert!(home.join(".codex/plugins/demo/data.txt").is_file());
    assert!(fs::read_dir(root.join("project")).unwrap().next().is_none());
}

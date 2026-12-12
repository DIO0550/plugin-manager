//! Personal の片側だけに配置先があるとき、空の同期元として扱わない。

use std::fs;
use std::process::Command;
use tempfile::TempDir;

#[test]
fn missing_home_skips_personal_sync_in_both_directions_and_keeps_project_sync() {
    let tmp = TempDir::new().unwrap();
    let project = tmp.path().join("project");
    let xdg = tmp.path().join("xdg");
    let personal_skill = xdg.join("opencode/skills/demo_keep");
    let project_skill = project.join(".codex/skills/demo_project");
    for path in [&personal_skill, &project_skill] {
        fs::create_dir_all(path).unwrap();
        fs::write(path.join("SKILL.md"), "original").unwrap();
    }

    let sync = |from: &str, to: &str, args: &[&str]| {
        let output = Command::new(env!("CARGO_BIN_EXE_plm"))
            .current_dir(&project)
            .env_remove("HOME")
            .env("XDG_CONFIG_HOME", &xdg)
            .env("PLM_HOME", tmp.path().join("state"))
            .args(["sync", "--from", from, "--to", to, "--type", "skill"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };

    sync("codex", "opencode", &[]);
    assert_eq!(
        fs::read_to_string(personal_skill.join("SKILL.md")).unwrap(),
        "original"
    );
    assert!(project
        .join(".opencode/skills/demo_project/SKILL.md")
        .is_file());

    sync("opencode", "codex", &["--scope", "personal"]);
    assert!(!project.join("~").exists());
}

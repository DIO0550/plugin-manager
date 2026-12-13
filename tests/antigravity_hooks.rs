//! Antigravity の変換で除外した matcher を配置時に通知する。

use serde_json::json;
use std::fs;
use std::process::Command;
use tempfile::TempDir;

#[test]
fn unsupported_matcher_is_reported_when_placing_antigravity_hooks() {
    for (command, scope, destination) in [
        ("install", "project", "project/.agents/hooks.json"),
        ("import", "personal", "home/.gemini/config/hooks.json"),
    ] {
        let temp = TempDir::new().unwrap();
        let root = temp.path();
        let cache = root.join("state/.plm/cache/plugins/github/example--demo");
        fs::create_dir_all(cache.join("hooks")).unwrap();
        fs::create_dir_all(root.join("home/.gemini/config")).unwrap();
        fs::create_dir_all(root.join("project/.agents")).unwrap();
        fs::write(
            cache.join("plugin.json"),
            r#"{"name":"demo","version":"1.0.0"}"#,
        )
        .unwrap();
        let input = json!({"hooks": {"PreToolUse": [{
            "matcher": "MultiEdit|Read",
            "hooks": [{"type": "command", "command": "./check.sh"}]
        }]}});
        fs::write(cache.join("hooks/hooks.json"), input.to_string()).unwrap();

        let output = Command::new(env!("CARGO_BIN_EXE_plm"))
            .env("HOME", root.join("home"))
            .env("PLM_HOME", root.join("state"))
            .current_dir(root.join("project"))
            .args([
                command,
                "example/demo",
                "--target",
                "antigravity",
                "--scope",
                scope,
            ])
            .output()
            .unwrap();

        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{command}\n{stdout}\n{stderr}");
        assert!(stdout.contains("demo_hooks"), "{command}\n{stdout}");
        assert!(stderr.contains("MultiEdit"), "{command}\n{stderr}");
        assert!(stderr.contains("PreToolUse"), "{command}\n{stderr}");
        let placed = fs::read(root.join(destination)).unwrap();
        let hooks: serde_json::Value = serde_json::from_slice(&placed).unwrap();
        assert_eq!(hooks["demo_hooks"]["PreToolUse"][0]["matcher"], "read_file");
    }
}

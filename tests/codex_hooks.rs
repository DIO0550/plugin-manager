//! キャッシュ済みの Hook を使い、利用者の設定と配置先を子プロセスに隔離する。

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use tempfile::TempDir;

const DISABLED: &str = "# keep this comment\n[features]\nhooks = false\n";

struct CliOutput {
    stdout: String,
    stderr: String,
}

impl CliOutput {
    fn assert_no_legacy_instructions(&self) {
        assert!(!self.stdout.contains("codex_hooks"), "{}", self.stdout);
        assert!(
            !self.stdout.contains("Skipped feature flag"),
            "{}",
            self.stdout
        );
    }

    fn assert_disabled_warning(&self, setting: &str) {
        assert_eq!(
            self.stderr.matches("Warning:").count(),
            1,
            "{}",
            self.stderr
        );
        assert!(self.stderr.contains(setting), "{}", self.stderr);
        assert!(self.stderr.contains("config.toml"), "{}", self.stderr);
        self.assert_no_legacy_instructions();
    }
}

struct Fixture {
    root: TempDir,
    personal: PathBuf,
    project: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = TempDir::new().unwrap();
        let cache = root
            .path()
            .join("state/.plm/cache/plugins/github/example--demo");
        fs::create_dir_all(cache.join("hooks")).unwrap();
        fs::write(
            cache.join("plugin.json"),
            r#"{"name":"demo","version":"1.0.0"}"#,
        )
        .unwrap();
        fs::write(
            cache.join("hooks/hooks.json"),
            r#"{"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"echo test"}]}]}}"#,
        ).unwrap();
        let personal = root.path().join("home/.codex");
        let project = root.path().join("project/.codex");
        fs::create_dir_all(&personal).unwrap();
        fs::create_dir_all(&project).unwrap();
        Self {
            root,
            personal,
            project,
        }
    }

    fn run(&self, args: &[&str]) -> CliOutput {
        let root = self.root.path();
        let output = Command::new(env!("CARGO_BIN_EXE_plm"))
            .env("HOME", root.join("home"))
            .env("PLM_HOME", root.join("state"))
            .env_remove("CODEX_HOME")
            .current_dir(root.join("project"))
            .args(args)
            .args(["--target", "codex"])
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(output.status.success(), "{args:?}\n{stdout}\n{stderr}");
        CliOutput { stdout, stderr }
    }
}

#[test]
fn install_project_hook_leaves_missing_config_absent() {
    let fixture = Fixture::new();
    fs::write(fixture.personal.join("config.toml"), DISABLED).unwrap();
    let config = fixture.project.join("config.toml");

    let output = fixture.run(&["install", "example/demo", "--scope", "project"]);

    assert!(
        fixture.project.join("hooks.json").is_file(),
        "{}",
        output.stdout
    );
    assert!(!config.exists());
    output.assert_no_legacy_instructions();
    assert!(output.stderr.is_empty(), "{}", output.stderr);
}

#[test]
fn import_personal_hook_preserves_explicit_disable() {
    let fixture = Fixture::new();
    let config = fixture.personal.join("config.toml");
    fs::write(&config, DISABLED).unwrap();

    let output = fixture.run(&["import", "example/demo", "--scope", "personal"]);

    assert!(
        fixture.personal.join("hooks.json").is_file(),
        "{}",
        output.stdout
    );
    assert_eq!(fs::read_to_string(config).unwrap(), DISABLED);
    output.assert_disabled_warning("hooks = false");
    assert!(!output.stderr.contains("codex_hooks = false"));
}

#[test]
fn install_repeated_target_warns_once_for_disabled_alias() {
    let fixture = Fixture::new();
    let config = fixture.project.join("config.toml");
    let before = "[features]\ncodex_hooks = false\n";
    fs::write(&config, before).unwrap();

    // run が加える --target codex と重ね、同じスコープを二度指定する。
    let output = fixture.run(&[
        "install",
        "example/demo",
        "--scope",
        "project",
        "--target",
        "codex",
    ]);

    assert!(
        fixture.project.join("hooks.json").is_file(),
        "{}",
        output.stdout
    );
    assert_eq!(fs::read_to_string(config).unwrap(), before);
    output.assert_disabled_warning("codex_hooks = false");
}

#[test]
fn legacy_option_skips_config_check_without_manual_enable_instructions() {
    for command in ["install", "import"] {
        let fixture = Fixture::new();
        let config = fixture.project.join("config.toml");
        fs::write(&config, DISABLED).unwrap();

        let output = fixture.run(&[
            command,
            "example/demo",
            "--scope",
            "project",
            "--no-enable-flag",
        ]);

        assert!(
            fixture.project.join("hooks.json").is_file(),
            "{}",
            output.stdout
        );
        assert_eq!(fs::read_to_string(config).unwrap(), DISABLED);
        output.assert_no_legacy_instructions();
        assert!(output.stderr.is_empty(), "{}", output.stderr);
    }
}

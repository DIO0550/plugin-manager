use super::FeatureFlagOutcome;
use std::fs;
use tempfile::TempDir;

fn check_unchanged(input: &str) -> Option<String> {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, input).unwrap();

    let outcome = FeatureFlagOutcome::check(path.clone());

    assert_eq!(fs::read(&path).unwrap(), input.as_bytes());
    let warning = outcome.warning();
    if let Some(message) = &warning {
        assert!(message.contains(&path.display().to_string()), "{message}");
    }
    warning
}

#[test]
fn absent_config_remains_absent_without_creating_parent() {
    let temp = TempDir::new().unwrap();
    let parent = temp.path().join("missing");
    let outcome = FeatureFlagOutcome::check(parent.join("config.toml"));

    assert!(outcome.warning().is_none());
    assert!(!parent.exists());
}

#[test]
fn unspecified_flag_preserves_other_settings_without_warning() {
    for input in [
        "",
        "# user comment\r\nmodel = 'gpt-5'\r\n",
        "[features]\nother = true\n",
        "[hooks]\nother = []\n",
        "[profiles.example.features]\nhooks = false\n",
    ] {
        assert_eq!(check_unchanged(input), None, "{input}");
    }
}

#[test]
fn enabled_hooks_need_no_warning_for_either_spelling() {
    for input in [
        "[features]\nhooks = true\n",
        "[features]\ncodex_hooks = true\n",
    ] {
        assert_eq!(check_unchanged(input), None, "{input}");
    }
}

#[test]
fn disabled_hooks_warn_for_table_inline_and_dotted_notation() {
    for input in [
        "# user comment\n[features]\nhooks = false\n",
        "features = { hooks = false }",
        "features.hooks = false",
    ] {
        let warning = check_unchanged(input).unwrap();
        assert!(warning.contains("[features] hooks = false"), "{warning}");
    }
}

#[test]
fn disabled_alias_names_the_existing_setting() {
    let warning = check_unchanged("[features]\ncodex_hooks = false\n").unwrap();
    assert!(warning.contains("[features] codex_hooks = false"));
}

#[test]
fn explicit_enable_overrides_disabled_alias_in_either_order() {
    for input in [
        "[features]\nhooks = true\ncodex_hooks = false",
        "[features]\ncodex_hooks = false\nhooks = true",
    ] {
        assert_eq!(check_unchanged(input), None, "{input}");
    }
}

#[test]
fn explicit_disable_overrides_enabled_alias_in_either_order() {
    for input in [
        "[features]\nhooks = false\ncodex_hooks = true",
        "[features]\ncodex_hooks = true\nhooks = false",
    ] {
        let warning = check_unchanged(input).unwrap();
        assert!(warning.contains("[features] hooks = false"), "{warning}");
    }
}

#[test]
fn invalid_toml_warns_without_exposing_the_source_line() {
    let warning = check_unchanged("token = 'private-value").unwrap();
    assert!(warning.contains("invalid TOML"));
    assert!(!warning.contains("private-value"));
}

#[test]
fn invalid_features_table_warns_without_exposing_its_value() {
    let warning = check_unchanged("features = 'private-value'").unwrap();
    assert!(warning.contains("[features] table"));
    assert!(!warning.contains("private-value"));
}

#[test]
fn invalid_hooks_type_does_not_fall_back_to_an_alias() {
    let warning =
        check_unchanged("[features]\nhooks = 'private-value'\ncodex_hooks = true").unwrap();
    assert!(warning.contains("boolean for [features] hooks"));
    assert!(!warning.contains("private-value"));
}

#[test]
fn invalid_alias_type_is_reported() {
    let warning = check_unchanged("features.codex_hooks = 0").unwrap();
    assert!(warning.contains("boolean for [features] codex_hooks"));
}

#[test]
fn unreadable_config_reports_the_path_without_claiming_hooks_are_disabled() {
    let temp = TempDir::new().unwrap();
    let path = temp.path().join("config.toml");
    fs::create_dir(&path).unwrap();
    let warning = FeatureFlagOutcome::check(path.clone()).warning().unwrap();

    assert!(warning.contains("Cannot read"));
    assert!(warning.contains(&path.display().to_string()));
    assert!(path.is_dir());
}

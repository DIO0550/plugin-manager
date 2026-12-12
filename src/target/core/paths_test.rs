use super::*;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// `XDG_CONFIG_HOME` を書き換えるテストを直列化する。
fn env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[test]
fn base_dir_personal_uses_home_personal_subdir() {
    // HOME の値そのものに依存させず、同じ home_dir() の結果で期待値を組み立てる。
    // これにより Personal 分岐が personal_subdir 側を選ぶことと、
    // project_subdir 側は一切使われないことを full-path で検証できる。
    let expected = home_dir().map(|home| home.join(".codex"));
    let dir = base_dir(
        Scope::Personal,
        Path::new("/proj"),
        ".codex",
        ".codex_project",
    );
    assert_eq!(dir, expected);
}

#[test]
fn base_dir_project_uses_project_root_with_project_subdir() {
    let dir = base_dir(Scope::Project, Path::new("/proj"), ".codex", ".github");
    assert_eq!(dir.as_deref(), Some(Path::new("/proj/.github")));
}

#[test]
fn xdg_config_child_falls_back_to_home_config() {
    let _lock = env_lock().lock().unwrap();
    let prev = std::env::var_os("XDG_CONFIG_HOME");
    std::env::remove_var("XDG_CONFIG_HOME");

    let home = Path::new("/home/u");
    assert_eq!(
        xdg_config_child(Some(home), "opencode").unwrap(),
        home.join(".config").join("opencode")
    );

    std::env::set_var("XDG_CONFIG_HOME", "/xdg/config");
    assert_eq!(
        xdg_config_child(Some(home), "opencode").unwrap(),
        Path::new("/xdg/config/opencode")
    );

    match prev {
        Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
        None => std::env::remove_var("XDG_CONFIG_HOME"),
    }
}

#[test]
fn xdg_config_child_ignores_relative_xdg_config_home() {
    let _lock = env_lock().lock().unwrap();
    let prev = std::env::var_os("XDG_CONFIG_HOME");
    let home = Path::new("/home/u");

    std::env::set_var("XDG_CONFIG_HOME", "tmp");
    assert_eq!(
        xdg_config_child(Some(home), "opencode").unwrap(),
        home.join(".config").join("opencode")
    );

    std::env::set_var("XDG_CONFIG_HOME", "  ./config  ");
    assert!(xdg_config_child(None, "opencode").is_none());
    assert_eq!(
        xdg_config_child(Some(home), "opencode").unwrap(),
        home.join(".config").join("opencode")
    );

    match prev {
        Some(v) => std::env::set_var("XDG_CONFIG_HOME", v),
        None => std::env::remove_var("XDG_CONFIG_HOME"),
    }
}

#[test]
fn home_dir_ignores_plm_home() {
    use std::sync::{Mutex, OnceLock};
    use tempfile::TempDir;

    fn env_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    let _lock = env_lock().lock().unwrap();
    let plm_home = TempDir::new().unwrap();
    let home = TempDir::new().unwrap();
    let prev_plm = std::env::var_os("PLM_HOME");
    let prev_home = std::env::var_os("HOME");
    std::env::set_var("PLM_HOME", plm_home.path());
    std::env::set_var("HOME", home.path());

    let got = home_dir();
    assert_eq!(got.as_deref(), Some(home.path()));
    assert_ne!(got.as_deref(), Some(plm_home.path()));

    match prev_plm {
        Some(v) => std::env::set_var("PLM_HOME", v),
        None => std::env::remove_var("PLM_HOME"),
    }
    match prev_home {
        Some(v) => std::env::set_var("HOME", v),
        None => std::env::remove_var("HOME"),
    }
}

#[test]
fn absolute_home_only_accepts_absolute_paths_after_trimming() {
    for raw in ["", "   ", ".", "~", " tmp ", "../relative"] {
        assert_eq!(absolute_home(raw.into()), None, "{raw:?}");
    }
    let home = tempfile::tempdir().unwrap();
    let padded = format!("  {}  ", home.path().display());
    assert_eq!(absolute_home(padded.into()).as_deref(), Some(home.path()));
}

#[cfg(unix)]
#[test]
fn absolute_home_preserves_non_utf8_paths_and_rejects_relative_ones() {
    use std::os::unix::ffi::OsStringExt;

    let absolute = OsString::from_vec(b"/home/user-\xff".to_vec());
    let relative = OsString::from_vec(b"user-\xff".to_vec());
    assert_eq!(
        absolute_home(absolute.clone()),
        Some(PathBuf::from(absolute))
    );
    assert_eq!(absolute_home(relative), None);
}

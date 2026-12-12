//! Target 共通のパス計算ユーティリティ

use crate::component::Scope;
use crate::env::EnvVar;
use crate::placement_names::OPENCODE_PERSONAL_PARENT;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// 配置とクリーンアップで共用する。PLM_HOME は状態保存専用であり、
/// HOME が無効でも相対パス（リテラルの `~` を含む）には置き換えない。
pub(crate) fn home_dir() -> Option<PathBuf> {
    absolute_home(std::env::var_os("HOME")?)
}

fn absolute_home(raw: OsString) -> Option<PathBuf> {
    let home = match raw.to_str() {
        Some(value) => PathBuf::from(value.trim()),
        // 非 UTF-8 の絶対パスも OS の表現のまま維持する。
        None => PathBuf::from(raw),
    };
    home.is_absolute().then_some(home)
}

/// Personal のルートを解決できない場合も Project の配置先には影響させない。
pub(crate) fn base_dir(
    scope: Scope,
    project_root: &Path,
    personal_subdir: &str,
    project_subdir: &str,
) -> Option<PathBuf> {
    match scope {
        Scope::Personal => Some(home_dir()?.join(personal_subdir)),
        Scope::Project => Some(project_root.join(project_subdir)),
    }
}

/// 有効な XDG_CONFIG_HOME は HOME がなくても使用できる。
/// 相対値は無視し、HOME も使えない場合は配置先なしとする。
pub(crate) fn xdg_config_child(home: Option<&Path>, child: &str) -> Option<PathBuf> {
    let config = EnvVar::get("XDG_CONFIG_HOME")
        .map(|value| PathBuf::from(value.trim()))
        .filter(|path| path.is_absolute())
        .or_else(|| home.map(|dir| dir.join(OPENCODE_PERSONAL_PARENT)))?;
    Some(config.join(child))
}

#[cfg(test)]
#[path = "paths_test.rs"]
mod tests;

//! Codex は Hooks が既定で有効なため、配置先の設定を読み取り専用で確認する。
//! <https://learn.chatgpt.com/docs/hooks#turn-hooks-off>

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use toml_edit::ImDocument;

/// 配置先の `config.toml` にある Hooks 設定の確認結果。
#[derive(Debug)]
pub struct FeatureFlagOutcome {
    path: PathBuf,
    setting: HookSetting,
}

#[derive(Debug)]
enum HookSetting {
    NotDisabled,
    Disabled(&'static str),
    Unreadable(ErrorKind),
    InvalidToml,
    InvalidFeatures,
    InvalidBoolean(&'static str),
}

impl HookSetting {
    fn from_toml(input: &str) -> Self {
        // パーサのエラー表示には設定原文が含まれ、機密値が露出するおそれがある。
        let Ok(doc) = ImDocument::parse(input) else {
            return Self::InvalidToml;
        };
        let Some(features) = doc.get("features") else {
            return Self::NotDisabled;
        };
        let Some(table) = features.as_table_like() else {
            return Self::InvalidFeatures;
        };

        for key in ["hooks", "codex_hooks"] {
            let Some(value) = table.get(key) else {
                continue;
            };
            return match value.as_bool() {
                Some(true) => Self::NotDisabled,
                Some(false) => Self::Disabled(key),
                None => Self::InvalidBoolean(key),
            };
        }
        Self::NotDisabled
    }
}

impl FeatureFlagOutcome {
    /// 設定ファイルが存在しない場合は Codex の既定値を尊重する。
    pub(crate) fn check(path: PathBuf) -> Self {
        let setting = match fs::read_to_string(&path) {
            Ok(input) => HookSetting::from_toml(&input),
            Err(error) if error.kind() == ErrorKind::NotFound => HookSetting::NotDisabled,
            Err(error) => HookSetting::Unreadable(error.kind()),
        };
        Self { path, setting }
    }

    /// 明示的な無効化または設定を確認できなかった理由を返す。
    pub(crate) fn warning(&self) -> Option<String> {
        let path = self.path.display();
        let message = match self.setting {
            HookSetting::NotDisabled => return None,
            HookSetting::Disabled(key) => {
                format!("Codex hooks disabled by [features] {key} = false in {path}")
            }
            HookSetting::Unreadable(kind) => {
                format!("Cannot read Codex hooks setting in {path} ({kind})")
            }
            HookSetting::InvalidToml => format!("Cannot check Codex hooks: invalid TOML in {path}"),
            HookSetting::InvalidFeatures => {
                format!("Cannot check Codex hooks: expected a [features] table in {path}")
            }
            HookSetting::InvalidBoolean(key) => format!(
                "Cannot check Codex hooks: expected a boolean for [features] {key} in {path}"
            ),
        };
        Some(message)
    }
}

#[cfg(test)]
#[path = "feature_flag_test.rs"]
mod tests;

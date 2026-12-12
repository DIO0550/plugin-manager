//! Codex Hook 配置時の互換オプション。

use clap::Args;

#[derive(Debug, Args)]
pub struct HookArgs {
    /// 非推奨。Codex Hook 配置時に config.toml の確認を省く。設定の自動追記は廃止済み。
    #[arg(long = "no-enable-flag", action = clap::ArgAction::SetFalse, default_value_t = true)]
    pub check_codex_config: bool,
}

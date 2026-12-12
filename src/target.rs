//! ターゲット環境の抽象化
//!
//! 各AI開発環境（Antigravity, Codex, Copilot）への配置を抽象化する。
//! 使う側は具体的なターゲットを意識せず、`Target` traitを通じて操作する。
//!
//! ## 使い方
//!
//! ```ignore
//! use crate::component::{ComponentRef, PlacementContext, PlacementScope, ProjectContext};
//!
//! let target = parse_target("codex")?;
//! let origin = PluginOrigin::from_marketplace("official", "my-plugin");
//! let ctx = PlacementContext {
//!     component: ComponentRef::new(ComponentKind::Skill, "my-skill"),
//!     origin: &origin,
//!     scope: PlacementScope::new(Scope::Project),
//!     project: ProjectContext::new(&project_root),
//! };
//! let location = target.placement_location(&ctx);
//! ```

mod core;
mod effect;
mod env;
mod placed;

pub(crate) use core::descriptor::{
    impl_target_layout, FileSuffixStyle, HookLayout, InstructionPlacement, PersonalRoot,
    SkillDirName, TargetLayout,
};
pub(crate) use core::paths;
pub use core::{AddOutcome, RemoveOutcome, TargetRegistry};
pub use effect::{AffectedTargets, OperationOutcome};
pub use env::{
    AntigravityTarget, CodexTarget, CopilotTarget, CursorTarget, FeatureFlagOutcome,
    GeminiCliTarget, OpenCodeTarget,
};
pub use placed::scanner;
pub(crate) use placed::{filter, list_all_placed, list_helpers, placement_helpers, scope_support};
// PluginOrigin はモジュール内で定義されているのでここでは再エクスポート不要

use crate::component::{
    AgentFormat, CommandFormat, Component, ComponentKind, FileOperation, PlacementContext,
    PlacementLocation,
};
// componentモジュールから再エクスポート
pub use crate::component::Scope;
use crate::error::{PlmError, Result};
use crate::fs::{FileSystem, RealFs};
use crate::marketplace::{MarketplaceRef, DEFAULT_MARKETPLACE};
use clap::ValueEnum;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// プラグインの出自情報
///
/// コンポーネントがどのマーケットプレイス・プラグインから来たかを追跡する。
/// デプロイ時に `<marketplace>/<plugin>/<component>` 階層を構築するために使用。
#[derive(Debug, Clone)]
pub enum PluginOrigin {
    /// 名前付きマーケットプレイス経由のプラグイン
    Marketplace {
        /// マーケットプレイス名
        marketplace: String,
        /// マーケットプレイス内でのプラグイン名（キャッシュディレクトリ名）
        plugin: String,
    },
    /// 直接 GitHub 経由のプラグイン
    Github {
        /// キャッシュ ID（`{owner}--{repo}` 形式のディレクトリ名）
        cache_id: crate::plugin::GithubCacheId,
    },
    /// 出自を復元できない配置物
    ///
    /// フラット 2 階層構造 `<base>/<plural>/<flattened_name>` では配置物から
    /// marketplace / plugin を復元できない。スキャン層 (`scan_components`)
    /// と sync ソース (`parse_component_name`) はいずれも `flattened_name`
    /// 単独でキー化する想定でこの variant を使う。
    Unknown,
}

impl PluginOrigin {
    /// マーケットプレイス経由のプラグイン
    ///
    /// `marketplace` がデフォルト（`"github"`）の場合は `Github` に正規化する。
    ///
    /// # Arguments
    ///
    /// * `marketplace` - Marketplace name.
    /// * `plugin` - Plugin name within the marketplace.
    pub fn from_marketplace(marketplace: &str, plugin: &str) -> Self {
        match MarketplaceRef::parse(marketplace) {
            MarketplaceRef::Github => Self::Github {
                cache_id: crate::plugin::GithubCacheId::from_cache_name(plugin),
            },
            MarketplaceRef::Named(name) => Self::Marketplace {
                marketplace: name,
                plugin: plugin.to_string(),
            },
        }
    }

    /// 直接GitHub経由のプラグイン
    ///
    /// # Arguments
    ///
    /// * `owner` - GitHub owner (user or organization).
    /// * `repo` - GitHub repository name.
    pub fn from_github(owner: &str, repo: &str) -> Self {
        Self::Github {
            cache_id: crate::plugin::GithubCacheId::from_parts(owner, repo),
        }
    }

    /// キャッシュされたプラグイン情報から PluginOrigin を生成する
    ///
    /// `marketplace` が `None`（またはデフォルトの `"github"`）の場合は
    /// `Github` として扱い、`plugin_name` は id（ディレクトリ名）として
    /// そのまま保持する。
    ///
    /// # Arguments
    ///
    /// * `marketplace` - Optional marketplace name; `None` means the default (GitHub).
    /// * `plugin_name` - id (directory name) used as the plugin identifier.
    pub fn from_cached_plugin(marketplace: Option<&str>, plugin_name: &str) -> Self {
        match MarketplaceRef::from_option(marketplace) {
            MarketplaceRef::Github => Self::Github {
                cache_id: crate::plugin::GithubCacheId::from_cache_name(plugin_name),
            },
            MarketplaceRef::Named(name) => Self::Marketplace {
                marketplace: name,
                plugin: plugin_name.to_string(),
            },
        }
    }

    /// デプロイ階層 `<marketplace>/<plugin>` のディレクトリ名ペアを返す
    ///
    /// `Unknown`（出自を復元できない配置物）の場合は `None`。呼び出し側は
    /// 番兵値を読む代わりに `None` を明示的に扱うこと。
    pub fn dir_names(&self) -> Option<(&str, &str)> {
        match self {
            Self::Marketplace {
                marketplace,
                plugin,
            } => Some((marketplace.as_str(), plugin.as_str())),
            Self::Github { cache_id } => Some((DEFAULT_MARKETPLACE, cache_id.as_str())),
            Self::Unknown => None,
        }
    }
}

/// ターゲット種別（CLIオプション用）
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, ValueEnum, Serialize, Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum TargetKind {
    Antigravity,
    Codex,
    Copilot,
    Cursor,
    #[value(name = "gemini")]
    #[serde(rename = "gemini")]
    GeminiCli,
    // clap の ValueEnum は既定で kebab-case（"open-code"）になるため明示する
    #[value(name = "opencode")]
    OpenCode,
}

impl TargetKind {
    /// ターゲット名を取得
    pub fn as_str(&self) -> &'static str {
        match self {
            TargetKind::Antigravity => "antigravity",
            TargetKind::Codex => "codex",
            TargetKind::Copilot => "copilot",
            TargetKind::Cursor => "cursor",
            TargetKind::GeminiCli => "gemini",
            TargetKind::OpenCode => "opencode",
        }
    }

    /// Command コンポーネントのフォーマットを取得
    ///
    /// ターゲット環境が期待する Command ファイル形式を返す。
    pub fn command_format(&self) -> CommandFormat {
        match self {
            TargetKind::Antigravity => CommandFormat::ClaudeCode, // Agents/Commands は未実装
            TargetKind::Codex => CommandFormat::Codex,
            TargetKind::Copilot => CommandFormat::Copilot,
            // Cursor は Claude Code 互換の Command 形式（#359 で配置対応）
            TargetKind::Cursor => CommandFormat::ClaudeCode,
            TargetKind::GeminiCli => CommandFormat::ClaudeCode, // Gemini CLI は Command 非サポート
            // OpenCode は Claude Code 互換の Command 形式（Epic #416）
            TargetKind::OpenCode => CommandFormat::ClaudeCode,
        }
    }

    /// Agent コンポーネントのフォーマットを取得
    ///
    /// ターゲット環境が期待する Agent ファイル形式を返す。
    pub fn agent_format(&self) -> AgentFormat {
        match self {
            TargetKind::Antigravity => AgentFormat::ClaudeCode, // Antigravity は Agent 非サポート
            TargetKind::Codex => AgentFormat::Codex,
            TargetKind::Copilot => AgentFormat::Copilot,
            // Cursor は Claude Code 互換の Agent 形式（#359 で配置対応）
            TargetKind::Cursor => AgentFormat::ClaudeCode,
            TargetKind::GeminiCli => AgentFormat::ClaudeCode, // Gemini CLI は Agent 非サポート
            // OpenCode は Claude Code 互換の Agent 形式（Epic #416）
            TargetKind::OpenCode => AgentFormat::ClaudeCode,
        }
    }
}

#[derive(Debug, Default)]
pub struct PostPlaceOutcome {
    pub feature_flags: Vec<FeatureFlagOutcome>,
    pub feature_flag_attempted: bool,
}

/// ターゲット環境の抽象化trait
///
/// 各ターゲット（Codex, Copilot）がこのtraitを実装する。
/// 使う側は具体的なターゲットを意識せずに配置操作を行える。
pub trait Target: Send + Sync {
    /// ターゲット種別（識別子の単一の真実源）
    fn kind(&self) -> TargetKind;

    /// ターゲット識別子文字列（"codex", "copilot" …）。
    ///
    /// `kind()` から導出するため、各ターゲットで再実装する必要はない。
    fn name(&self) -> &'static str {
        self.kind().as_str()
    }

    /// 表示名
    fn display_name(&self) -> &'static str;

    /// Command コンポーネントのフォーマットを取得
    fn command_format(&self) -> CommandFormat {
        self.kind().command_format()
    }

    /// Agent コンポーネントのフォーマットを取得
    fn agent_format(&self) -> AgentFormat {
        self.kind().agent_format()
    }

    /// サポートするコンポーネント種別
    ///
    /// 実ターゲットは宣言的レイアウト（`TargetLayout` / `Capabilities`）から導出する。
    fn supported_components(&self) -> &[ComponentKind];

    /// 指定コンポーネント種別をサポートするか
    ///
    /// # Arguments
    ///
    /// * `kind` - Component kind to check for support.
    fn supports(&self, kind: ComponentKind) -> bool {
        self.supported_components().contains(&kind)
    }

    /// kind × scope で配置可能か（サポート判定の単一真実源）。
    ///
    /// 実ターゲットは宣言的レイアウトの `Capabilities` から導出する。
    /// デフォルトは `supported_components` に含まれていれば両スコープ可
    ///（テスト用ダミー実装向け）。
    ///
    /// # Arguments
    ///
    /// * `kind` - Component kind to check.
    /// * `scope` - Scope (`Personal` or `Project`) to check.
    fn can_place_scope(&self, kind: ComponentKind, _scope: Scope) -> bool {
        self.supported_components().contains(&kind)
    }

    /// 指定コンポーネント・スコープの組み合わせをサポートするか
    ///
    /// # Arguments
    ///
    /// * `kind` - Component kind to check.
    /// * `scope` - Scope (`Personal` or `Project`) to check.
    fn supports_scope(&self, kind: ComponentKind, scope: Scope) -> bool {
        self.can_place_scope(kind, scope)
    }

    /// 配置先ロケーションを取得
    ///
    /// `PlacementContext` を受け取り、`PlacementLocation` を返す。
    /// 未対応の組み合わせや、Personal のルートを解決できない場合は `None` を返す。
    ///
    /// # Arguments
    ///
    /// * `context` - Placement context describing the component, origin, scope and project.
    fn placement_location(&self, context: &PlacementContext) -> Option<PlacementLocation>;

    /// Validates target-specific component conflicts within a single install/import call.
    fn component_conflict_error(&self, _components: &[Component]) -> Option<String> {
        None
    }

    /// Target-specific validation performed immediately before placement.
    fn pre_place_check(
        &self,
        _context: &PlacementContext,
        _target_path: &Path,
        _plugin_root: &Path,
    ) -> std::result::Result<(), String> {
        Ok(())
    }

    /// Target-specific post-processing after successful placement.
    fn post_place(
        &self,
        _context: &PlacementContext,
        _deployed_path: &Path,
        _plugin_root: &Path,
        _enable_feature_flag: bool,
    ) -> PostPlaceOutcome {
        PostPlaceOutcome::default()
    }

    /// Additional operations needed to clean up the same plugin's legacy layout.
    fn legacy_cleanup_operations(
        &self,
        _context: &PlacementContext,
    ) -> std::result::Result<Vec<FileOperation>, String> {
        Ok(vec![])
    }

    /// コンポーネントを削除
    ///
    /// # Arguments
    ///
    /// * `context` - Placement context identifying the component to remove.
    fn remove(&self, context: &PlacementContext) -> Result<()> {
        let fs = RealFs;
        let location = self.placement_location(context).ok_or_else(|| {
            PlmError::Deployment(format!(
                "{} is not supported on {} with {} scope",
                context.kind(),
                self.display_name(),
                context.scope().as_str()
            ))
        })?;

        let path = location.as_path();
        if fs.exists(path) {
            if location.is_dir() {
                fs.remove_dir_all(path)?;
            } else {
                fs.remove_file(path)?;
            }
        }

        Ok(())
    }

    /// 配置済みコンポーネント一覧を取得
    ///
    /// # Arguments
    ///
    /// * `kind` - Component kind to enumerate.
    /// * `scope` - Scope (`Personal` or `Project`) to inspect.
    /// * `project_root` - Project root directory used for project-scope lookups.
    fn list_placed(
        &self,
        kind: ComponentKind,
        scope: Scope,
        project_root: &Path,
    ) -> Result<Vec<String>>;
}

/// ターゲット名をパースしてTarget traitオブジェクトを返す
///
/// parse_sourceと同じパターンで、使う側は具体的なターゲットを意識しない。
///
/// # Arguments
///
/// * `name` - Target name (`"antigravity"`, `"codex"`, `"copilot"`, `"cursor"`, `"gemini"`, or `"opencode"`).
pub fn parse_target(name: &str) -> Result<Box<dyn Target>> {
    match name {
        "antigravity" => Ok(Box::new(AntigravityTarget::new())),
        "codex" => Ok(Box::new(CodexTarget::new())),
        "copilot" => Ok(Box::new(CopilotTarget::new())),
        "cursor" => Ok(Box::new(CursorTarget::new())),
        "gemini" => Ok(Box::new(GeminiCliTarget::new())),
        "opencode" => Ok(Box::new(OpenCodeTarget::new())),
        _ => Err(PlmError::TargetNotFound(name.to_string())),
    }
}

/// 全ターゲットを取得
pub fn all_targets() -> Vec<Box<dyn Target>> {
    vec![
        Box::new(AntigravityTarget::new()),
        Box::new(CodexTarget::new()),
        Box::new(CopilotTarget::new()),
        Box::new(CursorTarget::new()),
        Box::new(GeminiCliTarget::new()),
        Box::new(OpenCodeTarget::new()),
    ]
}

#[cfg(test)]
#[path = "target_test.rs"]
mod tests;

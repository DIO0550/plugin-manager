use super::*;
use crate::component::{ComponentRef, PlacementScope, ProjectContext};

#[test]
fn test_parse_target_codex() {
    let target = parse_target("codex").unwrap();
    assert_eq!(target.name(), "codex");
}

#[test]
fn test_parse_target_copilot() {
    let target = parse_target("copilot").unwrap();
    assert_eq!(target.name(), "copilot");
}

#[test]
fn test_parse_target_unknown() {
    let result = parse_target("unknown");
    assert!(result.is_err());
}

#[test]
fn test_parse_target_antigravity() {
    let target = parse_target("antigravity").unwrap();
    assert_eq!(target.name(), "antigravity");
}

#[test]
fn test_all_targets() {
    let targets = all_targets();
    assert_eq!(targets.len(), 6);
    assert!(targets.iter().any(|t| t.name() == "antigravity"));
    assert!(targets.iter().any(|t| t.name() == "codex"));
    assert!(targets.iter().any(|t| t.name() == "copilot"));
    assert!(targets.iter().any(|t| t.name() == "cursor"));
    assert!(targets.iter().any(|t| t.name() == "gemini"));
    assert!(targets.iter().any(|t| t.name() == "opencode"));
}

#[test]
fn test_parse_target_gemini() {
    let target = parse_target("gemini").unwrap();
    assert_eq!(target.name(), "gemini");
}

#[test]
fn test_parse_target_cursor() {
    let target = parse_target("cursor").unwrap();
    assert_eq!(target.name(), "cursor");
    assert_eq!(target.display_name(), "Cursor");
    assert_eq!(target.kind(), TargetKind::Cursor);
}

#[test]
fn test_target_kind_cursor_as_str_and_formats() {
    assert_eq!(TargetKind::Cursor.as_str(), "cursor");
    assert_eq!(
        TargetKind::Cursor.command_format(),
        crate::component::CommandFormat::ClaudeCode
    );
    assert_eq!(
        TargetKind::Cursor.agent_format(),
        crate::component::AgentFormat::ClaudeCode
    );
}

#[test]
fn test_target_kind_opencode_as_str_and_formats() {
    assert_eq!(TargetKind::OpenCode.as_str(), "opencode");
    assert_eq!(
        TargetKind::OpenCode.command_format(),
        crate::component::CommandFormat::ClaudeCode
    );
    assert_eq!(
        TargetKind::OpenCode.agent_format(),
        crate::component::AgentFormat::ClaudeCode
    );
}

#[test]
fn test_target_kind_opencode_serde_roundtrip() {
    let json = serde_json::to_string(&TargetKind::OpenCode).unwrap();
    assert_eq!(json, "\"opencode\"");
    let parsed: TargetKind = serde_json::from_str("\"opencode\"").unwrap();
    assert_eq!(parsed, TargetKind::OpenCode);
}

#[test]
fn test_target_kind_opencode_value_enum_name() {
    // clap 既定の kebab-case（"open-code"）ではなく "opencode" を受理する
    let parsed = <TargetKind as ValueEnum>::from_str("opencode", false).unwrap();
    assert_eq!(parsed, TargetKind::OpenCode);
}

#[test]
fn test_parse_target_opencode() {
    let target = parse_target("opencode").unwrap();
    assert_eq!(target.name(), "opencode");
    assert_eq!(target.display_name(), "OpenCode");
    assert_eq!(target.kind(), TargetKind::OpenCode);
}

#[test]
fn test_name_is_derived_from_kind() {
    // `Target::name()` は `kind().as_str()` から導出される単一の真実源。
    // 各ターゲットで両者が一致することを保証し、識別子表現のドリフトを防ぐ。
    for target in all_targets() {
        assert_eq!(target.name(), target.kind().as_str());
    }
}

#[test]
fn test_can_place_scope_matches_supports_and_supported_components() {
    // can_place_scope がサポート判定の単一真実源。
    // supports(kind) ⇔ supported_components 包含
    // supports_scope ⇔ can_place_scope
    // いずれかの scope で can_place_scope が true ⇔ supported_components に含まれる
    for target in all_targets() {
        for &kind in &[
            ComponentKind::Skill,
            ComponentKind::Agent,
            ComponentKind::Command,
            ComponentKind::Instruction,
            ComponentKind::Hook,
        ] {
            assert_eq!(
                target.supports(kind),
                target.supported_components().contains(&kind),
                "{} supports({}) vs supported_components",
                target.name(),
                kind
            );
            for &scope in &[Scope::Personal, Scope::Project] {
                assert_eq!(
                    target.supports_scope(kind, scope),
                    target.can_place_scope(kind, scope),
                    "{} supports_scope({:?}, {:?})",
                    target.name(),
                    kind,
                    scope
                );
            }
            let any_scope = target.can_place_scope(kind, Scope::Personal)
                || target.can_place_scope(kind, Scope::Project);
            assert_eq!(
                any_scope,
                target.supported_components().contains(&kind),
                "{} kind {:?} any-scope vs supported_components",
                target.name(),
                kind
            );
        }
    }
}

#[test]
fn test_placement_location_requires_supported_scope_and_available_root() {
    // original_name を付けて Skill の「元名必須」経路も配置可にする。
    // can_place_scope が false なら placement_location は必ず None。
    // Personal はターゲットが対応していても、ルートが未解決なら配置しない。
    let origin = PluginOrigin::from_marketplace("official", "plugin");
    let project_root = Path::new("/project");
    for target in all_targets() {
        for &kind in ComponentKind::all() {
            for &scope in &[Scope::Personal, Scope::Project] {
                let ctx = PlacementContext {
                    component: ComponentRef::with_names(kind, "plugin_comp", "comp", "plugin"),
                    origin: &origin,
                    scope: PlacementScope::new(scope),
                    project: ProjectContext::new(project_root),
                };
                let root_available =
                    scope == Scope::Project || target.kind().personal_base().is_some();
                let can_place = root_available && target.can_place_scope(kind, scope);
                let location = target.placement_location(&ctx);
                assert_eq!(
                    location.is_some(),
                    can_place,
                    "{} {:?} {:?} can_place_scope={} placement={}",
                    target.name(),
                    kind,
                    scope,
                    can_place,
                    location
                        .as_ref()
                        .map(|loc| loc.as_path().display().to_string())
                        .unwrap_or_else(|| "None".to_string()),
                );
            }
        }
    }
}

// ========================================
// PluginOrigin tests
// ========================================

#[test]
fn test_plugin_origin_from_marketplace_named() {
    let origin = PluginOrigin::from_marketplace("official", "my-plugin");
    assert_eq!(origin.dir_names(), Some(("official", "my-plugin")));
}

#[test]
fn test_plugin_origin_from_marketplace_github_is_normalized() {
    // marketplace = "github" は Github variant に正規化される
    let origin = PluginOrigin::from_marketplace("github", "owner--repo");
    assert!(matches!(origin, PluginOrigin::Github { .. }));
    assert_eq!(origin.dir_names(), Some(("github", "owner--repo")));
}

#[test]
fn test_plugin_origin_from_github() {
    let origin = PluginOrigin::from_github("owner", "repo");
    assert!(matches!(origin, PluginOrigin::Github { .. }));
    // owner--repo エンコードは GithubCacheId に集約されている
    assert_eq!(origin.dir_names(), Some(("github", "owner--repo")));
}

#[test]
fn test_plugin_origin_from_cached_plugin_none_is_github() {
    let origin = PluginOrigin::from_cached_plugin(None, "owner--repo");
    assert!(matches!(origin, PluginOrigin::Github { .. }));
    assert_eq!(origin.dir_names(), Some(("github", "owner--repo")));
}

#[test]
fn test_plugin_origin_from_cached_plugin_some_github_is_github() {
    // Some("github") と None の意味揺れを 1 つの variant に畳み込む
    let origin = PluginOrigin::from_cached_plugin(Some("github"), "owner--repo");
    assert!(matches!(origin, PluginOrigin::Github { .. }));
}

#[test]
fn test_plugin_origin_from_cached_plugin_named_marketplace() {
    let origin = PluginOrigin::from_cached_plugin(Some("official"), "my-plugin");
    assert_eq!(origin.dir_names(), Some(("official", "my-plugin")));
}

#[test]
fn test_plugin_origin_unknown_has_no_dir_names() {
    assert_eq!(PluginOrigin::Unknown.dir_names(), None);
}

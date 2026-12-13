use crate::hooks::converter::ToolMap;
use crate::hooks::tool::claude_code::{to_target_tool, HookTool, ToolBridge};

/// Claude Code → Antigravity tool names for matcher remapping.
///
/// 出典: https://antigravity.google/docs/hooks 、docs/reference/hooks-schema-mapping.md §10.4
pub(crate) const ANTIGRAVITY_TOOL_ENTRIES: &[ToolBridge] = &[
    ToolBridge {
        claude_code_tools: &[HookTool::Bash],
        target_name: "run_command",
        representative_index: 0,
    },
    ToolBridge {
        claude_code_tools: &[HookTool::Read],
        target_name: "read_file",
        representative_index: 0,
    },
    ToolBridge {
        claude_code_tools: &[HookTool::Write],
        target_name: "write_file",
        representative_index: 0,
    },
    ToolBridge {
        claude_code_tools: &[HookTool::Edit],
        target_name: "edit_file",
        representative_index: 0,
    },
    ToolBridge {
        claude_code_tools: &[HookTool::Glob],
        target_name: "find_by_name",
        representative_index: 0,
    },
    ToolBridge {
        claude_code_tools: &[HookTool::Grep],
        target_name: "grep_search",
        representative_index: 0,
    },
    ToolBridge {
        claude_code_tools: &[HookTool::Agent],
        target_name: "invoke_subagent",
        representative_index: 0,
    },
];

pub(crate) struct AntigravityToolMap;

impl ToolMap for AntigravityToolMap {
    fn preserves_matcher_pattern(&self, pattern: &str) -> bool {
        // エスケープ・文字クラス・グループ内の | を分解すると正規表現の意味が変わる。
        pattern == "*" || pattern.contains(['\\', '[', '('])
    }

    fn map_tool<'a>(&self, tool: &'a str) -> Option<&'a str> {
        let trimmed = tool.trim();
        if matches!(trimmed, "" | "*") {
            return None;
        }
        let hook_tool = HookTool::from_str(trimmed);
        if matches!(hook_tool, HookTool::Other(_)) {
            return Some(trimmed);
        }
        to_target_tool(ANTIGRAVITY_TOOL_ENTRIES, &hook_tool)
    }
}

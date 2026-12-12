//! Unit tests for Antigravity ToolMap.

use super::antigravity::AntigravityToolMap;
use crate::hooks::converter::ToolMap;

#[test]
fn test_antigravity_tool_map_known_tools() {
    let map = AntigravityToolMap;
    assert_eq!(map.map_tool("Bash"), Some("run_command"));
    assert_eq!(map.map_tool("Read"), Some("read_file"));
    assert_eq!(map.map_tool("Write"), Some("write_file"));
    assert_eq!(map.map_tool("Edit"), Some("edit_file"));
    assert_eq!(map.map_tool("Glob"), Some("find_by_name"));
    assert_eq!(map.map_tool("Grep"), Some("grep_search"));
    assert_eq!(map.map_tool("Agent"), Some("invoke_subagent"));
}

#[test]
fn test_antigravity_tool_map_unknown_passthrough() {
    let map = AntigravityToolMap;
    assert_eq!(map.map_tool("run_command"), Some("run_command"));
    assert_eq!(map.map_tool("CustomTool"), Some("CustomTool"));
}

#[test]
fn tools_without_an_equivalent_have_no_mapping() {
    let map = AntigravityToolMap;
    assert_eq!(map.map_tool("MultiEdit"), None);
    assert_eq!(map.map_tool("WebFetch"), None);
}

//! Tests for CursorToolMap.

use super::cursor::CursorToolMap;
use crate::hooks::converter::ToolMap;

#[test]
fn test_cursor_tool_map_known_tools() {
    let map = CursorToolMap;
    assert_eq!(map.map_tool("Bash"), Some("Shell"));
    assert_eq!(map.map_tool("Read"), Some("Read"));
    assert_eq!(map.map_tool("Write"), Some("Write"));
    assert_eq!(map.map_tool("Edit"), Some("Write"));
    assert_eq!(map.map_tool("MultiEdit"), Some("Write"));
    assert_eq!(map.map_tool("Grep"), Some("Grep"));
    assert_eq!(map.map_tool("Agent"), Some("Task"));
}

#[test]
fn test_cursor_tool_map_passthrough_unknown() {
    let map = CursorToolMap;
    assert_eq!(map.map_tool("Glob"), Some("Glob"));
    assert_eq!(map.map_tool("WebFetch"), Some("WebFetch"));
    assert_eq!(map.map_tool("mcp__server__tool"), Some("mcp__server__tool"));
}

#!/usr/bin/env bash
# 両エージェントの設定が拒否の終了コードと診断を返すか、隔離した作業ツリーで検証する。
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_COMMON_DIR
export HOME="$tmp" CLAUDE_PROJECT_DIR="$tmp/project with spaces" PATH="$tmp:$PATH"
mkdir -p "$CLAUDE_PROJECT_DIR"/{harness/hooks,src,.claude,.codex}
cp Makefile "$CLAUDE_PROJECT_DIR/"
cp .claude/settings.json "$CLAUDE_PROJECT_DIR/.claude/"
cp .codex/hooks.json "$CLAUDE_PROJECT_DIR/.codex/"
cp harness/hooks/architecture.py "$CLAUDE_PROJECT_DIR/harness/hooks/"
cd "$CLAUDE_PROJECT_DIR"
git init -q
touch src/main.rs
git add src/main.rs
git -c user.name=Test -c user.email=test@example.invalid commit -qm initial

cat >"$tmp/cargo" <<'STUB'
#!/usr/bin/env bash
set -eu
[ "$PWD" = "$CLAUDE_PROJECT_DIR" ] || exit 5
case "$*" in
  "test --locked --test architecture")
    [ -z "${VIOLATION:-}" ] || { echo 'src/plugin.rs:34: plugin → tui' >&2; exit 101; }
    ;;
  "clippy --locked -- -D warnings") ;;
  *) exit 6 ;;
esac
STUB
chmod +x "$tmp/cargo"

assert_hook() {
  local status=0 output
  output="$(bash -c "$1" <<<"$2" 2>&1)" || status=$?
  if [ "$status" != "$3" ]; then
    echo "予期しない終了コード $status ($2) $output" >&2
    exit 1
  fi
  case "$status" in
    0) [ -z "$output" ] ;;
    2) grep -q 'plugin → tui' <<<"$output" ;;
  esac
}

pre_tool_input() {
  jq -nc --arg cmd "$1" '{hook_event_name:"PreToolUse",tool_name:"Bash",tool_input:{command:$cmd}}'
}

hook_command() {
  jq -er --arg event "$1" '
    .hooks[$event][]
    | select($event == "Stop" or .matcher == "Bash")
    | .hooks[]
    | select(.type == "command" and .async != true)
    | .command
    | select(contains("/harness/hooks/architecture.py"))
  ' "$2"
}

make lint
export VIOLATION=1
if make lint >"$tmp/lint" 2>&1; then
  echo '依存違反で make lint が失敗しません' >&2
  exit 1
fi
grep -q 'plugin → tui' "$tmp/lint"

cd src
for settings in ../.claude/settings.json ../.codex/hooks.json; do
  before="$(hook_command PreToolUse "$settings")"
  stop="$(hook_command Stop "$settings")"
  writes=(
    'git commit -m test' 'git push' 'git -C "a b" push' 'git -c a=b commit'
    'true && git push' 'if git diff --quiet; then git push; fi'
    'git diff --quiet || { git commit -m test; }'
  )
  for command in "${writes[@]}"; do
    input="$(pre_tool_input "$command")"
    assert_hook "$before" "$input" 2
    VIOLATION='' assert_hook "$before" "$input" 0
  done
  for command in 'git status' 'echo "git push"' 'git log --grep=commit'; do
    input="$(pre_tool_input "$command")"
    assert_hook "$before" "$input" 0
  done

  heredoc="cat <<'DOC'
git push origin main
fn example<'a>() {}
DOC"
  assert_hook "$before" "$(pre_tool_input "$heredoc")" 0
  assert_hook "$before" "$(pre_tool_input "$heredoc
git push")" 2

  end='{"hook_event_name":"Stop","stop_hook_active":false}'
  touch ../README.md
  assert_hook "$stop" "$end" 0
  mkdir -p nested
  touch nested/new.rs
  assert_hook "$stop" "$end" 2
  rm nested/new.rs
  echo 'mod plugin;' >main.rs
  assert_hook "$stop" "$end" 2
  VIOLATION='' assert_hook "$stop" "$end" 0
  git add main.rs
  assert_hook "$stop" "$end" 2
  assert_hook "$stop" '{"hook_event_name":"Stop","stop_hook_active":true}' 0
  git restore --staged --worktree main.rs
  rm main.rs
  assert_hook "$stop" "$end" 2
  git restore main.rs
  echo "ok   $settings の依存検査"
done

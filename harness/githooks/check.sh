#!/usr/bin/env bash
# pre-push と PR の両方で、外部サービスへ接続せずに検証する。
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"

while IFS= read -r -d '' script; do
  bash -n -- "$script"
done < <(git ls-files -z -- '*.sh' 'harness/githooks/pre-push')

if ! [ -L CLAUDE.md ] || ! [ CLAUDE.md -ef AGENTS.md ]; then
  echo 'CLAUDE.md を AGENTS.md へのシンボリックリンクにしてください' >&2
  exit 1
fi
if ! [ -x harness/githooks/pre-push ]; then
  echo 'harness/githooks/pre-push に実行権限がありません' >&2
  exit 1
fi

bash harness/records/count.sh --ratchet
bash harness/records/count-cases.sh
bash harness/githooks/test-cli-cases.sh

if ! command -v jq >/dev/null 2>&1; then
  echo 'jq がないためプラグイン設定と Issue の判定表を検査できません' >&2
  [ -z "${GITHUB_ACTIONS:-}" ] || exit 1
  exit 0
fi
jq -e '
  .enabledPlugins["harness-core@agent-harness"] == true and
  .extraKnownMarketplaces["agent-harness"].source.repo == "DIO0550/agent-harness" and
  .extraKnownMarketplaces["agent-harness"].source.source == "github"
' .claude/settings.json >/dev/null || {
  echo '.claude/settings.json の harness-core とマーケットプレイス設定を確認してください' >&2
  exit 1
}
bash harness/hooks/architecture-cases.sh
bash .github/scripts/check-pr-closing-issue-cases.sh

#!/usr/bin/env bash
#
# この PR がマージ時に閉じる Issue を持っているかを検査する。1 件も無ければ exit 1。
#
# **判定は本文の綴りではなく、GitHub の GraphQL `closingIssuesReferences` に聞く。**
# 自前の正規表現で本文を見ると、`Closes: #1` のように GitHub が実際にはリンクしない
# 綴りでも緑になり、閉じ忘れがそこで素通りする。規約が求めるのは本文へ
# `Closes #<番号>` と書くことだが(rules/process.md「着手した Issue は、その回で閉じる」)、
# この検査が見るのは綴りではなく閉じる Issue の有無なので、GitHub の UI から
# リンクした PR も通る。
#
# 閉じ忘れは push の時点でリポジトリに痕跡が残らない(PR がまだ無い)ので、git hooks には
# 置けない。CI だけが層として使える。
#
# 記録 PR は対象外。`harness-record` が出す記録は判断を持たず、対応する Issue も立てないので
# 閉じ忘れる Issue が存在しない。記録 PR かどうかの判定は `lib/record-pull-request.sh` が持つ。
#
# 使い方:
#   bash .github/scripts/check-pr-closing-issue.sh              # GitHub へ問い合わせる(CI)
#   bash .github/scripts/check-pr-closing-issue.sh <file.json>  # 問い合わせ結果を差し替える(動作確認)
#
# **クエリ本体は CI でしか動かせない。** 判定表(`check-pr-closing-issue-cases.sh`)は
# `gh` を差し替えて振る舞いを覆う(覆う範囲は判定表の冒頭)が、クエリのフィールド名・
# `permissions` の過不足が分かるのは CI で実際に叩いたときだけ。
set -euo pipefail

. "$(dirname "$0")/lib/graphql-retry.sh" || exit 1
. "$(dirname "$0")/lib/record-pull-request.sh" || exit 1

# PR が閉じる Issue と、変更したファイルを 1 度の問い合わせで取る。
# 5xx に備えて間を空けて 3 回まで試す(理由は `lib/graphql-retry.sh`)。
# `PR_CLOSING_ISSUE_RETRY_WAIT`(既定 5)は判定表が待ちを 0 にするための差し替え口。
fetch_pull_request() {
  query_graphql_with_retry "${PR_CLOSING_ISSUE_RETRY_WAIT:-5}" \
    -F owner="${GITHUB_REPOSITORY%%/*}" \
    -F repo="${GITHUB_REPOSITORY##*/}" \
    -F number="${PR_NUMBER}" \
    -f query='
      query($owner: String!, $repo: String!, $number: Int!) {
        repository(owner: $owner, name: $repo) {
          pullRequest(number: $number) {
            id
            state
            closingIssuesReferences(first: 10) {
              nodes {
                number
                state
                closedByPullRequestsReferences(first: 20, includeClosedPrs: true) {
                  totalCount
                  nodes { id state url }
                }
              }
            }
            '"$record_pull_request_files_selection"'
          }
        }
      }'
}

# 問い合わせ結果が閉じる Issue を「#1 #2」の形で返す。無ければ空
closing_issues_of() {
  jq -r '.data.repository.pullRequest.closingIssuesReferences.nodes
         | map("#\(.number)") | join(" ")' <<<"$1"
}

# 閉じる Issue が空なのが、GitHub 側の反映待ちでありうるか。
# PR を作った直後(`opened`)は、本文に `Closes #<番号>` があっても `closingIssuesReferences` が
# 数秒は空で返る。記録 PR は閉じる Issue が無くても通るので待たない。
# `edited` は含めない。本文の手直しのたびに走るので、本来の赤(閉じ忘れ)に毎回待ちが乗る。
# 本文へ `Closes` を足した `edited` も反映待ちで赤になりうるが、次の編集・push か再実行で揃う。
awaits_closing_issue_link() {
  [ "$PR_ACTION" = "opened" ] || return 1
  [ -z "$(closing_issues_of "$1")" ] || return 1
  ! is_record_pull_request "$1"
}

# 反映待ちでありうる間だけ、間を空けて 5 回まで問い合わせ直し、最後の結果を返す。
# 待ちは合計 150 秒(10・20・30・40・50 秒)。15 秒では足りず、PR を作って 2 分後に
# 反映された回があったため。
# 数分から 1 時間かかる回もあり、そこまでは
# 待たない。ジョブの timeout(5 分)に収め、全部空なら閉じ忘れとして赤にして再実行に任せる。
# `PR_CLOSING_ISSUE_LINK_WAIT`(既定 10)は判定表が待ちを 0 にするための差し替え口。
refetch_while_awaiting_link() {
  local result="$1" attempt
  for attempt in 1 2 3 4 5; do
    awaits_closing_issue_link "$result" || break
    printf '閉じる Issue がまだ反映されていない(%s 回目)。待って問い合わせ直す\n' "$attempt" >&2
    sleep $((attempt * ${PR_CLOSING_ISSUE_LINK_WAIT:-10}))
    result="$(fetch_pull_request)" || return 1
  done
  printf '%s' "$result"
}

# 重複のどちらを残すべきかは判定できないので、Actions に警告だけを残す。
# 複数リポジトリで同じ番号が使われるため、自身の除外にはノード ID を使う。
warn_about_related_prs() {
  jq -r '
    .data.repository.pullRequest | select(.state == "OPEN") | .id as $self
    | .closingIssuesReferences.nodes[]
    | "Issue #\(.number)" as $issue
    | (. | select(.state == "CLOSED") | "::warning::\($issue) はクローズ済みです"),
      (.closedByPullRequestsReferences
       | select(.totalCount > (.nodes | length))
       | "::warning::\($issue) を閉じる PR は \(.totalCount) 件中 \(.nodes | length) 件だけ確認しました"),
      (.closedByPullRequestsReferences.nodes[]
       | select(.id != $self and (.state == "OPEN" or .state == "MERGED"))
       | "::warning::\($issue) を閉じる別の PR があります (\(.state)) \(.url)")
  ' <<<"$1"
}

result_file="${1:-}"
if [ -n "$result_file" ]; then
  result="$(cat "$result_file")"
else
  : "${GITHUB_REPOSITORY:?owner/repo が要る}"
  : "${PR_NUMBER:?PR 番号が要る}"
  : "${PR_ACTION:?PR のイベント種別(opened 等)が要る}"
  result="$(fetch_pull_request)"
  result="$(refetch_while_awaiting_link "$result")"
fi

closing_issues="$(closing_issues_of "$result")"

if [ -n "$closing_issues" ]; then
  echo "マージ時に閉じる Issue: ${closing_issues}"
  warn_about_related_prs "$result"
  exit 0
fi

if is_record_pull_request "$result"; then
  echo "記録 PR のため対象外: $(record_pull_request_file_path "$result")"
  exit 0
fi

cat <<'MESSAGE'
この PR がマージ時に閉じる Issue がありません。

PR 本文に `Closes #<Issue 番号>` を書いてください
(rules/process.md「着手した Issue は、その回で閉じる」)。
対応する Issue がまだ無いなら、先に立てます(implementation-flow フェーズ 1)。

記録 PR(形は `.github/scripts/lib/record-pull-request.sh`)は対象外です。
MESSAGE
exit 1

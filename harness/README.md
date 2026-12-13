# PLM の開発ハーネス

[AGENTS.md](../AGENTS.md) が Codex と Claude Code 共通の入口。CLI 本体のインストールや実行には影響しない。

## 初回の準備

1. シンボリックリンクを有効にして clone する。Windows では必要に応じて `git clone -c core.symlinks=true` を使う。
2. Bash、Git、jq、Make、Python 3.11 以上、Rust（rustfmt と Clippy を含む）を用意する。GitHub 操作には認証済みの gh を使う。
3. [Git フック](githooks/README.md) を設定し、下の検査を実行する。最後の集計は初回なら記録 0 件でよい。

```bash
bash harness/githooks/set-hooks-path.sh
bash harness/githooks/pre-push
bash harness/records/count.sh
```

Claude Code では [プロジェクト設定](../.claude/settings.json) で `harness-core@agent-harness` を有効にする。
初回にインストールを求められたら配布元を確認する。新しいセッションで `echo hook-canary` を単独実行し、
フックが拒否するか確認する。通常のシェルや Codex には Claude Code のフックは適用されない。

## エージェントの依存検査

Claude Code は [プロジェクト設定](../.claude/settings.json)、ローカルの Codex は [hooks.json](../.codex/hooks.json) を使う。
信頼できる作業ツリーで設定と[検査スクリプト](hooks/architecture.py)を確認し、`/hooks` で有効になっていることを確かめる。Codex では初回にフックを承認する。

- `PreToolUse` は Bash の通常の `git commit` と `git push` の前に `make lint-architecture` を実行する。失敗すると終了コード 2 で操作を拒否し、診断を返す。
- `Stop` は `src/` の Rust ソース、依存検査の Rust コード、`Cargo.toml`、`Cargo.lock` に未コミットの変更があるときに同じ検査を実行する。失敗したら修正を促す。終了の繰り返しを避けるため、`stop_hook_active` が真のときは再度止めない。

検査対象はこのリポジトリの作業ツリー。部分ステージや別コミットの push では送信内容と異なることがある。同じ Bash 呼び出しの中で編集とコミットを続けると、操作前のフックは編集前の状態を検査する。
シェルの別名、動的に生成したコマンド、API 経由の操作、ローカルフックを読み込まないクラウド環境では操作前に止められないことがある。
[Git フックと CI](githooks/README.md) でも検査し、PR ではチェックアウトしたコードを判定する。

## Issue から記録まで

1. [Issue フォーム](../.github/ISSUE_TEMPLATE/) で機能・不具合・性能・リファクタリング・調査を選ぶ。
   `flow:feature`、`flow:bugfix`、`flow:perf`、`flow:refactor`、`flow:investigation` のいずれか 1 つが付く。
   Epic は既存の `type:epic` を使い、子 Issue ごとに進める。
2. `implementation-flow` と [PLM 固有の手順](flow/implementation-flow.md) を使い、計画と実装を別々に検証する。
   [規約](../rules/) は対象に応じて読み、[判例](case-law/README.md) は判断に迷ったときと検証時に参照する。
3. PR 本文に `Closes #<番号>` を書く。GitHub の紐付けをチェックし、作成直後は反映を待って再試行する。
   同じ Issue を閉じる他の PR やクローズ済みの Issue は警告する。本文の編集で再実行するのはこの検査のみ。
4. マージ後に `harness-record` で [記録](records/README.md) を追加する。
   `harness/records/pr-<番号>.md` を新規に 1 ファイルだけ追加する PR は Issue チェックの例外。
   再発した指摘は `harness-growth` で見直す。

[ラベルの準備](../.github/workflows/harness-labels.yml) はフォームか同ワークフローが main に入ったときに不足する `flow:*` だけを作る。
既存の Issue のラベルは変えない。main から手動で再実行できる。
マージ条件にする場合のチェック名は「ハーネスの検査」「PR が閉じる Issue のチェック」。ブランチ保護は別途設定する。

## 更新するとき

- 共通部分は [agent-harness](https://github.com/DIO0550/agent-harness) の `harness-core` から取り込む。プラグイン更新後に `/harness-sync` で差分を確認する。
  [scaffold.json](scaffold.json) は元の生成物とその版の記録。PLM 向けに調整したファイルのハッシュで上書きしない。
- Rust の検査は既存の CI が担う。生成元の `stack-checks.yml` を重ねて追加しない。
- [design-composer](https://github.com/DIO0550/design-composer/tree/d4d014ecee4f00256615a09d38a4c1fbfacc1bcc) からはコミット・PR の書式、Issue の反映待ち、記録専用 PR の判定、重複の確認と判定表を PLM に合わせて取り込んだ。
  これらの変更は `/harness-sync` の際に PLM 側の差分として確認する。過去の PR の評価記録は持ち込まない。

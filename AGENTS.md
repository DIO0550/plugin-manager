# PLM の開発とレビュー

PLM は複数の AI 開発環境でプラグインの導入・変換・同期を行う Rust 2021 製の CLI / TUI。
応答・報告は日本語、コミットメッセージは英語にする。レビュー依頼では Rust を変更せず、結果を `docs/reviews/` に残す。

## 規約の入口

- @rules/coding.md
- @rules/naming.md
- @rules/process.md

`CLAUDE.md` はこのファイル、`.claude/rules` は `rules/` へのシンボリックリンク。
自動で展開されない環境では上の 3 本を読み、変更対象に合う `paths:` 付き規約も開く。

- Rust なら `rules/rust.md`、モジュールの境界は `rules/structure.md`、テストは `rules/testing.md`。
- 規約・判例・記録を触るときは `rules/rule-upkeep.md`。判例は検証時・判断に迷ったときに該当分だけ読む。

## 作業の進め方

実装の入口は harness-core の `implementation-flow`。PLM での手順は [harness/flow/implementation-flow.md](harness/flow/implementation-flow.md) を先に読む。
マージ後は `harness-record` で記録し、再発に応じて `harness-growth` で見直す。
プラグインが使えない環境でも `rules/process.md` と PLM の手順に沿って計画と差分を別々に検証し、実施できなかった検査を明記する。
導入・更新は [harness/README.md](harness/README.md) を参照。

## コマンド

```bash
cargo run -- --help
cargo fmt --all -- --check
cargo check --locked
make lint                              # モジュール依存の検査と Clippy
cargo build --locked
bash harness/githooks/test-cli.sh        # ビルドして実行ファイルを指定し、全テストを実行
bash harness/githooks/set-hooks-path.sh  # クローンごとに一度
bash harness/githooks/pre-push           # ハーネスと Rust の検査
bash harness/records/count.sh            # 指摘の再発を集計
bash harness/records/count.sh --ratchet  # 常時読み込む規約の行数と配線
```

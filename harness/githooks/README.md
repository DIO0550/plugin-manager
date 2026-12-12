# Git フック

## 配線

リポジトリのルートでクローンごとに一度実行する。設定先はこのリポジトリのローカル設定。
既に別の `core.hooksPath` を使っている場合は、既存の pre-push から `bash harness/githooks/pre-push` を呼ぶ。

```bash
bash harness/githooks/set-hooks-path.sh
git config --get core.hooksPath
```

## 何が走るか

| 検査 | push 前 | PR |
| --- | --- | --- |
| シェル構文、シンボリックリンク、実行権限、プラグイン設定 | [check.sh](check.sh) | harness |
| 常時読む行数、記録集計・CLI 実行パス・Issue 紐付けの判定表 | [check.sh](check.sh) | harness |
| fmt、check、Clippy、build、test | [pre-push](pre-push) | 既存の CI |
| 画面モデルの命名 | 手動（GNU grep と Perl が必要） | harness |
| 実際の PR が閉じる Issue | PR 作成後に確認 | pr-closing-issue |

[test-cli.sh](test-cli.sh) は `cargo build --locked` の後、ビルドした plm のパスを `CARGO_BIN_EXE_plm` に指定して `cargo test --locked` を実行する。
標準の `target/` と Dev Container の `CARGO_TARGET_DIR` の両方に対応する。

全体は `bash harness/githooks/pre-push`、ハーネス単体は `bash harness/githooks/check.sh` で再実行できる。
ローカルに jq が無い場合は設定と Issue の判定表、Cargo が無い場合は Rust の検査を、警告を出してスキップする。
PR の CI は両方とも必要。Rust 検査を追加する場合は [ci.yml](../../.github/workflows/ci.yml) と pre-push を合わせる。

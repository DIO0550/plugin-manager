# PLM での実装フロー

harness-core の 8 フェーズに次の手順を加える。作業種別に固有の手順は各フェーズで併用する。

## 1〜2. ゴールと分割

- 対象のコマンド、ターゲット、コンポーネント、Personal / Project のどこが変わるかを決める。
  変換・配置の仕様は [対応表](../../docs/concepts/targets.md) と [スコープ](../../docs/concepts/scopes.md) を起点に、対象の実装と照合する。
- 既存 Issue で分類が未設定のときは、既存の `bug` 等から自動決定せず、種別を提案して確認する。Epic は既存の `type:epic` を使う。
- 同じ Issue を閉じる PR と進行中の作業を調べる。独立して導入できる変更は分け、1 Issue ごとに main 向けの PR を作る。

## 3〜4. 計画と検証

- `src/main.rs` → `src/cli.rs`（Clap）→ `src/commands.rs`（dispatch）から対象のハンドラを辿る。
  変換は `src/parser/` と `src/hooks/`、配置は `src/component/` と `src/target/`、管理画面は `src/tui/` を確認する。
- 計画のレビューでは、対象外の環境・スコープへの影響と、途中失敗時に既存ファイルがどうなるかも確認する。
  ラベル、計画、採否と理由を実装者に渡す。

## 5〜6. 実装と検証

- 機能追加・不具合修正では失敗するテストを先に実行し、最小の修正で成功させてから整理する。テストの配置は [テスト規約](../../rules/testing.md) に従う。
- テストで使う HOME・設定・作業先は一時ディレクトリに隔離する。ネットワークやファイル操作を自動検証できない場合は、入力・手順・期待結果を PR に残す。
- CLI の変更では終了コード、標準出力、標準エラーも検証する。TUI の変更では [TUI の設計](../../docs/architecture/tui.md) と照合し、関連画面でキー操作と状態遷移を確かめる。
- 仕様や出力を変えたら対応する `docs/` や README を更新する。版を付けて仕様書を更新する場合は旧版を `docs/old/` へ移す。
- 依存関係を変えたら `cargo about generate --fail -o THIRD_PARTY_LICENSES.md about.md.hbs` で一覧を同期し、`cargo deny check` の結果を確認する。

## 7〜8. PR とマージ後

- フェーズ 7 の検査一覧は [pre-push の検査](../githooks/README.md) に置き換える。Rust の変更はコミット前にも整形・型検査・関連テストを実行する。
  CLI バイナリを使うテストがあるので `cargo build --locked` を `cargo test --locked` より先に行う。
- PR に変更理由、検証結果、`Closes #<番号>` を書く。CI、ハーネス、Issue の紐付けを確認し、マージは人に引き渡す。
- マージ後に判断の変更を元の Issue に追記し、[評価記録](../records/README.md) を作る。続きは別 Issue で扱う。

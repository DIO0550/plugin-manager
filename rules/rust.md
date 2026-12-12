---
paths:
  - "**/*.rs"
  - "**/Cargo.toml"
  - "**/clippy.toml"
---
# Rust の規約

Rust の規範。共通の規範（`rules/coding.md` ほか）に足すもの。

## 共通の規範の読み替え

- `rules/naming.md`「メソッド名を既存の語彙に揃える」: 値を組み立てる入口は `create` ではなく `new`。
  複数をまとめて返すものは `<返すもの>_of`（`dependencies_of`。接尾辞の `_of` は common の `of*`（接頭辞）とは別）にし、自前の関数・型の名前に
  `collect` / `Collection` を使わない（`Iterator::collect` と同じ操作に読まれる）。判定は `is_*` / `has_*`、変換は `to_*` / `into_*`
- `rules/naming.md`「ファイル名」の 1 ファイル 1 関数: `impl` のメソッドはトップレベルの関数に数えない
- `rules/coding.md`「doc に書く項目」: doc は rustdoc（`///` / `//!`）で書く。`@param` / `@returns` は使わず
  引数と戻り値を本文に書き、`Result` を返すなら `# Errors`、パニックしうるなら `# Panics` の節を置く
- テストの置き場所と名前は `rules/testing.md`「配置と命名」に従う。

## PLM のモジュールと名前

- Rust 2021 と rustfmt に従う。ファイル・モジュール・関数は `snake_case`、型は `UpperCamelCase`、定数は `SCREAMING_SNAKE_CASE`。
- Feature ごとに型と判断をまとめ、モジュールの入口を `foo.rs`、内部を `foo/` に置く。`mod.rs` は作らない。
  エントリポイントは引数の解析・処理の呼び出し・終了処理に絞る。CLI / TUI から共用する判断は対象の Feature に置く。
- `Result` 接尾辞は結果型の別名に、ドメインの成果報告は `Outcome` にする。画面の状態型は `<画面名>ScreenModel` を使う。
  例外と適用範囲は [命名規約](../docs/architecture/naming-conventions.md) を参照。

## 前提として守るもの

- 早期 return でネストを浅くする
- push 前に `cargo clippy --locked -- -D warnings` を通す
- マジックナンバーは定数にする
- 参照を優先し、変更が要るときだけ `&mut`
- `let` を基本にし、`mut` は要るときだけ
- 失敗は `Result`、伝播は `?`

## unwrap / expect

- 本番コードで `unwrap()` / `expect()` を使わない。失敗を呼び出し側へ伝える。
- テストの中では使ってよい。`expect()` には、崩れた前提が分かるメッセージを付ける

## エラーと不在

- 「見つからない」「まだ取れていない」は `Option`。やってみて駄目だったもので、呼び出し側が理由で分岐しうるなら `Result`
- エラーを `String` 1 本にしない。呼び出し側が分岐できる粒度で enum のバリアントを分け、`Display` で人が読む文にする。
  直す先が違う失敗を 1 つのバリアントにまとめない
- バリアントが持つ値は、直すために要る情報（読めなかった文字列など）に限る

## 検証込みの入口

- 検証込みの入口は `new` で、失敗しうるなら `Option` / `Result` を返す
- 自前の型を作る前に標準の型を探す（「0 が無い」だけなら `NonZeroUsize`）
- 標準の型がその値の意味まで言えないなら newtype にする。判断の軸は、その型に置き場所が要る操作があるか
- `type Score = f64;` のような別名は素の型がそのまま入り、何も狭めない。狭めるなら newtype にする

## 語彙と状態の表し方

- 語彙は `String` ではなく enum で、意味の違う数は素の `f64` ではなく別の newtype で表す
- 取りうる状態は enum のバリアントで並べ、値はそれを持つバリアントにだけ置く
  （`struct { available: bool, score: f64 }` ではなく `enum { Unavailable { reason }, Measured { score } }`）
- `match` に `_` の受け皿を置かない。網羅のためだけの `_ => unreachable!()` も書かない

## 置き場所と公開

- 値を組み立てる・判定する・変換するコードの置き場所は、その値の型の `impl`。`(String, String)` のようなタプルは、
  名前の付いていない型があるサイン
- `pub` は外から触る必要があるものだけにし、`pub(crate)` で段階を作る

## 禁止事項

- `#[allow]` などで lint を抑えない。抑えたくなったら設計を変える
- `unsafe` を使わない

## 外部プロセスを要するテスト

- 外部プロセス（言語サーバ・git など）が無い環境で走らないテストを黙って通さない。理由を書いた `#[ignore]` を付けるか、
  飛ばしたことを出力する

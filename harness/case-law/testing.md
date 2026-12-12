# 判例: テスト

以下は harness-core が名指す節を agent-harness の判例から写したもの。別のリポジトリで起きた実例なので形だけを取る。

## `test-default-input` — 確かめた入力が既定値と一致していた

規則そのものを壊すミューテーションでも、既定値のほうで結果が変わらず通ってしまう。

| 起きたこと |
|---|
| 「保存済みに戻る」の通しテストが、開いた直後の既定状態だけを見ていた |
| 通しのテストがすべて時計の開始時刻（既定値）を起点にしていた |
| 「複数選んでいる間は部品化できない」の対照を単一側だけ既定値と違えたが、複数側は既定値（インスタンス 2 つ）のままだった |
| 「凍結中でなくても `none` を返す」`removeNode` / `undo` / `redo` / `pasteNode` を、前提（選択・履歴・クリップボード）を用意せずに凍結だけで確かめようとしていた（計画検証で発覚） |

```typescript
// NG: 「ノードから artboard を辿る」規則を確かめたいのに、選んだのが先頭の artboard 配下。
// 辿る側が常に none を返すよう壊しても「選択なしは先頭」の既定で同じ答えになる
EditorState.select(state, "home-title"); // home は 1 枚目
expect(currentName(state)).toBe("home");

// OK: 既定値（先頭 = home）と違う答えになる 2 枚目の配下を選ぶ
EditorState.select(state, "settings-title");
expect(currentName(state)).toBe("settings");
```

## assert が落ちない形

```typescript
// NG: props が名前と回数しか持たないので、実装によらず常に null（絶対に落ちない）
render(<ComponentList refCounts={[{ name: "divider", count: 0 }]} />);
expect(screen.queryByText("Box")).toBeNull();

// OK: 出る側を確かめる（実装が壊れれば落ちる）
expect(screen.getByText("◆")).toBeDefined();
```

```typescript
// NG: gray-900 を指すものが 1 つも無いので、常に空を返す実装でも通る
const document = setupDocument({ title: { color: "gray-500" } });
expect(collect(document, Gray900)).toEqual([]);

// OK: 同じドキュメントに gray-900 を指すノードを 1 件置く
const document = setupDocument({
  plain: {},                      // color 未設定（既定で gray-900 に解決される）
  title: { color: "gray-900" },   // 対照
});
expect(collect(document, Gray900).map(toText)).toEqual(["title.color"]);
```

| NG | OK |
|---|---|
| `expect(queryByRole("combobox", { name: "Shadow", description: "8" })).toBeNull()` — `Shadow` の欄ごと消えても通る | `expect(getByRole("combobox", { name: "Shadow" }).getAttribute("aria-describedby")).toBeNull()` |
| `expect(rows.map((row) => row.textContent)).toEqual(["◆card×0挿入", ...])` — 並び・アイコン・使用数・ボタン文言の 4 つを同時に固定している | 行を一意に指せるラベル（`aria-label` 等）の並びだけを比べる |

「0 件なら枠を出さない」を守りたいなら、行の数ではなく**枠そのもの**を見る
（`queryAllByRole("listitem")` が空 → `queryByRole("list")` が `null`）。

## `test-partial-observation` — 観測の一部だけを比べて、残りを素通りさせる

判定(ok / deny・画面に出たか)そのものは確かめているのに、**判定と一緒に出る観測**(照会のログ・
別の規則の診断行・画面の状態)を比べていないため、誤実装がそちらへ出ても通る。design-composer では 3 件とも
実装の検証を通過した後に bot が見つけた。

| 起きたこと | 素通りした観測 |
|---|---|
| 判定表が、対象規則の警告と別の規則の error が同じファイルに出るケースを deny と読んだ。対象規則を warn に下げても 169 行すべて ok(pr-1465) | 対象規則以外の行。`[Error/` の有無をファイル単位で見ていた |
| PR と確認して通すケースが、照会を 1 件もしなくても通った(pr-1512) | 照会のログ。通過時の空ログを常に許していた |
| 3 桁の色の確定を、部品のコールバックに渡った引数だけで確かめていた(pr-1418) | 画面。一覧と欄が 6 桁に広がるか・undo で戻るかを誰も見ていなかった |

```bash
# NG: 判定が合えば終わり。照会しない誤実装でも ok になる
[ "$decision" = "$expected" ] && report ok

# OK: 判定が合ったら、ケースごとに期待する照会のログと厳密に比べる(照会なしのケースは空と比べる)
if [ "$decision" = "$expected" ] && [ "$(cat "$lookup_log")" != "$(lookup_lines "$paths")" ]; then
  decision="照会先不一致"
fi
```

```bash
# NG: ファイル内のどこかに [Error/ があれば対象規則の error とみなす
grep -qE '\[Error/' <<<"$lines" && has_error=1

# OK: 対象規則の見出しに当たらない行が混ざれば broken。重大度は対象規則の行だけで見る
[ -n "$(grep -vE "$heading" <<<"$lines")" ] && echo broken
grep -qE "\[Error/.*${heading}" <<<"$lines" && has_error=1
```

判定の分かれ目: assert が**無視している出力**(空のログ・余分な行・画面)を列挙し、誤実装がそこへ
結果を出しても通るなら穴。「空なら許す」「どれか 1 行に含まれれば十分」はこの形の入口になる。
コールバックの引数は部品の境界の観測にすぎないので、利用者に見える結果(画面・undo 後の状態)を
通しで 1 件見る。

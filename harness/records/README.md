# harness/records — マージ後の評価記録

マージされた PR 1 本につき `pr-<番号>.md` を 1 ファイル置く。
書くのは harness-core プラグインの `harness-record` スキル。
数えて手を入れるのは harness-core プラグインの `harness-growth` スキル。

**`.claude/` の下には置かない。** 記録はマージのたびに必ず 1 ファイル増えるが、
`.claude/` 配下への書き込みは編集のたびに承認を求められる。記録を残すこと自体が
目的なのに、毎回そこで人の手を止めるのは割に合わない。読み書きの頻度が高い
成果物はリポジトリの通常のフォルダに置く。

## 何のためにあるか

`rules/rule-upkeep.md`「規約の更新」は「ルールに書かれていない指摘が **2 回以上**出たら
規約の抜けとして扱う」と定めている。ここはその**回数を数えるための材料**。
指摘がレビューコメントに散っている限り横断して数えられないので、
分類タグを付けた形でマージのたびに 1 ファイル残す。

## 数え方

```bash
bash harness/records/count.sh
bash harness/records/count.sh --ratchet                                   # 常時ロードの行数と上限
HARNESS_CORE_ROOT=<harness-core のディレクトリ> bash harness/records/count.sh --shrink   # 縮める側
```

既定では分類ごとに「**最後の介入以降**の再発数」「そのうち人・bot まで届いた件数(すり抜け)」
「通算」「介入後の記録の本数」「前回置いた層」を出す。`--ratchet` は `AGENTS.md` と `paths:` の無い `rules/` の
行数を `always-loaded-cap` と突き合わせる(pre-push と CI が実行する)。`--shrink` / `--unused` は
プラグインの語彙表と装置を読むので `HARNESS_CORE_ROOT` が要る(スキルからは
`HARNESS_CORE_ROOT="${CLAUDE_PLUGIN_ROOT}"` を付けて呼ぶ)。

**すり抜けを別に数える理由**は
harness-core プラグインの `harness-record` の `templates/record.md`「出どころの語彙」。
判断の手順は `harness-growth` スキルの「Step 1」「Step 2」。

**通算ではなく再発で判断する。** 通算は単調増加するので、介入が効いたかどうかを表さない。
再発を数えられるのは、介入した回の記録に次の行が入っているため。

```markdown
- 対策済: `naming` 層=rules at pr-168
```

介入した回の記録に書く。

## 書き方

形式・層の語彙・分類の語彙は harness-core プラグインの `harness-record` の `templates/record.md`。

- 指摘 1 件 = 1 ブロック(まとめない)
- 指摘 0 件の回も記録を残す(「順調だった」もデータ)
- **過去の記録は書き換えない。** 判断が変わったら新しい記録に書く

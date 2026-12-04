# SPEC.md — 受け皿の形式仕様

## レイアウト

```
<repo>/
  READ.md          読み手プロトコル（fatrag の READ.md のコピー）
  INDEX.md         上位 index（機械生成。人手で編集しない）
  index.json       機械可読 index（機械生成）
  MANIFEST.json    ソース母集団とカバレッジ
  semantics.md     意味層（定義・スキーマ・分類軸）
  index/           下位 index（階層化した場合のみ）
    <domain>.md
  packs/
    <pack-id>.md
```

## pack の形式

Markdown + 先頭 frontmatter。

```markdown
---
id: m4-msa2
title: MSA2（MiniMax Sparse Attention 2）
parent: m4
keywords: [sparse attention, indexer, block, KV]
related: [m4-shared-kv, m4-mflashkv]
source: [src-msa2]
---

本文。1 pack だけで読める自己完結の内容にする。
定義は semantics.md を参照し、本文に重複させない。
```

必須フィールド: `id`, `title`, `keywords`, `related`, `source`
任意フィールド: `parent`（下位 index に属する場合、その index の ID）

規則:
- `id` は英小文字・数字・ハイフン、リポジトリ内で一意、内容が同じなら変えない（安定 ID）。
- ファイル名は `<id>.md`。
- 本文サイズの目安は 500〜16,000 字（典型は数千字）。意味単位を割ってまで範囲に合わせない
  （範囲外は警告であり、検証の不合格理由にはしない）。
- `related` は実在する関係だけ。双方向でなくてよいが、リンク先 ID は実在すること。
- `source` は `MANIFEST.json` のソース ID を指す。

## index の形式

`index.json`（`scripts/build_index.py` が生成）:

```json
{
  "packs": [
    {"id": "m4-msa2", "file": "packs/m4-msa2.md", "title": "...",
     "parent": "m4", "keywords": ["..."], "related": ["..."]}
  ]
}
```

`INDEX.md` は同じ情報の人間（AI）可読版。上位 index の掲載方針:
- まず `parent` を持たないエントリと下位 index へのリンクを載せる。
- 1 エントリは「タイトル + キーワード + 1 行説明」に留め、本文を転記しない。

到達可能性: どの pack も、上位 index から index リンクと `related` を辿って
3 ホップ以内に到達できなければならない。

## MANIFEST.json の形式

```json
{
  "sources": [
    {"id": "src-msa2", "locator": "原典の場所（URL / パス / 節）", "covered_by": ["m4-msa2"]}
  ]
}
```

- `covered_by` が空のソースがあってはならない（読めないソースは `"missing": true` を付け、
  その旨を構築報告に含める。この場合も `covered_by` は空のままでよいが、
  validate では警告として数える）。
- pack の `source` と manifest の `covered_by` は一致させる（build_index は照合しない。
  validate が両方向を検査する）。

## semantics.md の形式

自由形式の Markdown。最低限次を含む:
- 用語定義（出典のあるものだけ。無いものは「未定義」と書く）
- データのフィールド・単位（該当する場合）
- 分類軸（index の階層が何に従っているか）

## 検証条件（scripts/validate.py）

不合格（exit 1）:
- frontmatter 必須フィールドの欠落、ID の重複
- manifest のソース（missing を除く）がどの pack からも覆われていない
- pack の `source` と manifest の `covered_by` の不整合
- `related` / index エントリのリンク切れ
- index から到達できない pack（孤児）
- 上位 index から 4 ホップ以上かかる pack

警告（exit 0）:
- pack 本文がサイズ目安の範囲外
- missing ソースの存在

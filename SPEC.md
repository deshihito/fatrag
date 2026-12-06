# SPEC.md — 受け皿の形式仕様

## レイアウト

```
<repo>/
  READ.md          読み手プロトコル（fatrag の READ.md のコピー）
  INDEX.md         上位 index（機械生成。人手で編集しない）
  index.json       機械可読 index（機械生成）
  MANIFEST.json    ソース母集団とカバレッジ
  semantics.md     意味層（定義・スキーマ・分類軸）
  index/           下位 index（階層化した場合のみ。最大2段: <domain>.md と <domain>/<sub>.md）
    <domain>.md
    <domain>/
      <sub>.md
  packs/
    <pack-id>.md
```

## pack の形式

Markdown + 先頭 frontmatter。

```markdown
---
id: sales-orders-schema
title: 受注テーブルの定義
parent: sales
keywords: [受注, テーブル定義, スキーマ]
related: [sales-customers-schema]
source: [src-orders-table]
classification: internal
updated: 2026-12-04
---

本文。原則としてソース原文のコピー（BUILD.md の原則「原文ベタ貼り可」）。
1 pack だけで意味が成立する単位にする。
定義は semantics.md を参照し、本文に重複させない。
```

必須フィールド: `id`, `title`, `keywords`, `related`, `source`
任意フィールド:
- `parent`（下位 index に属する場合の階層パス。`<domain>` または `<domain>/<sub>` の最大2段。各セグメントは英小文字・数字・ハイフン）
- `summary`（index 掲載用の 1 行説明）
- `classification`（機密区分。`public` / `internal` / `confidential` の3値。省略時は `public` として扱う）
- `updated`（ソース側の最終更新日。`YYYY-MM-DD` 形式。実数値のスナップショットを含む pack では必須）

**後方互換**: 任意フィールドは追加フィールドであり、必須5フィールドの意味と検証条件は
従来と変わらない。任意フィールドを省略した既存の受け皿は、そのまま検証を通る。
社内運用では `classification` が必須化される（`enterprise.md`）。

規則:
- `id` は英小文字・数字・ハイフン、リポジトリ内で一意、内容が同じなら変えない（安定 ID）。
- ファイル名は `<id>.md`。
- 本文サイズの目安は 500〜16,000 字（典型は数千字）。意味単位を割ってまで範囲に合わせない
  （範囲外は警告であり、検証の不合格理由にはしない）。
- `related` は実在する関係だけ。双方向でなくてよいが、リンク先 ID は実在すること。関連先が無い場合は空配列 `[]` を明示する。
- `source` は `MANIFEST.json` のソース ID を指す。
- `classification` の値は上記3値以外を使わない。
- frontmatter の配列フィールドはインライン配列（`[a, "b, c"]`）と YAML ブロック配列（`- a`）の両方を受け付ける。

## index の形式

`index.json`（`scripts/build_index.py` または CLI の `fatrag index` が生成）:

```json
{
  "packs": [
    {"id": "sales-orders-schema", "file": "packs/sales-orders-schema.md", "title": "...",
     "parent": "sales/orders", "keywords": ["..."], "related": ["..."],
     "summary": "...", "classification": "internal", "updated": "2026-12-04"}
  ]
}
```
（`summary` / `classification` / `updated` は pack に定義がある場合のみ出力する。これにより、読み手や CLI は pack 本文を開かずに概要・機密区分・鮮度を判定できる。）

`INDEX.md` および `index/**/*.md` は同じ情報の人間（AI）可読版。階層と掲載方針:
- 第1階層（`INDEX.md`）: `parent` を持たないエントリと、第2階層（`index/<domain>.md`）へのリンクを載せる。
- 第2階層（`index/<domain>.md`）: `parent: <domain>` のエントリと、第3階層（`index/<domain>/<sub>.md`）へのリンクを載せる。
- 第3階層（`index/<domain>/<sub>.md`）: `parent: <domain>/<sub>` のエントリを載せる。
- 1 エントリは「タイトル + キーワード + 1 行説明（`summary`）」に留め、本文を転記しない。

到達可能性: どの pack も、上位 index から index リンクと `related` を辿って
3 ホップ以内に到達できなければならない。

## MANIFEST.json の形式

```json
{
  "sources": [
    {"id": "src-orders-table", "locator": "原典の場所（URL / パス / テーブル名等）",
     "covered_by": ["sales-orders-schema"],
     "sha256": "ソース内容の SHA-256（任意）",
     "fetched_at": "2026-12-04T00:00:00Z"}
  ]
}
```

- `covered_by` が空のソースがあってはならない（読めないソースは `"missing": true` を付け、
  その旨を構築報告に含める。この場合も `covered_by` は空のままでよいが、
  validate では警告として数える）。
- pack の `source` と manifest の `covered_by` は一致させる（build_index は照合しない。
  validate が両方向を検査する）。
- `sha256` / `fetched_at` は任意フィールド（後方互換: 無い manifest も検証を通る）。
  再取り込みを行う対象では両方を付け、旧 manifest との `sha256` 比較で
  追加・変更・削除を機械判定する（`BUILD.md` の再取り込み手順）。
- 機械ルールで除外したソースは、エントリを残したまま除外であることが分かる形で記録する
  （例: `"excluded": "個人情報を含む列"`）。黙って落とさない。

## semantics.md の形式

自由形式の Markdown。最低限次を含む:
- 用語定義（出典のあるものだけ。無いものは「未定義」と書く）
- データのフィールド・単位（該当する場合）
- 分類軸（index の階層が何に従っているか）

## 検証条件（scripts/validate.py）

不合格（exit 1）:
- frontmatter の解析エラー、必須フィールドの欠落、ID の重複・文字種違反・ファイル名不一致
- `parent` / `classification` / `updated` の形式違反
- manifest のソース（`missing` および `excluded` を除く）がどの pack からも覆われていない
- `excluded` ソースに `covered_by` が付いている、または pack から参照されている
- pack の `source` と manifest の `covered_by` の不整合
- `related` / index エントリ / `INDEX.md` および下位 index 内リンクのリンク切れ・受け皿外へのパス逸脱
- index から到達できない pack（孤児）
- 上位 index から 4 ホップ以上かかる pack

警告（exit 0）:
- pack 本文がサイズ目安の範囲外
- index ファイルのエントリ数が目安（60件）を超過
- `missing` ソースの存在

社内運用（`--enterprise`）での追加ゲートは `enterprise.md` に定義する。
このファイルの検証条件自体は緩和しない。

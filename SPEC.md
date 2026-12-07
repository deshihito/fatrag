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
  assets/          非テキスト原本（画像・PDF・音声・動画・表等。マルチモーダル利用時のみ）
    <asset-id>.<ext>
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
- `modality`（メディア種別。`text` / `image` / `pdf` / `audio` / `video` / `table` の6値。省略時は `text` として扱う）
- `asset`（非テキスト原本の場所。`assets/<path>` の相対パス、または `https://` / `s3://` / `gs://` 等の外部 URI。`modality` が `text` 以外の pack では必須）
- `asset_sha256`（`asset` 原本の SHA-256。64桁小文字16進数。ローカル `assets/` の場合は `fatrag validate` が実体ハッシュと照合する）
- `mime`（原本の MIME タイプ。例: `image/png`, `application/pdf`, `audio/mpeg`）
- `pages` / `duration` / `dimensions`（PDF ページ範囲・音声/動画の再生長や区間・画像解像度などの補助メタデータ）

**マルチモーダル（サイドカー pack）規則**:
- 非テキスト原本は `assets/`（または Git LFS / 外部 URI）に置き、`packs/<id>.md` 本文にはバイナリを埋め込まない。
- サイドカー pack 本文には、原本から抽出した事実だけを書く（無発明原則: 画像/PDF は OCR 全文・図表テキスト・構造化キャプション、音声/動画は `[mm:ss]` タイムスタンプ付き文字起こし、表データはスキーマと代表行）。推測で補わない。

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

`index.json`（`fatrag index` が生成）:

```json
{
  "packs": [
    {"id": "sales-orders-schema", "file": "packs/sales-orders-schema.md", "title": "...",
     "parent": "sales/orders", "keywords": ["..."], "related": ["..."],
     "summary": "...", "classification": "internal", "updated": "2026-12-04",
     "modality": "image", "asset": "assets/er-diagram.png", "mime": "image/png"}
  ]
}
```
（`summary` / `classification` / `updated` / `modality` / `asset` / `mime` は pack に定義がある場合のみ出力する。これにより、読み手や CLI は pack 本文や原本を開かずに概要・機密区分・鮮度・モダリティを判定できる。）
（`keywords` は frontmatter の値そのものに加え、`updated` がある場合は index 生成時に
日付から機械導出したトークン（ISO 日付・西暦年・英語月名・`月名 西暦年`・日・月番号）が
末尾に自動追加される。frontmatter 側は変更されない。詳細は `CLI.md` の `fatrag index` を参照。）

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

## 検証条件（`fatrag validate`）

不合格（exit 1）:
- frontmatter の解析エラー、必須フィールドの欠落、ID の重複・文字種違反・ファイル名不一致
- `parent` / `classification` / `updated` / `modality` / `asset_sha256` の形式違反
- `modality` が `text` 以外の pack で `asset` が欠落、またはローカル `asset` が `assets/` 外へ逸脱・不在・`asset_sha256` 不一致
- manifest のソース（`missing` および `excluded` を除く）がどの pack からも覆われていない
- `excluded` ソースに `covered_by` が付いている、または pack から参照されている
- pack の `source` と manifest の `covered_by` の不整合
- `related` / index エントリ / `INDEX.md` および下位 index 内リンクのリンク切れ・受け皿外へのパス逸脱
- index から到達できない pack（孤児）
- 上位 index から 4 ホップ以上かかる pack

警告（exit 0）:
- pack 本文がサイズ目安の範囲外
- index ファイルのエントリ数が目安（60件）を超過
- キーワード lint: `keywords` が3件未満、または本文中の候補語（バッククォート
  内用語・日付表記・英大文字始まりの語/連語）が title / keywords に未カバー
  （抽出規則は `CLI.md` の `fatrag validate` を参照）
- ローカル `asset` ファイルサイズが目安（10 MiB）を超過（Git LFS または外部 URI の利用を推奨）
- `missing` ソースの存在

社内運用（`--enterprise`）での追加ゲートは `enterprise.md` に定義する。
このファイルの検証条件自体は緩和しない。

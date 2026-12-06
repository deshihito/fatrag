<img src="logo/fatrag-icon.svg" width="88" alt="fatrag">

[English](README.md) | **日本語**

# fatrag

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust 2021](https://img.shields.io/badge/Rust-2021%20(single%20binary)-DEA584.svg)](src/)
[![Runtime Dependencies: Zero](https://img.shields.io/badge/Runtime%20Deps-0-brightgreen.svg)](Cargo.toml)
[![Scale: Up to 216k packs](https://img.shields.io/badge/Scale-up%20to%20216%2C000%20packs-6366F1.svg)](SPEC.md)
[![Multimodal](https://img.shields.io/badge/Multimodal-text%20%7C%20image%20%7C%20pdf%20%7C%20audio%20%7C%20video%20%7C%20table-0EA5E9.svg)](profiles/multimodal.md)

Git リポジトリ形式の RAG 知識ベース（受け皿）の構築仕様と、Rust 製の参照実装（単一バイナリ CLI）。embedding モデルは使わない。

対象は DB スキーマ、社内規程、コードベース、Wiki、非テキスト資産（画像・PDF・音声・動画・表データ）。成果物は Git リポジトリそのもので、サーバやベクトル DB は立てない。読む側の AI はリポジトリを渡され、`READ.md` の手順で参照する。CLI からも同じ手順を実行できる。MCP サーバにもランタイムにも依存しない。

## 3層モデル

| 層 | 実体 | 役割 |
|---|---|---|
| 構築仕様 | `BUILD.md` + `profiles/*.md` | エージェントに渡すと受け皿を構築する |
| 受け皿 | 構築された Git リポジトリ | `MANIFEST.json`、index、pack 群、`assets/`、semantics |
| 読み手プロトコル | `READ.md` / CLI | 読む側の辿り方 |

## 設計原則

1. **Indexer 分離**: index だけを常駐させ、pack 本文は必要なものだけ開く。
2. **階層 index**: 最大3階層。全 pack へ3ホップ以内で到達する。
3. **ページ整列 pack**: 1ファイル = 1取得単位。意味単位を割らず、500〜16,000 字の目安に収める。
4. **先読み**: frontmatter の `related` には実在する関連 pack のみを書く。
5. **原文ベタ貼り・無発明**: 要約や推測で本文を書き換えない。非テキストは抽出した事実のみを書く。
6. **機械仕事は決定的処理**: index 生成、リンク切れ、孤児、manifest 網羅性、ハッシュ照合、機密スキャンはすべてスクリプト／CLI で行う。

## Quick Start

前提: Rust（Cargo）、Git。

```bash
cargo build --release
cargo install --path .   # 任意
cargo test
```

### 受け皿の構築

プロファイル（`profiles/`）を選び、`BUILD.md` と一緒に対象コーパスをエージェントへ渡す。あわせて伝えるもの:

- 対象コーパスの場所
- 出力先リポジトリパス
- 公開範囲（public / private、社内利用の既定は private）

エージェントは `SPEC.md` に従って受け皿を生成し、`fatrag validate` が通過するまで直す。

### CLI

```bash
fatrag index <dir>                 # index.json / INDEX.md / 下位 index の機械生成
fatrag validate <dir> --enterprise --json
fatrag search <dir> --parent sales --max-classification internal --modality text 受注
fatrag get <dir> sales-orders-schema --related
fatrag get <dir> er-diagram --asset-path
fatrag ls <dir>
fatrag semantics <dir>
fatrag scan <dir>                  # 機密・PII スキャン（検出値はマスク表示）
fatrag diff <old-manifest.json> <new-manifest.json>
```

## マルチモーダル

非テキスト資産は `assets/`（原本または外部 URI）+ `packs/<id>.md`（サイドカー pack）として同じ受け皿に入る。詳細は `profiles/multimodal.md`。

```yaml
---
id: er-diagram
title: 受注 ER 図
parent: sales/orders
keywords: [受注, ER図, テーブル関連]
related: [sales-orders-schema]
source: [src-er-diagram]
classification: internal
modality: image
asset: assets/er.png
asset_sha256: <64-char-lowercase-sha256>
mime: image/png
---
```

- サイドカー本文には、OCR 全文・図表ラベル・タイムスタンプ付き文字起こしなど、原本から抽出した事実のみを書く。
- 読み手はまずサイドカーを読み、必要な時だけ `fatrag get --asset-path` で原本を開く（2段階ロード）。
- `fatrag validate` が検査する: `assets/` 外へのパストラバーサル拒否、ファイル実在、SHA-256 照合、10 MiB 超過警告（Git LFS / 外部 URI 推奨）。

## 規模

| 指標 | 目安 |
|---|---|
| 1 pack | 500〜16,000 字（典型は数千字。範囲外は警告のみ） |
| 上位 index | 4,000 トークン以内・60 エントリ以内 |
| 実用圏 | 20,000〜30,000 pack |
| 天井 | 60 分岐 × 3 階層 = 216,000 pack |
| 動的層との境界 | リアルタイム集計・在庫残高・売上ランキング等は受け皿に入れず、決定的クエリ層（SQL / API）へ分ける（`BUILD.md`） |

## ファイル

### 仕様

| ファイル | 役割 |
|---|---|
| `BUILD.md` | 構築仕様（Step 0〜7） |
| `SPEC.md` | 形式仕様（レイアウト、frontmatter、`index.json`、マルチモーダル、検証条件） |
| `READ.md` | 読み手プロトコル原版。構築時に受け皿のルートへ配置する |
| `CLI.md` | CLI のコマンド・一致定義・終了コード |
| `enterprise.md` | 社内運用の拡張仕様（private 既定、機密区分、機密ゲート、監査） |

### プロファイル（`profiles/`）

コア手順への差分のみを定義する。

| ファイル | 対象 |
|---|---|
| `docs-code.md` | 社内文書・仕様書・コード |
| `database.md` | 関係DB スキーマ・コード表・業務マスタ |
| `wiki-kb.md` | Wiki・ナレッジベース・チケット |
| `multimodal.md` | 画像・PDF・音声・動画・表データ |

### 実装（`src/`）とテスト

| ファイル | 機能 |
|---|---|
| `frontmatter.rs` | frontmatter パーサ（BOM/CRLF、インライン／ブロック配列）・共通バリデータ |
| `index.rs` | `index.json`、`INDEX.md`、下位 index の機械生成 |
| `validate.rs` | 構造、リンク切れ、孤児、到達性、MANIFEST、asset SHA-256、`--enterprise` 検証 |
| `search.rs` | 決定的キーワード検索（`--parent` / `--max-classification` / `--modality` / `--json`） |
| `get.rs` | pack、`--related`、`--asset-path` の取得 |
| `scan.rs` | 認証情報・秘密鍵・PII のスキャン（値マスク表示） |
| `diff.rs` | `MANIFEST.json` の sha256 差分 |
| `cli.rs` / `main.rs` | CLI エントリポイント |
| `tests/integration_test.rs` | 結合・単体テスト（`cargo test`） |

ロゴは `logo/`（`fatrag-icon.svg`、`fatrag-logo.svg`、`fatrag-logo-dark.svg`）。

## Enterprise

社内・機密データを扱う場合は `enterprise.md` に従う。

- 受け皿は既定で private。閲覧権限は Git ホスト側のリポジトリ権限で制御する。
- `--enterprise` 検証では全 pack に `classification`（public / internal / confidential）の明示を必須化する。`search` / `get` では `--max-classification` で上限を絞れる。
- `fatrag scan` が API キー・秘密鍵・トークン・個人情報パターンを push 前に検出し、値はマスクして報告する。
- `parent`・`id`・`asset`・index リンクはすべて、ディレクトリ外への逸脱を拒否する。

## Roadmap

- 完成実例 `examples/db-mini`（ダミー社内DB）の追加
- `fatrag init` / `manifest` / `import` の実装と、GitHub Releases による配布

## ライセンス

MIT（`LICENSE`）

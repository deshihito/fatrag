<div align="center">

# fatrag

**Embedding モデルもベクトル DB も使わない、Git リポジトリ形式の大規模 RAG 受け皿・構築仕様**

*A deterministic, embedding-free, Git-native RAG knowledge receptacle specification & reference toolkit for LLMs.*

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust 2021](https://img.shields.io/badge/Rust-2021%20(single%20binary)-DEA584.svg)](src/)
[![Runtime Dependencies: Zero](https://img.shields.io/badge/Runtime%20Deps-0-brightgreen.svg)](Cargo.toml)
[![Scale: Up to 216k packs](https://img.shields.io/badge/Scale-up%20to%20216%2C000%20packs-6366F1.svg)](SPEC.md)
[![Multimodal](https://img.shields.io/badge/Multimodal-text%20%7C%20image%20%7C%20pdf%20%7C%20audio%20%7C%20video%20%7C%20table-0EA5E9.svg)](profiles/multimodal.md)

[Why fatrag?](#why-fatrag) · [Architecture](#architecture) · [Quick Start](#quick-start) · [Multimodal](#multimodal-support) · [Specifications](#specifications--files) · [Enterprise & Security](#enterprise--security)

</div>

---

**fatrag** は、DB スキーマ・社内規程・コードベース・Wiki・非テキスト資産（画像・PDF・音声・動画・表データ）を、**embedding モデルなしで LLM に装着できる Git リポジトリ形式の知識ベース（受け皿）** として構築・検証・検索するためのオープン仕様と参照実装です。

常駐サーバもベクトル DB も必要ありません。成果物はプレーンな Git リポジトリそのものであり、読む側の AI はリポジトリを渡されるだけで `READ.md` の手順に従って即座に知識を参照できます。ローカル環境では **Rust 製の単一バイナリ CLI `fatrag`**（[`CLI.md`](CLI.md) / [`src/`](src/)）から同じ手順を高速かつ決定的に実行でき、MCP サーバにもランタイムにも依存しません。

---

## Why fatrag?

| 観点 | 従来のベクトル DB RAG | fatrag |
|---|---|---|
| **インフラ** | Embedding API + ベクトル DB + 検索サーバ | **Git リポジトリのみ**（常駐プロセス不要） |
| **検索の再現性** | 類似度スコア依存（モデル更新で結果が変動） | **決定的**（NFKC + casefold 部分一致 / AND、スコア付けなし） |
| **情報劣化** | チャンク分割・要約による文脈欠落 | **原文ベタ貼り**（1 pack = 意味が完結する単位、無発明原則） |
| **検証と差分管理** | 網羅性・リンク切れの機械検証が困難 | `MANIFEST.json` + `fatrag validate` で**カバレッジ・到達性・機密を機械検証** |
| **バージョン管理 / 権限** | 専用 DB 側で別途実装が必要 | **Git の履歴・PR レビュー・リポジトリ権限**をそのまま活用 |
| **マルチモーダル** | マルチモーダル embedding モデルに依存 | `assets/` 原本 + Markdown サイドカー pack の **2 段階遅延ロード** |

---

## Architecture

fatrag は **構築仕様（`BUILD.md`）**・**受け皿（Git リポジトリ）**・**読み手プロトコル（`READ.md`）** の 3 層モデルで構成されます。

```mermaid
flowchart LR
  subgraph Build["1. 構築層"]
    B["BUILD.md<br/>+ profiles/*.md"]
    S["ソース資産<br/>DB / 文書 / コード / メディア"]
  end

  subgraph Repo["2. 受け皿（Git リポジトリ）"]
    M["MANIFEST.json<br/>母集団・カバレッジ"]
    I1["INDEX.md / index.json<br/>上位 index（60件以内）"]
    I2["index/&lt;domain&gt;/*.md<br/>下位 index（最大3階層）"]
    P["packs/*.md<br/>原文 pack / サイドカー pack"]
    A["assets/*<br/>非テキスト原本 / 外部 URI"]
    SEM["semantics.md<br/>用語・分類・定義"]
    I1 --> I2 --> P
    P -.->|asset| A
  end

  subgraph Read["3. 読み手層"]
    R["READ.md / CLI"]
    LLM["LLM / Agent"]
  end

  S --> B --> Repo
  Repo --> R --> LLM
```

### 設計原則

1. **Indexer 分離**: 軽い index（`INDEX.md`）だけを常駐させ、必要な pack 本文だけをオンデマンドで開く。
2. **最大 3 階層の index**: `INDEX.md` → `index/<domain>.md` → `index/<domain>/<sub>.md` → `packs/<id>.md`。全 pack へ 3 ホップ以内で到達。
3. **ページ整列 pack**: 1 ファイル = 1 取得単位。意味単位を割らず、500〜16,000 字の目安に収める。
4. **先読み（`related`）**: frontmatter の `related` に実在する関連 pack のみを記載し、並列取得を可能にする。
5. **原文ベタ貼り・無発明**: 要約や推測で本文を書き換えない。非テキストは抽出した事実のみを記載する。
6. **機械仕事はスクリプト**: index 生成・リンク切れ・孤児・manifest 網羅性・ハッシュ照合・機密スキャンはすべて決定的スクリプトで実行する。

---

## Quick Start

### 前提条件

- **Rust（Cargo）** — `cargo build --release` で単一バイナリ `target/release/fatrag` を生成（実行時ランタイム不要）
- **Git**

### 1. ビルド

```bash
cargo build --release
# 必要に応じて PATH へインストール:
cargo install --path .
```

### 2. AI エージェントで受け皿を構築する

対象コーパスに合うプロファイル（[`profiles/`](profiles/)）を選び、[`BUILD.md`](BUILD.md) と一緒にコーディングエージェント（Claude Code / Codex / Devin 等）へ渡します。

- 対象コーパスの場所（DB ダンプ、ドキュメント群、コード、メディア等）
- 出力先リポジトリパス
- 公開範囲（`public` / `private`、社内利用の既定は `private`）

エージェントは [`SPEC.md`](SPEC.md) に従って `MANIFEST.json`・`packs/`・`semantics.md`・`READ.md` を生成し、`fatrag validate` がすべて通過するまで自動で修復します。

### 3. `fatrag` CLI で生成・検証・検索する

構築済みの受け皿ディレクトリ `<receptacle-dir>` に対して、ネイティブバイナリで高速に実行できます。

```bash
# index.json / INDEX.md / 最大3階層の下位 index/**/*.md を機械生成
fatrag index <receptacle-dir>

# 構造・リンク・3ホップ到達性・MANIFEST網羅性・asset整合性・機密ゲートを検証
fatrag validate <receptacle-dir> --enterprise --json

# 決定的キーワード検索（NFKC + casefold、AND一致、ドメイン・機密区分・モダリティ絞り込み）
fatrag search <receptacle-dir> --parent sales --max-classification internal --modality text 受注

# pack 本文と関連 pack の取得（--asset-path で非テキスト原本パス/URIを取得）
fatrag get <receptacle-dir> sales-orders-schema --related
fatrag get <receptacle-dir> er-diagram --asset-path

# INDEX.md / semantics.md の表示
fatrag ls <receptacle-dir>
fatrag semantics <receptacle-dir>

# 機密情報・PII の決定的スキャン（検出値はマスク表示）
fatrag scan <receptacle-dir>

# 新旧 MANIFEST.json の sha256 差分判定（増分更新用）
fatrag diff <old-manifest.json> <new-manifest.json>
```

### 4. テストスイートの実行

```bash
cargo test
```

---

## Multimodal Support

画像・PDF・音声・動画・表データも、embedding を使わずに **`assets/`（原本または外部 URI）＋ `packs/<id>.md`（サイドカー pack）** として同じ受け皿へ統合できます（詳細: [`profiles/multimodal.md`](profiles/multimodal.md)）。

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

- **サイドカー本文**: OCR 全文・図表ラベル・`[mm:ss]` タイムスタンプ付き文字起こしなど、原本から抽出した事実のみを記載。
- **2 段階遅延ロード**: 読み手はまずサイドカー本文を読み、視覚・聴覚確認が必要な時だけ `fatrag get --asset-path` 等で原本を開く。
- **決定的検証**: `fatrag validate` が `assets/` 外へのパストラバーサル拒否、ファイル実在、SHA-256 照合、10 MiB 超過警告（Git LFS / 外部 URI 推奨）を自動検査。

---

## Scale & Boundaries

| 指標 | 仕様上の目安 |
|---|---|
| **1 pack のサイズ** | 500〜16,000 字（典型は数千字。範囲外は警告のみで不合格にしない） |
| **上位 index（`INDEX.md`）** | 4,000 tokens 以内・60 エントリ以内を常駐前提 |
| **実用圏** | 約 20,000〜30,000 pack |
| **仕様上の理論上限** | `60 分岐 × 3 階層 = 216,000 pack`（全 pack 3 ホップ以内） |
| **動的クエリとの境界** | リアルタイム集計・在庫残高・売上ランキング等は受け皿に入れず、決定的クエリ層（SQL / API）へ分離（[`BUILD.md`](BUILD.md)） |

---

## Specifications & Files

### コア仕様

| ファイル | 役割 |
|---|---|
| [`BUILD.md`](BUILD.md) | 受け皿の構築仕様（Step 0〜7、無発明・原文ベタ貼り・動的層境界） |
| [`SPEC.md`](SPEC.md) | 受け皿の形式仕様（レイアウト、frontmatter、`index.json`、マルチモーダル、検証条件） |
| [`READ.md`](READ.md) | 読み手プロトコル原版（構築時に受け皿のルートへそのまま配置） |
| [`CLI.md`](CLI.md) | CLI `fatrag` のコマンド・一致定義・終了コード仕様 |
| [`enterprise.md`](enterprise.md) | 社内運用向け拡張仕様（private 既定、機密区分、機密ゲート、監査） |

### 対象別プロファイル（[`profiles/`](profiles/)）

コア手順（`BUILD.md`）に対する差分のみを定義しています。

| プロファイル | 対象 |
|---|---|
| [`profiles/docs-code.md`](profiles/docs-code.md) | 社内文書・仕様書・ソースコードリポジトリ |
| [`profiles/database.md`](profiles/database.md) | 関係 DB スキーマ・コード表・業務マスタ |
| [`profiles/wiki-kb.md`](profiles/wiki-kb.md) | Wiki・ナレッジベース・チケット |
| [`profiles/multimodal.md`](profiles/multimodal.md) | 画像・PDF・音声・動画・表データ |

### Rust 実装（[`src/`](src/)）とテスト（[`tests/`](tests/)）

| ファイル | 機能 |
|---|---|
| [`src/frontmatter.rs`](src/frontmatter.rs) | 厳密 frontmatter パーサ（BOM/CRLF・インライン/ブロック配列対応）・共通バリデータ |
| [`src/index.rs`](src/index.rs) | `index.json`、`INDEX.md`、最大 3 階層の下位 `index/**/*.md` の機械生成 |
| [`src/validate.rs`](src/validate.rs) | 構造・リンク切れ・孤児・3 ホップ到達性・MANIFEST・asset SHA-256・`--enterprise` 検証 |
| [`src/search.rs`](src/search.rs) | 決定的キーワード検索（`--parent` / `--max-classification` / `--modality` / `--json`） |
| [`src/get.rs`](src/get.rs) | pack・`--related`・`--asset-path` の取得（`--max-classification` 対応） |
| [`src/scan.rs`](src/scan.rs) | 認証情報・秘密鍵・PII パターンの決定的スキャン（値マスク表示） |
| [`src/diff.rs`](src/diff.rs) | 新旧 `MANIFEST.json` の `sha256` 差分判定 |
| [`src/cli.rs`](src/cli.rs) / [`src/main.rs`](src/main.rs) | 単一バイナリ CLI エントリポイント（`index` / `validate` / `scan` / `diff` / `ls` / `search` / `get` / `semantics`） |
| [`tests/integration_test.rs`](tests/integration_test.rs) | Rust 結合・単体テストスイート（`cargo test`） |

---

## Enterprise & Security

社内・機密データを扱う場合は [`enterprise.md`](enterprise.md) に従います。

- **Private 既定**: 受け皿リポジトリは既定で `private` とし、閲覧権限は Git ホスト側のリポジトリ権限で制御します。
- **機密区分（`classification`）**: `--enterprise` 検証では全 pack に `public` / `internal` / `confidential` の明示を必須化し、`fatrag search` / `fatrag get` で `--max-classification` による上限フィルタを強制できます。
- **機密ゲート（`fatrag scan`）**: API キー・秘密鍵・アクセストークン・個人情報パターンを push 前に機械検出し、検出値はマスクして報告します。
- **パストラバーサル対策**: `parent`・`id`・`asset`・index リンクのすべてでディレクトリ外への逸脱を拒否します。

---

## Roadmap

- ダミー社内 DB を題材にした完成リポジトリ実例（`examples/db-mini`）の追加
- `fatrag init` / `fatrag manifest` / `fatrag import` 構築補助サブコマンドの実装と GitHub Releases によるクロスプラットフォーム配布

---

## Contributing

Issue や Pull Request を歓迎します。仕様変更や実装修正を行う場合は、`cargo test` がすべて通過することを確認してください。

## License

[MIT License](LICENSE) — Copyright (c) 2026 deshihito

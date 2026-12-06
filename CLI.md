# CLI.md — Rust 製 CLI `fatrag` の仕様

fatrag の構築と読みを、シェルから実行するための CLI の仕様。
この文書が CLI の動作の正であり、実装はこの文書に従う。

## 位置づけ

- 実体は **Rust 製の単一バイナリ `fatrag`**。実行にランタイムもインタプリタも要らない。
- 配布は GitHub Releases のビルド済みバイナリ（Windows / macOS / Linux）が正道。
  利用者はビルドしない。cargo でのソースビルドは開発者向けの副経路。
- CLI は `BUILD.md` の手順と `READ.md` のプロトコルの機械化である。
  CLI の内部でしか定義されていない動作を持たない。全コマンドに対応する
  手作業の手順が `BUILD.md` / `READ.md` にあること。
- MCP には依存しない。シェルでコマンドを実行できるエージェントであれば、
  ローカルでもクラウドでも同じに使える。CLI の薄いラッパとして外部で
  MCP 化することは妨げないが、仕様と実例は MCP を前提にしない。

## 制約

- 常駐プロセス（デーモン）を持たない。コマンドは実行のたびに起動して終了する。
- 設定ファイルを持たない。指定はすべて引数で行う。
- 状態は受け皿のファイル群（`MANIFEST.json` / `index.json` / `INDEX.md` /
  `semantics.md` / `packs/`）だけに置く。隠れた状態を持たない。
- 受け皿の形式は Markdown + JSON のみとし、人が目で読んで直せる形を崩さない。

## 実装方針

- 依存クレートは最小に絞る。標準ライブラリで足りないのは JSON、SHA-256、
  正規表現程度であり、採用するクレートはその範囲に限定する。
- 依存バージョンは `Cargo.lock` で固定する。
- CLI フレームワークは使わず、引数解釈は標準の範囲で書く。
- `scripts/`（Python、標準ライブラリのみ）は **仕様の参照実装** として併置する。
  Rust CLI と参照実装は同じ入力に対して同じ出力を返すこと
  （`index` の生成物と `validate` の合否・内訳）を、テストで担保する。
  片方だけにしか無い動作を作らない。

## 共通規則

- 書式: `fatrag <command> [options] <args>`
- 出力は既定で人が読めるテキスト。`--json` を付けると機械可読な JSON を
  標準出力に出す（対応コマンドは各コマンドの定義に明記）。
- 終了コード:
  - `0`: 成功
  - `1`: 処理は完了したが不合格・不一致・対象が見つからない等の結果エラー
  - `2`: 使い方のエラー（引数不足、不正な値、対象ディレクトリが受け皿でない）
- エラーメッセージは標準エラー出力に出す。
- 受け皿ディレクトリの指定は、断りのない限り「受け皿のルート」を指す。

## 構築側コマンド

### `fatrag init <dir> [--profile <name>]`

- 入力: 作成先ディレクトリ。`--profile` で `profiles/` のプロファイル名を指定できる。
- 動作: 受け皿の雛形を作る（`packs/` と `index/` のディレクトリ、空の
  `MANIFEST.json`、`semantics.md` の骨格、`READ.md` のコピー）。
  プロファイル指定時は、そのプロファイルの差分表を構築メモとして配置する。
- 出力: 作成したファイルの一覧。
- 終了コード: 成功 `0`。既に受け皿が存在するディレクトリでは上書きせず `2`。

### `fatrag manifest <src> -o <dir>`

- 入力: 対象コーパスの場所（パスまたは URL）。`-o` は受け皿ディレクトリ。
- 動作: ソースを全件列挙し、各項目の `sha256` と `fetched_at` を記録した
  `MANIFEST.json` の骨格を生成する（`BUILD.md` Step 0 に対応）。
  `covered_by` は空で出力し、Step 3 で埋める。
- 出力: ソース総数と、機械ルールで除外した項目の一覧。`--json` 対応。
- 終了コード: 成功 `0`。ソースに到達できない場合は `2`、
  一部が読めない場合は該当項目を `missing` として記録した上で `0`
  （欠落は構築報告で扱う）。

### `fatrag import <dir> <source-file> --id <id> [--title <title>]`

- 入力: 受け皿ディレクトリ、取り込むソースファイル、pack の安定 ID。
- 動作: ソース原文をそのまま本文にした pack を `packs/<id>.md` として作り、
  frontmatter の骨格（`id` / `source` は確定値、`title` / `keywords` /
  `related` は未記入であることが分かる形）を付ける（`BUILD.md` Step 3 に対応）。
  本文の書き換え・要約は行わない。
- 出力: 作成した pack のパス。
- 終了コード: 成功 `0`。同じ ID の pack が既にある場合は上書きせず `2`。

### `fatrag index <dir>`

- 入力: 受け皿ディレクトリ。
- 動作: pack の frontmatter から `index.json` と `INDEX.md`、および下位 index を
  機械生成する（`BUILD.md` Step 4 に対応。参照実装は `scripts/build_index.py`）。
- 出力: index した pack 数と下位 index 数。
- 終了コード: 成功 `0`。frontmatter の解析に失敗した pack がある場合は `1`
  （該当ファイル名を標準エラーに出す）。

### `fatrag validate <dir> [--enterprise]`

- 入力: 受け皿ディレクトリ。`--enterprise` で社内運用ゲートを追加する。
- 動作: `SPEC.md` の検証条件を全て検査する（`BUILD.md` Step 5 に対応。
  参照実装は `scripts/validate.py`）。`--enterprise` 時は `enterprise.md` の
  追加ゲート（機密スキャン、`classification` 必須化）も検査する。
- 出力: pack 数、ソース数、警告一覧、失敗一覧。`--json` 対応。
- 終了コード: 全ゲート通過（警告のみ含む）で `0`、不合格が1件でもあれば `1`。

### `fatrag scan <dir>`

- 入力: 受け皿ディレクトリ。
- 動作: 受け皿全体を機密パターン（APIキー・トークンらしい文字列、
  パスワードに相当する列、個人情報パターン）で走査する（`enterprise.md`、参照実装は `scripts/scan.py`）。
  `validate --enterprise` の内部でも同じ走査を行う。
- 出力: 検出箇所（ファイル、行、パターンの種類）。値はマスクして表示する。
  `--json` 対応。
- 終了コード: 検出0件で `0`、検出があれば `1`。

### `fatrag diff <old-manifest> <new-manifest>`

- 入力: 旧・新 2つの `MANIFEST.json` のパス。
- 動作: ソース ID と `sha256` を比較し、追加・変更・削除されたソースの一覧を出す
  （`BUILD.md` の再取り込み手順に対応。参照実装は `scripts/diff_manifest.py`）。
- 出力: 区分ごとのソース ID 一覧。`--json` 対応。
- 終了コード: 差分が無ければ `0`、差分があれば `0`（差分はエラーではない）。
  入力が manifest として読めない場合は `2`。

## 読み側コマンド

読み側は `READ.md` のプロトコルをローカルで実行するためのものである。
どのコマンドも、対象を受け皿ディレクトリとして読み取り専用で動作する。

### `fatrag ls <dir>`

- 動作: `INDEX.md` の内容を標準出力に出す（`READ.md` 手順1に対応）。
- 終了コード: 成功 `0`。`INDEX.md` が無ければ `2`。

### `fatrag search <dir> [--json] [--parent <prefix>] [--max-classification <level>] [--modality <type>] [--] <keyword...>`

- 入力: 1つ以上のキーワード。
  - `--parent <prefix>`: 指定したドメインまたはサブドメイン配下の pack のみに絞り込む（`<prefix>` 完全一致または `<prefix>/...`）。
  - `--max-classification <level>`: 指定した機密区分（`public` / `internal` / `confidential`）以下の pack のみに絞り込む。
  - `--modality <type>`: 指定したメディア種別（`text` / `image` / `pdf` / `audio` / `video` / `table`）の pack のみに絞り込む（省略された pack は `text` 扱い）。
  - `--`: 以降をすべて検索キーワードとして扱う（`-` で始まる語を検索する場合）。
- 動作: `index.json` の `title` / `keywords` に対する決定的なキーワード一致で
  候補 pack を返す（`READ.md` 手順1〜2の探索に対応。参照実装は `scripts/search.py`）。
  embedding は使わない。
  下位 index に属する pack は、その所属も併せて返す。
- 一致の定義（実装はこれ以外をしてはならない）:
  - 正規化は、検索語・`title`・`keywords` の各要素のすべてに対して
    Unicode NFKC 正規化と casefold のみを行う。分かち書き、形態素解析、
    stemming、カナ変換は行わない。
  - 1つの検索語は、正規化後の文字列が `title` またはいずれか1つの
    `keywords` 要素の中に部分文字列として含まれればヒットとする
    （完全一致ではない。複数要素にまたがる一致はヒットとしない）。
  - 複数の検索語は AND とする。すべての検索語がヒットした pack だけを返す。
    OR が必要な場合はコマンドを分けて実行する。
  - 正規化後に空文字列になる検索語は使い方のエラーとする。
- 出力: 候補 pack の ID、タイトル、キーワード、所属 index を、
  `index.json` における出現順のまま返す。スコア付けや並べ替えはしない。
  `--json` 対応（`{"packs": [...]}` の形で、要素は `index.json` のエントリそのもの）。
- 終了コード: 候補があれば `0`、候補が0件なら `1`、
  `index.json` が無い・読めない場合と引数エラーは `2`。

### `fatrag get <dir> <pack-id> [--related] [--max-classification <level>] [--asset-path]`

- 入力: pack の安定 ID。`--max-classification` を指定すると権限を超える pack の取得を拒否する。`--asset-path` を付けると本文の代わりに `asset` の解決済みローカルパス（または外部 URI）だけを出力する。
- 動作: 指定 pack の本文（frontmatter を含む）を標準出力に出す
  （`READ.md` 手順2に対応。参照実装は `scripts/get.py`）。`--related` を付けると、frontmatter の
  `related` 先の pack も続けて出す（手順3の先読み）。
- 出力: pack 本文。`--related` 時は pack ごとに区切って出す。
- 終了コード: 成功 `0`。ID が存在しない・権限超過の場合は `1`。

### `fatrag semantics <dir>`

- 動作: `semantics.md` の内容を標準出力に出す（`READ.md` 手順4に対応）。
- 終了コード: 成功 `0`。ファイルが無ければ `2`。

## やらないこと

- サーバ機能、API 提供、ベクトル検索（embedding）の同梱
- MCP サーバとしての実装
- 認証機能（アクセス制御はリポジトリ権限に委ねる。`enterprise.md`）
- 受け皿ファイル群以外の場所への状態の保存

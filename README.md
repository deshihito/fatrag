<img src="logo/fatrag-icon.svg" width="88" alt="fatrag">

**English** | [日本語](README.ja.md)

# fatrag

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust 2021](https://img.shields.io/badge/Rust-2021%20(single%20binary)-DEA584.svg)](src/)
[![Runtime Dependencies: Zero](https://img.shields.io/badge/Runtime%20Deps-0-brightgreen.svg)](Cargo.toml)
[![Scale: Up to 216k packs](https://img.shields.io/badge/Scale-up%20to%20216%2C000%20packs-6366F1.svg)](SPEC.md)
[![Multimodal](https://img.shields.io/badge/Multimodal-text%20%7C%20image%20%7C%20pdf%20%7C%20audio%20%7C%20video%20%7C%20table-0EA5E9.svg)](profiles/multimodal.md)

Build specification for a Git-repository-format RAG knowledge base (a "receptacle"), plus a Rust reference implementation (single-binary CLI). No embedding model is used.

Targets: DB schemas, internal regulations, codebases, wikis, and non-text assets (images, PDFs, audio, video, tabular data). The deliverable is the Git repository itself; no server or vector DB is run. A reading AI is handed the repository and follows `READ.md` to consult it. The same procedure can be run from the CLI. There is no dependency on an MCP server or a runtime.

## Three-layer model

| Layer | Artifact | Role |
|---|---|---|
| Build specification | `BUILD.md` + `profiles/*.md` | Hand it to an agent and it builds a receptacle |
| Receptacle | The built Git repository | `MANIFEST.json`, indexes, packs, `assets/`, semantics |
| Reader protocol | `READ.md` / CLI | How the reading side traverses the receptacle |

## Design principles

1. **Indexer separation**: only the index stays resident; pack bodies are opened on demand.
2. **Hierarchical index**: at most 3 levels. Every pack is reachable within 3 hops.
3. **Page-aligned packs**: one file = one retrieval unit. Semantic units are not split; packs target 500–16,000 characters.
4. **Prefetch**: frontmatter `related` lists only related packs that actually exist.
5. **Verbatim text, no invention**: body text is not rewritten by summary or guesswork. For non-text assets, only extracted facts are recorded.
6. **Mechanical work is deterministic**: index generation, broken links, orphans, manifest coverage, hash checks, and secret scanning are all done by the CLI.

## Quick Start

Requirements: Rust (Cargo), Git.

```bash
cargo build --release
cargo install --path .   # optional
cargo test
```

### Building a receptacle

Pick a profile (`profiles/`), and hand it to an agent together with `BUILD.md` and the target corpus. Also provide:

- The location of the target corpus
- The output repository path
- Visibility (public / private; the default for internal use is private)

The agent generates a receptacle following `SPEC.md` and fixes it until `fatrag validate` passes.

### CLI

```bash
fatrag init <dir> --profile database   # scaffold a receptacle (READ.md / profiles embedded)
fatrag manifest <src> -o <dir>         # generate a MANIFEST.json skeleton (sha256 + fetched_at)
fatrag import <dir> <source-file> --id <id>   # import a source verbatim as a pack skeleton
fatrag index <dir>                 # generate index.json / INDEX.md / sub-indexes
fatrag validate <dir> --enterprise --json
fatrag suggest <dir> <pack-id>     # keyword candidates for a pack (deterministic rules)
fatrag search <dir> --parent sales --max-classification internal --modality text orders
fatrag get <dir> sales-orders-schema --related
fatrag get <dir> er-diagram --asset-path
fatrag ls <dir>
fatrag semantics <dir>
fatrag scan <dir>                  # secret / PII scan (detected values are masked)
fatrag diff <old-manifest.json> <new-manifest.json>
```

## Multimodal

Non-text assets go into the same receptacle as `assets/` (the original file or an external URI) plus `packs/<id>.md` (a sidecar pack). See `profiles/multimodal.md`.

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

- A sidecar body records only facts extracted from the original: full OCR text, diagram labels, timestamped transcripts, and similar.
- The reader reads the sidecar first and opens the original via `fatrag get --asset-path` only when needed (two-stage loading).
- `fatrag validate` checks: rejection of path traversal outside `assets/`, file existence, SHA-256 match, and a warning for files over 10 MiB (Git LFS or an external URI is recommended).

## Scale

| Metric | Guideline |
|---|---|
| One pack | 500–16,000 characters (typically a few thousand; out of range is a warning only) |
| Top-level index | Within 4,000 tokens and 60 entries |
| Practical range | 20,000–30,000 packs |
| Ceiling | 60 branches × 3 levels = 216,000 packs |
| Boundary with the dynamic layer | Real-time aggregation, inventory levels, sales rankings, and similar data do not go into a receptacle; they are split off to a deterministic query layer (SQL / API) (`BUILD.md`) |

## Files

### Specifications

| File | Role |
|---|---|
| `BUILD.md` | Build specification (Steps 0–7) |
| `SPEC.md` | Format specification (layout, frontmatter, `index.json`, multimodal, validation rules) |
| `READ.md` | The reader protocol master copy. Placed at the receptacle root at build time |
| `CLI.md` | CLI commands, matching definitions, exit codes |
| `enterprise.md` | Extension specification for internal use (private by default, classification, secret gate, audit) |

### Profiles (`profiles/`)

Each profile defines only its differences from the core procedure.

| File | Target |
|---|---|
| `docs-code.md` | Internal documents, specifications, code |
| `database.md` | Relational DB schemas, code tables, business master data |
| `wiki-kb.md` | Wikis, knowledge bases, tickets |
| `multimodal.md` | Images, PDFs, audio, video, tabular data |

### Implementation (`src/`) and tests

| File | Function |
|---|---|
| `frontmatter.rs` | Frontmatter parser (BOM/CRLF, inline and block arrays) and shared validators |
| `index.rs` | Generation of `index.json`, `INDEX.md`, and sub-indexes |
| `build_cmds.rs` | Build-side commands: `init` / `manifest` / `import` / `suggest` |
| `lint.rs` | Deterministic keyword-candidate extraction shared by `validate` (keyword lint) and `suggest` |
| `validate.rs` | Structure, broken links, orphans, reachability, MANIFEST, asset SHA-256, `--enterprise` validation, keyword lint warnings |
| `search.rs` | Deterministic keyword search (`--parent` / `--max-classification` / `--modality` / `--json`); `--partial` ranks by IDF-weighted matched terms, `--expand` adds PMI co-occurrence query expansion (max 2 terms per query term, weight 0.3), `--excerpt <budget>` packs matching sentences from the top packs into a token budget |
| `get.rs` | Retrieval of packs, `--related`, and `--asset-path` |
| `scan.rs` | Scanning for credentials, private keys, and PII (values masked) |
| `diff.rs` | sha256 diff of `MANIFEST.json` files |
| `cli.rs` / `main.rs` | CLI entry points |
| `tests/integration_test.rs` | Integration and unit tests (`cargo test`) |

The logo is in `logo/` (`fatrag-icon.svg`, `fatrag-logo.svg`, `fatrag-logo-dark.svg`).

## Enterprise

For internal or confidential data, follow `enterprise.md`.

- Receptacles are private by default. Read access is controlled by the Git host's repository permissions.
- `--enterprise` validation requires an explicit `classification` (public / internal / confidential) on every pack. `search` and `get` can cap it with `--max-classification`.
- `fatrag scan` detects API keys, private keys, tokens, and personal-information patterns before push, and reports values masked.
- `parent`, `id`, `asset`, and index links all reject traversal outside their directory.

## Example

`examples/db-mini` is a completed miniature receptacle (dummy internal DB,
database profile, `classification: internal` on every pack):
`fatrag validate examples/db-mini --enterprise` passes with no warnings.

## Distribution

Prebuilt binaries for Linux / macOS / Windows are attached to GitHub
Releases for tags `v*` (built by `.github/workflows/release.yml`).

## Roadmap

- No open items at the moment. Previously listed items — the `db-mini`
  example, `fatrag init` / `manifest` / `import` / `suggest`, CI, and
  GitHub Releases distribution — are implemented.

## License

MIT (`LICENSE`)

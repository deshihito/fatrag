# examples/db-mini — a completed miniature receptacle (dummy internal DB)

A small, complete fatrag receptacle built from a dummy internal database,
following the `database` profile. Everything here is fictional.

Layout:

- `sources/` — the three source artifacts (2 DDL files, 1 code-table CSV)
- `packs/` — 4 packs. Bodies are the source text copied verbatim
  (schema packs and the relation pack), or the full code table
  (`master-codes`)
- `MANIFEST.json` — generated with `fatrag manifest sources -o .`, then
  `covered_by` filled in by hand (BUILD.md Step 3). `sha256` /
  `fetched_at` are the values recorded at generation time
- `semantics.md` — term definitions, field units, classification axis
- `index.json` / `INDEX.md` / `index/` — generated with
  `fatrag index examples/db-mini` and committed as-is

Verify it:

```bash
fatrag validate examples/db-mini --enterprise   # -> OK
fatrag search examples/db-mini 受注 テーブル
fatrag get examples/db-mini sales-orders-schema --related
```

All packs carry `classification: internal`, so the receptacle itself is a
worked example of the enterprise gate in `enterprise.md`.

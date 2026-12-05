#!/usr/bin/env python3
"""Search index.json by deterministic keyword matching (CLI.md `search`).

Usage: python3 scripts/search.py <receptacle-dir> [--json] <keyword...>

Matching (CLI.md is the authority):
- Normalize the query terms, each pack's title, and each keyword element
  with Unicode NFKC + casefold only. No tokenizing, stemming, or kana
  conversion.
- A term hits when its normalized form is a substring of the normalized
  title or of any single keyword element (matches never span elements).
- Multiple terms are AND: a pack is returned only if every term hits.
- Results keep index.json order. No scoring or reordering.

Exit codes: 0 = at least one candidate, 1 = no candidates,
2 = usage error or index.json missing/unreadable.
Standard library only.
"""
import json
import sys
import unicodedata
from pathlib import Path


def normalize(text):
    return unicodedata.normalize("NFKC", text).casefold()


def term_hits(term, pack):
    if term in normalize(pack.get("title", "")):
        return True
    return any(term in normalize(kw) for kw in pack.get("keywords", []))


def main():
    args = sys.argv[1:]
    as_json = "--json" in args
    args = [a for a in args if a != "--json"]
    if len(args) < 2:
        print("usage: search.py <receptacle-dir> [--json] <keyword...>",
              file=sys.stderr)
        return 2
    root = Path(args[0])
    terms = []
    for raw in args[1:]:
        term = normalize(raw)
        if not term:
            print(f"error: keyword normalizes to empty: {raw!r}",
                  file=sys.stderr)
            return 2
        terms.append(term)

    index_path = root / "index.json"
    try:
        index = json.loads(index_path.read_text(encoding="utf-8"))
        packs = index["packs"]
    except (OSError, ValueError, KeyError, TypeError) as e:
        print(f"error: cannot read {index_path}: {e}", file=sys.stderr)
        return 2

    hits = [p for p in packs if all(term_hits(t, p) for t in terms)]

    if as_json:
        print(json.dumps({"packs": hits}, ensure_ascii=False, indent=2))
    else:
        for p in hits:
            line = f"- {p['id']}: {p.get('title', '')}"
            kw = ", ".join(p.get("keywords", []))
            if kw:
                line += f" （keywords: {kw}）"
            if p.get("parent"):
                line += f" [index: {p['parent']}]"
            print(line)
    return 0 if hits else 1


if __name__ == "__main__":
    sys.exit(main())

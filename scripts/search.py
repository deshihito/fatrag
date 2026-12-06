#!/usr/bin/env python3
"""Search index.json by deterministic keyword matching (CLI.md `search`).

Usage:
    python3 scripts/search.py <receptacle-dir> [--json] [--parent <prefix>]
                              [--max-classification <level>] [--modality <type>]
                              [--] <keyword...>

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

sys.path.insert(0, str(Path(__file__).parent))
from frontmatter import CLASSIFICATION_RANK, CLASSIFICATIONS, MODALITIES


def normalize(text):
    return unicodedata.normalize("NFKC", text).casefold()


def term_hits(term, pack):
    title = pack.get("title", "")
    if not isinstance(title, str):
        raise TypeError("pack title must be a string")
    if term in normalize(title):
        return True
    keywords = pack.get("keywords", [])
    if not isinstance(keywords, list) or not all(isinstance(k, str) for k in keywords):
        raise TypeError("pack keywords must be a list of strings")
    return any(term in normalize(kw) for kw in keywords)


def _matches_parent(pack, prefix):
    parent = pack.get("parent") or ""
    return parent == prefix or parent.startswith(prefix + "/")


def _allowed_classification(pack, max_rank):
    cls = pack.get("classification") or "public"
    rank = CLASSIFICATION_RANK.get(cls)
    if rank is None:
        return False
    return rank <= max_rank


def _matches_modality(pack, modality):
    pack_mod = pack.get("modality") or "text"
    return pack_mod == modality


def _parse_args(argv):
    as_json = False
    parent_prefix = None
    max_cls = None
    modality = None
    positional = []
    i = 0
    end_of_opts = False
    while i < len(argv):
        arg = argv[i]
        if end_of_opts:
            positional.append(arg)
            i += 1
            continue
        if arg == "--":
            end_of_opts = True
            i += 1
            continue
        if arg == "--json":
            as_json = True
            i += 1
            continue
        if arg == "--parent":
            if i + 1 >= len(argv):
                raise ValueError("--parent requires a value")
            parent_prefix = argv[i + 1]
            i += 2
            continue
        if arg == "--max-classification":
            if i + 1 >= len(argv):
                raise ValueError("--max-classification requires a value")
            max_cls = argv[i + 1]
            if max_cls not in CLASSIFICATIONS:
                raise ValueError(
                    f"invalid classification '{max_cls}' (allowed: {', '.join(CLASSIFICATIONS)})"
                )
            i += 2
            continue
        if arg == "--modality":
            if i + 1 >= len(argv):
                raise ValueError("--modality requires a value")
            modality = argv[i + 1]
            if modality not in MODALITIES:
                raise ValueError(
                    f"invalid modality '{modality}' (allowed: {', '.join(MODALITIES)})"
                )
            i += 2
            continue
        if arg.startswith("-"):
            raise ValueError(f"unknown option '{arg}'")
        positional.append(arg)
        i += 1
    return positional, as_json, parent_prefix, max_cls, modality


def main(argv=None):
    raw_args = list(sys.argv[1:] if argv is None else argv)
    try:
        positional, as_json, parent_prefix, max_cls, modality = _parse_args(raw_args)
    except ValueError as e:
        print(f"error: {e}", file=sys.stderr)
        return 2

    if len(positional) < 2:
        print(
            "usage: search.py <receptacle-dir> [--json] [--parent <prefix>] "
            "[--max-classification <level>] [--modality <type>] [--] <keyword...>",
            file=sys.stderr,
        )
        return 2

    root = Path(positional[0])
    terms = []
    for raw in positional[1:]:
        term = normalize(raw)
        if not term:
            print(f"error: keyword normalizes to empty: {raw!r}", file=sys.stderr)
            return 2
        terms.append(term)

    index_path = root / "index.json"
    try:
        index = json.loads(index_path.read_text(encoding="utf-8"))
        if not isinstance(index, dict) or not isinstance(index.get("packs"), list):
            raise TypeError("index.json must contain a 'packs' list")
        packs = index["packs"]
        max_rank = CLASSIFICATION_RANK[max_cls] if max_cls else None
        hits = []
        for p in packs:
            if not isinstance(p, dict) or not isinstance(p.get("id"), str):
                raise TypeError("invalid pack entry in index.json")
            if parent_prefix is not None and not _matches_parent(p, parent_prefix):
                continue
            if max_rank is not None and not _allowed_classification(p, max_rank):
                continue
            if modality is not None and not _matches_modality(p, modality):
                continue
            if all(term_hits(t, p) for t in terms):
                hits.append(p)
    except (OSError, ValueError, KeyError, TypeError) as e:
        print(f"error: cannot read {index_path}: {e}", file=sys.stderr)
        return 2

    if as_json:
        print(json.dumps({"packs": hits}, ensure_ascii=False, indent=2))
    else:
        for p in hits:
            mod = p.get("modality")
            mod_tag = f" [{mod}]" if mod and mod != "text" else ""
            line = f"- {p['id']}: {p.get('title', '')}{mod_tag}"
            kw = ", ".join(p.get("keywords", []))
            if kw:
                line += f" （keywords: {kw}）"
            if p.get("parent"):
                line += f" [index: {p['parent']}]"
            print(line)
    return 0 if hits else 1


if __name__ == "__main__":
    sys.exit(main())

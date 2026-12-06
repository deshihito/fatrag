#!/usr/bin/env python3
"""Compare two MANIFEST.json files by source id and sha256 (CLI.md `diff`).

Usage: python3 scripts/diff_manifest.py <old-manifest> <new-manifest> [--json]

Exit codes: 0 = success (with or without diff), 2 = usage or manifest read error.
Standard library only.
"""
import json
import sys
from pathlib import Path


def _load_manifest(path):
    data = json.loads(Path(path).read_text(encoding="utf-8"))
    if not isinstance(data, dict) or not isinstance(data.get("sources"), list):
        raise ValueError("manifest must contain a 'sources' list")
    by_id = {}
    for s in data["sources"]:
        if not isinstance(s, dict) or not isinstance(s.get("id"), str):
            raise ValueError("each source entry must have a string 'id'")
        by_id[s["id"]] = s
    return by_id


def diff_manifests(old_sources, new_sources):
    old_ids = set(old_sources)
    new_ids = set(new_sources)
    added = sorted(new_ids - old_ids)
    removed = sorted(old_ids - new_ids)
    modified = []
    unchanged = []
    for sid in sorted(old_ids & new_ids):
        old_s = old_sources[sid]
        new_s = new_sources[sid]
        old_hash = old_s.get("sha256")
        new_hash = new_s.get("sha256")
        old_excl = bool(old_s.get("excluded"))
        new_excl = bool(new_s.get("excluded"))
        old_miss = bool(old_s.get("missing"))
        new_miss = bool(new_s.get("missing"))
        if old_hash != new_hash or old_excl != new_excl or old_miss != new_miss:
            modified.append(sid)
        else:
            unchanged.append(sid)
    return {
        "added": added,
        "modified": modified,
        "removed": removed,
        "unchanged": unchanged,
    }


def main(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    as_json = False
    positional = []
    for arg in args:
        if arg == "--json":
            as_json = True
        elif arg.startswith("-"):
            print(f"error: unknown option '{arg}'", file=sys.stderr)
            return 2
        else:
            positional.append(arg)

    if len(positional) != 2:
        print("usage: diff_manifest.py <old-manifest> <new-manifest> [--json]", file=sys.stderr)
        return 2

    try:
        old_sources = _load_manifest(positional[0])
        new_sources = _load_manifest(positional[1])
    except (OSError, ValueError, TypeError) as e:
        print(f"error: cannot read manifest: {e}", file=sys.stderr)
        return 2

    result = diff_manifests(old_sources, new_sources)
    if as_json:
        print(json.dumps(result, ensure_ascii=False, indent=2))
    else:
        for key in ("added", "modified", "removed"):
            items = result[key]
            print(f"{key} ({len(items)}):")
            for sid in items:
                print(f"  - {sid}")
        print(f"unchanged ({len(result['unchanged'])})")
    return 0


if __name__ == "__main__":
    sys.exit(main())

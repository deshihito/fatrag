#!/usr/bin/env python3
"""Deterministic validation of a fatrag receptacle.

Usage: python3 scripts/validate.py <receptacle-dir>

Exit 1 on hard failures, exit 0 with warnings allowed.
Standard library only.
"""
import json
import os
import re
import sys
from collections import deque
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from frontmatter import parse_pack

REQUIRED = ["id", "title", "keywords", "related", "source"]
SIZE_MIN, SIZE_MAX = 500, 16000
MAX_HOPS = 3


def as_list(v):
    if v is None:
        return []
    return v if isinstance(v, list) else [v]


def md_links(text):
    return re.findall(r"\]\(([^)]+\.md)\)", text)


def main():
    if len(sys.argv) != 2:
        print("usage: validate.py <receptacle-dir>", file=sys.stderr)
        return 2
    root = Path(sys.argv[1])
    failures, warnings = [], []

    # ---- packs ----
    packs = {}
    for path in sorted((root / "packs").glob("*.md")):
        fm, body = parse_pack(path.read_text(encoding="utf-8"))
        for field in REQUIRED:
            if not fm.get(field):
                failures.append(f"{path.name}: missing frontmatter field '{field}'")
        pid = fm.get("id")
        if pid in packs:
            failures.append(f"duplicate pack id: {pid}")
        if pid and path.name != f"{pid}.md":
            failures.append(f"{path.name}: filename does not match id '{pid}'")
        packs[pid] = {"fm": fm, "body": body, "file": f"packs/{path.name}"}
        if not (SIZE_MIN <= len(body) <= SIZE_MAX):
            warnings.append(f"{pid}: body size {len(body)} chars outside {SIZE_MIN}-{SIZE_MAX}")

    # ---- related links ----
    for pid, p in packs.items():
        for rel in as_list(p["fm"].get("related")):
            if rel not in packs:
                failures.append(f"{pid}: related link to missing pack '{rel}'")

    # ---- manifest coverage, both directions ----
    manifest_path = root / "MANIFEST.json"
    if not manifest_path.exists():
        failures.append("MANIFEST.json missing")
        sources = {}
    else:
        data = json.loads(manifest_path.read_text(encoding="utf-8"))
        sources = {s["id"]: s for s in data.get("sources", [])}
    for sid, s in sources.items():
        if s.get("missing"):
            warnings.append(f"source {sid}: marked missing")
            continue
        covered = s.get("covered_by", [])
        if not covered:
            failures.append(f"source {sid}: not covered by any pack")
        for pid in covered:
            if pid not in packs:
                failures.append(f"source {sid}: covered_by missing pack '{pid}'")
            elif sid not in as_list(packs[pid]["fm"].get("source")):
                failures.append(f"source {sid}: covered_by '{pid}' but pack does not list it in source")
    for pid, p in packs.items():
        for sid in as_list(p["fm"].get("source")):
            if sid not in sources:
                failures.append(f"{pid}: source '{sid}' not in MANIFEST.json")
            elif pid not in sources[sid].get("covered_by", []):
                failures.append(f"{pid}: lists source '{sid}' but manifest covered_by does not include it")

    # ---- index consistency ----
    index_path = root / "index.json"
    if not index_path.exists():
        failures.append("index.json missing (run build_index.py)")
        indexed_ids = set()
    else:
        idx = json.loads(index_path.read_text(encoding="utf-8"))
        indexed_ids = {e["id"] for e in idx.get("packs", [])}
        for e in idx.get("packs", []):
            if not (root / e["file"]).exists():
                failures.append(f"index entry {e['id']}: file missing {e['file']}")
    for pid in packs:
        if pid not in indexed_ids:
            failures.append(f"{pid}: pack not in index.json")

    # ---- reachability from INDEX.md (file-level BFS) ----
    def resolve(base_file, link):
        return os.path.normpath(str(Path(base_file).parent / link))

    file_of_pack = {p["file"]: pid for pid, p in packs.items()}
    dist = {}
    queue = deque()
    if (root / "INDEX.md").exists():
        queue.append(("INDEX.md", 0))
        seen_files = {"INDEX.md"}
        pack_dist = {}
        while queue:
            cur, d = queue.popleft()
            text = (root / cur).read_text(encoding="utf-8")
            for link in md_links(text):
                target = resolve(cur, link)
                if target in file_of_pack:
                    pid = file_of_pack[target]
                    if pid not in pack_dist or d + 1 < pack_dist[pid]:
                        pack_dist[pid] = d + 1
                        # follow related links from this pack
                        for rel in as_list(packs[pid]["fm"].get("related")):
                            if rel in packs and (rel not in pack_dist or d + 2 < pack_dist[rel]):
                                pack_dist[rel] = d + 2
                elif target not in seen_files and (root / target).exists():
                    seen_files.add(target)
                    queue.append((target, d + 1))
        dist = pack_dist
    else:
        failures.append("INDEX.md missing (run build_index.py)")

    for pid in packs:
        if pid not in dist:
            failures.append(f"{pid}: unreachable from INDEX.md (orphan)")
        elif dist[pid] > MAX_HOPS:
            failures.append(f"{pid}: {dist[pid]} hops from INDEX.md (max {MAX_HOPS})")

    # ---- report ----
    for w in warnings:
        print(f"WARN: {w}")
    for f in failures:
        print(f"FAIL: {f}")
    print(f"packs={len(packs)} sources={len(sources)} warnings={len(warnings)} failures={len(failures)}")
    if failures:
        return 1
    print("OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())

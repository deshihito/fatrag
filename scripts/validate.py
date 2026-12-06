#!/usr/bin/env python3
"""Deterministic validation of a fatrag receptacle.

Usage: python3 scripts/validate.py <receptacle-dir> [--enterprise] [--json]

Exit 0 on pass (warnings allowed), exit 1 on failures, exit 2 on usage error.
Standard library only.
"""
import hashlib
import json
import os
import re
import sys
from collections import deque
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from frontmatter import (
    CLASSIFICATIONS,
    EXTERNAL_URI_PREFIXES,
    MODALITIES,
    SHA256_RE,
    FrontmatterError,
    as_list,
    is_valid_date,
    is_valid_id,
    parse_pack,
    parse_parent_segments,
)
from scan import scan_receptacle

REQUIRED_NONEMPTY = ("id", "title", "keywords", "source")
REQUIRED_ALLOW_EMPTY = ("related",)
SIZE_MIN, SIZE_MAX = 500, 16000
MAX_HOPS = 3
MAX_INDEX_ENTRIES = 60
ASSET_WARN_BYTES = 10 * 1024 * 1024  # 10 MiB


def _sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def md_links(text):
    return re.findall(r"\]\(([^)]+\.md)\)", text)


def _resolve_in_root(root_resolved, base_file, link):
    rel = os.path.normpath(str(Path(base_file).parent / link))
    target_path = (root_resolved / rel).resolve()
    if not target_path.is_relative_to(root_resolved):
        return None, rel
    norm_rel = target_path.relative_to(root_resolved).as_posix()
    return target_path, norm_rel


def validate_receptacle(root, enterprise=False):
    root = Path(root)
    root_resolved = root.resolve()
    failures, warnings = [], []

    # ---- packs ----
    packs = {}
    pack_records = []
    for path in sorted((root / "packs").glob("*.md")):
        try:
            fm, body = parse_pack(path.read_text(encoding="utf-8"), strict=True)
        except (OSError, UnicodeDecodeError, FrontmatterError) as e:
            failures.append(f"{path.name}: frontmatter parse error: {e}")
            continue

        for field in REQUIRED_NONEMPTY:
            if not fm.get(field):
                failures.append(f"{path.name}: missing frontmatter field '{field}'")
        for field in REQUIRED_ALLOW_EMPTY:
            if field not in fm:
                failures.append(f"{path.name}: missing frontmatter field '{field}'")

        pid = fm.get("id")
        if pid:
            if not is_valid_id(pid):
                failures.append(f"{path.name}: invalid id '{pid}' (must match [a-z0-9-]+)")
            if path.name != f"{pid}.md":
                failures.append(f"{path.name}: filename does not match id '{pid}'")

        parent = fm.get("parent")
        if parent:
            if parse_parent_segments(parent) is None:
                failures.append(
                    f"{path.name}: invalid parent '{parent}' "
                    "(must be '<domain>' or '<domain>/<sub>' with [a-z0-9-] segments)"
                )

        classification = fm.get("classification")
        if classification:
            if classification not in CLASSIFICATIONS:
                failures.append(
                    f"{path.name}: invalid classification '{classification}' "
                    f"(allowed: {', '.join(CLASSIFICATIONS)})"
                )
        elif enterprise:
            failures.append(f"{path.name}: missing required 'classification' in enterprise mode")

        updated = fm.get("updated")
        if updated and not is_valid_date(updated):
            failures.append(f"{path.name}: invalid updated date '{updated}' (expected YYYY-MM-DD)")

        modality = fm.get("modality")
        if modality and modality not in MODALITIES:
            failures.append(
                f"{path.name}: invalid modality '{modality}' "
                f"(allowed: {', '.join(MODALITIES)})"
            )

        asset = fm.get("asset")
        asset_sha = fm.get("asset_sha256")
        if asset_sha and not SHA256_RE.match(str(asset_sha)):
            failures.append(f"{path.name}: invalid asset_sha256 '{asset_sha}' (expected 64 lowercase hex chars)")

        if modality and modality != "text" and not asset:
            failures.append(f"{path.name}: non-text modality '{modality}' requires 'asset' field")

        if asset:
            if not any(asset.startswith(pfx) for pfx in EXTERNAL_URI_PREFIXES):
                assets_root = (root_resolved / "assets").resolve()
                asset_path = (root_resolved / asset).resolve()
                if not asset_path.is_relative_to(assets_root):
                    failures.append(
                        f"{path.name}: asset '{asset}' must reside inside assets/ directory"
                    )
                elif not asset_path.is_file():
                    failures.append(f"{path.name}: asset file missing '{asset}'")
                else:
                    if asset_sha and SHA256_RE.match(str(asset_sha)):
                        actual_sha = _sha256_file(asset_path)
                        if actual_sha != asset_sha:
                            failures.append(
                                f"{path.name}: asset_sha256 mismatch for '{asset}' "
                                f"(expected {asset_sha}, got {actual_sha})"
                            )
                    asset_size = asset_path.stat().st_size
                    if asset_size > ASSET_WARN_BYTES:
                        warnings.append(
                            f"{pid or path.name}: asset '{asset}' is {asset_size} bytes "
                            f"(>{ASSET_WARN_BYTES}; consider Git LFS or external URI)"
                        )

        record = {"id": pid, "fm": fm, "body": body, "file": f"packs/{path.name}", "name": path.name}
        pack_records.append(record)

        if pid:
            if pid in packs:
                failures.append(f"duplicate pack id: {pid}")
            else:
                packs[pid] = record

        label = pid or path.name
        if not (SIZE_MIN <= len(body) <= SIZE_MAX):
            warnings.append(f"{label}: body size {len(body)} chars outside {SIZE_MIN}-{SIZE_MAX}")

    # ---- related links ----
    for rec in pack_records:
        label = rec["id"] or rec["name"]
        for rel in as_list(rec["fm"].get("related")):
            if rel not in packs:
                failures.append(f"{label}: related link to missing pack '{rel}'")

    # ---- manifest coverage, both directions ----
    manifest_path = root / "MANIFEST.json"
    sources = {}
    excluded_count = 0
    if not manifest_path.exists():
        failures.append("MANIFEST.json missing")
    else:
        try:
            data = json.loads(manifest_path.read_text(encoding="utf-8"))
            if not isinstance(data, dict) or not isinstance(data.get("sources", []), list):
                raise ValueError("MANIFEST.json must contain a 'sources' list")
            for s in data.get("sources", []):
                if not isinstance(s, dict) or "id" not in s:
                    failures.append("MANIFEST.json: source entry missing 'id'")
                    continue
                if s["id"] in sources:
                    failures.append(f"MANIFEST.json: duplicate source id '{s['id']}'")
                    continue
                sources[s["id"]] = s
        except (OSError, ValueError, TypeError) as e:
            failures.append(f"MANIFEST.json unreadable: {e}")

    for sid, s in sources.items():
        if s.get("missing"):
            warnings.append(f"source {sid}: marked missing")
            continue
        if s.get("excluded"):
            excluded_count += 1
            if s.get("covered_by"):
                failures.append(f"source {sid}: marked excluded but still has covered_by")
            continue
        covered = s.get("covered_by", [])
        if not covered:
            failures.append(f"source {sid}: not covered by any pack")
        for pid in covered:
            if pid not in packs:
                failures.append(f"source {sid}: covered_by missing pack '{pid}'")
            elif sid not in as_list(packs[pid]["fm"].get("source")):
                failures.append(f"source {sid}: covered_by '{pid}' but pack does not list it in source")

    for rec in pack_records:
        pid = rec["id"]
        label = pid or rec["name"]
        for sid in as_list(rec["fm"].get("source")):
            if sid not in sources:
                failures.append(f"{label}: source '{sid}' not in MANIFEST.json")
            elif sources[sid].get("excluded"):
                failures.append(f"{label}: references excluded source '{sid}'")
            elif pid and pid not in sources[sid].get("covered_by", []):
                failures.append(f"{label}: lists source '{sid}' but manifest covered_by does not include it")

    # ---- index consistency ----
    index_path = root / "index.json"
    indexed_ids = set()
    if not index_path.exists():
        failures.append("index.json missing (run build_index.py)")
    else:
        try:
            idx = json.loads(index_path.read_text(encoding="utf-8"))
            if not isinstance(idx, dict) or not isinstance(idx.get("packs"), list):
                raise ValueError("index.json must contain a 'packs' list")
            for e in idx["packs"]:
                eid = e.get("id")
                efile = e.get("file", "")
                indexed_ids.add(eid)
                target_path = (root_resolved / efile).resolve()
                if not target_path.is_relative_to(root_resolved):
                    failures.append(f"index entry {eid}: file escapes receptacle '{efile}'")
                elif not target_path.is_file():
                    failures.append(f"index entry {eid}: file missing {efile}")
        except (OSError, ValueError, TypeError) as e:
            failures.append(f"index.json unreadable: {e}")

    for pid in packs:
        if pid not in indexed_ids:
            failures.append(f"{pid}: pack not in index.json")

    # ---- reachability from INDEX.md (unified index + related BFS) ----
    file_of_pack = {p["file"]: pid for pid, p in packs.items()}
    pack_dist = {}
    if (root / "INDEX.md").is_file():
        queue = deque([("file", "INDEX.md", 0)])
        seen_files = {"INDEX.md"}
        while queue:
            kind, cur, d = queue.popleft()
            if kind == "file":
                text = (root_resolved / cur).read_text(encoding="utf-8")
                links = md_links(text)
                if len(links) > MAX_INDEX_ENTRIES:
                    warnings.append(f"{cur}: {len(links)} entries exceeds recommended max {MAX_INDEX_ENTRIES}")
                for link in links:
                    target_path, norm_rel = _resolve_in_root(root_resolved, cur, link)
                    if target_path is None:
                        failures.append(f"{cur}: link escapes receptacle '{link}'")
                        continue
                    if not target_path.is_file():
                        failures.append(f"{cur}: broken link '{link}'")
                        continue
                    if norm_rel in file_of_pack:
                        pid = file_of_pack[norm_rel]
                        if pid not in pack_dist or d + 1 < pack_dist[pid]:
                            pack_dist[pid] = d + 1
                            queue.append(("pack", pid, d + 1))
                    elif norm_rel not in seen_files:
                        seen_files.add(norm_rel)
                        queue.append(("file", norm_rel, d + 1))
            else:
                pid = cur
                if d > pack_dist.get(pid, d):
                    continue
                for rel in as_list(packs[pid]["fm"].get("related")):
                    if rel in packs and (rel not in pack_dist or d + 1 < pack_dist[rel]):
                        pack_dist[rel] = d + 1
                        queue.append(("pack", rel, d + 1))
    else:
        failures.append("INDEX.md missing (run build_index.py)")

    for pid in packs:
        if pid not in pack_dist:
            failures.append(f"{pid}: unreachable from INDEX.md (orphan)")
        elif pack_dist[pid] > MAX_HOPS:
            failures.append(f"{pid}: {pack_dist[pid]} hops from INDEX.md (max {MAX_HOPS})")

    # ---- enterprise secret/PII gate ----
    if enterprise:
        for finding in scan_receptacle(root):
            failures.append(
                f"scan: {finding['file']}:{finding['line']} [{finding['pattern']}] {finding['masked']}"
            )

    return {
        "ok": not failures,
        "packs": len(packs),
        "sources": len(sources),
        "excluded": excluded_count,
        "warnings": warnings,
        "failures": failures,
    }


def main(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    enterprise = False
    as_json = False
    positional = []
    for arg in args:
        if arg == "--enterprise":
            enterprise = True
        elif arg == "--json":
            as_json = True
        elif arg.startswith("-"):
            print(f"error: unknown option '{arg}'", file=sys.stderr)
            return 2
        else:
            positional.append(arg)

    if len(positional) != 1:
        print("usage: validate.py <receptacle-dir> [--enterprise] [--json]", file=sys.stderr)
        return 2

    root = Path(positional[0])
    if not root.is_dir() or not (root / "packs").is_dir():
        print(f"error: not a fatrag receptacle directory: {root}", file=sys.stderr)
        return 2

    result = validate_receptacle(root, enterprise=enterprise)
    if as_json:
        print(json.dumps(result, ensure_ascii=False, indent=2))
    else:
        for w in result["warnings"]:
            print(f"WARN: {w}")
        for f in result["failures"]:
            print(f"FAIL: {f}")
        print(
            f"packs={result['packs']} sources={result['sources']} "
            f"excluded={result['excluded']} warnings={len(result['warnings'])} "
            f"failures={len(result['failures'])}"
        )
        if result["ok"]:
            print("OK")
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())

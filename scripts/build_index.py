#!/usr/bin/env python3
"""Generate index.json, INDEX.md and hierarchical index/**/*.md from pack frontmatter.

Usage: python3 scripts/build_index.py <receptacle-dir>

Supports up to 3 levels of index hierarchy:
- Level 1: INDEX.md (packs with no parent + links to top-level domains)
- Level 2: index/<domain>.md (packs with parent=<domain> + links to sub-domains)
- Level 3: index/<domain>/<sub>.md (packs with parent=<domain>/<sub>)

Deterministic: entries are sorted by id, index/ is rebuilt cleanly on each run.
Standard library only.
"""
import json
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from frontmatter import FrontmatterError, as_list, parse_pack, parse_parent_segments


def load_packs(root):
    packs = []
    errors = []
    for path in sorted((root / "packs").glob("*.md")):
        try:
            fm, _ = parse_pack(path.read_text(encoding="utf-8"), strict=True)
        except (OSError, UnicodeDecodeError, FrontmatterError) as e:
            errors.append(f"{path.name}: {e}")
            continue

        parent = fm.get("parent") or None
        if parent is not None and parse_parent_segments(parent) is None:
            errors.append(
                f"{path.name}: invalid parent '{parent}' "
                "(must be '<domain>' or '<domain>/<sub>' with [a-z0-9-] segments)"
            )
            continue

        entry = {
            "id": fm.get("id") or path.stem,
            "file": f"packs/{path.name}",
            "title": fm.get("title", ""),
            "parent": parent,
            "keywords": as_list(fm.get("keywords")),
            "related": as_list(fm.get("related")),
        }
        if fm.get("summary"):
            entry["summary"] = fm["summary"]
        if fm.get("classification"):
            entry["classification"] = fm["classification"]
        if fm.get("updated"):
            entry["updated"] = fm["updated"]
        if fm.get("modality"):
            entry["modality"] = fm["modality"]
        if fm.get("asset"):
            entry["asset"] = fm["asset"]
        if fm.get("mime"):
            entry["mime"] = fm["mime"]
        packs.append(entry)

    packs.sort(key=lambda p: p["id"])
    return packs, errors


def entry_line(p, prefix=""):
    kw = ", ".join(p["keywords"])
    mod = p.get("modality")
    mod_tag = f" [{mod}]" if mod and mod != "text" else ""
    line = f"- [{p['title']}]({prefix}{p['file']}){mod_tag}"
    if p.get("summary"):
        line += f" — {p['summary']}"
    if kw:
        line += f" （keywords: {kw}）"
    return line


def _safe_write(base_dir, rel_path, content):
    base_resolved = base_dir.resolve()
    target = (base_dir / rel_path).resolve()
    if not target.is_relative_to(base_resolved):
        raise ValueError(f"path escapes index directory: {rel_path}")
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(content, encoding="utf-8")


def main(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    if len(args) != 1 or args[0].startswith("-"):
        print("usage: build_index.py <receptacle-dir>", file=sys.stderr)
        return 2

    root = Path(args[0])
    if not root.is_dir() or not (root / "packs").is_dir():
        print(f"error: not a fatrag receptacle directory: {root}", file=sys.stderr)
        return 2

    packs, errors = load_packs(root)
    if errors:
        for err in errors:
            print(f"error: {err}", file=sys.stderr)
        return 1

    (root / "index.json").write_text(
        json.dumps({"packs": packs}, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )

    top_packs = []
    # domains[d] = {"packs": [...], "subs": {sub: [...]}}
    domains = {}
    for p in packs:
        parent = p["parent"]
        if not parent:
            top_packs.append(p)
            continue
        segs = parent.split("/")
        dom = domains.setdefault(segs[0], {"packs": [], "subs": {}})
        if len(segs) == 1:
            dom["packs"].append(p)
        else:
            dom["subs"].setdefault(segs[1], []).append(p)

    lines = ["# INDEX", ""]
    for p in top_packs:
        lines.append(entry_line(p))
    if top_packs and domains:
        lines.append("")
    for d in sorted(domains):
        dom = domains[d]
        total = len(dom["packs"]) + sum(len(v) for v in dom["subs"].values())
        lines.append(f"- [{d}](index/{d}.md) — 下位 index（{total} packs）")
    lines.append("")
    (root / "INDEX.md").write_text("\n".join(lines), encoding="utf-8")

    index_dir = root / "index"
    if index_dir.exists():
        shutil.rmtree(index_dir)

    sub_index_count = 0
    if domains:
        index_dir.mkdir(exist_ok=True)
        for d, dom in sorted(domains.items()):
            dlines = [f"# INDEX: {d}", ""]
            for p in dom["packs"]:
                dlines.append(entry_line(p, prefix="../"))
            if dom["packs"] and dom["subs"]:
                dlines.append("")
            for sub, members in sorted(dom["subs"].items()):
                dlines.append(f"- [{d}/{sub}]({d}/{sub}.md) — 下位 index（{len(members)} packs）")
            dlines.append("")
            _safe_write(index_dir, f"{d}.md", "\n".join(dlines))
            sub_index_count += 1

            for sub, members in sorted(dom["subs"].items()):
                slines = [f"# INDEX: {d}/{sub}", ""]
                for p in members:
                    slines.append(entry_line(p, prefix="../../"))
                slines.append("")
                _safe_write(index_dir, f"{d}/{sub}.md", "\n".join(slines))
                sub_index_count += 1

    print(f"indexed {len(packs)} packs, {sub_index_count} sub-indexes")
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Generate index.json, INDEX.md and index/<parent>.md from pack frontmatter.

Usage: python3 scripts/build_index.py <receptacle-dir>

Deterministic: entries are sorted by id, files are rewritten wholesale.
Standard library only.
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from frontmatter import parse_pack


def load_packs(root):
    packs = []
    for path in sorted((root / "packs").glob("*.md")):
        fm, _ = parse_pack(path.read_text(encoding="utf-8"))
        packs.append({
            "id": fm.get("id", path.stem),
            "file": f"packs/{path.name}",
            "title": fm.get("title", ""),
            "parent": fm.get("parent") or None,
            "keywords": fm.get("keywords", []),
            "related": fm.get("related", []),
            "summary": fm.get("summary", ""),
        })
    packs.sort(key=lambda p: p["id"])
    return packs


def entry_line(p, prefix=""):
    kw = ", ".join(p["keywords"])
    line = f"- [{p['title']}]({prefix}{p['file']})"
    if p["summary"]:
        line += f" — {p['summary']}"
    if kw:
        line += f" （keywords: {kw}）"
    return line


def main():
    if len(sys.argv) != 2:
        print("usage: build_index.py <receptacle-dir>", file=sys.stderr)
        return 2
    root = Path(sys.argv[1])
    packs = load_packs(root)

    (root / "index.json").write_text(
        json.dumps({"packs": packs}, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

    groups = {}
    top = []
    for p in packs:
        if p["parent"]:
            groups.setdefault(p["parent"], []).append(p)
        else:
            top.append(p)

    lines = ["# INDEX", ""]
    for p in top:
        lines.append(entry_line(p))
    if top and groups:
        lines.append("")
    for g in sorted(groups):
        lines.append(f"- [{g}](index/{g}.md) — 下位 index（{len(groups[g])} packs）")
    lines.append("")
    (root / "INDEX.md").write_text("\n".join(lines), encoding="utf-8")

    if groups:
        (root / "index").mkdir(exist_ok=True)
        for g, members in sorted(groups.items()):
            glines = [f"# INDEX: {g}", ""]
            for p in members:
                glines.append(entry_line(p, prefix="../"))
            glines.append("")
            (root / "index" / f"{g}.md").write_text("\n".join(glines), encoding="utf-8")

    print(f"indexed {len(packs)} packs, {len(groups)} groups")
    return 0


if __name__ == "__main__":
    sys.exit(main())

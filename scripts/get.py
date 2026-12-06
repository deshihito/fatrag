#!/usr/bin/env python3
"""Read a pack (and optionally its related packs) from a fatrag receptacle (CLI.md `get`).

Usage:
    python3 scripts/get.py <receptacle-dir> <pack-id> [--related]
                           [--max-classification <level>] [--asset-path]

Exit codes: 0 = found, 1 = pack not found or denied by classification, 2 = usage error.
Standard library only.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from frontmatter import (
    CLASSIFICATION_RANK,
    CLASSIFICATIONS,
    EXTERNAL_URI_PREFIXES,
    FrontmatterError,
    as_list,
    is_valid_id,
    parse_pack,
)


def _read_pack_checked(root_resolved, pack_id, max_rank=None):
    if not is_valid_id(pack_id):
        return None, f"invalid pack id '{pack_id}'"
    path = (root_resolved / "packs" / f"{pack_id}.md").resolve()
    if not path.is_relative_to(root_resolved / "packs"):
        return None, f"pack id escapes packs directory: '{pack_id}'"
    if not path.is_file():
        return None, f"pack not found: '{pack_id}'"
    text = path.read_text(encoding="utf-8")
    try:
        fm, _ = parse_pack(text, strict=True)
    except FrontmatterError as e:
        return None, f"frontmatter parse error in '{pack_id}': {e}"
    if max_rank is not None:
        cls = fm.get("classification") or "public"
        rank = CLASSIFICATION_RANK.get(cls)
        if rank is None or rank > max_rank:
            return None, f"pack '{pack_id}' exceeds allowed classification"
    return (fm, text), None


def main(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    include_related = False
    asset_path_only = False
    max_cls = None
    positional = []
    i = 0
    while i < len(args):
        arg = args[i]
        if arg == "--related":
            include_related = True
            i += 1
        elif arg == "--asset-path":
            asset_path_only = True
            i += 1
        elif arg == "--max-classification":
            if i + 1 >= len(args):
                print("error: --max-classification requires a value", file=sys.stderr)
                return 2
            max_cls = args[i + 1]
            if max_cls not in CLASSIFICATIONS:
                print(
                    f"error: invalid classification '{max_cls}' "
                    f"(allowed: {', '.join(CLASSIFICATIONS)})",
                    file=sys.stderr,
                )
                return 2
            i += 2
        elif arg.startswith("-"):
            print(f"error: unknown option '{arg}'", file=sys.stderr)
            return 2
        else:
            positional.append(arg)
            i += 1

    if len(positional) != 2:
        print(
            "usage: get.py <receptacle-dir> <pack-id> [--related] "
            "[--max-classification <level>] [--asset-path]",
            file=sys.stderr,
        )
        return 2

    root = Path(positional[0])
    pack_id = positional[1]
    if not root.is_dir() or not (root / "packs").is_dir():
        print(f"error: not a fatrag receptacle directory: {root}", file=sys.stderr)
        return 2

    root_resolved = root.resolve()
    max_rank = CLASSIFICATION_RANK[max_cls] if max_cls else None
    loaded, err = _read_pack_checked(root_resolved, pack_id, max_rank=max_rank)
    if err:
        print(f"error: {err}", file=sys.stderr)
        return 1

    fm, text = loaded
    if asset_path_only:
        asset = fm.get("asset")
        if not asset:
            print(f"error: pack '{pack_id}' has no 'asset' field", file=sys.stderr)
            return 1
        if any(asset.startswith(pfx) for pfx in EXTERNAL_URI_PREFIXES):
            print(asset)
            return 0
        assets_root = (root_resolved / "assets").resolve()
        resolved = (root_resolved / asset).resolve()
        if not resolved.is_relative_to(assets_root) or not resolved.is_file():
            print(f"error: invalid or missing asset '{asset}'", file=sys.stderr)
            return 1
        print(resolved)
        return 0

    chunks = [(pack_id, text)]
    if include_related:
        seen = {pack_id}
        for rel in as_list(fm.get("related")):
            if rel in seen:
                continue
            seen.add(rel)
            rel_loaded, rel_err = _read_pack_checked(root_resolved, rel, max_rank=max_rank)
            if rel_err:
                print(f"warning: skipping related pack '{rel}': {rel_err}", file=sys.stderr)
                continue
            chunks.append((rel, rel_loaded[1]))

    if len(chunks) == 1:
        sys.stdout.write(chunks[0][1])
        if not chunks[0][1].endswith("\n"):
            sys.stdout.write("\n")
    else:
        for idx, (pid, content) in enumerate(chunks):
            if idx > 0:
                sys.stdout.write("\n")
            sys.stdout.write(f"=== pack: {pid} ===\n")
            sys.stdout.write(content)
            if not content.endswith("\n"):
                sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())

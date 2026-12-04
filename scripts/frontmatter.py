"""Minimal frontmatter parser shared by build_index.py and validate.py.

Format (a small YAML subset):
    ---
    id: some-id
    title: Some title
    keywords: [a, b, c]
    related: [other-id]
    ---

Only flat `key: value` lines and inline `[a, b]` lists are supported.
Standard library only.
"""
import re


def parse_pack(text):
    """Return (frontmatter dict, body str). Frontmatter values are str or list[str]."""
    if not text.startswith("---"):
        return {}, text
    end = text.find("\n---", 3)
    if end == -1:
        return {}, text
    raw = text[3:end]
    body = text[end + 4:]
    fm = {}
    for line in raw.splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        m = re.match(r"^([A-Za-z_][A-Za-z0-9_-]*):\s*(.*)$", line)
        if not m:
            continue
        key, val = m.group(1), m.group(2).strip()
        if val.startswith("[") and val.endswith("]"):
            inner = val[1:-1].strip()
            fm[key] = [v.strip().strip("'\"") for v in inner.split(",") if v.strip()] if inner else []
        else:
            fm[key] = val.strip("'\"")
    return fm, body

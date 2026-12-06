"""Minimal frontmatter parser and validators shared by fatrag scripts.

Format (a small YAML subset):
    ---
    id: some-id
    title: Some title
    keywords: [a, b, c]
    related: [other-id]
    ---

Supports flat `key: value`, inline `[a, "b, c"]` lists, and YAML block lists:
    keywords:
      - a
      - b

Standard library only.
"""
import datetime
import re

ID_RE = re.compile(r"^[a-z0-9-]+$")
DATE_RE = re.compile(r"^\d{4}-\d{2}-\d{2}$")
SHA256_RE = re.compile(r"^[0-9a-f]{64}$")
CLASSIFICATIONS = ("public", "internal", "confidential")
CLASSIFICATION_RANK = {"public": 0, "internal": 1, "confidential": 2}
MODALITIES = ("text", "image", "pdf", "audio", "video", "table")
EXTERNAL_URI_PREFIXES = ("http://", "https://", "s3://", "gs://")
MAX_PARENT_DEPTH = 2  # INDEX.md -> index/<a>.md -> index/<a>/<b>.md -> pack (3 hops)


class FrontmatterError(ValueError):
    """Raised when pack frontmatter cannot be parsed."""


def as_list(value):
    if value is None:
        return []
    return value if isinstance(value, list) else [value]


def is_valid_id(value):
    return isinstance(value, str) and bool(ID_RE.match(value))


def parse_parent_segments(value):
    """Validate parent path (`domain` or `domain/sub`) and return segments, or None if invalid."""
    if not isinstance(value, str) or not value:
        return None
    parts = value.split("/")
    if not (1 <= len(parts) <= MAX_PARENT_DEPTH):
        return None
    if not all(ID_RE.match(p) for p in parts):
        return None
    return parts


def is_valid_date(value):
    if not isinstance(value, str) or not DATE_RE.match(value):
        return False
    try:
        datetime.date.fromisoformat(value)
    except ValueError:
        return False
    return True


def _unquote(raw):
    raw = raw.strip()
    if len(raw) >= 2 and raw[0] == raw[-1] and raw[0] in ("'", '"'):
        return raw[1:-1]
    return raw


def _parse_inline_list(inner):
    items = []
    buf = []
    quote = None
    i = 0
    n = len(inner)
    while i < n:
        ch = inner[i]
        if quote:
            if ch == "\\" and i + 1 < n and inner[i + 1] in (quote, "\\"):
                buf.append(inner[i + 1])
                i += 2
                continue
            if ch == quote:
                quote = None
            else:
                buf.append(ch)
        else:
            if ch in ("'", '"') and not "".join(buf).strip():
                quote = ch
                buf = []
            elif ch == ",":
                item = _unquote("".join(buf))
                if item:
                    items.append(item)
                buf = []
            else:
                buf.append(ch)
        i += 1
    if quote is not None:
        raise FrontmatterError("unclosed quote in inline list")
    tail = _unquote("".join(buf))
    if tail:
        items.append(tail)
    return items


def parse_pack(text, strict=False):
    """Return (frontmatter dict, body str). Frontmatter values are str or list[str]."""
    if text.startswith("\ufeff"):
        text = text[1:]
    lines = text.splitlines(keepends=True)
    if not lines or lines[0].strip() != "---":
        if strict:
            raise FrontmatterError("missing opening '---' delimiter")
        return {}, text

    closing_idx = None
    for idx in range(1, len(lines)):
        if lines[idx].strip() == "---":
            closing_idx = idx
            break
    if closing_idx is None:
        if strict:
            raise FrontmatterError("missing closing '---' delimiter")
        return {}, text

    fm = {}
    current_list_key = None
    for lineno, raw_line in enumerate(lines[1:closing_idx], start=2):
        stripped = raw_line.strip()
        if not stripped or stripped.startswith("#"):
            continue
        if stripped.startswith("- ") or stripped == "-":
            if current_list_key is None:
                if strict:
                    raise FrontmatterError(f"line {lineno}: list item without preceding key")
                continue
            item = _unquote(stripped[1:])
            if item:
                fm[current_list_key].append(item)
            continue

        m = re.match(r"^([A-Za-z_][A-Za-z0-9_-]*):\s*(.*)$", stripped)
        if not m:
            if strict:
                raise FrontmatterError(f"line {lineno}: malformed frontmatter line: {stripped!r}")
            current_list_key = None
            continue

        key, val = m.group(1), m.group(2).strip()
        if val == "":
            fm[key] = []
            current_list_key = key
        elif val.startswith("["):
            if not val.endswith("]"):
                if strict:
                    raise FrontmatterError(f"line {lineno}: unclosed inline list for '{key}'")
                current_list_key = None
                continue
            inner = val[1:-1].strip()
            fm[key] = _parse_inline_list(inner) if inner else []
            current_list_key = None
        else:
            fm[key] = _unquote(val)
            current_list_key = None

    body = "".join(lines[closing_idx + 1:])
    return fm, body

#!/usr/bin/env python3
"""Scan a fatrag receptacle for secret and PII patterns (CLI.md `scan`, enterprise.md).

Usage: python3 scripts/scan.py <receptacle-dir> [--json]

Exit codes: 0 = no findings, 1 = findings detected, 2 = usage/directory error.
Standard library only.
"""
import json
import re
import sys
from pathlib import Path

PLACEHOLDER_WORDS = (
    "example",
    "placeholder",
    "changeme",
    "your_",
    "your-",
    "dummy",
    "sample",
    "redacted",
    "masked",
    "xxxx",
    "****",
)

EXAMPLE_EMAIL_DOMAINS = (
    "@example.com",
    "@example.org",
    "@example.net",
    "@example.jp",
)

PATTERNS = [
    ("aws_access_key", re.compile(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b")),
    ("github_token", re.compile(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}\b|\bgithub_pat_[A-Za-z0-9_]{20,}\b")),
    ("slack_token", re.compile(r"\bxox[baprs]-[A-Za-z0-9-]{10,}\b")),
    ("openai_or_stripe_key", re.compile(r"\b(?:sk|pk)_(?:live|test|proj)_[A-Za-z0-9_-]{16,}\b|\bsk-[A-Za-z0-9]{20,}\b")),
    ("private_key", re.compile(r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----")),
    (
        "secret_assignment",
        re.compile(
            r"(?i)\b(?:api[_-]?key|secret[_-]?key|access[_-]?token|auth[_-]?token|"
            r"client[_-]?secret|password|passwd|pwd)\s*[:=]\s*[\"']?([A-Za-z0-9_\-./+=]{8,})[\"']?"
        ),
    ),
    ("email", re.compile(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b")),
    ("phone_jp", re.compile(r"(?<![0-9A-Za-z-])0\d{1,4}-\d{1,4}-\d{3,4}(?![0-9A-Za-z-])")),
]


def mask_value(value):
    if len(value) <= 6:
        return "***"
    return f"{value[:2]}***{value[-2:]}"


def _is_placeholder(kind, matched):
    lower = matched.lower()
    if kind == "email" and any(lower.endswith(dom) for dom in EXAMPLE_EMAIL_DOMAINS):
        return True
    if kind == "secret_assignment":
        if any(word in lower for word in PLACEHOLDER_WORDS):
            return True
    return False


def _iter_scan_files(root):
    candidates = []
    for name in ("INDEX.md", "index.json", "MANIFEST.json", "semantics.md"):
        p = root / name
        if p.is_file():
            candidates.append(p)
    for sub in ("packs", "index"):
        d = root / sub
        if d.is_dir():
            for p in sorted(d.rglob("*.md")):
                if p.is_file():
                    candidates.append(p)
    return candidates


def scan_receptacle(root):
    root = Path(root)
    findings = []
    for path in _iter_scan_files(root):
        rel = path.relative_to(root).as_posix()
        try:
            text = path.read_text(encoding="utf-8")
        except (OSError, UnicodeDecodeError):
            continue
        for lineno, line in enumerate(text.splitlines(), start=1):
            for kind, regex in PATTERNS:
                for m in regex.finditer(line):
                    val = m.group(1) if (kind == "secret_assignment" and m.lastindex) else m.group(0)
                    if _is_placeholder(kind, val):
                        continue
                    findings.append({
                        "file": rel,
                        "line": lineno,
                        "pattern": kind,
                        "masked": mask_value(val),
                    })
    return findings


def main(argv=None):
    args = list(sys.argv[1:] if argv is None else argv)
    as_json = False
    positional = []
    i = 0
    while i < len(args):
        arg = args[i]
        if arg == "--json":
            as_json = True
        elif arg.startswith("-"):
            print(f"error: unknown option '{arg}'", file=sys.stderr)
            return 2
        else:
            positional.append(arg)
        i += 1

    if len(positional) != 1:
        print("usage: scan.py <receptacle-dir> [--json]", file=sys.stderr)
        return 2

    root = Path(positional[0])
    if not root.is_dir() or not (root / "packs").is_dir():
        print(f"error: not a fatrag receptacle directory: {root}", file=sys.stderr)
        return 2

    findings = scan_receptacle(root)
    if as_json:
        print(json.dumps({"findings": findings}, ensure_ascii=False, indent=2))
    else:
        for f in findings:
            print(f"FINDING: {f['file']}:{f['line']} [{f['pattern']}] {f['masked']}")
        if not findings:
            print("OK (0 findings)")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())

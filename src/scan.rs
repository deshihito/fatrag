use regex::Regex;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const PLACEHOLDER_WORDS: &[&str] = &[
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
];

const EXAMPLE_EMAIL_DOMAINS: &[&str] = &[
    "@example.com",
    "@example.org",
    "@example.net",
    "@example.jp",
];

#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub file: String,
    pub line: usize,
    pub pattern: String,
    pub masked: String,
}

struct CompiledPatterns {
    standard: Vec<(&'static str, Regex, bool)>,
    phone_jp: Regex,
}

fn patterns() -> &'static CompiledPatterns {
    static PATS: OnceLock<CompiledPatterns> = OnceLock::new();
    PATS.get_or_init(|| CompiledPatterns {
        standard: vec![
            (
                "aws_access_key",
                Regex::new(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b").unwrap(),
                false,
            ),
            (
                "github_token",
                Regex::new(
                    r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{20,}\b|\bgithub_pat_[A-Za-z0-9_]{20,}\b",
                )
                .unwrap(),
                false,
            ),
            (
                "slack_token",
                Regex::new(r"\bxox[baprs]-[A-Za-z0-9-]{10,}\b").unwrap(),
                false,
            ),
            (
                "openai_or_stripe_key",
                Regex::new(
                    r"\b(?:sk|pk)_(?:live|test|proj)_[A-Za-z0-9_-]{16,}\b|\bsk-[A-Za-z0-9]{20,}\b",
                )
                .unwrap(),
                false,
            ),
            (
                "private_key",
                Regex::new(r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----").unwrap(),
                false,
            ),
            (
                "secret_assignment",
                Regex::new(
                    r#"(?i)\b(?:api[_-]?key|secret[_-]?key|access[_-]?token|auth[_-]?token|client[_-]?secret|password|passwd|pwd)\s*[:=]\s*["']?([A-Za-z0-9_\-./+=]{8,})["']?"#,
                )
                .unwrap(),
                true,
            ),
            (
                "email",
                Regex::new(r"\b[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}\b").unwrap(),
                false,
            ),
        ],
        phone_jp: Regex::new(r"0\d{1,4}-\d{1,4}-\d{3,4}").unwrap(),
    })
}

pub fn mask_value(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= 6 {
        return "***".to_string();
    }
    let head: String = chars[..2].iter().collect();
    let tail: String = chars[chars.len() - 2..].iter().collect();
    format!("{head}***{tail}")
}

fn is_placeholder(kind: &str, matched: &str) -> bool {
    let lower = matched.to_ascii_lowercase();
    if kind == "email" && EXAMPLE_EMAIL_DOMAINS.iter().any(|d| lower.ends_with(d)) {
        return true;
    }
    if kind == "secret_assignment" && PLACEHOLDER_WORDS.iter().any(|w| lower.contains(w)) {
        return true;
    }
    false
}

fn collect_md_recursive(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    paths.sort();
    for p in paths {
        if p.is_dir() {
            collect_md_recursive(&p, out);
        } else if p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("md") {
            out.push(p);
        }
    }
}

fn iter_scan_files(root: &Path) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for name in ["INDEX.md", "index.json", "MANIFEST.json", "semantics.md"] {
        let p = root.join(name);
        if p.is_file() {
            candidates.push(p);
        }
    }
    for sub in ["packs", "index"] {
        let d = root.join(sub);
        if d.is_dir() {
            let mut sub_files = Vec::new();
            collect_md_recursive(&d, &mut sub_files);
            sub_files.sort();
            candidates.extend(sub_files);
        }
    }
    candidates
}

fn is_phone_boundary(b: u8) -> bool {
    !(b.is_ascii_alphanumeric() || b == b'-')
}

pub fn scan_receptacle(root: &Path) -> Vec<Finding> {
    let pats = patterns();
    let mut findings = Vec::new();

    for path in iter_scan_files(root) {
        let rel = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        for (idx, line) in text.lines().enumerate() {
            let lineno = idx + 1;
            for (kind, regex, use_group1) in &pats.standard {
                for caps in regex.captures_iter(line) {
                    let val = if *use_group1 {
                        caps.get(1).or_else(|| caps.get(0)).map(|m| m.as_str()).unwrap_or("")
                    } else {
                        caps.get(0).map(|m| m.as_str()).unwrap_or("")
                    };
                    if is_placeholder(kind, val) {
                        continue;
                    }
                    findings.push(Finding {
                        file: rel.clone(),
                        line: lineno,
                        pattern: (*kind).to_string(),
                        masked: mask_value(val),
                    });
                }
            }
            let bytes = line.as_bytes();
            for m in pats.phone_jp.find_iter(line) {
                let left_ok = m.start() == 0 || is_phone_boundary(bytes[m.start() - 1]);
                let right_ok = m.end() == bytes.len() || is_phone_boundary(bytes[m.end()]);
                if left_ok && right_ok {
                    findings.push(Finding {
                        file: rel.clone(),
                        line: lineno,
                        pattern: "phone_jp".to_string(),
                        masked: mask_value(m.as_str()),
                    });
                }
            }
        }
    }
    findings
}

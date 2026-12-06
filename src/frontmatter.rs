use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const CLASSIFICATIONS: &[&str] = &["public", "internal", "confidential"];
pub const MODALITIES: &[&str] = &["text", "image", "pdf", "audio", "video", "table"];
pub const EXTERNAL_URI_PREFIXES: &[&str] = &["http://", "https://", "s3://", "gs://"];
pub const MAX_PARENT_DEPTH: usize = 2;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FmValue {
    Str(String),
    List(Vec<String>),
}

impl FmValue {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            FmValue::Str(s) => Some(s.as_str()),
            FmValue::List(_) => None,
        }
    }

    pub fn is_nonempty(&self) -> bool {
        match self {
            FmValue::Str(s) => !s.is_empty(),
            FmValue::List(v) => !v.is_empty(),
        }
    }

    pub fn as_list(&self) -> Vec<String> {
        match self {
            FmValue::Str(s) => vec![s.clone()],
            FmValue::List(v) => v.clone(),
        }
    }
}

pub type Frontmatter = BTreeMap<String, FmValue>;

pub fn fm_get_str<'a>(fm: &'a Frontmatter, key: &str) -> Option<&'a str> {
    fm.get(key).and_then(|v| v.as_str()).filter(|s| !s.is_empty())
}

pub fn fm_get_list(fm: &Frontmatter, key: &str) -> Vec<String> {
    fm.get(key).map(|v| v.as_list()).unwrap_or_default()
}

pub fn classification_rank(cls: &str) -> Option<u8> {
    match cls {
        "public" => Some(0),
        "internal" => Some(1),
        "confidential" => Some(2),
        _ => None,
    }
}

pub fn is_valid_modality(m: &str) -> bool {
    MODALITIES.contains(&m)
}

pub fn is_external_uri(s: &str) -> bool {
    EXTERNAL_URI_PREFIXES.iter().any(|pfx| s.starts_with(pfx))
}

pub fn is_valid_id(value: &str) -> bool {
    !value.is_empty()
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

pub fn is_valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn parse_parent_segments(value: &str) -> Option<Vec<&str>> {
    if value.is_empty() {
        return None;
    }
    let parts: Vec<&str> = value.split('/').collect();
    if parts.is_empty() || parts.len() > MAX_PARENT_DEPTH {
        return None;
    }
    if parts.iter().all(|p| is_valid_id(p)) {
        Some(parts)
    } else {
        None
    }
}

pub fn is_valid_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let Ok(y) = value[0..4].parse::<u32>() else {
        return false;
    };
    let Ok(m) = value[5..7].parse::<u32>() else {
        return false;
    };
    let Ok(d) = value[8..10].parse::<u32>() else {
        return false;
    };
    if y == 0 || !(1..=12).contains(&m) || d == 0 {
        return false;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || (y % 400 == 0);
    let max_day = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if leap { 29 } else { 28 },
        _ => return false,
    };
    d <= max_day
}

fn unquote(raw: &str) -> String {
    let s = raw.trim();
    if s.len() >= 2 {
        let bytes = s.as_bytes();
        if (bytes[0] == b'\'' && bytes[s.len() - 1] == b'\'')
            || (bytes[0] == b'"' && bytes[s.len() - 1] == b'"')
        {
            return s[1..s.len() - 1].to_string();
        }
    }
    s.to_string()
}

fn parse_inline_list(inner: &str) -> Result<Vec<String>, String> {
    let mut items = Vec::new();
    let mut buf = String::new();
    let mut quote: Option<char> = None;
    let chars: Vec<char> = inner.chars().collect();
    let mut i = 0;
    let n = chars.len();
    while i < n {
        let ch = chars[i];
        if let Some(q) = quote {
            if ch == '\\' && i + 1 < n && (chars[i + 1] == q || chars[i + 1] == '\\') {
                buf.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if ch == q {
                quote = None;
            } else {
                buf.push(ch);
            }
        } else if (ch == '\'' || ch == '"') && buf.trim().is_empty() {
            quote = Some(ch);
            buf.clear();
        } else if ch == ',' {
            let item = unquote(&buf);
            if !item.is_empty() {
                items.push(item);
            }
            buf.clear();
        } else {
            buf.push(ch);
        }
        i += 1;
    }
    if quote.is_some() {
        return Err("unclosed quote in inline list".to_string());
    }
    let tail = unquote(&buf);
    if !tail.is_empty() {
        items.push(tail);
    }
    Ok(items)
}

fn split_lines_keepends(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\n' {
            lines.push(&text[start..=i]);
            start = i + 1;
        }
        i += 1;
    }
    if start < bytes.len() {
        lines.push(&text[start..]);
    }
    lines
}

fn is_valid_key(key: &str) -> bool {
    let mut chars = key.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn parse_pack(text: &str, strict: bool) -> Result<(Frontmatter, String), String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let lines = split_lines_keepends(text);
    if lines.is_empty() || lines[0].trim() != "---" {
        if strict {
            return Err("missing opening '---' delimiter".to_string());
        }
        return Ok((Frontmatter::new(), text.to_string()));
    }

    let mut closing_idx = None;
    for (idx, line) in lines.iter().enumerate().skip(1) {
        if line.trim() == "---" {
            closing_idx = Some(idx);
            break;
        }
    }
    let Some(closing_idx) = closing_idx else {
        if strict {
            return Err("missing closing '---' delimiter".to_string());
        }
        return Ok((Frontmatter::new(), text.to_string()));
    };

    let mut fm = Frontmatter::new();
    let mut current_list_key: Option<String> = None;

    for (offset, raw_line) in lines[1..closing_idx].iter().enumerate() {
        let lineno = offset + 2;
        let stripped = raw_line.trim();
        if stripped.is_empty() || stripped.starts_with('#') {
            continue;
        }
        if stripped.starts_with("- ") || stripped == "-" {
            if let Some(ref key) = current_list_key {
                let item = unquote(&stripped[1..]);
                if !item.is_empty() {
                    if let Some(FmValue::List(vec)) = fm.get_mut(key) {
                        vec.push(item);
                    }
                }
            } else if strict {
                return Err(format!("line {lineno}: list item without preceding key"));
            }
            continue;
        }

        let Some((key_raw, val_raw)) = stripped.split_once(':') else {
            if strict {
                return Err(format!("line {lineno}: malformed frontmatter line: {stripped:?}"));
            }
            current_list_key = None;
            continue;
        };
        if !is_valid_key(key_raw) {
            if strict {
                return Err(format!("line {lineno}: malformed frontmatter line: {stripped:?}"));
            }
            current_list_key = None;
            continue;
        }

        let key = key_raw.to_string();
        let val = val_raw.trim();
        if val.is_empty() {
            fm.insert(key.clone(), FmValue::List(Vec::new()));
            current_list_key = Some(key);
        } else if val.starts_with('[') {
            if !val.ends_with(']') {
                if strict {
                    return Err(format!("line {lineno}: unclosed inline list for '{key}'"));
                }
                current_list_key = None;
                continue;
            }
            let inner = val[1..val.len() - 1].trim();
            let list = if inner.is_empty() {
                Vec::new()
            } else {
                parse_inline_list(inner)?
            };
            fm.insert(key, FmValue::List(list));
            current_list_key = None;
        } else {
            fm.insert(key, FmValue::Str(unquote(val)));
            current_list_key = None;
        }
    }

    let body: String = lines[closing_idx + 1..].concat();
    Ok((fm, body))
}

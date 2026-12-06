use crate::frontmatter::{classification_rank, is_valid_modality, CLASSIFICATIONS, MODALITIES};
use serde_json::Value;
use std::fs;
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

pub fn normalize(text: &str) -> String {
    let nfkc: String = text.nfkc().collect();
    // Unicode casefold: to_lowercase() handles almost all Unicode; handle German 'ß' -> "ss" explicitly
    let mut out = String::with_capacity(nfkc.len());
    for ch in nfkc.chars() {
        if ch == 'ß' || ch == 'ẞ' {
            out.push_str("ss");
        } else {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
        }
    }
    out
}

fn term_hits(term: &str, pack: &Value) -> Result<bool, String> {
    let title = match pack.get("title") {
        None => "",
        Some(Value::String(s)) => s.as_str(),
        _ => return Err("pack title must be a string".to_string()),
    };
    if normalize(title).contains(term) {
        return Ok(true);
    }
    let keywords = match pack.get("keywords") {
        None => return Ok(false),
        Some(Value::Array(arr)) => arr,
        _ => return Err("pack keywords must be a list of strings".to_string()),
    };
    for kw in keywords {
        let Some(s) = kw.as_str() else {
            return Err("pack keywords must be a list of strings".to_string());
        };
        if normalize(s).contains(term) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn matches_parent(pack: &Value, prefix: &str) -> bool {
    let parent = pack.get("parent").and_then(|v| v.as_str()).unwrap_or("");
    parent == prefix
        || (parent.len() > prefix.len()
            && parent.starts_with(prefix)
            && parent.as_bytes()[prefix.len()] == b'/')
}

fn allowed_classification(pack: &Value, max_rank: u8) -> bool {
    let cls = pack
        .get("classification")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("public");
    classification_rank(cls).map(|r| r <= max_rank).unwrap_or(false)
}

fn matches_modality(pack: &Value, modality: &str) -> bool {
    let pack_mod = pack
        .get("modality")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("text");
    pack_mod == modality
}

pub fn search_packs(
    root: &Path,
    raw_terms: &[String],
    parent_prefix: Option<&str>,
    max_classification: Option<&str>,
    modality: Option<&str>,
) -> Result<Vec<Value>, String> {
    if raw_terms.is_empty() {
        return Err("at least one keyword is required".to_string());
    }
    let max_rank = match max_classification {
        None => None,
        Some(cls) => match classification_rank(cls) {
            Some(r) => Some(r),
            None => {
                return Err(format!(
                    "invalid classification '{cls}' (allowed: {})",
                    CLASSIFICATIONS.join(", ")
                ));
            }
        },
    };
    if let Some(m) = modality {
        if !is_valid_modality(m) {
            return Err(format!(
                "invalid modality '{m}' (allowed: {})",
                MODALITIES.join(", ")
            ));
        }
    }

    let mut terms = Vec::with_capacity(raw_terms.len());
    for raw in raw_terms {
        let t = normalize(raw);
        if t.is_empty() {
            return Err(format!("keyword normalizes to empty: {raw:?}"));
        }
        terms.push(t);
    }

    let index_path = root.join("index.json");
    let text = fs::read_to_string(&index_path)
        .map_err(|e| format!("cannot read {}: {e}", index_path.display()))?;
    let index: Value = serde_json::from_str(&text)
        .map_err(|e| format!("cannot read {}: {e}", index_path.display()))?;
    let packs = index
        .as_object()
        .and_then(|o| o.get("packs"))
        .and_then(|v| v.as_array())
        .ok_or_else(|| format!("cannot read {}: index.json must contain a 'packs' list", index_path.display()))?;

    let mut hits = Vec::new();
    for p in packs {
        if p.as_object().and_then(|o| o.get("id")).and_then(|v| v.as_str()).is_none() {
            return Err(format!("cannot read {}: invalid pack entry in index.json", index_path.display()));
        }
        if let Some(pfx) = parent_prefix {
            if !matches_parent(p, pfx) {
                continue;
            }
        }
        if let Some(mr) = max_rank {
            if !allowed_classification(p, mr) {
                continue;
            }
        }
        if let Some(m) = modality {
            if !matches_modality(p, m) {
                continue;
            }
        }
        let mut all_hit = true;
        for t in &terms {
            if !term_hits(t, p)? {
                all_hit = false;
                break;
            }
        }
        if all_hit {
            hits.push(p.clone());
        }
    }
    Ok(hits)
}

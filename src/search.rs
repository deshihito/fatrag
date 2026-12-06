use crate::frontmatter::{classification_rank, is_valid_modality, CLASSIFICATIONS, MODALITIES};
use serde_json::Value;
use std::fs;
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

/// Rule-based English inflection normalization (light suffix stripper).
///
/// Deterministic and applied identically to the indexed text (title /
/// keywords) and to query terms, so an inflected form on one side matches
/// the base form on the other (`attended` <-> `attend`, `events` <-> `event`).
/// Only ASCII letter tokens are affected; all other text passes through.
fn stem_en(word: &str) -> String {
    let n = word.len();
    if n <= 3 || word.bytes().all(|b| b.is_ascii_digit()) {
        return word.to_string();
    }
    if word.ends_with("ies") && n > 4 {
        return format!("{}y", &word[..n - 3]);
    }
    if word.ends_with("ing") && n > 5 {
        let mut base = &word[..n - 3];
        let b = base.as_bytes();
        if b.len() >= 2 && b[b.len() - 1] == b[b.len() - 2] && !matches!(b[b.len() - 1], b'l' | b's' | b'z') {
            base = &base[..base.len() - 1];
        }
        return base.to_string();
    }
    if word.ends_with("ed") && n > 4 {
        let mut base = &word[..n - 2];
        let b = base.as_bytes();
        if b.len() >= 2 && b[b.len() - 1] == b[b.len() - 2] && !matches!(b[b.len() - 1], b'l' | b's' | b'z') {
            base = &base[..base.len() - 1];
        }
        return base.to_string();
    }
    if word.ends_with("es") && n > 4 && matches!(word.as_bytes()[n - 3], b's' | b'x' | b'z' | b'h' | b'o') {
        return word[..n - 2].to_string();
    }
    if word.ends_with('s') && !word.ends_with("ss") && n > 3 {
        return word[..n - 1].to_string();
    }
    if word.ends_with("ly") && n > 5 {
        return word[..n - 2].to_string();
    }
    word.to_string()
}

fn is_latin_token_char(ch: char) -> bool {
    ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_'
}

/// Apply `stem_en` to every maximal `[a-z0-9_]` run in an already
/// case-folded string; separators and non-Latin text are preserved.
fn stem_latin_tokens(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut tok = String::new();
    for ch in text.chars() {
        if is_latin_token_char(ch) {
            tok.push(ch);
        } else {
            if !tok.is_empty() {
                out.push_str(&stem_en(&tok));
                tok.clear();
            }
            out.push(ch);
        }
    }
    if !tok.is_empty() {
        out.push_str(&stem_en(&tok));
    }
    out
}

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
    stem_latin_tokens(&out)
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
    search_packs_mode(root, raw_terms, parent_prefix, max_classification, modality, false)
}

/// Like `search_packs`, but with `partial = true` the result also includes
/// packs that match only some of the terms (for questions whose evidence is
/// spread across several packs). Ordering stays deterministic: packs matching
/// more terms come first, ties keep index order. Full matches therefore
/// always precede partial ones. No probabilistic scoring is involved.
pub fn search_packs_partial(
    root: &Path,
    raw_terms: &[String],
    parent_prefix: Option<&str>,
    max_classification: Option<&str>,
    modality: Option<&str>,
) -> Result<Vec<Value>, String> {
    search_packs_mode(root, raw_terms, parent_prefix, max_classification, modality, true)
}

fn search_packs_mode(
    root: &Path,
    raw_terms: &[String],
    parent_prefix: Option<&str>,
    max_classification: Option<&str>,
    modality: Option<&str>,
    partial: bool,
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

    let mut hits: Vec<(Value, usize)> = Vec::new();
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
        let mut matched = 0usize;
        for t in &terms {
            if term_hits(t, p)? {
                matched += 1;
            }
        }
        if matched == terms.len() || (partial && matched > 0) {
            hits.push((p.clone(), matched));
        }
    }
    if partial {
        // Stable sort: more matched terms first, index order within a tier.
        hits.sort_by(|a, b| b.1.cmp(&a.1));
    }
    Ok(hits.into_iter().map(|(p, _)| p).collect())
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn inflection_normalization_is_symmetric() {
        // inflected query forms and base forms in keywords converge
        assert_eq!(normalize("attended"), normalize("attend"));
        assert_eq!(normalize("events"), normalize("event"));
        assert_eq!(normalize("running"), normalize("run"));
        assert_eq!(normalize("stopped"), normalize("stop"));
        assert_eq!(normalize("babies"), normalize("baby"));
        assert_eq!(normalize("classes"), normalize("class"));
        assert_eq!(normalize("quickly"), normalize("quick"));
        // short words, digits and non-Latin text are untouched
        assert_eq!(normalize("2023"), "2023");
        assert_eq!(normalize("受注 テーブル"), "受注 テーブル");
        // stemming applies per token inside phrases, separators preserved
        assert_eq!(normalize("Attended the EVENTS"), "attend the event");
    }
}

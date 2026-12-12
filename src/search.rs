use crate::frontmatter::{classification_rank, is_valid_modality, CLASSIFICATIONS, MODALITIES};
use crate::get::read_pack_body;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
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
        if b.len() >= 2
            && b[b.len() - 1] == b[b.len() - 2]
            && !matches!(b[b.len() - 1], b'l' | b's' | b'z')
        {
            base = &base[..base.len() - 1];
        }
        return base.to_string();
    }
    if word.ends_with("ed") && n > 4 {
        let mut base = &word[..n - 2];
        let b = base.as_bytes();
        if b.len() >= 2
            && b[b.len() - 1] == b[b.len() - 2]
            && !matches!(b[b.len() - 1], b'l' | b's' | b'z')
        {
            base = &base[..base.len() - 1];
        }
        return base.to_string();
    }
    if word.ends_with("es")
        && n > 4
        && matches!(word.as_bytes()[n - 3], b's' | b'x' | b'z' | b'h' | b'o')
    {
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

/// Normalized search surface of a pack: title first, then each keyword.
/// A term hits when it is a substring of any single element.
fn pack_surface(pack: &Value) -> Result<Vec<String>, String> {
    let title = match pack.get("title") {
        None => "",
        Some(Value::String(s)) => s.as_str(),
        _ => return Err("pack title must be a string".to_string()),
    };
    let mut out = vec![normalize(title)];
    let keywords = match pack.get("keywords") {
        None => return Ok(out),
        Some(Value::Array(arr)) => arr,
        _ => return Err("pack keywords must be a list of strings".to_string()),
    };
    for kw in keywords {
        let Some(s) = kw.as_str() else {
            return Err("pack keywords must be a list of strings".to_string());
        };
        out.push(normalize(s));
    }
    Ok(out)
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
    classification_rank(cls)
        .map(|r| r <= max_rank)
        .unwrap_or(false)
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
    search_packs_mode(
        root,
        raw_terms,
        parent_prefix,
        max_classification,
        modality,
        false,
        false,
    )
    .map(|(hits, _)| hits)
}

/// Like `search_packs`, but with `partial = true` the result also includes
/// packs that match only some of the terms (for questions whose evidence is
/// spread across several packs). Ordering is deterministic: packs are ranked
/// by the sum of IDF over matched terms (rare terms weigh more than common
/// ones; IDF = ln((N-df+0.5)/(df+0.5)+1), df counted over the packs that
/// pass the filters), ties keep index order. Note this means a pack matching
/// one rare term can outrank a pack matching several common terms, so full
/// matches do not always precede partial ones.
pub fn search_packs_partial(
    root: &Path,
    raw_terms: &[String],
    parent_prefix: Option<&str>,
    max_classification: Option<&str>,
    modality: Option<&str>,
) -> Result<Vec<Value>, String> {
    search_packs_mode(
        root,
        raw_terms,
        parent_prefix,
        max_classification,
        modality,
        true,
        false,
    )
    .map(|(hits, _)| hits)
}

/// Partial search with PMI co-occurrence query expansion (`--expand`):
/// up to 2 expansion terms per query term, weight 0.3, are added before
/// IDF ranking. See `expansion_terms` for the co-occurrence definition.
pub fn search_packs_expanded(
    root: &Path,
    raw_terms: &[String],
    parent_prefix: Option<&str>,
    max_classification: Option<&str>,
    modality: Option<&str>,
) -> Result<Vec<Value>, String> {
    search_packs_mode(
        root,
        raw_terms,
        parent_prefix,
        max_classification,
        modality,
        true,
        true,
    )
    .map(|(hits, _)| hits)
}

#[derive(Clone)]
struct WeightedTerm {
    term: String,
    weight: f64,
}

const EXPANSION_WEIGHT: f64 = 0.3;
const EXPANSION_PER_TERM: usize = 2;
const PMI_MIN: f64 = 1.5;
const PMI_RADIUS: usize = 2;
const PMI_MIN_COOC: usize = 2;
const EXCERPT_TOP_PACKS: usize = 10;

fn idf_of(df: usize, n_docs: usize) -> f64 {
    (((n_docs as f64 - df as f64 + 0.5) / (df as f64 + 0.5)) + 1.0).ln()
}

/// Deterministic approximate token count (same formula as the bench
/// harness): CJK chars count 1, other chars count 1/4, minimum 1.
pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let cjk = text
        .chars()
        .filter(|c| {
            ('\u{3000}' <= *c && *c <= '\u{9fff}') || ('\u{ac00}' <= *c && *c <= '\u{d7af}')
        })
        .count();
    let other = text.chars().count() - cjk;
    std::cmp::max(1, cjk + (other + 3) / 4)
}

struct Prepared {
    /// Packs passing the filters, in index order.
    packs: Vec<Value>,
    /// Normalized title + keywords per pack (same order), computed once.
    surfaces: Vec<Vec<String>>,
    terms: Vec<WeightedTerm>,
    /// IDF per weighted term (same order as `terms`).
    idfs: Vec<f64>,
    max_rank: Option<u8>,
}

fn prepare(
    root: &Path,
    raw_terms: &[String],
    parent_prefix: Option<&str>,
    max_classification: Option<&str>,
    modality: Option<&str>,
    expand: bool,
) -> Result<Prepared, String> {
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

    let mut terms: Vec<WeightedTerm> = Vec::with_capacity(raw_terms.len());
    for raw in raw_terms {
        let t = normalize(raw);
        if t.is_empty() {
            return Err(format!("keyword normalizes to empty: {raw:?}"));
        }
        terms.push(WeightedTerm {
            term: t,
            weight: 1.0,
        });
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
        .ok_or_else(|| {
            format!(
                "cannot read {}: index.json must contain a 'packs' list",
                index_path.display()
            )
        })?;

    let mut filtered: Vec<Value> = Vec::new();
    for p in packs {
        if p.as_object()
            .and_then(|o| o.get("id"))
            .and_then(|v| v.as_str())
            .is_none()
        {
            return Err(format!(
                "cannot read {}: invalid pack entry in index.json",
                index_path.display()
            ));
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
        filtered.push(p.clone());
    }

    if expand {
        let extra = expansion_terms(root, &filtered, &terms, max_rank);
        terms.extend(extra);
    }

    let mut surfaces: Vec<Vec<String>> = Vec::with_capacity(filtered.len());
    for p in &filtered {
        surfaces.push(pack_surface(p)?);
    }
    let n = filtered.len();
    let mut idfs = Vec::with_capacity(terms.len());
    for t in &terms {
        let df = surfaces
            .iter()
            .filter(|surf| surf.iter().any(|e| e.contains(&t.term)))
            .count();
        idfs.push(idf_of(df, n));
    }

    Ok(Prepared {
        packs: filtered,
        surfaces,
        terms,
        idfs,
        max_rank,
    })
}

fn search_packs_mode(
    root: &Path,
    raw_terms: &[String],
    parent_prefix: Option<&str>,
    max_classification: Option<&str>,
    modality: Option<&str>,
    partial: bool,
    expand: bool,
) -> Result<(Vec<Value>, Prepared), String> {
    let prep = prepare(
        root,
        raw_terms,
        parent_prefix,
        max_classification,
        modality,
        expand,
    )?;
    // In AND mode only the original query terms count (expansion implies
    // partial at the CLI layer; weight < 1 terms are expansion terms).
    let mut hits: Vec<(usize, f64, Value)> = Vec::new();
    for (idx, p) in prep.packs.iter().enumerate() {
        let mut score = 0.0f64;
        let mut matched_query = 0usize;
        let mut query_terms = 0usize;
        for (t, idf) in prep.terms.iter().zip(prep.idfs.iter()) {
            let hit = prep.surfaces[idx].iter().any(|e| e.contains(&t.term));
            if t.weight >= 1.0 {
                query_terms += 1;
                if hit {
                    matched_query += 1;
                }
            }
            if hit {
                score += t.weight * idf;
            }
        }
        if matched_query == query_terms || (partial && score > 0.0) {
            hits.push((idx, score, p.clone()));
        }
    }
    if partial {
        // Stable sort by IDF score desc; ties keep index order.
        hits.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    }
    Ok((hits.into_iter().map(|(_, _, p)| p).collect(), prep))
}

const EN_STOPWORDS: &[&str] = &[
    "a", "an", "the", "and", "or", "but", "if", "nor", "so", "yet", "is", "am", "are", "was",
    "were", "be", "been", "being", "have", "has", "had", "do", "does", "did", "done", "will",
    "would", "could", "should", "may", "might", "can", "must", "to", "of", "in", "on", "at", "for",
    "with", "by", "from", "about", "into", "through", "during", "above", "below", "between", "out",
    "off", "over", "under", "again", "further", "then", "once", "here", "there", "where", "why",
    "how", "what", "which", "who", "whom", "whose", "when",
];

fn line_tokens(line: &str) -> HashSet<String> {
    let norm = normalize(line);
    let mut out = HashSet::new();
    let mut tok = String::new();
    let flush = |tok: &mut String, out: &mut HashSet<String>| {
        if tok.chars().count() >= 2 && !EN_STOPWORDS.contains(&tok.as_str()) {
            out.insert(tok.clone());
        }
        tok.clear();
    };
    for ch in norm.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            tok.push(ch);
        } else {
            flush(&mut tok, &mut out);
        }
    }
    flush(&mut tok, &mut out);
    out
}

/// PMI co-occurrence expansion terms, computed at search time over the
/// bodies of the filter-passing packs (no index-format change; the cost is
/// one body read per pack, same order as the search itself).
///
/// Windows are +/-2 lines within one pack (the bench used +/-2 dialog
/// turns; a body line is the closest general equivalent). A neighbour must
/// co-occur in at least 2 windows with PMI >= 1.5. At most
/// EXPANSION_PER_TERM neighbours per query term are kept (highest PMI,
/// ties alphabetical), each with weight EXPANSION_WEIGHT. Query terms
/// themselves are never re-added.
fn expansion_terms(
    root: &Path,
    packs: &[Value],
    query_terms: &[WeightedTerm],
    max_rank: Option<u8>,
) -> Vec<WeightedTerm> {
    let mut windows: Vec<HashSet<String>> = Vec::new();
    for p in packs {
        let Some(id) = p.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let Ok(body) = read_pack_body(root, id, max_rank) else {
            continue;
        };
        let lines: Vec<HashSet<String>> = body.lines().map(line_tokens).collect();
        for i in 0..lines.len() {
            let lo = i.saturating_sub(PMI_RADIUS);
            let hi = std::cmp::min(lines.len(), i + PMI_RADIUS + 1);
            let mut win = HashSet::new();
            for line in &lines[lo..hi] {
                win.extend(line.iter().cloned());
            }
            if !win.is_empty() {
                windows.push(win);
            }
        }
    }
    if windows.is_empty() {
        return Vec::new();
    }
    let n_win = windows.len() as f64;
    let mut df: HashMap<&str, usize> = HashMap::new();
    for win in &windows {
        for w in win {
            *df.entry(w.as_str()).or_insert(0) += 1;
        }
    }
    let query_set: HashSet<&str> = query_terms.iter().map(|t| t.term.as_str()).collect();
    let mut chosen: Vec<WeightedTerm> = Vec::new();
    let mut chosen_set: HashSet<String> = HashSet::new();
    for qt in query_terms {
        let term = qt.term.as_str();
        let Some(&df_t) = df.get(term) else { continue };
        let mut cooc: HashMap<&str, usize> = HashMap::new();
        for win in &windows {
            if win.contains(term) {
                for v in win {
                    if v != term {
                        *cooc.entry(v.as_str()).or_insert(0) += 1;
                    }
                }
            }
        }
        let mut cand: Vec<(f64, &str)> = Vec::new();
        for (v, c) in cooc {
            if c < PMI_MIN_COOC || query_set.contains(v) {
                continue;
            }
            let pmi = ((c as f64 / n_win) / ((df_t as f64 / n_win) * (df[v] as f64 / n_win))).ln();
            if pmi >= PMI_MIN {
                cand.push((pmi, v));
            }
        }
        cand.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.1.cmp(b.1))
        });
        for (_, v) in cand.into_iter().take(EXPANSION_PER_TERM) {
            if chosen_set.insert(v.to_string()) {
                chosen.push(WeightedTerm {
                    term: v.to_string(),
                    weight: EXPANSION_WEIGHT,
                });
            }
        }
    }
    chosen
}

#[derive(Debug, Serialize)]
pub struct Excerpt {
    pub pack: String,
    pub text: String,
    pub score: f64,
    pub tokens: usize,
}

fn sentences_of(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in line.chars() {
        cur.push(ch);
        if matches!(ch, '.' | '!' | '?' | '。' | '！' | '？') {
            let s = cur.trim();
            if s.chars().count() >= 2 {
                out.push(s.to_string());
            }
            cur.clear();
        }
    }
    let s = cur.trim();
    if s.chars().count() >= 2 {
        out.push(s.to_string());
    }
    out
}

/// Sentence-level excerpt packing (`--excerpt <budget>`): from the top
/// EXCERPT_TOP_PACKS packs of the partial IDF ranking, take sentences
/// matching at least one (weighted) term, rank them by matched
/// weight*IDF (ties: pack rank, then body order), and greedily fill the
/// token budget, skipping sentences that do not fit. The formatted line
/// `[pack-id] sentence` is what the budget is charged for.
pub fn search_excerpt(
    root: &Path,
    raw_terms: &[String],
    parent_prefix: Option<&str>,
    max_classification: Option<&str>,
    modality: Option<&str>,
    expand: bool,
    budget: usize,
) -> Result<Vec<Excerpt>, String> {
    let (hits, prep) = search_packs_mode(
        root,
        raw_terms,
        parent_prefix,
        max_classification,
        modality,
        true,
        expand,
    )?;
    struct Cand {
        score: f64,
        pack_rank: usize,
        order: usize,
        pack: String,
        text: String,
        tokens: usize,
    }
    let mut cands: Vec<Cand> = Vec::new();
    for (pack_rank, p) in hits.iter().take(EXCERPT_TOP_PACKS).enumerate() {
        let Some(id) = p.get("id").and_then(|v| v.as_str()) else {
            continue;
        };
        let body = read_pack_body(root, id, prep.max_rank)?;
        let mut order = 0usize;
        for line in body.lines() {
            for sent in sentences_of(line) {
                order += 1;
                let sent_n = normalize(&sent);
                let mut score = 0.0f64;
                for (t, idf) in prep.terms.iter().zip(prep.idfs.iter()) {
                    if sent_n.contains(&t.term) {
                        score += t.weight * idf;
                    }
                }
                if score <= 0.0 {
                    continue;
                }
                let tokens = estimate_tokens(&format!("[{id}] {sent}"));
                cands.push(Cand {
                    score,
                    pack_rank,
                    order,
                    pack: id.to_string(),
                    text: sent,
                    tokens,
                });
            }
        }
    }
    cands.sort_by(|a, b| {
        b.score
            .partial_cmp(&a.score)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.pack_rank.cmp(&b.pack_rank))
            .then_with(|| a.order.cmp(&b.order))
    });
    let mut chosen = Vec::new();
    let mut used = 0usize;
    for c in cands {
        if used + c.tokens > budget {
            continue;
        }
        used += c.tokens;
        chosen.push(Excerpt {
            pack: c.pack,
            text: c.text,
            score: c.score,
            tokens: c.tokens,
        });
    }
    Ok(chosen)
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

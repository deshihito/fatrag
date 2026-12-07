//! Keyword lint: deterministic candidate-term extraction from pack bodies.
//!
//! Rules (no dictionary, no probability, no stemming beyond the shared
//! search normalization):
//! - terms inside backticks (`` `...` ``)
//! - date notations (`YYYY-MM-DD`, `YYYY/M/D`, `YYYY年M月D日`)
//! - capitalized words and capitalized phrases: a word whose first letter
//!   is ASCII uppercase and which contains a lowercase letter (so all-caps
//!   tokens such as SQL keywords are not treated as proper nouns), plus
//!   CamelCase words. Consecutive capitalized words joined by a single
//!   space form one phrase candidate.
//! - a lone capitalized word at the start of a sentence (after `.`/`!`/`?`,
//!   a newline, or a Markdown heading marker) is not a candidate, because
//!   sentence-initial capitalization carries no proper-noun signal. A
//!   multi-word capitalized phrase is a candidate even at sentence start.
//!
//! A candidate is "covered" when its normalized form appears as a substring
//! of the normalized title or of any single normalized keyword element
//! (the same containment rule as `fatrag search`).

use crate::search::normalize;
use std::collections::HashSet;

fn is_word_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'
}

fn is_capitalized_word(word: &str) -> bool {
    let mut chars = word.chars();
    match chars.next() {
        Some(c) if c.is_ascii_uppercase() => {}
        _ => return false,
    }
    // Proper-noun style: contains a lowercase letter (covers CamelCase too).
    word.chars().any(|c| c.is_ascii_lowercase())
}

fn is_date_like_at(chars: &[char], i: usize) -> Option<usize> {
    // Returns the end index (exclusive) if a date notation starts at `i`.
    let rest: String = chars[i..].iter().collect();
    let bytes = rest.as_bytes();
    // YYYY-MM-DD or YYYY/M/D
    if rest.len() >= 8
        && bytes[0..4].iter().all(|b| b.is_ascii_digit())
        && (bytes[4] == b'-' || bytes[4] == b'/')
    {
        let sep = bytes[4] as char;
        let tail = &rest[5..];
        let parts: Vec<&str> = tail.splitn(3, sep).collect();
        if parts.len() >= 2 {
            let m = parts[0];
            let d = parts[1];
            let d_digits: usize = d.chars().take_while(|c| c.is_ascii_digit()).count();
            if !m.is_empty()
                && m.chars().all(|c| c.is_ascii_digit())
                && m.len() <= 2
                && d_digits >= 1
                && d_digits <= 2
            {
                let consumed = 5 + m.len() + 1 + d_digits;
                return Some(i + consumed);
            }
        }
    }
    // YYYY年M月D日
    if rest.len() >= 8
        && bytes[0..4].iter().all(|b| b.is_ascii_digit())
        && rest[4..].starts_with('年')
    {
        let tail = &rest[5..];
        if let Some(m_end) = tail.find('月') {
            let m = &tail[..m_end];
            let after = &tail[m_end + 1..];
            if let Some(d_end) = after.find('日') {
                let d = &after[..d_end];
                if !m.is_empty()
                    && m.chars().all(|c| c.is_ascii_digit())
                    && !d.is_empty()
                    && d.chars().all(|c| c.is_ascii_digit())
                {
                    let consumed = 5 + m.len() + 1 + d.len() + 1;
                    return Some(i + consumed);
                }
            }
        }
    }
    None
}

/// Extract candidate terms from a pack body, in first-appearance order,
/// deduplicated by normalized form.
pub fn extract_candidates(body: &str) -> Vec<String> {
    let chars: Vec<char> = body.chars().collect();
    let mut found: Vec<(usize, String)> = Vec::new();

    // Backtick terms and dates: scan char by char.
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '`' {
            // Skip fenced blocks (```) — inline terms only.
            if i + 2 < chars.len() && chars[i + 1] == '`' && chars[i + 2] == '`' {
                i += 3;
                continue;
            }
            let mut j = i + 1;
            let mut term = String::new();
            while j < chars.len() && chars[j] != '`' && chars[j] != '\n' {
                term.push(chars[j]);
                j += 1;
            }
            if j < chars.len() && chars[j] == '`' {
                let t = term.trim().to_string();
                if !t.is_empty() {
                    found.push((i, t));
                }
                i = j + 1;
                continue;
            }
            i += 1;
            continue;
        }
        if chars[i].is_ascii_digit() {
            if let Some(end) = is_date_like_at(&chars, i) {
                let term: String = chars[i..end].iter().collect();
                found.push((i, term));
                i = end;
                continue;
            }
        }
        i += 1;
    }

    // Capitalized words / phrases: tokenize into words with positions.
    #[derive(Clone)]
    struct Word {
        start: usize,
        end: usize, // exclusive, in char indices
        text: String,
        sentence_start: bool,
    }
    let mut words: Vec<Word> = Vec::new();
    let mut prev_significant: Option<char> = None;
    let mut at_line_start = true;
    let mut k = 0;
    while k < chars.len() {
        let ch = chars[k];
        if is_word_char(ch) {
            let start = k;
            let mut text = String::new();
            while k < chars.len() && is_word_char(chars[k]) {
                text.push(chars[k]);
                k += 1;
            }
            let sentence_start = at_line_start
                || matches!(
                    prev_significant,
                    None | Some('.') | Some('!') | Some('?') | Some('#')
                );
            words.push(Word {
                start,
                end: k,
                text,
                sentence_start,
            });
            prev_significant = Some(chars[k - 1]);
            at_line_start = false;
        } else {
            if ch == '\n' {
                at_line_start = true;
                prev_significant = Some('\n');
            } else if !ch.is_whitespace() {
                prev_significant = Some(ch);
            }
            k += 1;
        }
    }

    // Group consecutive capitalized words separated by exactly one space.
    let mut idx = 0;
    while idx < words.len() {
        if !is_capitalized_word(&words[idx].text) {
            idx += 1;
            continue;
        }
        let mut group = vec![words[idx].clone()];
        let mut j = idx + 1;
        while j < words.len() {
            let prev = &words[j - 1];
            let cur = &words[j];
            // Exactly one space between the two words in the original text.
            let gap: String = chars[prev.end..cur.start].iter().collect();
            if gap == " " && is_capitalized_word(&cur.text) {
                group.push(cur.clone());
                j += 1;
            } else {
                break;
            }
        }
        if group.len() >= 2 {
            let phrase: Vec<&str> = group.iter().map(|w| w.text.as_str()).collect();
            found.push((group[0].start, phrase.join(" ")));
        } else if !group[0].sentence_start {
            found.push((group[0].start, group[0].text.clone()));
        }
        idx = j.max(idx + 1);
    }

    found.sort_by_key(|(pos, _)| *pos);
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();
    for (_, term) in found {
        let key = normalize(&term);
        if key.is_empty() || !seen.insert(key) {
            continue;
        }
        out.push(term);
    }
    out
}

/// Candidates in `body` covered by neither the title nor any keyword.
pub fn uncovered_candidates(body: &str, title: &str, keywords: &[String]) -> Vec<String> {
    let norm_title = normalize(title);
    let norm_kws: Vec<String> = keywords.iter().map(|k| normalize(k)).collect();
    extract_candidates(body)
        .into_iter()
        .filter(|cand| {
            let n = normalize(cand);
            !norm_title.contains(&n) && !norm_kws.iter().any(|k| k.contains(&n))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{extract_candidates, uncovered_candidates};

    #[test]
    fn extracts_backtick_date_and_proper_nouns_in_order() {
        let body = "This pack describes the `orders_table` used by Order Hub. \
                    It was exported on 2026-01-15 and uses PostgreSQL daily.";
        let cands = extract_candidates(body);
        assert_eq!(
            cands,
            vec!["orders_table", "Order Hub", "2026-01-15", "PostgreSQL"]
        );
    }

    #[test]
    fn sentence_initial_single_word_is_not_a_candidate() {
        let body = "Tables are defined here. The schema follows.";
        assert!(extract_candidates(body).is_empty());
    }

    #[test]
    fn uncovered_filters_title_and_keywords() {
        let body = "This pack uses PostgreSQL and `orders_table` with Redis.";
        let uncovered =
            uncovered_candidates(body, "PostgreSQL notes", &["orders_table".to_string()]);
        assert_eq!(uncovered, vec!["Redis"]);
    }
}

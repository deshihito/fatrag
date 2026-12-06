use crate::frontmatter::{fm_get_list, fm_get_str, is_valid_date, parse_pack, parse_parent_segments};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexPackEntry {
    pub id: String,
    pub file: String,
    pub title: String,
    pub parent: Option<String>,
    pub keywords: Vec<String>,
    pub related: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub classification: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modality: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub asset: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mime: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IndexJson {
    pub packs: Vec<IndexPackEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildIndexSummary {
    pub packs: usize,
    pub sub_indexes: usize,
}

const MONTH_NAMES: [&str; 12] = [
    "january", "february", "march", "april", "may", "june",
    "july", "august", "september", "october", "november", "december",
];

/// Searchable tokens derived mechanically from an ISO `updated` date
/// (`YYYY-MM-DD`). Dates live in frontmatter, not in pack bodies, so without
/// this derivation a date mentioned in a question can never match anything.
/// The index builder appends these to the pack's index keywords (frontmatter
/// itself is never modified). Deterministic; no other fields are derived.
pub fn date_keyword_tokens(iso: &str) -> Vec<String> {
    if !is_valid_date(iso) {
        return Vec::new();
    }
    let year = &iso[0..4];
    let month: usize = iso[5..7].parse().unwrap_or(0);
    let day: u32 = iso[8..10].parse().unwrap_or(0);
    if month == 0 || month > 12 {
        return Vec::new();
    }
    let month_name = MONTH_NAMES[month - 1];
    vec![
        iso.to_string(),
        year.to_string(),
        month_name.to_string(),
        format!("{month_name} {year}"),
        day.to_string(),
        month.to_string(),
    ]
}

fn sorted_md_files(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    let entries = fs::read_dir(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("md") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn entry_line(p: &IndexPackEntry, prefix: &str) -> String {
    let mod_tag = match p.modality.as_deref() {
        Some(m) if !m.is_empty() && m != "text" => format!(" [{m}]"),
        _ => String::new(),
    };
    let mut line = format!("- [{}]({}{}{})", p.title, prefix, p.file, "");
    line.push_str(&mod_tag);
    if let Some(ref summary) = p.summary {
        if !summary.is_empty() {
            line.push_str(&format!(" — {summary}"));
        }
    }
    if !p.keywords.is_empty() {
        line.push_str(&format!(" （keywords: {}）", p.keywords.join(", ")));
    }
    line
}

fn safe_write(base_dir: &Path, rel_path: &str, content: &str) -> Result<(), String> {
    let target = base_dir.join(rel_path);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let base_resolved = fs::canonicalize(base_dir).map_err(|e| e.to_string())?;
    let parent_resolved =
        fs::canonicalize(target.parent().unwrap_or(base_dir)).map_err(|e| e.to_string())?;
    if !parent_resolved.starts_with(&base_resolved) {
        return Err(format!("path escapes index directory: {rel_path}"));
    }
    fs::write(&target, content).map_err(|e| format!("cannot write {}: {e}", target.display()))
}

pub fn build_index(root: &Path) -> Result<BuildIndexSummary, Vec<String>> {
    let packs_dir = root.join("packs");
    let files = sorted_md_files(&packs_dir).map_err(|e| vec![e])?;
    let mut packs = Vec::with_capacity(files.len());
    let mut errors = Vec::new();

    for path in files {
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                errors.push(format!("{fname}: {e}"));
                continue;
            }
        };
        let (fm, _) = match parse_pack(&text, true) {
            Ok(v) => v,
            Err(e) => {
                errors.push(format!("{fname}: {e}"));
                continue;
            }
        };

        let parent = fm_get_str(&fm, "parent").map(|s| s.to_string());
        if let Some(ref p) = parent {
            if parse_parent_segments(p).is_none() {
                errors.push(format!(
                    "{fname}: invalid parent '{p}' (must be '<domain>' or '<domain>/<sub>' with [a-z0-9-] segments)"
                ));
                continue;
            }
        }

        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let id = fm_get_str(&fm, "id")
            .map(|s| s.to_string())
            .unwrap_or(stem);

        let updated = fm_get_str(&fm, "updated").map(|s| s.to_string());
        let mut keywords = fm_get_list(&fm, "keywords");
        if let Some(ref upd) = updated {
            for tok in date_keyword_tokens(upd) {
                if !keywords.contains(&tok) {
                    keywords.push(tok);
                }
            }
        }

        packs.push(IndexPackEntry {
            id,
            file: format!("packs/{fname}"),
            title: fm_get_str(&fm, "title").unwrap_or("").to_string(),
            parent,
            keywords,
            related: fm_get_list(&fm, "related"),
            summary: fm_get_str(&fm, "summary").map(|s| s.to_string()),
            classification: fm_get_str(&fm, "classification").map(|s| s.to_string()),
            updated,
            modality: fm_get_str(&fm, "modality").map(|s| s.to_string()),
            asset: fm_get_str(&fm, "asset").map(|s| s.to_string()),
            mime: fm_get_str(&fm, "mime").map(|s| s.to_string()),
        });
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    packs.sort_by(|a, b| a.id.cmp(&b.id));

    let index_json = IndexJson { packs: packs.clone() };
    let json_text = serde_json::to_string_pretty(&index_json)
        .map_err(|e| vec![e.to_string()])?
        + "\n";
    fs::write(root.join("index.json"), json_text).map_err(|e| vec![e.to_string()])?;

    let mut top_packs: Vec<&IndexPackEntry> = Vec::new();
    // domains[d] = (direct_packs, subs[sub] = packs)
    let mut domains: BTreeMap<String, (Vec<&IndexPackEntry>, BTreeMap<String, Vec<&IndexPackEntry>>)> =
        BTreeMap::new();

    for p in &packs {
        match p.parent.as_deref() {
            None => top_packs.push(p),
            Some(parent) => {
                let mut segs = parent.split('/');
                let dom = segs.next().unwrap().to_string();
                let entry = domains.entry(dom).or_insert_with(|| (Vec::new(), BTreeMap::new()));
                if let Some(sub) = segs.next() {
                    entry.1.entry(sub.to_string()).or_default().push(p);
                } else {
                    entry.0.push(p);
                }
            }
        }
    }

    let mut lines = vec!["# INDEX".to_string(), String::new()];
    for p in &top_packs {
        lines.push(entry_line(p, ""));
    }
    if !top_packs.is_empty() && !domains.is_empty() {
        lines.push(String::new());
    }
    for (d, (direct, subs)) in &domains {
        let total = direct.len() + subs.values().map(|v| v.len()).sum::<usize>();
        lines.push(format!("- [{d}](index/{d}.md) — 下位 index（{total} packs）"));
    }
    lines.push(String::new());
    fs::write(root.join("INDEX.md"), lines.join("\n")).map_err(|e| vec![e.to_string()])?;

    let index_dir = root.join("index");
    if index_dir.exists() {
        fs::remove_dir_all(&index_dir).map_err(|e| vec![e.to_string()])?;
    }

    let mut sub_index_count = 0usize;
    if !domains.is_empty() {
        fs::create_dir_all(&index_dir).map_err(|e| vec![e.to_string()])?;
        for (d, (direct, subs)) in &domains {
            let mut dlines = vec![format!("# INDEX: {d}"), String::new()];
            for p in direct {
                dlines.push(entry_line(p, "../"));
            }
            if !direct.is_empty() && !subs.is_empty() {
                dlines.push(String::new());
            }
            for (sub, members) in subs {
                dlines.push(format!(
                    "- [{d}/{sub}]({d}/{sub}.md) — 下位 index（{} packs）",
                    members.len()
                ));
            }
            dlines.push(String::new());
            safe_write(&index_dir, &format!("{d}.md"), &dlines.join("\n"))
                .map_err(|e| vec![e])?;
            sub_index_count += 1;

            for (sub, members) in subs {
                let mut slines = vec![format!("# INDEX: {d}/{sub}"), String::new()];
                for p in members {
                    slines.push(entry_line(p, "../../"));
                }
                slines.push(String::new());
                safe_write(&index_dir, &format!("{d}/{sub}.md"), &slines.join("\n"))
                    .map_err(|e| vec![e])?;
                sub_index_count += 1;
            }
        }
    }

    Ok(BuildIndexSummary {
        packs: packs.len(),
        sub_indexes: sub_index_count,
    })
}

#[cfg(test)]
mod tests {
    use super::date_keyword_tokens;

    #[test]
    fn date_tokens_cover_question_forms() {
        let toks = date_keyword_tokens("2023-05-08");
        assert_eq!(
            toks,
            vec!["2023-05-08", "2023", "may", "may 2023", "8", "5"]
        );
        // invalid dates derive nothing
        assert!(date_keyword_tokens("2023-13-01").is_empty());
        assert!(date_keyword_tokens("not-a-date").is_empty());
        assert!(date_keyword_tokens("2023-02-29").is_empty());
        assert_eq!(date_keyword_tokens("2024-02-29")[3], "february 2024");
    }
}

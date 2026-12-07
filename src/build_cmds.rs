//! Build-side commands defined in CLI.md: `init`, `manifest`, `import`,
//! and the keyword-candidate helper `suggest`.
//!
//! `init` copies READ.md and the named profile from copies embedded in the
//! binary (`include_str!`), so the command works from any directory and
//! never depends on the caller's working tree.

use crate::frontmatter::fm_get_list;
use crate::frontmatter::{is_valid_id, parse_pack};
use crate::lint::uncovered_candidates;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub type CmdResult<T> = Result<T, (i32, String)>;

fn err2(msg: impl Into<String>) -> (i32, String) {
    (2, msg.into())
}

// ---------------------------------------------------------------- time ---

/// Current UTC time as ISO 8601 (`YYYY-MM-DDTHH:MM:SSZ`), computed from the
/// system clock with a civil-date conversion (no external clock crate).
pub fn now_iso8601_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let secs_of_day = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs_of_day / 3600,
        (secs_of_day % 3600) / 60,
        secs_of_day % 60
    )
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    // Howard Hinnant's civil-from-days algorithm.
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------- init ---

const READ_MD: &str = include_str!("../READ.md");
const PROFILES: &[(&str, &str)] = &[
    ("database", include_str!("../profiles/database.md")),
    ("docs-code", include_str!("../profiles/docs-code.md")),
    ("wiki-kb", include_str!("../profiles/wiki-kb.md")),
    ("multimodal", include_str!("../profiles/multimodal.md")),
];

const SEMANTICS_SKELETON: &str = "\
# Semantics

## 用語定義

未定義

## フィールド・単位

## 分類軸

`parent` は未設定（フラット）。階層化する場合はここに分類軸を書く。
";

pub fn cmd_init(dir: &Path, profile: Option<&str>) -> CmdResult<Vec<String>> {
    if dir.join("MANIFEST.json").exists() || dir.join("packs").is_dir() {
        return Err(err2(format!(
            "already a fatrag receptacle (refusing to overwrite): {}",
            dir.display()
        )));
    }
    let profile_content = match profile {
        None => None,
        Some(name) => {
            if !is_valid_id(name) {
                return Err(err2(format!("invalid profile name '{name}'")));
            }
            match PROFILES.iter().find(|(n, _)| *n == name) {
                Some((_, content)) => Some((name, *content)),
                None => {
                    return Err(err2(format!(
                        "unknown profile '{name}' (available: {})",
                        PROFILES
                            .iter()
                            .map(|(n, _)| *n)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )));
                }
            }
        }
    };

    let mut created: Vec<String> = Vec::new();
    for sub in ["packs", "index"] {
        fs::create_dir_all(dir.join(sub)).map_err(|e| err2(e.to_string()))?;
        created.push(format!("{sub}/"));
    }
    let files: Vec<(String, String)> = vec![
        (
            "MANIFEST.json".to_string(),
            serde_json::to_string_pretty(&json!({ "sources": [] })).unwrap() + "\n",
        ),
        ("semantics.md".to_string(), SEMANTICS_SKELETON.to_string()),
        ("READ.md".to_string(), READ_MD.to_string()),
    ];
    for (name, content) in files {
        fs::write(dir.join(&name), content).map_err(|e| err2(e.to_string()))?;
        created.push(name);
    }
    if let Some((name, content)) = profile_content {
        let rel = format!("profiles/{name}.md");
        let path = dir.join(&rel);
        fs::create_dir_all(path.parent().unwrap()).map_err(|e| err2(e.to_string()))?;
        fs::write(&path, content).map_err(|e| err2(e.to_string()))?;
        created.push(rel);
    }
    Ok(created)
}

// ------------------------------------------------------------ manifest ---

/// Deterministic source ID from a relative path: lowercase, every run of
/// characters outside `[a-z0-9]` becomes a single `-`, leading/trailing
/// `-` trimmed. Collisions get `-2`, `-3`, ... in enumeration order.
pub fn source_id_from_relpath(rel: &str) -> String {
    let mut out = String::new();
    let mut last_dash = true; // trims leading dashes
    for ch in rel.chars() {
        let lc: String = ch.to_lowercase().collect();
        for c in lc.chars() {
            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                out.push(c);
                last_dash = false;
            } else if !last_dash {
                out.push('-');
                last_dash = true;
            }
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        out.push_str("source");
    }
    out
}

fn collect_files(src: &Path, base: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    if src.is_file() {
        out.push(src.to_path_buf());
        return Ok(());
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(src)
        .map_err(|e| e.to_string())?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_files(&path, base, out)?;
        } else if path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

pub struct ManifestOutcome {
    pub manifest: Value,
    pub total: usize,
    pub excluded: Vec<String>,
    pub manifest_path: PathBuf,
}

pub fn cmd_manifest(src: &Path, out_dir: &Path) -> CmdResult<ManifestOutcome> {
    if !src.exists() {
        return Err(err2(format!("source not found: {}", src.display())));
    }
    let mut files = Vec::new();
    collect_files(src, src, &mut files).map_err(err2)?;
    // Deterministic order: by relative path string.
    let base = if src.is_file() {
        src.parent().map(|p| p.to_path_buf()).unwrap_or_default()
    } else {
        src.to_path_buf()
    };
    let mut rels: Vec<(String, PathBuf)> = files
        .iter()
        .map(|p| {
            let rel = p
                .strip_prefix(&base)
                .unwrap_or(p)
                .to_string_lossy()
                .replace('\\', "/");
            (rel, p.clone())
        })
        .collect();
    rels.sort_by(|a, b| a.0.cmp(&b.0));

    let fetched_at = now_iso8601_utc();
    let mut used_ids: Vec<String> = Vec::new();
    let mut sources: Vec<Value> = Vec::new();
    for (rel, path) in &rels {
        let base_id = source_id_from_relpath(rel);
        let mut id = base_id.clone();
        let mut n = 2;
        while used_ids.contains(&id) {
            id = format!("{base_id}-{n}");
            n += 1;
        }
        used_ids.push(id.clone());
        match fs::read(path) {
            Ok(bytes) => {
                sources.push(json!({
                    "id": id,
                    "locator": rel,
                    "covered_by": [],
                    "sha256": sha256_hex(&bytes),
                    "fetched_at": fetched_at,
                }));
            }
            Err(_) => {
                sources.push(json!({
                    "id": id,
                    "locator": rel,
                    "covered_by": [],
                    "missing": true,
                }));
            }
        }
    }

    let manifest = json!({ "sources": sources });
    fs::create_dir_all(out_dir).map_err(|e| err2(e.to_string()))?;
    let manifest_path = out_dir.join("MANIFEST.json");
    fs::write(
        &manifest_path,
        serde_json::to_string_pretty(&manifest).unwrap() + "\n",
    )
    .map_err(|e| err2(e.to_string()))?;

    Ok(ManifestOutcome {
        total: sources.len(),
        manifest,
        excluded: Vec::new(),
        manifest_path,
    })
}

// -------------------------------------------------------------- import ---

fn fm_quote(value: &str) -> String {
    if value.contains('"') || value.contains('\\') {
        format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
    } else if value.contains(':') || value.contains(',') || value.contains('#') {
        format!("\"{value}\"")
    } else {
        value.to_string()
    }
}

pub fn cmd_import(
    dir: &Path,
    source_file: &Path,
    id: &str,
    title: Option<&str>,
) -> CmdResult<PathBuf> {
    if !dir.join("packs").is_dir() {
        return Err(err2(format!(
            "not a fatrag receptacle directory: {}",
            dir.display()
        )));
    }
    if !is_valid_id(id) {
        return Err(err2(format!(
            "invalid pack id '{id}' (must match [a-z0-9-]+)"
        )));
    }
    let pack_path = dir.join("packs").join(format!("{id}.md"));
    if pack_path.exists() {
        return Err(err2(format!(
            "pack '{id}' already exists (refusing to overwrite)"
        )));
    }
    let content = fs::read_to_string(source_file).map_err(|e| {
        err2(format!(
            "cannot read source file {}: {e}",
            source_file.display()
        ))
    })?;
    let source_name = source_file
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("source")
        .to_string();
    let title_value = title
        .map(|t| t.to_string())
        .unwrap_or_else(|| format!("TODO: set title for {id}"));
    let mut out = String::new();
    out.push_str("---\n");
    out.push_str(&format!("id: {id}\n"));
    out.push_str(&format!("title: {}\n", fm_quote(&title_value)));
    out.push_str("keywords: []\n");
    out.push_str("related: []\n");
    out.push_str(&format!("source: [{}]\n", fm_quote(&source_name)));
    out.push_str("---\n");
    out.push_str(&content);
    fs::write(&pack_path, out).map_err(|e| err2(e.to_string()))?;
    Ok(pack_path)
}

// ------------------------------------------------------------- suggest ---

pub fn cmd_suggest(dir: &Path, pack_id: &str) -> CmdResult<Vec<String>> {
    if !is_valid_id(pack_id) {
        return Err((1, format!("invalid pack id '{pack_id}'")));
    }
    let path = dir.join("packs").join(format!("{pack_id}.md"));
    let text =
        fs::read_to_string(&path).map_err(|_| (1, format!("pack not found: '{pack_id}'")))?;
    let (fm, body) = parse_pack(&text, true)
        .map_err(|e| (1, format!("frontmatter parse error in '{pack_id}': {e}")))?;
    let title = crate::frontmatter::fm_get_str(&fm, "title").unwrap_or("");
    let keywords = fm_get_list(&fm, "keywords");
    Ok(uncovered_candidates(&body, title, &keywords))
}

#[cfg(test)]
mod tests {
    use super::{civil_from_days, source_id_from_relpath};

    #[test]
    fn source_id_rules() {
        assert_eq!(
            source_id_from_relpath("Orders Table.SQL"),
            "orders-table-sql"
        );
        assert_eq!(source_id_from_relpath("a/b_c.csv"), "a-b-c-csv");
        assert_eq!(source_id_from_relpath("---"), "source");
    }

    #[test]
    fn civil_date_known_values() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
    }
}

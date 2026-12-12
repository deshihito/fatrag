use crate::frontmatter::{
    classification_rank, fm_get_list, fm_get_str, is_external_uri, is_valid_id, parse_pack,
    Frontmatter, CLASSIFICATIONS,
};
use std::collections::HashSet;
use std::fs;
use std::path::Path;

fn read_pack_checked(
    root_resolved: &Path,
    pack_id: &str,
    max_rank: Option<u8>,
) -> Result<(Frontmatter, String), String> {
    if !is_valid_id(pack_id) {
        return Err(format!("invalid pack id '{pack_id}'"));
    }
    let packs_dir = fs::canonicalize(root_resolved.join("packs"))
        .map_err(|e| format!("packs directory missing: {e}"))?;
    let path = packs_dir.join(format!("{pack_id}.md"));
    if !path.is_file() {
        return Err(format!("pack not found: '{pack_id}'"));
    }
    let canon = fs::canonicalize(&path).map_err(|e| e.to_string())?;
    if !canon.starts_with(&packs_dir) {
        return Err(format!("pack id escapes packs directory: '{pack_id}'"));
    }
    let text = fs::read_to_string(&canon).map_err(|e| e.to_string())?;
    let (fm, _) = parse_pack(&text, true)
        .map_err(|e| format!("frontmatter parse error in '{pack_id}': {e}"))?;
    if let Some(mr) = max_rank {
        let cls = fm_get_str(&fm, "classification").unwrap_or("public");
        let rank = classification_rank(cls);
        if rank.map(|r| r > mr).unwrap_or(true) {
            return Err(format!("pack '{pack_id}' exceeds allowed classification"));
        }
    }
    Ok((fm, text))
}

/// Read one pack's body (frontmatter stripped) through the same checked
/// path as `get`. Used by search excerpt packing.
pub(crate) fn read_pack_body(
    root: &Path,
    pack_id: &str,
    max_rank: Option<u8>,
) -> Result<String, String> {
    let root_resolved = fs::canonicalize(root)
        .map_err(|_| format!("not a fatrag receptacle directory: {}", root.display()))?;
    let (_fm, text) = read_pack_checked(&root_resolved, pack_id, max_rank)?;
    let (_fm, body) = parse_pack(&text, true)
        .map_err(|e| format!("frontmatter parse error in '{pack_id}': {e}"))?;
    Ok(body)
}

pub fn get_pack(
    root: &Path,
    pack_id: &str,
    include_related: bool,
    max_classification: Option<&str>,
    asset_path_only: bool,
) -> Result<String, (u8, String)> {
    let max_rank = match max_classification {
        None => None,
        Some(cls) => match classification_rank(cls) {
            Some(r) => Some(r),
            None => {
                return Err((
                    2,
                    format!(
                        "invalid classification '{cls}' (allowed: {})",
                        CLASSIFICATIONS.join(", ")
                    ),
                ));
            }
        },
    };

    let root_resolved = fs::canonicalize(root).map_err(|_| {
        (
            2,
            format!("not a fatrag receptacle directory: {}", root.display()),
        )
    })?;
    if !root_resolved.join("packs").is_dir() {
        return Err((
            2,
            format!("not a fatrag receptacle directory: {}", root.display()),
        ));
    }

    let (fm, text) = read_pack_checked(&root_resolved, pack_id, max_rank).map_err(|e| (1, e))?;

    if asset_path_only {
        let Some(asset) = fm_get_str(&fm, "asset") else {
            return Err((1, format!("pack '{pack_id}' has no 'asset' field")));
        };
        if is_external_uri(asset) {
            return Ok(format!("{asset}\n"));
        }
        let assets_root = fs::canonicalize(root_resolved.join("assets"))
            .map_err(|_| (1, format!("invalid or missing asset '{asset}'")))?;
        let candidate = root_resolved.join(asset);
        let resolved = fs::canonicalize(&candidate)
            .map_err(|_| (1, format!("invalid or missing asset '{asset}'")))?;
        if !resolved.starts_with(&assets_root) || !resolved.is_file() {
            return Err((1, format!("invalid or missing asset '{asset}'")));
        }
        return Ok(format!("{}\n", resolved.display()));
    }

    let mut chunks = vec![(pack_id.to_string(), text)];
    if include_related {
        let mut seen = HashSet::new();
        seen.insert(pack_id.to_string());
        for rel in fm_get_list(&fm, "related") {
            if seen.contains(&rel) {
                continue;
            }
            seen.insert(rel.clone());
            match read_pack_checked(&root_resolved, &rel, max_rank) {
                Ok((_, rel_text)) => chunks.push((rel, rel_text)),
                Err(e) => {
                    eprintln!("warning: skipping related pack '{rel}': {e}");
                }
            }
        }
    }

    let mut out = String::new();
    if chunks.len() == 1 {
        out.push_str(&chunks[0].1);
        if !out.ends_with('\n') {
            out.push('\n');
        }
    } else {
        for (idx, (pid, content)) in chunks.iter().enumerate() {
            if idx > 0 {
                out.push('\n');
            }
            out.push_str(&format!("=== pack: {pid} ===\n"));
            out.push_str(content);
            if !content.ends_with('\n') {
                out.push('\n');
            }
        }
    }
    Ok(out)
}

use crate::frontmatter::{
    classification_rank, fm_get_list, fm_get_str, is_external_uri, is_valid_date, is_valid_id,
    is_valid_modality, is_valid_sha256, parse_pack, parse_parent_segments, Frontmatter,
    CLASSIFICATIONS, MODALITIES,
};
use crate::scan::scan_receptacle;
use regex::Regex;
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

const REQUIRED_NONEMPTY: &[&str] = &["id", "title", "keywords", "source"];
const REQUIRED_ALLOW_EMPTY: &[&str] = &["related"];
const SIZE_MIN: usize = 500;
const SIZE_MAX: usize = 16000;
const MAX_HOPS: usize = 3;
const MAX_INDEX_ENTRIES: usize = 60;
const ASSET_WARN_BYTES: u64 = 10 * 1024 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct ValidateResult {
    pub ok: bool,
    pub packs: usize,
    pub sources: usize,
    pub excluded: usize,
    pub warnings: Vec<String>,
    pub failures: Vec<String>,
}

struct PackRecord {
    id: Option<String>,
    fm: Frontmatter,
    file: String,
    name: String,
}

fn md_link_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\]\(([^)]+\.md)\)").unwrap())
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut fh = fs::File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = fh.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn lexical_normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(comp);
                }
            }
            other => out.push(other),
        }
    }
    out
}

fn resolve_in_dir(base_resolved: &Path, rel: &Path) -> Option<PathBuf> {
    let joined = lexical_normalize(&base_resolved.join(rel));
    if joined.exists() {
        let canon = fs::canonicalize(&joined).ok()?;
        if canon.starts_with(base_resolved) {
            Some(canon)
        } else {
            None
        }
    } else if joined.starts_with(base_resolved) {
        Some(joined)
    } else {
        None
    }
}

fn is_truthy(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
    }
}

pub fn validate_receptacle(root: &Path, enterprise: bool) -> ValidateResult {
    let root_resolved = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let mut failures = Vec::new();
    let mut warnings = Vec::new();

    // ---- packs ----
    let mut packs: BTreeMap<String, usize> = BTreeMap::new();
    let mut pack_records: Vec<PackRecord> = Vec::new();

    let mut md_files: Vec<PathBuf> = fs::read_dir(root.join("packs"))
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && p.extension().and_then(|s| s.to_str()) == Some("md"))
        .collect();
    md_files.sort();

    for path in md_files {
        let fname = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) => {
                failures.push(format!("{fname}: frontmatter parse error: {e}"));
                continue;
            }
        };
        let (fm, body) = match parse_pack(&text, true) {
            Ok(v) => v,
            Err(e) => {
                failures.push(format!("{fname}: frontmatter parse error: {e}"));
                continue;
            }
        };

        for field in REQUIRED_NONEMPTY {
            let ok = fm.get(*field).map(|v| v.is_nonempty()).unwrap_or(false);
            if !ok {
                failures.push(format!("{fname}: missing frontmatter field '{field}'"));
            }
        }
        for field in REQUIRED_ALLOW_EMPTY {
            if !fm.contains_key(*field) {
                failures.push(format!("{fname}: missing frontmatter field '{field}'"));
            }
        }

        let pid = fm_get_str(&fm, "id").map(|s| s.to_string());
        if let Some(ref p) = pid {
            if !is_valid_id(p) {
                failures.push(format!("{fname}: invalid id '{p}' (must match [a-z0-9-]+)"));
            }
            if fname != format!("{p}.md") {
                failures.push(format!("{fname}: filename does not match id '{p}'"));
            }
        }

        if let Some(parent) = fm_get_str(&fm, "parent") {
            if parse_parent_segments(parent).is_none() {
                failures.push(format!(
                    "{fname}: invalid parent '{parent}' (must be '<domain>' or '<domain>/<sub>' with [a-z0-9-] segments)"
                ));
            }
        }

        if let Some(cls) = fm_get_str(&fm, "classification") {
            if classification_rank(cls).is_none() {
                failures.push(format!(
                    "{fname}: invalid classification '{cls}' (allowed: {})",
                    CLASSIFICATIONS.join(", ")
                ));
            }
        } else if enterprise {
            failures.push(format!(
                "{fname}: missing required 'classification' in enterprise mode"
            ));
        }

        if let Some(updated) = fm_get_str(&fm, "updated") {
            if !is_valid_date(updated) {
                failures.push(format!(
                    "{fname}: invalid updated date '{updated}' (expected YYYY-MM-DD)"
                ));
            }
        }

        let modality = fm_get_str(&fm, "modality").map(|s| s.to_string());
        if let Some(ref m) = modality {
            if !is_valid_modality(m) {
                failures.push(format!(
                    "{fname}: invalid modality '{m}' (allowed: {})",
                    MODALITIES.join(", ")
                ));
            }
        }

        let asset = fm_get_str(&fm, "asset").map(|s| s.to_string());
        let asset_sha = fm_get_str(&fm, "asset_sha256").map(|s| s.to_string());
        if let Some(ref sha) = asset_sha {
            if !is_valid_sha256(sha) {
                failures.push(format!(
                    "{fname}: invalid asset_sha256 '{sha}' (expected 64 lowercase hex chars)"
                ));
            }
        }

        if let Some(ref m) = modality {
            if m != "text" && asset.is_none() {
                failures.push(format!(
                    "{fname}: non-text modality '{m}' requires 'asset' field"
                ));
            }
        }

        if let Some(ref asset_val) = asset {
            if !is_external_uri(asset_val) {
                let assets_root = fs::canonicalize(root_resolved.join("assets"))
                    .unwrap_or_else(|_| lexical_normalize(&root_resolved.join("assets")));
                let cand = lexical_normalize(&root_resolved.join(asset_val));
                let resolved_asset = if cand.exists() {
                    fs::canonicalize(&cand)
                        .ok()
                        .filter(|c| c.starts_with(&assets_root))
                } else if cand.starts_with(&assets_root) {
                    Some(cand)
                } else {
                    None
                };
                match resolved_asset {
                    None => {
                        failures.push(format!(
                            "{fname}: asset '{asset_val}' must reside inside assets/ directory"
                        ));
                    }
                    Some(asset_path) if !asset_path.is_file() => {
                        failures.push(format!("{fname}: asset file missing '{asset_val}'"));
                    }
                    Some(asset_path) => {
                        if let Some(ref sha) = asset_sha {
                            if is_valid_sha256(sha) {
                                if let Ok(actual_sha) = sha256_file(&asset_path) {
                                    if actual_sha != *sha {
                                        failures.push(format!(
                                            "{fname}: asset_sha256 mismatch for '{asset_val}' (expected {sha}, got {actual_sha})"
                                        ));
                                    }
                                }
                            }
                        }
                        if let Ok(meta) = fs::metadata(&asset_path) {
                            if meta.len() > ASSET_WARN_BYTES {
                                let lbl = pid.as_deref().unwrap_or(&fname);
                                warnings.push(format!(
                                    "{lbl}: asset '{asset_val}' is {} bytes (>{ASSET_WARN_BYTES}; consider Git LFS or external URI)",
                                    meta.len()
                                ));
                            }
                        }
                    }
                }
            }
        }

        let body_chars = body.chars().count();
        let label = pid.clone().unwrap_or_else(|| fname.clone());

        // Keyword lint (warnings only, never failures): thin keyword lists
        // and body terms not covered by title/keywords cap search recall,
        // because search matches title/keywords only. Deterministic rules
        // live in lint.rs; `fatrag suggest` prints the same candidates.
        let kw_list = fm_get_list(&fm, "keywords");
        if kw_list.len() < 3 {
            warnings.push(format!(
                "{label}: keyword lint: only {} keyword(s) (< 3); add more keywords (see `fatrag suggest`)",
                kw_list.len()
            ));
        }
        let title = fm_get_str(&fm, "title").unwrap_or("");
        for cand in crate::lint::uncovered_candidates(&body, title, &kw_list) {
            warnings.push(format!(
                "{label}: keyword lint: term '{cand}' appears in body but is not covered by title/keywords"
            ));
        }

        let idx = pack_records.len();
        pack_records.push(PackRecord {
            id: pid.clone(),
            fm,
            file: format!("packs/{fname}"),
            name: fname,
        });

        if let Some(p) = pid {
            if packs.contains_key(&p) {
                failures.push(format!("duplicate pack id: {p}"));
            } else {
                packs.insert(p, idx);
            }
        }

        if !(SIZE_MIN..=SIZE_MAX).contains(&body_chars) {
            warnings.push(format!(
                "{label}: body size {body_chars} chars outside {SIZE_MIN}-{SIZE_MAX}"
            ));
        }
    }

    // ---- related links ----
    for rec in &pack_records {
        let label = rec.id.as_deref().unwrap_or(&rec.name);
        for rel in fm_get_list(&rec.fm, "related") {
            if !packs.contains_key(&rel) {
                failures.push(format!("{label}: related link to missing pack '{rel}'"));
            }
        }
    }

    // ---- manifest coverage ----
    let manifest_path = root.join("MANIFEST.json");
    let mut sources: BTreeMap<String, Value> = BTreeMap::new();
    let mut excluded_count = 0usize;
    if !manifest_path.exists() {
        failures.push("MANIFEST.json missing".to_string());
    } else {
        match fs::read_to_string(&manifest_path)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()))
        {
            Ok(data) => {
                if let Some(arr) = data
                    .as_object()
                    .and_then(|o| o.get("sources"))
                    .and_then(|v| v.as_array())
                {
                    for s in arr {
                        let Some(sid) = s
                            .as_object()
                            .and_then(|o| o.get("id"))
                            .and_then(|v| v.as_str())
                        else {
                            failures.push("MANIFEST.json: source entry missing 'id'".to_string());
                            continue;
                        };
                        if sources.contains_key(sid) {
                            failures.push(format!("MANIFEST.json: duplicate source id '{sid}'"));
                            continue;
                        }
                        sources.insert(sid.to_string(), s.clone());
                    }
                } else {
                    failures.push(
                        "MANIFEST.json unreadable: MANIFEST.json must contain a 'sources' list"
                            .to_string(),
                    );
                }
            }
            Err(e) => failures.push(format!("MANIFEST.json unreadable: {e}")),
        }
    }

    for (sid, s) in &sources {
        let obj = s.as_object();
        if is_truthy(obj.and_then(|o| o.get("missing"))) {
            warnings.push(format!("source {sid}: marked missing"));
            continue;
        }
        let covered: Vec<String> = obj
            .and_then(|o| o.get("covered_by"))
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();

        if is_truthy(obj.and_then(|o| o.get("excluded"))) {
            excluded_count += 1;
            if !covered.is_empty() {
                failures.push(format!(
                    "source {sid}: marked excluded but still has covered_by"
                ));
            }
            continue;
        }
        if covered.is_empty() {
            failures.push(format!("source {sid}: not covered by any pack"));
        }
        for pid in &covered {
            match packs.get(pid) {
                None => failures.push(format!("source {sid}: covered_by missing pack '{pid}'")),
                Some(&ridx) => {
                    let pack_sources = fm_get_list(&pack_records[ridx].fm, "source");
                    if !pack_sources.contains(sid) {
                        failures.push(format!(
                            "source {sid}: covered_by '{pid}' but pack does not list it in source"
                        ));
                    }
                }
            }
        }
    }

    for rec in &pack_records {
        let label = rec.id.as_deref().unwrap_or(&rec.name);
        for sid in fm_get_list(&rec.fm, "source") {
            match sources.get(&sid) {
                None => failures.push(format!("{label}: source '{sid}' not in MANIFEST.json")),
                Some(s) => {
                    let obj = s.as_object();
                    if is_truthy(obj.and_then(|o| o.get("excluded"))) {
                        failures.push(format!("{label}: references excluded source '{sid}'"));
                    } else if let Some(ref pid) = rec.id {
                        let covered: Vec<&str> = obj
                            .and_then(|o| o.get("covered_by"))
                            .and_then(|v| v.as_array())
                            .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
                            .unwrap_or_default();
                        if !covered.contains(&pid.as_str()) {
                            failures.push(format!(
                                "{label}: lists source '{sid}' but manifest covered_by does not include it"
                            ));
                        }
                    }
                }
            }
        }
    }

    // ---- index consistency ----
    let index_path = root.join("index.json");
    let mut indexed_ids: BTreeSet<String> = BTreeSet::new();
    if !index_path.exists() {
        failures.push("index.json missing (run build_index.py)".to_string());
    } else {
        match fs::read_to_string(&index_path)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()))
        {
            Ok(idx) => {
                if let Some(arr) = idx
                    .as_object()
                    .and_then(|o| o.get("packs"))
                    .and_then(|v| v.as_array())
                {
                    for e in arr {
                        let eid = e.get("id").and_then(|v| v.as_str()).unwrap_or("");
                        let efile = e.get("file").and_then(|v| v.as_str()).unwrap_or("");
                        if !eid.is_empty() {
                            indexed_ids.insert(eid.to_string());
                        }
                        match resolve_in_dir(&root_resolved, Path::new(efile)) {
                            None => failures.push(format!(
                                "index entry {eid}: file escapes receptacle '{efile}'"
                            )),
                            Some(tp) if !tp.is_file() => {
                                failures.push(format!("index entry {eid}: file missing {efile}"))
                            }
                            Some(_) => {}
                        }
                    }
                } else {
                    failures.push(
                        "index.json unreadable: index.json must contain a 'packs' list".to_string(),
                    );
                }
            }
            Err(e) => failures.push(format!("index.json unreadable: {e}")),
        }
    }

    for pid in packs.keys() {
        if !indexed_ids.contains(pid) {
            failures.push(format!("{pid}: pack not in index.json"));
        }
    }

    // ---- reachability BFS from INDEX.md ----
    let mut file_of_pack: HashMap<String, String> = HashMap::new();
    for (pid, &ridx) in &packs {
        file_of_pack.insert(pack_records[ridx].file.clone(), pid.clone());
    }
    let mut pack_dist: HashMap<String, usize> = HashMap::new();

    if root.join("INDEX.md").is_file() {
        let mut queue: VecDeque<(bool, String, usize)> = VecDeque::new(); // true = file, false = pack
        let mut seen_files: HashSet<String> = HashSet::new();
        queue.push_back((true, "INDEX.md".to_string(), 0));
        seen_files.insert("INDEX.md".to_string());

        let link_re = md_link_regex();
        while let Some((is_file, cur, d)) = queue.pop_front() {
            if is_file {
                let text = fs::read_to_string(root_resolved.join(&cur)).unwrap_or_default();
                let links: Vec<&str> = link_re
                    .captures_iter(&text)
                    .filter_map(|c| c.get(1).map(|m| m.as_str()))
                    .collect();
                if links.len() > MAX_INDEX_ENTRIES {
                    warnings.push(format!(
                        "{cur}: {} entries exceeds recommended max {MAX_INDEX_ENTRIES}",
                        links.len()
                    ));
                }
                let base_parent = Path::new(&cur).parent().unwrap_or(Path::new(""));
                for link in links {
                    let rel = base_parent.join(link);
                    match resolve_in_dir(&root_resolved, &rel) {
                        None => {
                            failures.push(format!("{cur}: link escapes receptacle '{link}'"));
                        }
                        Some(tp) if !tp.is_file() => {
                            failures.push(format!("{cur}: broken link '{link}'"));
                        }
                        Some(tp) => {
                            let norm_rel = tp
                                .strip_prefix(&root_resolved)
                                .unwrap_or(&tp)
                                .to_string_lossy()
                                .replace('\\', "/");
                            if let Some(pid) = file_of_pack.get(&norm_rel) {
                                let better =
                                    pack_dist.get(pid).map(|&old| d + 1 < old).unwrap_or(true);
                                if better {
                                    pack_dist.insert(pid.clone(), d + 1);
                                    queue.push_back((false, pid.clone(), d + 1));
                                }
                            } else if !seen_files.contains(&norm_rel) {
                                seen_files.insert(norm_rel.clone());
                                queue.push_back((true, norm_rel, d + 1));
                            }
                        }
                    }
                }
            } else {
                let pid = &cur;
                if let Some(&best) = pack_dist.get(pid) {
                    if d > best {
                        continue;
                    }
                }
                if let Some(&ridx) = packs.get(pid) {
                    for rel in fm_get_list(&pack_records[ridx].fm, "related") {
                        if packs.contains_key(&rel) {
                            let better =
                                pack_dist.get(&rel).map(|&old| d + 1 < old).unwrap_or(true);
                            if better {
                                pack_dist.insert(rel.clone(), d + 1);
                                queue.push_back((false, rel, d + 1));
                            }
                        }
                    }
                }
            }
        }
    } else {
        failures.push("INDEX.md missing (run build_index.py)".to_string());
    }

    for pid in packs.keys() {
        match pack_dist.get(pid) {
            None => failures.push(format!("{pid}: unreachable from INDEX.md (orphan)")),
            Some(&d) if d > MAX_HOPS => {
                failures.push(format!("{pid}: {d} hops from INDEX.md (max {MAX_HOPS})"))
            }
            Some(_) => {}
        }
    }

    // ---- enterprise secret/PII gate ----
    if enterprise {
        for f in scan_receptacle(root) {
            failures.push(format!(
                "scan: {}:{} [{}] {}",
                f.file, f.line, f.pattern, f.masked
            ));
        }
    }

    ValidateResult {
        ok: failures.is_empty(),
        packs: packs.len(),
        sources: sources.len(),
        excluded: excluded_count,
        warnings,
        failures,
    }
}

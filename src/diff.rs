use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct DiffResult {
    pub added: Vec<String>,
    pub modified: Vec<String>,
    pub removed: Vec<String>,
    pub unchanged: Vec<String>,
}

struct SourceMeta {
    sha256: Option<String>,
    excluded: bool,
    missing: bool,
}

fn load_manifest(path: &Path) -> Result<BTreeMap<String, SourceMeta>, String> {
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let data: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let sources = data
        .as_object()
        .and_then(|o| o.get("sources"))
        .and_then(|v| v.as_array())
        .ok_or_else(|| "manifest must contain a 'sources' list".to_string())?;

    let mut by_id = BTreeMap::new();
    for s in sources {
        let obj = s
            .as_object()
            .ok_or_else(|| "each source entry must have a string 'id'".to_string())?;
        let id = obj
            .get("id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| "each source entry must have a string 'id'".to_string())?
            .to_string();
        let sha256 = obj.get("sha256").and_then(|v| v.as_str()).map(|s| s.to_string());
        let excluded = is_truthy(obj.get("excluded"));
        let missing = is_truthy(obj.get("missing"));
        by_id.insert(id, SourceMeta { sha256, excluded, missing });
    }
    Ok(by_id)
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

pub fn diff_manifests(old_path: &Path, new_path: &Path) -> Result<DiffResult, String> {
    let old_sources = load_manifest(old_path)?;
    let new_sources = load_manifest(new_path)?;

    let old_ids: BTreeSet<&String> = old_sources.keys().collect();
    let new_ids: BTreeSet<&String> = new_sources.keys().collect();

    let added: Vec<String> = new_ids.difference(&old_ids).map(|s| (*s).clone()).collect();
    let removed: Vec<String> = old_ids.difference(&new_ids).map(|s| (*s).clone()).collect();
    let mut modified = Vec::new();
    let mut unchanged = Vec::new();

    for sid in old_ids.intersection(&new_ids) {
        let o = &old_sources[*sid];
        let n = &new_sources[*sid];
        if o.sha256 != n.sha256 || o.excluded != n.excluded || o.missing != n.missing {
            modified.push((*sid).clone());
        } else {
            unchanged.push((*sid).clone());
        }
    }

    Ok(DiffResult {
        added,
        modified,
        removed,
        unchanged,
    })
}

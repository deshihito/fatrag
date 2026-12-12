use fatrag::frontmatter::{is_valid_date, parse_pack, parse_parent_segments, FmValue};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(name: &str) -> Self {
        let id = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!(
            "fatrag-test-{}-{}-{name}",
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn bin_path() -> &'static str {
    env!("CARGO_BIN_EXE_fatrag")
}

fn run_cli(args: &[&str]) -> Output {
    Command::new(bin_path()).args(args).output().unwrap()
}

fn stdout_str(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn stderr_str(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).to_string()
}

#[derive(Default)]
struct PackSpec<'a> {
    title: Option<&'a str>,
    keywords: Option<&'a str>,
    related: Option<&'a str>,
    source: Option<&'a str>,
    parent: Option<&'a str>,
    summary: Option<&'a str>,
    classification: Option<&'a str>,
    updated: Option<&'a str>,
    modality: Option<&'a str>,
    asset: Option<&'a str>,
    asset_sha256: Option<&'a str>,
    mime: Option<&'a str>,
    body: Option<&'a str>,
}

fn write_pack(root: &Path, pid: &str, spec: PackSpec) {
    let default_src = format!("[src-{pid}]");
    let mut lines = vec![
        "---".to_string(),
        format!("id: {pid}"),
        format!("title: {}", spec.title.unwrap_or("Title")),
        format!("keywords: {}", spec.keywords.unwrap_or("[alpha]")),
        format!("related: {}", spec.related.unwrap_or("[]")),
        format!("source: {}", spec.source.unwrap_or(&default_src)),
    ];
    if let Some(v) = spec.parent {
        lines.push(format!("parent: {v}"));
    }
    if let Some(v) = spec.summary {
        lines.push(format!("summary: {v}"));
    }
    if let Some(v) = spec.classification {
        lines.push(format!("classification: {v}"));
    }
    if let Some(v) = spec.updated {
        lines.push(format!("updated: {v}"));
    }
    if let Some(v) = spec.modality {
        lines.push(format!("modality: {v}"));
    }
    if let Some(v) = spec.asset {
        lines.push(format!("asset: {v}"));
    }
    if let Some(v) = spec.asset_sha256 {
        lines.push(format!("asset_sha256: {v}"));
    }
    if let Some(v) = spec.mime {
        lines.push(format!("mime: {v}"));
    }
    lines.push("---".to_string());
    let default_body = "body ".repeat(120);
    lines.push(spec.body.unwrap_or(&default_body).to_string());
    fs::create_dir_all(root.join("packs")).unwrap();
    fs::write(
        root.join("packs").join(format!("{pid}.md")),
        lines.join("\n") + "\n",
    )
    .unwrap();
}

#[test]
fn test_frontmatter_inline_list_block_list_and_strict_errors() {
    let text = "---\nid: p1\ntitle: \"Hello, World\"\nkeywords: [alpha, \"beta, gamma\", 'delta']\nrelated: []\n---\nbody\n";
    let (fm, body) = parse_pack(text, true).unwrap();
    assert_eq!(fm.get("id"), Some(&FmValue::Str("p1".into())));
    assert_eq!(fm.get("title"), Some(&FmValue::Str("Hello, World".into())));
    assert_eq!(
        fm.get("keywords"),
        Some(&FmValue::List(vec![
            "alpha".into(),
            "beta, gamma".into(),
            "delta".into()
        ]))
    );
    assert_eq!(fm.get("related"), Some(&FmValue::List(vec![])));
    assert_eq!(body, "body\n");

    let bom_crlf = "\u{feff}---\r\nid: p1\r\nkeywords:\r\n  - one\r\n  - two\r\n---\r\nline1\r\n----\r\nline2\r\n";
    let (fm2, body2) = parse_pack(bom_crlf, true).unwrap();
    assert_eq!(
        fm2.get("keywords"),
        Some(&FmValue::List(vec!["one".into(), "two".into()]))
    );
    assert!(body2.contains("----"));

    assert!(parse_pack("---\nid: p1\nbad line\n---\n", true).is_err());
    assert!(parse_pack("---\nid: p1\n----\n", true).is_err());
    assert!(parse_pack("---\nid: p1\nkeywords: [a, b\n---\n", true).is_err());

    assert_eq!(parse_parent_segments("sales"), Some(vec!["sales"]));
    assert_eq!(
        parse_parent_segments("sales/orders"),
        Some(vec!["sales", "orders"])
    );
    assert_eq!(parse_parent_segments("../evil"), None);
    assert_eq!(parse_parent_segments("a/b/c"), None);
    assert_eq!(parse_parent_segments("Sales"), None);
    assert!(is_valid_date("2026-12-06"));
    assert!(!is_valid_date("2026-02-30"));
}

#[test]
fn test_empty_related_and_excluded_source_pass() {
    let tmp = TempDir::new("empty-related");
    write_pack(
        &tmp.path,
        "pack-a",
        PackSpec {
            title: Some("Pack A"),
            classification: Some("public"),
            ..Default::default()
        },
    );
    fs::write(
        tmp.path.join("MANIFEST.json"),
        json!({
            "sources": [
                {"id": "src-pack-a", "locator": "a.txt", "covered_by": ["pack-a"]},
                {"id": "src-pii", "locator": "pii.csv", "covered_by": [], "excluded": "PII"}
            ]
        })
        .to_string(),
    )
    .unwrap();

    let r_idx = run_cli(&["index", tmp.path.to_str().unwrap()]);
    assert_eq!(r_idx.status.code(), Some(0), "{}", stderr_str(&r_idx));

    let r_val = run_cli(&["validate", tmp.path.to_str().unwrap(), "--json"]);
    assert_eq!(r_val.status.code(), Some(0), "{}", stdout_str(&r_val));
    let data: Value = serde_json::from_str(&stdout_str(&r_val)).unwrap();
    assert_eq!(data["ok"], true);
    assert_eq!(data["excluded"], 1);
}

#[test]
fn test_three_level_hierarchy_and_stale_cleanup() {
    let tmp = TempDir::new("three-level");
    write_pack(
        &tmp.path,
        "p-order",
        PackSpec {
            parent: Some("sales/orders"),
            classification: Some("internal"),
            ..Default::default()
        },
    );
    write_pack(
        &tmp.path,
        "p-top",
        PackSpec {
            classification: Some("public"),
            ..Default::default()
        },
    );
    fs::write(
        tmp.path.join("MANIFEST.json"),
        json!({
            "sources": [
                {"id": "src-p-order", "locator": "o.sql", "covered_by": ["p-order"]},
                {"id": "src-p-top", "locator": "t.md", "covered_by": ["p-top"]}
            ]
        })
        .to_string(),
    )
    .unwrap();

    fs::create_dir_all(tmp.path.join("index")).unwrap();
    fs::write(tmp.path.join("index/stale.md"), "# stale\n").unwrap();

    let r_idx = run_cli(&["index", tmp.path.to_str().unwrap()]);
    assert_eq!(r_idx.status.code(), Some(0), "{}", stderr_str(&r_idx));
    assert!(!tmp.path.join("index/stale.md").exists());
    assert!(tmp.path.join("index/sales.md").is_file());
    assert!(tmp.path.join("index/sales/orders.md").is_file());

    let r_val = run_cli(&["validate", tmp.path.to_str().unwrap(), "--enterprise", "--json"]);
    assert_eq!(r_val.status.code(), Some(0), "{}", stdout_str(&r_val));
    let data: Value = serde_json::from_str(&stdout_str(&r_val)).unwrap();
    assert_eq!(data["ok"], true);
}

#[test]
fn test_parent_path_traversal_rejected() {
    let tmp = TempDir::new("traversal");
    write_pack(
        &tmp.path,
        "evil",
        PackSpec {
            parent: Some("../../pwned"),
            ..Default::default()
        },
    );
    let r_idx = run_cli(&["index", tmp.path.to_str().unwrap()]);
    assert_eq!(r_idx.status.code(), Some(1));
    assert!(stderr_str(&r_idx).contains("invalid parent"));
}

#[test]
fn test_broken_link_and_multihop_related_bfs() {
    let tmp = TempDir::new("bfs");
    write_pack(
        &tmp.path,
        "p1",
        PackSpec {
            related: Some("[p2]"),
            ..Default::default()
        },
    );
    write_pack(
        &tmp.path,
        "p2",
        PackSpec {
            related: Some("[p3]"),
            ..Default::default()
        },
    );
    write_pack(&tmp.path, "p3", PackSpec::default());
    fs::write(
        tmp.path.join("MANIFEST.json"),
        json!({
            "sources": [
                {"id": "src-p1", "locator": "1", "covered_by": ["p1"]},
                {"id": "src-p2", "locator": "2", "covered_by": ["p2"]},
                {"id": "src-p3", "locator": "3", "covered_by": ["p3"]}
            ]
        })
        .to_string(),
    )
    .unwrap();
    run_cli(&["index", tmp.path.to_str().unwrap()]);

    // Only p1 linked directly from INDEX.md -> p1(1) -> p2(2) -> p3(3)
    fs::write(tmp.path.join("INDEX.md"), "# INDEX\n\n- [p1](packs/p1.md)\n").unwrap();
    let r_ok = run_cli(&["validate", tmp.path.to_str().unwrap(), "--json"]);
    assert_eq!(r_ok.status.code(), Some(0), "{}", stdout_str(&r_ok));

    // Add a broken link
    fs::write(
        tmp.path.join("INDEX.md"),
        "# INDEX\n\n- [p1](packs/p1.md)\n- [ghost](packs/ghost.md)\n",
    )
    .unwrap();
    let r_bad = run_cli(&["validate", tmp.path.to_str().unwrap(), "--json"]);
    assert_eq!(r_bad.status.code(), Some(1));
    assert!(stdout_str(&r_bad).contains("broken link"));
}

#[test]
fn test_enterprise_classification_and_secret_scan() {
    let tmp = TempDir::new("enterprise");
    let fake_key = format!("{}IOSFODNN7EXAMPLE", "AKIA");
    let body = format!("body {} key={}", "x".repeat(500), fake_key);
    write_pack(
        &tmp.path,
        "leak",
        PackSpec {
            body: Some(&body),
            ..Default::default()
        },
    );
    fs::write(
        tmp.path.join("MANIFEST.json"),
        json!({
            "sources": [{"id": "src-leak", "locator": "l.md", "covered_by": ["leak"]}]
        })
        .to_string(),
    )
    .unwrap();
    run_cli(&["index", tmp.path.to_str().unwrap()]);

    let r_val = run_cli(&["validate", tmp.path.to_str().unwrap(), "--enterprise", "--json"]);
    assert_eq!(r_val.status.code(), Some(1));
    let out = stdout_str(&r_val);
    assert!(out.contains("missing required 'classification'"));
    assert!(out.contains("aws_access_key"));
    assert!(!out.contains(&fake_key));

    let r_scan = run_cli(&["scan", tmp.path.to_str().unwrap(), "--json"]);
    assert_eq!(r_scan.status.code(), Some(1));
}

#[test]
fn test_search_get_ls_semantics_and_diff() {
    let tmp = TempDir::new("search-get");
    write_pack(
        &tmp.path,
        "p-pub",
        PackSpec {
            title: Some("受注 ＦＯＯ テーブル"),
            keywords: Some("[受注, foo]"),
            related: Some("[p-sec]"),
            parent: Some("sales/orders"),
            classification: Some("public"),
            ..Default::default()
        },
    );
    write_pack(
        &tmp.path,
        "p-sec",
        PackSpec {
            title: Some("受注 機密ルール"),
            keywords: Some("[受注, 機密]"),
            parent: Some("sales/orders"),
            classification: Some("confidential"),
            ..Default::default()
        },
    );
    fs::write(tmp.path.join("semantics.md"), "# Semantics\n受注 = order\n").unwrap();
    run_cli(&["index", tmp.path.to_str().unwrap()]);

    // NFKC + casefold search + max-classification
    let r_s = run_cli(&[
        "search",
        tmp.path.to_str().unwrap(),
        "--json",
        "--parent",
        "sales",
        "--max-classification",
        "internal",
        "foo",
        "受注",
    ]);
    assert_eq!(r_s.status.code(), Some(0));
    let data: Value = serde_json::from_str(&stdout_str(&r_s)).unwrap();
    assert_eq!(data["packs"].as_array().unwrap().len(), 1);
    assert_eq!(data["packs"][0]["id"], "p-pub");

    // get --related with --max-classification skips confidential
    let r_g = run_cli(&[
        "get",
        tmp.path.to_str().unwrap(),
        "p-pub",
        "--related",
        "--max-classification",
        "internal",
    ]);
    assert_eq!(r_g.status.code(), Some(0));
    assert!(stdout_str(&r_g).contains("p-pub"));
    assert!(!stdout_str(&r_g).contains("機密ルール"));

    // ls and semantics
    let r_ls = run_cli(&["ls", tmp.path.to_str().unwrap()]);
    assert_eq!(r_ls.status.code(), Some(0));
    assert!(stdout_str(&r_ls).contains("# INDEX"));

    let r_sem = run_cli(&["semantics", tmp.path.to_str().unwrap()]);
    assert_eq!(r_sem.status.code(), Some(0));
    assert!(stdout_str(&r_sem).contains("受注 = order"));

    // diff
    let old_m = tmp.path.join("old.json");
    let new_m = tmp.path.join("new.json");
    fs::write(
        &old_m,
        json!({
            "sources": [
                {"id": "s1", "sha256": "aaa"},
                {"id": "s2", "sha256": "bbb"},
                {"id": "s3", "sha256": "ccc"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    fs::write(
        &new_m,
        json!({
            "sources": [
                {"id": "s1", "sha256": "aaa"},
                {"id": "s2", "sha256": "bbb2"},
                {"id": "s4", "sha256": "ddd"}
            ]
        })
        .to_string(),
    )
    .unwrap();
    let r_d = run_cli(&[
        "diff",
        old_m.to_str().unwrap(),
        new_m.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(r_d.status.code(), Some(0));
    let d: Value = serde_json::from_str(&stdout_str(&r_d)).unwrap();
    assert_eq!(d["added"], json!(["s4"]));
    assert_eq!(d["modified"], json!(["s2"]));
    assert_eq!(d["removed"], json!(["s3"]));
    assert_eq!(d["unchanged"], json!(["s1"]));
}

#[test]
fn test_multimodal_valid_and_failures() {
    let tmp = TempDir::new("multimodal");
    fs::create_dir_all(tmp.path.join("assets")).unwrap();
    let img_bytes = b"\x89PNG\r\n\x1a\nfake-image-data";
    fs::write(tmp.path.join("assets/er.png"), img_bytes).unwrap();
    let mut hasher = Sha256::new();
    hasher.update(img_bytes);
    let img_sha: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();

    write_pack(
        &tmp.path,
        "er-diagram",
        PackSpec {
            title: Some("受注 ER 図"),
            keywords: Some("[受注, ER図]"),
            classification: Some("internal"),
            modality: Some("image"),
            asset: Some("assets/er.png"),
            asset_sha256: Some(&img_sha),
            mime: Some("image/png"),
            ..Default::default()
        },
    );
    write_pack(
        &tmp.path,
        "meeting-audio",
        PackSpec {
            title: Some("受注音声"),
            keywords: Some("[受注, 音声]"),
            classification: Some("internal"),
            modality: Some("audio"),
            asset: Some("https://storage.example.com/meeting.mp3"),
            mime: Some("audio/mpeg"),
            ..Default::default()
        },
    );
    fs::write(
        tmp.path.join("MANIFEST.json"),
        json!({
            "sources": [
                {"id": "src-er-diagram", "locator": "assets/er.png", "covered_by": ["er-diagram"]},
                {"id": "src-meeting-audio", "locator": "https://storage.example.com/meeting.mp3", "covered_by": ["meeting-audio"]}
            ]
        })
        .to_string(),
    )
    .unwrap();

    assert_eq!(run_cli(&["index", tmp.path.to_str().unwrap()]).status.code(), Some(0));
    assert_eq!(
        run_cli(&["validate", tmp.path.to_str().unwrap(), "--enterprise", "--json"])
            .status
            .code(),
        Some(0)
    );

    let r_img = run_cli(&[
        "search",
        tmp.path.to_str().unwrap(),
        "--json",
        "--modality",
        "image",
        "受注",
    ]);
    assert_eq!(r_img.status.code(), Some(0));
    let sdata: Value = serde_json::from_str(&stdout_str(&r_img)).unwrap();
    assert_eq!(sdata["packs"][0]["id"], "er-diagram");

    let r_ap = run_cli(&["get", tmp.path.to_str().unwrap(), "er-diagram", "--asset-path"]);
    assert_eq!(r_ap.status.code(), Some(0));
    assert_eq!(
        fs::canonicalize(stdout_str(&r_ap).trim()).unwrap(),
        fs::canonicalize(tmp.path.join("assets/er.png")).unwrap()
    );

    let r_uri = run_cli(&["get", tmp.path.to_str().unwrap(), "meeting-audio", "--asset-path"]);
    assert_eq!(r_uri.status.code(), Some(0));
    assert_eq!(stdout_str(&r_uri).trim(), "https://storage.example.com/meeting.mp3");

    // Failures: missing asset, escape assets/, sha mismatch
    let bad = TempDir::new("multimodal-bad");
    fs::create_dir_all(bad.path.join("assets")).unwrap();
    fs::write(bad.path.join("assets/doc.pdf"), b"%PDF-1.7 test").unwrap();
    write_pack(
        &bad.path,
        "no-asset",
        PackSpec {
            modality: Some("pdf"),
            ..Default::default()
        },
    );
    write_pack(
        &bad.path,
        "escape-asset",
        PackSpec {
            modality: Some("image"),
            asset: Some("../outside.png"),
            ..Default::default()
        },
    );
    write_pack(
        &bad.path,
        "bad-sha",
        PackSpec {
            modality: Some("pdf"),
            asset: Some("assets/doc.pdf"),
            asset_sha256: Some(&"0".repeat(64)),
            ..Default::default()
        },
    );
    fs::write(
        bad.path.join("MANIFEST.json"),
        json!({
            "sources": [
                {"id": "src-no-asset", "locator": "1", "covered_by": ["no-asset"]},
                {"id": "src-escape-asset", "locator": "2", "covered_by": ["escape-asset"]},
                {"id": "src-bad-sha", "locator": "3", "covered_by": ["bad-sha"]}
            ]
        })
        .to_string(),
    )
    .unwrap();
    run_cli(&["index", bad.path.to_str().unwrap()]);
    let r_bad = run_cli(&["validate", bad.path.to_str().unwrap(), "--json"]);
    assert_eq!(r_bad.status.code(), Some(1));
    let out = stdout_str(&r_bad);
    assert!(out.contains("requires 'asset' field"));
    assert!(out.contains("must reside inside assets/"));
    assert!(out.contains("asset_sha256 mismatch"));
}

#[test]
fn test_partial_search_and_date_keywords() {
    let tmp = TempDir::new("partial-date");
    // pack with an `updated` date: date tokens are derived at index time
    write_pack(
        &tmp.path,
        "p-trip",
        PackSpec {
            title: Some("Trip notes"),
            keywords: Some("[camping, tents]"),
            updated: Some("2023-05-08"),
            ..Default::default()
        },
    );
    write_pack(
        &tmp.path,
        "p-cook",
        PackSpec {
            title: Some("Cooking notes"),
            keywords: Some("[camping, recipes]"),
            ..Default::default()
        },
    );
    assert_eq!(run_cli(&["index", tmp.path.to_str().unwrap()]).status.code(), Some(0));

    // date words hit p-trip via derived keywords (may / 2023 are not authored)
    let r_date = run_cli(&[
        "search", tmp.path.to_str().unwrap(), "--json", "may", "2023",
    ]);
    assert_eq!(r_date.status.code(), Some(0));
    let data: Value = serde_json::from_str(&stdout_str(&r_date)).unwrap();
    assert_eq!(data["packs"].as_array().unwrap().len(), 1);
    assert_eq!(data["packs"][0]["id"], "p-trip");

    // inflected query form matches authored base form
    let r_infl = run_cli(&[
        "search", tmp.path.to_str().unwrap(), "--json", "tent",
    ]);
    assert_eq!(r_infl.status.code(), Some(0));
    let data: Value = serde_json::from_str(&stdout_str(&r_infl)).unwrap();
    assert_eq!(data["packs"][0]["id"], "p-trip");

    // strict AND: no pack has both "tents" and "recipes" -> exit 1, no hits
    let r_and = run_cli(&[
        "search", tmp.path.to_str().unwrap(), "--json", "tents", "recipes",
    ]);
    assert_eq!(r_and.status.code(), Some(1));

    // --partial: both packs match one term; index order kept within the tier
    let r_part = run_cli(&[
        "search", tmp.path.to_str().unwrap(), "--json", "--partial", "tents", "recipes",
    ]);
    assert_eq!(r_part.status.code(), Some(0));
    let data: Value = serde_json::from_str(&stdout_str(&r_part)).unwrap();
    let ids: Vec<&str> = data["packs"].as_array().unwrap()
        .iter().map(|p| p["id"].as_str().unwrap()).collect();
    assert_eq!(ids, vec!["p-cook", "p-trip"]);
}

#[test]
fn test_init_manifest_import_and_suggest_flow() {
    let tmp = TempDir::new("build-flow");
    let rec = tmp.path.join("rec");

    // init with profile
    let r_init = run_cli(&["init", rec.to_str().unwrap(), "--profile", "database"]);
    assert_eq!(r_init.status.code(), Some(0), "{}", stderr_str(&r_init));
    assert!(rec.join("packs").is_dir());
    assert!(rec.join("index").is_dir());
    assert!(rec.join("MANIFEST.json").is_file());
    assert!(rec.join("semantics.md").is_file());
    assert!(fs::read_to_string(rec.join("READ.md")).unwrap().contains("読み手プロトコル"));
    assert!(rec.join("profiles/database.md").is_file());
    let manifest: Value =
        serde_json::from_str(&fs::read_to_string(rec.join("MANIFEST.json")).unwrap()).unwrap();
    assert_eq!(manifest["sources"], json!([]));

    // init refuses to overwrite an existing receptacle; unknown profile is usage error
    assert_eq!(run_cli(&["init", rec.to_str().unwrap()]).status.code(), Some(2));
    let rec2 = tmp.path.join("rec2");
    assert_eq!(
        run_cli(&["init", rec2.to_str().unwrap(), "--profile", "nope"]).status.code(),
        Some(2)
    );

    // manifest: deterministic enumeration, ids, sha256, fetched_at
    let src = tmp.path.join("src");
    fs::create_dir_all(src.join("sub")).unwrap();
    fs::write(src.join("a.txt"), b"alpha\n").unwrap();
    fs::write(src.join("sub/b.txt"), b"beta\n").unwrap();
    let out_dir = tmp.path.join("mout");
    let r_man = run_cli(&[
        "manifest",
        src.to_str().unwrap(),
        "-o",
        out_dir.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(r_man.status.code(), Some(0), "{}", stderr_str(&r_man));
    let data: Value = serde_json::from_str(&stdout_str(&r_man)).unwrap();
    assert_eq!(data["total"], 2);
    assert_eq!(data["excluded"], json!([]));
    let sources = data["manifest"]["sources"].as_array().unwrap();
    assert_eq!(sources[0]["id"], "a-txt");
    assert_eq!(sources[1]["id"], "sub-b-txt");
    assert_eq!(sources[0]["covered_by"], json!([]));
    let mut hasher = Sha256::new();
    hasher.update(b"alpha\n");
    let expect_sha: String = hasher.finalize().iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(sources[0]["sha256"], expect_sha);
    let fetched = sources[0]["fetched_at"].as_str().unwrap();
    assert!(fetched.ends_with('Z') && fetched.len() == 20, "{fetched}");
    assert!(out_dir.join("MANIFEST.json").is_file());
    // missing source directory -> 2
    assert_eq!(
        run_cli(&[
            "manifest",
            tmp.path.join("no-such").to_str().unwrap(),
            "-o",
            out_dir.to_str().unwrap(),
        ])
        .status
        .code(),
        Some(2)
    );

    // import: verbatim body, definite id/source, placeholder title
    let source_file = tmp.path.join("note.md");
    let source_text = "# 見出し\n原文そのまま *verbatim* です。\n";
    fs::write(&source_file, source_text).unwrap();
    let r_imp = run_cli(&[
        "import",
        rec.to_str().unwrap(),
        source_file.to_str().unwrap(),
        "--id",
        "pack-one",
    ]);
    assert_eq!(r_imp.status.code(), Some(0), "{}", stderr_str(&r_imp));
    let pack_text = fs::read_to_string(rec.join("packs/pack-one.md")).unwrap();
    assert!(pack_text.ends_with(source_text), "body must be verbatim");
    let (fm, body) = parse_pack(&pack_text, true).unwrap();
    assert_eq!(fm.get("id"), Some(&FmValue::Str("pack-one".into())));
    assert_eq!(fm.get("source"), Some(&FmValue::List(vec!["note.md".into()])));
    assert_eq!(fm.get("keywords"), Some(&FmValue::List(vec![])));
    assert_eq!(fm.get("related"), Some(&FmValue::List(vec![])));
    match fm.get("title") {
        Some(FmValue::Str(t)) => assert!(t.starts_with("TODO:"), "{t}"),
        other => panic!("unexpected title: {other:?}"),
    }
    assert_eq!(body, source_text);
    // duplicate id -> 2; explicit title wins
    assert_eq!(
        run_cli(&[
            "import",
            rec.to_str().unwrap(),
            source_file.to_str().unwrap(),
            "--id",
            "pack-one",
        ])
        .status
        .code(),
        Some(2)
    );
    let r_imp2 = run_cli(&[
        "import",
        rec.to_str().unwrap(),
        source_file.to_str().unwrap(),
        "--id",
        "pack-two",
        "--title",
        "明示タイトル",
    ]);
    assert_eq!(r_imp2.status.code(), Some(0));
    let (fm2, _) = parse_pack(&fs::read_to_string(rec.join("packs/pack-two.md")).unwrap(), true).unwrap();
    assert_eq!(fm2.get("title"), Some(&FmValue::Str("明示タイトル".into())));
}

#[test]
fn test_search_regression_fixture_recall_and_keyword_lint() {
    let tmp = TempDir::new("regression");
    // Fixed fixture: 5 packs, each uniquely identified by a keyword pair.
    let fixture: [(&str, &str, &str); 5] = [
        ("fx-orders", "受注テーブル定義", "[受注, テーブル, スキーマ]"),
        ("fx-customers", "顧客マスタ定義", "[顧客, マスタ, 一覧]"),
        ("fx-stock", "在庫倉庫定義", "[在庫, 倉庫, 棚卸]"),
        ("fx-billing", "請求支払定義", "[請求, 支払, 締日]"),
        ("fx-delivery", "配送送料定義", "[配送, 送料, 区域]"),
    ];
    let mut manifest_sources = Vec::new();
    for (pid, title, kws) in &fixture {
        write_pack(
            &tmp.path,
            pid,
            PackSpec {
                title: Some(title),
                keywords: Some(kws),
                classification: Some("internal"),
                ..Default::default()
            },
        );
        manifest_sources.push(json!({"id": format!("src-{pid}"), "locator": "x", "covered_by": [pid]}));
    }
    fs::write(
        tmp.path.join("MANIFEST.json"),
        json!({ "sources": manifest_sources }).to_string(),
    )
    .unwrap();
    assert_eq!(run_cli(&["index", tmp.path.to_str().unwrap()]).status.code(), Some(0));

    // Question table: (query terms, expected pack). recall@5 must be 1.0.
    let questions: [(&[&str], &str); 5] = [
        (&["受注", "テーブル"], "fx-orders"),
        (&["顧客", "マスタ"], "fx-customers"),
        (&["在庫", "倉庫"], "fx-stock"),
        (&["請求", "支払"], "fx-billing"),
        (&["配送", "送料"], "fx-delivery"),
    ];
    let mut hits_at5 = 0usize;
    for (terms, expected) in &questions {
        let mut args = vec!["search", tmp.path.to_str().unwrap(), "--json"];
        args.extend_from_slice(terms);
        let r = run_cli(&args);
        assert_eq!(r.status.code(), Some(0), "{}", stderr_str(&r));
        let data: Value = serde_json::from_str(&stdout_str(&r)).unwrap();
        let ids: Vec<&str> = data["packs"]
            .as_array()
            .unwrap()
            .iter()
            .take(5)
            .map(|p| p["id"].as_str().unwrap())
            .collect();
        if ids.contains(expected) {
            hits_at5 += 1;
        }
    }
    assert_eq!(hits_at5 as f64 / questions.len() as f64, 1.0);

    // --partial returns both packs for a cross-pack question; strict AND none.
    let r_and = run_cli(&["search", tmp.path.to_str().unwrap(), "--json", "受注", "顧客"]);
    assert_eq!(r_and.status.code(), Some(1));
    let r_part = run_cli(&[
        "search",
        tmp.path.to_str().unwrap(),
        "--json",
        "--partial",
        "受注",
        "顧客",
    ]);
    assert_eq!(r_part.status.code(), Some(0));
    let data: Value = serde_json::from_str(&stdout_str(&r_part)).unwrap();
    let ids: Vec<&str> = data["packs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["fx-customers", "fx-orders"]);

    // Keyword lint + suggest on a dedicated receptacle.
    let lint_tmp = TempDir::new("lint");
    let body = format!(
        "Storage uses PostgreSQL daily. The table `zebra_code` is internal. {}",
        "あ".repeat(600)
    );
    write_pack(
        &lint_tmp.path,
        "lint-pack",
        PackSpec {
            title: Some("Lint対象パック"),
            keywords: Some("[only]"),
            body: Some(&body),
            ..Default::default()
        },
    );
    fs::write(
        lint_tmp.path.join("MANIFEST.json"),
        json!({"sources": [{"id": "src-lint-pack", "locator": "x", "covered_by": ["lint-pack"]}]})
            .to_string(),
    )
    .unwrap();
    assert_eq!(run_cli(&["index", lint_tmp.path.to_str().unwrap()]).status.code(), Some(0));

    // Lint warnings fire but do not fail validation.
    let r_val = run_cli(&["validate", lint_tmp.path.to_str().unwrap(), "--json"]);
    assert_eq!(r_val.status.code(), Some(0), "{}", stdout_str(&r_val));
    let vdata: Value = serde_json::from_str(&stdout_str(&r_val)).unwrap();
    assert_eq!(vdata["ok"], true);
    let warnings = vdata["warnings"].to_string();
    assert!(warnings.contains("keyword lint: only 1 keyword"), "{warnings}");
    assert!(warnings.contains("PostgreSQL"), "{warnings}");
    assert!(warnings.contains("zebra_code"), "{warnings}");

    // suggest returns exactly the uncovered candidates, in appearance order.
    let r_sug = run_cli(&["suggest", lint_tmp.path.to_str().unwrap(), "lint-pack", "--json"]);
    assert_eq!(r_sug.status.code(), Some(0), "{}", stderr_str(&r_sug));
    let sdata: Value = serde_json::from_str(&stdout_str(&r_sug)).unwrap();
    assert_eq!(sdata["candidates"], json!(["PostgreSQL", "zebra_code"]));
    // suggest on a missing pack -> 1
    assert_eq!(
        run_cli(&["suggest", lint_tmp.path.to_str().unwrap(), "no-pack"]).status.code(),
        Some(1)
    );
}

#[test]
fn test_idf_ranking_excerpt_budget_and_pmi_expansion_cap() {
    let tmp = TempDir::new("chrono-retrieval");
    // 8 filler packs make alpha/beta common; gamma is rare.
    for i in 0..8 {
        write_pack(
            &tmp.path,
            &format!("p-filler-{i}"),
            PackSpec {
                title: Some("Filler"),
                keywords: Some("[alpha, beta]"),
                body: Some("apple banana cherry dragon elderberry fig grape hazel\n"),
                ..Default::default()
            },
        );
    }
    write_pack(
        &tmp.path,
        "p-many",
        PackSpec {
            title: Some("Many common"),
            keywords: Some("[alpha, beta]"),
            body: Some("alpha beta together here. Nothing else follows.\n"),
            ..Default::default()
        },
    );
    write_pack(
        &tmp.path,
        "p-rare",
        PackSpec {
            title: Some("Rare"),
            keywords: Some("[gamma]"),
            body: Some("Gamma rays are rare. The gamma detector clicked twice. Unrelated filler sentence here.\n"),
            ..Default::default()
        },
    );
    // PMI seed: quokka always co-occurs with bilby/numbat/wombat.
    write_pack(
        &tmp.path,
        "p-seed",
        PackSpec {
            title: Some("Seed"),
            keywords: Some("[quokka]"),
            body: Some("quokka bilby numbat wombat\nquokka bilby numbat wombat\nquokka bilby numbat wombat\nquokka bilby numbat wombat\n"),
            ..Default::default()
        },
    );
    write_pack(
        &tmp.path,
        "p-numbat",
        PackSpec {
            title: Some("Numbat"),
            keywords: Some("[numbat]"),
            body: Some("numbat notes only.\n"),
            ..Default::default()
        },
    );
    write_pack(
        &tmp.path,
        "p-wombat",
        PackSpec {
            title: Some("Wombat"),
            keywords: Some("[wombat]"),
            body: Some("wombat notes only.\n"),
            ..Default::default()
        },
    );
    // Background lines so co-occurrence is informative (PMI > 1.5).
    let bg = (0..40)
        .map(|i| format!("background{i} ordinary{i} mundane{i} routine{i}"))
        .collect::<Vec<_>>()
        .join("\n");
    write_pack(
        &tmp.path,
        "p-background",
        PackSpec {
            title: Some("Background"),
            keywords: Some("[background]"),
            body: Some(&bg),
            ..Default::default()
        },
    );
    assert_eq!(
        run_cli(&["index", tmp.path.to_str().unwrap()])
            .status
            .code(),
        Some(0)
    );
    let dir = tmp.path.to_str().unwrap();

    // IDF ranking: one rare-term match outranks two common-term matches.
    let r = run_cli(&[
        "search",
        dir,
        "--json",
        "--partial",
        "alpha",
        "beta",
        "gamma",
    ]);
    assert_eq!(r.status.code(), Some(0), "{}", stderr_str(&r));
    let data: Value = serde_json::from_str(&stdout_str(&r)).unwrap();
    assert_eq!(data["packs"][0]["id"], "p-rare");

    // Default AND semantics unchanged: no pack has both alpha and gamma.
    let r_and = run_cli(&["search", dir, "--json", "alpha", "gamma"]);
    assert_eq!(r_and.status.code(), Some(1));

    // Excerpt: budget is respected and lines carry the pack id.
    let r_ex = run_cli(&["search", dir, "--json", "--excerpt", "12", "gamma"]);
    assert_eq!(r_ex.status.code(), Some(0), "{}", stderr_str(&r_ex));
    let data: Value = serde_json::from_str(&stdout_str(&r_ex)).unwrap();
    assert_eq!(data["budget"], 12);
    assert!(data["tokens"].as_u64().unwrap() <= 12);
    let excerpts = data["excerpts"].as_array().unwrap();
    assert!(!excerpts.is_empty());
    assert!(excerpts.iter().all(|e| e["pack"] == "p-rare"));
    let r_ex_plain = run_cli(&["search", dir, "--excerpt", "50", "gamma"]);
    assert_eq!(r_ex_plain.status.code(), Some(0));
    assert!(stdout_str(&r_ex_plain)
        .lines()
        .all(|l| l.starts_with("[p-rare] ")));

    // PMI expansion cap: at most 2 neighbours per query term. bilby/numbat
    // win the alphabetical tie-break, so wombat is not expanded to.
    let r_exp = run_cli(&["search", dir, "--json", "--expand", "quokka"]);
    assert_eq!(r_exp.status.code(), Some(0), "{}", stderr_str(&r_exp));
    let data: Value = serde_json::from_str(&stdout_str(&r_exp)).unwrap();
    let ids: Vec<&str> = data["packs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert!(ids.contains(&"p-seed"), "{ids:?}");
    assert!(ids.contains(&"p-numbat"), "{ids:?}");
    assert!(!ids.contains(&"p-wombat"), "{ids:?}");

    // Without --expand, expansion-only packs do not appear.
    let r_noexp = run_cli(&["search", dir, "--json", "--partial", "quokka"]);
    let data: Value = serde_json::from_str(&stdout_str(&r_noexp)).unwrap();
    let ids: Vec<&str> = data["packs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["p-seed"]);
}

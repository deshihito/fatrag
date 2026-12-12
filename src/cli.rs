use crate::diff::diff_manifests;
use crate::get::get_pack;
use crate::index::build_index;
use crate::scan::scan_receptacle;
use crate::search::{search_excerpt, search_packs, search_packs_expanded, search_packs_partial};
use crate::validate::validate_receptacle;
use serde_json::json;
use std::fs;
use std::path::Path;

const USAGE: &str = "\
fatrag — Deterministic, embedding-free, Git-native RAG CLI

Usage:
  fatrag init <dir> [--profile <name>]
  fatrag manifest <src> -o <dir> [--json]
  fatrag import <dir> <source-file> --id <id> [--title <title>]
  fatrag suggest <dir> <pack-id> [--json]
  fatrag index <dir>
  fatrag validate <dir> [--enterprise] [--json]
  fatrag scan <dir> [--json]
  fatrag diff <old-manifest> <new-manifest> [--json]
  fatrag ls <dir>
  fatrag search <dir> [--json] [--partial] [--expand] [--excerpt <budget>] [--parent <prefix>] [--max-classification <level>] [--modality <type>] [--] <keyword...>
  fatrag get <dir> <pack-id> [--related] [--max-classification <level>] [--asset-path]
  fatrag semantics <dir>
  fatrag --version | --help
";

fn check_receptacle(dir: &Path) -> Result<(), i32> {
    if !dir.is_dir() || !dir.join("packs").is_dir() {
        eprintln!(
            "error: not a fatrag receptacle directory: {}",
            dir.display()
        );
        return Err(2);
    }
    Ok(())
}

pub fn run(args: &[String]) -> i32 {
    if args.is_empty() {
        eprint!("{USAGE}");
        return 2;
    }
    match args[0].as_str() {
        "-h" | "--help" | "help" => {
            print!("{USAGE}");
            0
        }
        "-V" | "--version" | "version" => {
            println!("fatrag {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "init" => cmd_init_cli(&args[1..]),
        "manifest" => cmd_manifest_cli(&args[1..]),
        "import" => cmd_import_cli(&args[1..]),
        "suggest" => cmd_suggest_cli(&args[1..]),
        "index" => cmd_index(&args[1..]),
        "validate" => cmd_validate(&args[1..]),
        "scan" => cmd_scan(&args[1..]),
        "diff" => cmd_diff(&args[1..]),
        "ls" => cmd_ls(&args[1..]),
        "search" => cmd_search(&args[1..]),
        "get" => cmd_get(&args[1..]),
        "semantics" => cmd_semantics(&args[1..]),
        other => {
            eprintln!("error: unknown command '{other}'\n");
            eprint!("{USAGE}");
            2
        }
    }
}

fn cmd_index(args: &[String]) -> i32 {
    if args.len() != 1 || args[0].starts_with('-') {
        eprintln!("usage: fatrag index <dir>");
        return 2;
    }
    let root = Path::new(&args[0]);
    if let Err(code) = check_receptacle(root) {
        return code;
    }
    match build_index(root) {
        Ok(summary) => {
            println!(
                "indexed {} packs, {} sub-indexes",
                summary.packs, summary.sub_indexes
            );
            0
        }
        Err(errs) => {
            for e in errs {
                eprintln!("error: {e}");
            }
            1
        }
    }
}

fn cmd_validate(args: &[String]) -> i32 {
    let mut enterprise = false;
    let mut as_json = false;
    let mut positional = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--enterprise" => enterprise = true,
            "--json" => as_json = true,
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}'");
                return 2;
            }
            _ => positional.push(arg.as_str()),
        }
    }
    if positional.len() != 1 {
        eprintln!("usage: fatrag validate <dir> [--enterprise] [--json]");
        return 2;
    }
    let root = Path::new(positional[0]);
    if let Err(code) = check_receptacle(root) {
        return code;
    }
    let res = validate_receptacle(root, enterprise);
    if as_json {
        println!("{}", serde_json::to_string_pretty(&res).unwrap());
    } else {
        for w in &res.warnings {
            println!("WARN: {w}");
        }
        for f in &res.failures {
            println!("FAIL: {f}");
        }
        println!(
            "packs={} sources={} excluded={} warnings={} failures={}",
            res.packs,
            res.sources,
            res.excluded,
            res.warnings.len(),
            res.failures.len()
        );
        if res.ok {
            println!("OK");
        }
    }
    if res.ok {
        0
    } else {
        1
    }
}

fn cmd_scan(args: &[String]) -> i32 {
    let mut as_json = false;
    let mut positional = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--json" => as_json = true,
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}'");
                return 2;
            }
            _ => positional.push(arg.as_str()),
        }
    }
    if positional.len() != 1 {
        eprintln!("usage: fatrag scan <dir> [--json]");
        return 2;
    }
    let root = Path::new(positional[0]);
    if let Err(code) = check_receptacle(root) {
        return code;
    }
    let findings = scan_receptacle(root);
    if as_json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "findings": findings })).unwrap()
        );
    } else {
        for f in &findings {
            println!(
                "FINDING: {}:{} [{}] {}",
                f.file, f.line, f.pattern, f.masked
            );
        }
        if findings.is_empty() {
            println!("OK (0 findings)");
        }
    }
    if findings.is_empty() {
        0
    } else {
        1
    }
}

fn cmd_diff(args: &[String]) -> i32 {
    let mut as_json = false;
    let mut positional = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--json" => as_json = true,
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}'");
                return 2;
            }
            _ => positional.push(arg.as_str()),
        }
    }
    if positional.len() != 2 {
        eprintln!("usage: fatrag diff <old-manifest> <new-manifest> [--json]");
        return 2;
    }
    match diff_manifests(Path::new(positional[0]), Path::new(positional[1])) {
        Ok(res) => {
            if as_json {
                println!("{}", serde_json::to_string_pretty(&res).unwrap());
            } else {
                for (name, items) in [
                    ("added", &res.added),
                    ("modified", &res.modified),
                    ("removed", &res.removed),
                ] {
                    println!("{name} ({}):", items.len());
                    for sid in items {
                        println!("  - {sid}");
                    }
                }
                println!("unchanged ({})", res.unchanged.len());
            }
            0
        }
        Err(e) => {
            eprintln!("error: cannot read manifest: {e}");
            2
        }
    }
}

fn cmd_ls(args: &[String]) -> i32 {
    if args.len() != 1 || args[0].starts_with('-') {
        eprintln!("usage: fatrag ls <dir>");
        return 2;
    }
    let path = Path::new(&args[0]).join("INDEX.md");
    match fs::read_to_string(&path) {
        Ok(content) => {
            print!("{content}");
            0
        }
        Err(e) => {
            eprintln!("error: cannot read {}: {e}", path.display());
            2
        }
    }
}

fn cmd_semantics(args: &[String]) -> i32 {
    if args.len() != 1 || args[0].starts_with('-') {
        eprintln!("usage: fatrag semantics <dir>");
        return 2;
    }
    let path = Path::new(&args[0]).join("semantics.md");
    match fs::read_to_string(&path) {
        Ok(content) => {
            print!("{content}");
            0
        }
        Err(e) => {
            eprintln!("error: cannot read {}: {e}", path.display());
            2
        }
    }
}

fn cmd_search(args: &[String]) -> i32 {
    let mut as_json = false;
    let mut partial = false;
    let mut expand = false;
    let mut excerpt_budget: Option<usize> = None;
    let mut parent_prefix: Option<String> = None;
    let mut max_cls: Option<String> = None;
    let mut modality: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut end_of_opts = false;

    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        if end_of_opts {
            positional.push(arg.clone());
            i += 1;
            continue;
        }
        match arg.as_str() {
            "--" => {
                end_of_opts = true;
                i += 1;
            }
            "--json" => {
                as_json = true;
                i += 1;
            }
            "--partial" => {
                partial = true;
                i += 1;
            }
            "--expand" => {
                expand = true;
                i += 1;
            }
            "--excerpt" => {
                if i + 1 >= args.len() {
                    eprintln!("error: --excerpt requires a value");
                    return 2;
                }
                match args[i + 1].parse::<usize>() {
                    Ok(n) if n > 0 => excerpt_budget = Some(n),
                    _ => {
                        eprintln!("error: --excerpt requires a positive integer budget");
                        return 2;
                    }
                }
                i += 2;
            }
            "--parent" => {
                if i + 1 >= args.len() {
                    eprintln!("error: --parent requires a value");
                    return 2;
                }
                parent_prefix = Some(args[i + 1].clone());
                i += 2;
            }
            "--max-classification" => {
                if i + 1 >= args.len() {
                    eprintln!("error: --max-classification requires a value");
                    return 2;
                }
                max_cls = Some(args[i + 1].clone());
                i += 2;
            }
            "--modality" => {
                if i + 1 >= args.len() {
                    eprintln!("error: --modality requires a value");
                    return 2;
                }
                modality = Some(args[i + 1].clone());
                i += 2;
            }
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}'");
                return 2;
            }
            _ => {
                positional.push(arg.clone());
                i += 1;
            }
        }
    }

    if positional.len() < 2 {
        eprintln!(
            "usage: fatrag search <dir> [--json] [--partial] [--expand] [--excerpt <budget>] [--parent <prefix>] [--max-classification <level>] [--modality <type>] [--] <keyword...>"
        );
        return 2;
    }

    let root = Path::new(&positional[0]);
    let terms = &positional[1..];
    // --expand and --excerpt both operate on the partial ranking.
    if let Some(budget) = excerpt_budget {
        return match search_excerpt(
            root,
            terms,
            parent_prefix.as_deref(),
            max_cls.as_deref(),
            modality.as_deref(),
            expand,
            budget,
        ) {
            Ok(excerpts) => {
                if as_json {
                    let used: usize = excerpts.iter().map(|e| e.tokens).sum();
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "excerpts": excerpts,
                            "budget": budget,
                            "tokens": used,
                        }))
                        .unwrap()
                    );
                } else {
                    for e in &excerpts {
                        println!("[{}] {}", e.pack, e.text);
                    }
                }
                if excerpts.is_empty() {
                    1
                } else {
                    0
                }
            }
            Err(e) => {
                eprintln!("error: {e}");
                2
            }
        };
    }
    let search_result = if expand {
        search_packs_expanded(
            root,
            terms,
            parent_prefix.as_deref(),
            max_cls.as_deref(),
            modality.as_deref(),
        )
    } else if partial {
        search_packs_partial(
            root,
            terms,
            parent_prefix.as_deref(),
            max_cls.as_deref(),
            modality.as_deref(),
        )
    } else {
        search_packs(
            root,
            terms,
            parent_prefix.as_deref(),
            max_cls.as_deref(),
            modality.as_deref(),
        )
    };
    match search_result {
        Ok(hits) => {
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "packs": hits })).unwrap()
                );
            } else {
                for p in &hits {
                    let id = p.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let title = p.get("title").and_then(|v| v.as_str()).unwrap_or("");
                    let mod_tag = match p.get("modality").and_then(|v| v.as_str()) {
                        Some(m) if !m.is_empty() && m != "text" => format!(" [{m}]"),
                        _ => String::new(),
                    };
                    let mut line = format!("- {id}: {title}{mod_tag}");
                    if let Some(kws) = p.get("keywords").and_then(|v| v.as_array()) {
                        let kw_strs: Vec<&str> = kws.iter().filter_map(|v| v.as_str()).collect();
                        if !kw_strs.is_empty() {
                            line.push_str(&format!(" （keywords: {}）", kw_strs.join(", ")));
                        }
                    }
                    if let Some(parent) = p.get("parent").and_then(|v| v.as_str()) {
                        if !parent.is_empty() {
                            line.push_str(&format!(" [index: {parent}]"));
                        }
                    }
                    println!("{line}");
                }
            }
            if hits.is_empty() {
                1
            } else {
                0
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            2
        }
    }
}

fn cmd_get(args: &[String]) -> i32 {
    let mut include_related = false;
    let mut asset_path_only = false;
    let mut max_cls: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--related" => {
                include_related = true;
                i += 1;
            }
            "--asset-path" => {
                asset_path_only = true;
                i += 1;
            }
            "--max-classification" => {
                if i + 1 >= args.len() {
                    eprintln!("error: --max-classification requires a value");
                    return 2;
                }
                max_cls = Some(args[i + 1].clone());
                i += 2;
            }
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}'");
                return 2;
            }
            _ => {
                positional.push(args[i].clone());
                i += 1;
            }
        }
    }

    if positional.len() != 2 {
        eprintln!(
            "usage: fatrag get <dir> <pack-id> [--related] [--max-classification <level>] [--asset-path]"
        );
        return 2;
    }

    match get_pack(
        Path::new(&positional[0]),
        &positional[1],
        include_related,
        max_cls.as_deref(),
        asset_path_only,
    ) {
        Ok(out) => {
            print!("{out}");
            0
        }
        Err((code, msg)) => {
            eprintln!("error: {msg}");
            code as i32
        }
    }
}

fn report_cmd<T>(res: crate::build_cmds::CmdResult<T>, on_ok: impl Fn(T)) -> i32 {
    match res {
        Ok(v) => {
            on_ok(v);
            0
        }
        Err((code, msg)) => {
            eprintln!("error: {msg}");
            code
        }
    }
}

fn cmd_init_cli(args: &[String]) -> i32 {
    let mut profile: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--profile" => {
                if i + 1 >= args.len() {
                    eprintln!("error: --profile requires a value");
                    return 2;
                }
                profile = Some(args[i + 1].clone());
                i += 2;
            }
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}'");
                return 2;
            }
            _ => {
                positional.push(args[i].clone());
                i += 1;
            }
        }
    }
    if positional.len() != 1 {
        eprintln!("usage: fatrag init <dir> [--profile <name>]");
        return 2;
    }
    report_cmd(
        crate::build_cmds::cmd_init(Path::new(&positional[0]), profile.as_deref()),
        |created| {
            for f in created {
                println!("{f}");
            }
        },
    )
}

fn cmd_manifest_cli(args: &[String]) -> i32 {
    let mut as_json = false;
    let mut out_dir: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                as_json = true;
                i += 1;
            }
            "-o" => {
                if i + 1 >= args.len() {
                    eprintln!("error: -o requires a value");
                    return 2;
                }
                out_dir = Some(args[i + 1].clone());
                i += 2;
            }
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}'");
                return 2;
            }
            _ => {
                positional.push(args[i].clone());
                i += 1;
            }
        }
    }
    let Some(out_dir) = out_dir else {
        eprintln!("usage: fatrag manifest <src> -o <dir> [--json]");
        return 2;
    };
    if positional.len() != 1 {
        eprintln!("usage: fatrag manifest <src> -o <dir> [--json]");
        return 2;
    }
    report_cmd(
        crate::build_cmds::cmd_manifest(Path::new(&positional[0]), Path::new(&out_dir)),
        |outcome| {
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "total": outcome.total,
                        "excluded": outcome.excluded,
                        "manifest": outcome.manifest,
                    }))
                    .unwrap()
                );
            } else {
                println!("sources: {}", outcome.total);
                println!("excluded: {}", outcome.excluded.len());
                for e in &outcome.excluded {
                    println!("  - {e}");
                }
                println!("wrote {}", outcome.manifest_path.display());
            }
        },
    )
}

fn cmd_import_cli(args: &[String]) -> i32 {
    let mut id: Option<String> = None;
    let mut title: Option<String> = None;
    let mut positional: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--id" => {
                if i + 1 >= args.len() {
                    eprintln!("error: --id requires a value");
                    return 2;
                }
                id = Some(args[i + 1].clone());
                i += 2;
            }
            "--title" => {
                if i + 1 >= args.len() {
                    eprintln!("error: --title requires a value");
                    return 2;
                }
                title = Some(args[i + 1].clone());
                i += 2;
            }
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}'");
                return 2;
            }
            _ => {
                positional.push(args[i].clone());
                i += 1;
            }
        }
    }
    let Some(id) = id else {
        eprintln!("usage: fatrag import <dir> <source-file> --id <id> [--title <title>]");
        return 2;
    };
    if positional.len() != 2 {
        eprintln!("usage: fatrag import <dir> <source-file> --id <id> [--title <title>]");
        return 2;
    }
    report_cmd(
        crate::build_cmds::cmd_import(
            Path::new(&positional[0]),
            Path::new(&positional[1]),
            &id,
            title.as_deref(),
        ),
        |path| println!("{}", path.display()),
    )
}

fn cmd_suggest_cli(args: &[String]) -> i32 {
    let mut as_json = false;
    let mut positional: Vec<String> = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--json" => as_json = true,
            s if s.starts_with('-') => {
                eprintln!("error: unknown option '{s}'");
                return 2;
            }
            _ => positional.push(arg.clone()),
        }
    }
    if positional.len() != 2 {
        eprintln!("usage: fatrag suggest <dir> <pack-id> [--json]");
        return 2;
    }
    let root = Path::new(&positional[0]);
    if let Err(code) = check_receptacle(root) {
        return code;
    }
    report_cmd(
        crate::build_cmds::cmd_suggest(root, &positional[1]),
        |cands| {
            if as_json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "candidates": cands })).unwrap()
                );
            } else {
                for c in cands {
                    println!("{c}");
                }
            }
        },
    )
}

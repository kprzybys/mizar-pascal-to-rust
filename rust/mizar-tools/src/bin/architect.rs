// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) 2026 Karol Przybyszewski

//! architect: the graph of the theorems, definitions and schemes of Mizar
//! articles in the schema `cpl-blueprint-graph/1` (MizarArchitect). Not
//! part of Mizar 8.2.1; see `architect --help` and src/architect/mod.rs.

use mizar_tools::architect::{self, notes, xml::Doc, Article};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const HELP: &str = "\
architect: the graph of the theorems of Mizar articles (cpl-blueprint-graph/1)

Usage: architect [options] INPUT...

INPUT is a .miz file or a directory (its *.miz files). The vocabulary
ART.voc next to ART.miz, when there is one, is used for the check.

For every article the tool runs makeenv and the verifier of this port in a
work directory (text/, dict/) and reads the syntax tree that the verifier
writes (.msx): the theorems, the definientia with labels (DefN) and the
schemes become nodes; the references of `by` and `from` to other nodes
become edges (`proof`, or `cross` between the given articles); references
to the MML go to library_refs. The status of a node is
  proved         no error of the verifier in its lines
  error          an error in its lines
  proof_skipped  an `@proof` in it (Mizar 8.2.1 itself reports error 203)
  unchecked      not verified (--no-verify, or the environment failed)
The numbers of the results of a paper come from the comments:
  ::$N <author year> <result>       (pragma; `work` = up to the year)
  :: (4.27)  :: Twierdzenie 4.3     (free comments: Tw., Lemat, Wniosek,
                                     Właściwość, Uwaga, (x.y))
  :: @blueprint uses: (4.11), Tw. 4.3   (declared dependencies, checked
                                     against the proof: `declared` edges
                                     and `review` entries)
in the comment lines just above the item and after its keyword (for a
definiens also above its func/pred/... and up to its label).

Options:
  --out FILE           the graph of all inputs (default: standard output)
  --json-dir DIR       also one graph per article, DIR/<art>.json
                       (references between articles go to library_refs)
  --repo-root DIR      the field `file` relative to DIR
  --source-commit H    the field source_commit (default: the content of
                       <repo-root or .>/src/COMMIT, else `unknown`)
  --no-verify          only the parser (verifier -p): status `unchecked`
  --verify             verify (the default)
  --work-dir DIR       keep the work directory (default: a temporary one,
                       removed at the end)
  --mizfiles DIR       MIZFILES (default: the environment variable)
  --bin-dir DIR        where makeenv and verifier are (default: the
                       directory of this program)
  --prover-version V   prover.version (default 8.2.1)
  --mml-version V      prover.library = MML V (default 5.106)
  --mizar-macros FILE  \\mizar{art:Label} for every labelled node
  --dot FILE           the graph for graphviz
  -h, --help           this text

Differences from cpl-toolkit's scripts/mizar_architect/mizar_architect.py:
the structure comes from the parser, not from regular expressions (the
definition numbers count every definiens and $CD, theorems count $CT);
mizf is not needed (no --mizar-env, --mizcheck); no --svg (run
`dot -Tsvg` on the --dot file).
";

struct Opts {
    inputs: Vec<String>,
    out: Option<PathBuf>,
    json_dir: Option<PathBuf>,
    repo_root: Option<PathBuf>,
    source_commit: Option<String>,
    verify: bool,
    work_dir: Option<PathBuf>,
    mizfiles: Option<String>,
    bin_dir: Option<PathBuf>,
    prover_version: String,
    mml_version: String,
    macros: Option<PathBuf>,
    dot: Option<PathBuf>,
}

fn parse_args() -> Result<Opts, String> {
    let mut o = Opts {
        inputs: Vec::new(),
        out: None,
        json_dir: None,
        repo_root: None,
        source_commit: None,
        verify: true,
        work_dir: None,
        mizfiles: None,
        bin_dir: None,
        prover_version: "8.2.1".into(),
        mml_version: "5.106".into(),
        macros: None,
        dot: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let (key, inline) = match a.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k.to_string(), Some(v.to_string())),
            _ => (a.clone(), None),
        };
        let mut val = |name: &str| -> Result<String, String> {
            inline
                .clone()
                .or_else(|| args.next())
                .ok_or(format!("{name} needs a value"))
        };
        match key.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                std::process::exit(0);
            }
            "--out" => o.out = Some(val(&key)?.into()),
            "--json-dir" => o.json_dir = Some(val(&key)?.into()),
            "--repo-root" => o.repo_root = Some(val(&key)?.into()),
            "--source-commit" => o.source_commit = Some(val(&key)?),
            "--verify" => o.verify = true,
            "--no-verify" => o.verify = false,
            "--work-dir" => o.work_dir = Some(val(&key)?.into()),
            "--mizfiles" => o.mizfiles = Some(val(&key)?),
            "--bin-dir" => o.bin_dir = Some(val(&key)?.into()),
            "--prover-version" => o.prover_version = val(&key)?,
            "--mml-version" => o.mml_version = val(&key)?,
            "--mizar-macros" => o.macros = Some(val(&key)?.into()),
            "--dot" => o.dot = Some(val(&key)?.into()),
            k if k.starts_with('-') && k.len() > 1 => return Err(format!("unknown option {k}")),
            _ => o.inputs.push(a),
        }
    }
    if o.inputs.is_empty() {
        return Err("no input (see --help)".into());
    }
    Ok(o)
}

fn collect_inputs(inputs: &[String]) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    for i in inputs {
        let p = PathBuf::from(i);
        if p.is_dir() {
            let mut v: Vec<PathBuf> = fs::read_dir(&p)
                .map_err(|e| format!("{i}: {e}"))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "miz") && p.is_file())
                .collect();
            v.sort();
            out.extend(v);
        } else if p.extension().is_some_and(|x| x == "miz") {
            out.push(p);
        } else {
            return Err(format!("not a .miz file or a directory: {i}"));
        }
    }
    let mut seen = HashSet::new();
    out.retain(|p| seen.insert(fs::canonicalize(p).unwrap_or(p.clone())));
    if out.is_empty() {
        return Err("no .miz file".into());
    }
    Ok(out)
}

fn relpath(p: &Path, root: Option<&Path>) -> String {
    if let Some(r) = root {
        if let (Ok(a), Ok(b)) = (fs::canonicalize(p), fs::canonicalize(r)) {
            if let Ok(rel) = a.strip_prefix(&b) {
                return rel.to_string_lossy().into_owned();
            }
        }
    }
    p.to_string_lossy().into_owned()
}

/// Runs a program of the port in `dir`; its exit code, `None` when it
/// could not run or was killed
fn run(
    bin_dir: &Path,
    prog: &str,
    args: &[&str],
    dir: &Path,
    mizfiles: &str,
) -> Result<Option<i32>, String> {
    let exe = bin_dir.join(prog);
    let st = Command::new(&exe)
        .args(args)
        .current_dir(dir)
        .env("MIZFILES", mizfiles)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|e| format!("{}: {e}", exe.display()))?;
    Ok(st.code())
}

/// The lines of the errors in `ART.err`
fn err_lines(path: &Path) -> Vec<usize> {
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_whitespace().next()?.parse().ok())
        .collect()
}

/// One article: copy, makeenv, verifier, the syntax tree, the nodes
fn process(
    path: &Path,
    o: &Opts,
    work: &Path,
    bin_dir: &Path,
    mizfiles: &str,
) -> Result<Article, String> {
    let stem = path
        .file_stem()
        .ok_or("no file name")?
        .to_string_lossy()
        .into_owned();
    let key = stem.to_lowercase();
    let src = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&src).into_owned();
    let lines = notes::split_lines(&text);
    let miz = work.join("text").join(format!("{key}.miz"));
    fs::write(&miz, &src).map_err(|e| format!("{}: {e}", miz.display()))?;
    for ext in ["msx", "wsx", "err", "frx"] {
        let _ = fs::remove_file(work.join("text").join(format!("{key}.{ext}")));
    }
    let name = format!("text/{key}");
    let env_rc = run(bin_dir, "makeenv", &["-q", &name], work, mizfiles)?;
    let env_ok = env_rc == Some(0);
    let args: Vec<&str> = if o.verify && env_ok {
        vec!["-q", &name]
    } else {
        vec!["-q", "-p", &name]
    };
    let ver_rc = run(bin_dir, "verifier", &args, work, mizfiles)?;
    let tree = ["msx", "wsx"]
        .iter()
        .map(|e| work.join("text").join(format!("{key}.{e}")))
        .find(|p| p.exists())
        .ok_or_else(|| {
            format!(
                "{}: no syntax tree (makeenv rc {env_rc:?}, verifier rc {ver_rc:?})",
                path.display()
            )
        })?;
    let doc =
        Doc::parse(&fs::read_to_string(&tree).map_err(|e| format!("{}: {e}", tree.display()))?)
            .map_err(|e| format!("{}: {e}", tree.display()))?;
    let file = relpath(path, o.repo_root.as_deref());
    let mut nodes = architect::extract(&doc, &lines, &key, &file)?;
    let verified = o.verify && env_ok && matches!(ver_rc, Some(0 | 1));
    if o.verify && !verified {
        eprintln!(
            "warning: {}: not verified (makeenv rc {env_rc:?}, verifier rc {ver_rc:?})",
            path.display()
        );
    }
    let errs = err_lines(&work.join("text").join(format!("{key}.err")));
    architect::apply_status(&mut nodes, verified.then_some(errs.as_slice()));
    Ok(Article {
        key: key.clone(),
        name: key.to_uppercase(),
        nodes,
    })
}

fn write(path: &Path, text: &str) -> Result<(), String> {
    if let Some(d) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn main_inner() -> Result<(), String> {
    let o = parse_args()?;
    let inputs = collect_inputs(&o.inputs)?;
    let mizfiles = o
        .mizfiles
        .clone()
        .or_else(|| std::env::var("MIZFILES").ok())
        .ok_or("MIZFILES is not set (use --mizfiles)")?;
    let mizfiles = fs::canonicalize(&mizfiles)
        .map_err(|e| format!("MIZFILES {mizfiles}: {e}"))?
        .to_string_lossy()
        .into_owned();
    let bin_dir = match &o.bin_dir {
        Some(d) => d.clone(),
        None => std::env::current_exe()
            .map_err(|e| e.to_string())?
            .parent()
            .ok_or("no directory of the program")?
            .to_path_buf(),
    };
    let source_commit = o.source_commit.clone().unwrap_or_else(|| {
        let root = o.repo_root.clone().unwrap_or_else(|| PathBuf::from("."));
        fs::read_to_string(root.join("src").join("COMMIT"))
            .map(|s| s.trim().to_string())
            .unwrap_or_else(|_| "unknown".into())
    });
    let (work, temp) = match &o.work_dir {
        Some(d) => (d.clone(), false),
        None => {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos())
                .unwrap_or(0);
            let d = std::env::temp_dir().join(format!("architect-{}-{nanos}", std::process::id()));
            (d, true)
        }
    };
    for sub in ["text", "dict"] {
        fs::create_dir_all(work.join(sub)).map_err(|e| format!("{}: {e}", work.display()))?;
    }
    // all vocabularies first: an article may use the symbols of another
    for p in &inputs {
        let voc = p.with_extension("voc");
        if voc.is_file() {
            let stem = p
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase();
            fs::copy(&voc, work.join("dict").join(format!("{stem}.voc")))
                .map_err(|e| format!("{}: {e}", voc.display()))?;
        }
    }
    let arts: Result<Vec<Article>, String> = inputs
        .iter()
        .map(|p| process(p, &o, &work, &bin_dir, &mizfiles))
        .collect();
    if temp {
        let _ = fs::remove_dir_all(&work);
    }
    let arts = arts?;
    let prover = [
        ("name", "Mizar".to_string()),
        ("version", o.prover_version.clone()),
        ("library", format!("MML {}", o.mml_version)),
    ];
    let g = architect::build_graph(&arts);
    let text = architect::graph_json(&g, &source_commit, &prover).to_text();
    match &o.out {
        Some(p) => write(p, &text)?,
        None => print!("{text}"),
    }
    if let Some(d) = &o.json_dir {
        for a in &arts {
            let one = std::slice::from_ref(a);
            let sub = architect::build_graph(one);
            write(
                &d.join(format!("{}.json", a.key)),
                &architect::graph_json(&sub, &source_commit, &prover).to_text(),
            )?;
        }
    }
    if let Some(p) = &o.macros {
        write(p, &architect::mizar_macros(&arts))?;
    }
    if let Some(p) = &o.dot {
        write(p, &architect::graph_dot(&g))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    match main_inner() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("architect: {e}");
            ExitCode::FAILURE
        }
    }
}

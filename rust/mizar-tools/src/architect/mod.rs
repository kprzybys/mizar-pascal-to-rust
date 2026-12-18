// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) 2026 Karol Przybyszewski

//! MizarArchitect: the graph of the theorems of Mizar articles in the
//! schema `cpl-blueprint-graph/1` (a Rust version of cpl-toolkit's
//! scripts/mizar_architect/mizar_architect.py). It is not part of
//! Mizar 8.2.1. The binary is src/bin/architect.rs.
//!
//! The structure comes from the verifier's syntax tree (`.msx`, or `.wsx`
//! when there is no `.msx`), not from regular expressions: items and their
//! extent, labels, the definientia and their numbers, and the references
//! of `by` and `from` (in the `.msx` a local reference names the label it
//! resolves to). The comments with the numbers of the results of a paper
//! are read from the source lines at the positions of the items
//! (`notes`).

pub mod json;
pub mod notes;
pub mod xml;

use json::Json;
use notes::Line;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use xml::Doc;

pub const SCHEMA: &str = "cpl-blueprint-graph/1";
pub const GENERATOR: &str = "mizar-pascal-to-rust/rust/mizar-tools/src/bin/architect.rs";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RefKind {
    Theorem,
    Def,
    Scheme,
}

/// A reference in a justification
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Dep {
    /// a node of the same article (its id)
    Node(String),
    /// `ART:n`, `ART:def n`, `ART:sch n`
    Lib { art: String, kind: RefKind, nr: i64 },
}

impl Dep {
    fn lib_text(art: &str, kind: RefKind, nr: i64) -> String {
        match kind {
            RefKind::Theorem => format!("{art}:{nr}"),
            RefKind::Def => format!("{art}:def {nr}"),
            RefKind::Scheme => format!("{art}:sch {nr}"),
        }
    }
}

pub struct Node {
    pub id: String,
    /// `theorem`, `definition` or `scheme`
    pub kind: &'static str,
    pub file: String,
    pub line: usize,
    pub label: Option<String>,
    /// the MML number: `ART:n`, `ART:def n`, `ART:sch n`
    pub number: i64,
    pub work: Option<String>,
    pub refs: Vec<String>,
    pub ref_source: &'static str,
    /// `proved`, `proof_skipped`, `error`, `unchecked`
    pub status: &'static str,
    pub uses_declared: Vec<String>,
    /// the lines of the node (for the errors of the verifier)
    pub start: usize,
    pub end: usize,
    /// an `@proof` in the node
    pub skipped: bool,
    pub deps: Vec<Dep>,
}

pub struct Article {
    /// the file name without `.miz`, lower case (`xboole_1`)
    pub key: String,
    /// the article name (`XBOOLE_1`)
    pub name: String,
    pub nodes: Vec<Node>,
}

/// The labels of the nodes seen so far, by the label's serial number
/// (`.msx`) and by spelling (`.wsx`); the schemes by name
#[derive(Default)]
struct Labels {
    serial: HashMap<i64, String>,
    spelling: HashMap<String, String>,
    schemes: HashMap<String, String>,
}

impl Labels {
    fn add(&mut self, doc: &Doc, label: Option<usize>, id: &str) {
        let Some(l) = label else { return };
        if let Some(s) = doc.num(l, "serialnr") {
            self.serial.insert(s, id.to_string());
        }
        if let Some(sp) = doc.attr(l, "spelling").filter(|s| !s.is_empty()) {
            self.spelling.insert(sp.to_string(), id.to_string());
        }
    }
}

/// The references below the elements `roots`, in the order of the text
fn collect_deps(doc: &Doc, roots: &[usize], labels: &Labels) -> Vec<Dep> {
    let mut out: Vec<Dep> = Vec::new();
    for &r in roots {
        for e in doc.subtree(r) {
            let spelling = doc.attr(e, "spelling").unwrap_or("");
            let dep = match doc.name(e) {
                "Local-Reference" => match doc.num(e, "serialnr") {
                    Some(s) => labels.serial.get(&s).cloned().map(Dep::Node),
                    None => labels.spelling.get(spelling).cloned().map(Dep::Node),
                },
                "Theorem-Reference" | "Definition-Reference" => {
                    let kind = if doc.name(e) == "Theorem-Reference" {
                        RefKind::Theorem
                    } else {
                        RefKind::Def
                    };
                    doc.num(e, "number").map(|nr| Dep::Lib {
                        art: spelling.to_string(),
                        kind,
                        nr,
                    })
                }
                "Scheme-Justification" => {
                    if doc.num(e, "nr") == Some(0) {
                        labels.schemes.get(spelling).cloned().map(Dep::Node)
                    } else {
                        doc.num(e, "idnr").map(|nr| Dep::Lib {
                            art: spelling.to_string(),
                            kind: RefKind::Scheme,
                            nr,
                        })
                    }
                }
                _ => None,
            };
            if let Some(d) = dep {
                if !out.contains(&d) {
                    out.push(d);
                }
            }
        }
    }
    out
}

/// Is there an `@proof` (a proof that the author skipped) below `roots`?
/// Mizar 8.2.1 does not know `@proof` (error 203 at `@`), but its parser
/// goes on with `proof`; the position of a proof block is the last
/// character of `proof`.
fn has_at_proof(doc: &Doc, roots: &[usize], lines: &[Line]) -> bool {
    roots.iter().any(|&r| {
        doc.subtree(r).into_iter().any(|e| {
            if doc.name(e) != "Block" || doc.attr(e, "kind") != Some("Proof") {
                return false;
            }
            let (Some(l), Some(c)) = (doc.num(e, "line"), doc.num(e, "col")) else {
                return false;
            };
            let Some(line) = lines.get((l as usize).wrapping_sub(1)) else {
                return false;
            };
            c >= 6 && line.raw.as_bytes().get(c as usize - 6) == Some(&b'@')
        })
    })
}

/// Does the text after line `line`, column `col` (the end of a scheme's
/// head) begin with `@proof`? A scheme's proof has no block of its own in
/// the syntax tree.
fn at_proof_after(lines: &[Line], line: usize, col: usize) -> bool {
    let mut first = true;
    for l in lines.iter().skip(line.saturating_sub(1)) {
        let code = l.code.as_str();
        let rest = if first {
            code.get(col.min(code.len())..).unwrap_or("")
        } else {
            code
        };
        first = false;
        let t = rest.trim_start();
        if !t.is_empty() {
            return t.starts_with("@proof")
                && !t[6..].starts_with(|c: char| c.is_alphanumeric() || c == '_');
        }
    }
    false
}

/// `$CT n`, `$CD n`, `$CS n`: canceled theorems, definitions, schemes
fn canceled(spelling: &str) -> Option<(RefKind, i64)> {
    let s = spelling.trim();
    let (kind, rest) = if let Some(r) = s.strip_prefix("$CT") {
        (RefKind::Theorem, r)
    } else if let Some(r) = s.strip_prefix("$CD") {
        (RefKind::Def, r)
    } else {
        (RefKind::Scheme, s.strip_prefix("$CS")?)
    };
    let rest = rest.trim();
    if rest.is_empty() {
        return Some((kind, 1));
    }
    rest.parse().ok().map(|n| (kind, n))
}

fn line_of(doc: &Doc, e: usize, key: &str) -> usize {
    doc.num(e, key).unwrap_or(0).max(0) as usize
}

/// The nodes of an article from its syntax tree `doc` (`.msx` or `.wsx`)
/// and its source `lines`
pub fn extract(doc: &Doc, lines: &[Line], key: &str, file: &str) -> Result<Vec<Node>, String> {
    if doc.name(0) != "Text-Proper" {
        return Err(format!("unexpected root element <{}>", doc.name(0)));
    }
    let mut nodes = Vec::new();
    let mut labels = Labels::default();
    let (mut thm, mut def, mut sch) = (0i64, 0i64, 0i64);
    let count = |k: RefKind, n: i64, thm: &mut i64, def: &mut i64, sch: &mut i64| match k {
        RefKind::Theorem => *thm += n,
        RefKind::Def => *def += n,
        RefKind::Scheme => *sch += n,
    };
    let new_node = |kind, id: String, label: Option<String>, number, line, start, end| Node {
        id,
        kind,
        file: file.to_string(),
        line,
        label,
        number,
        work: None,
        refs: Vec::new(),
        ref_source: "none",
        status: "unchecked",
        uses_declared: Vec::new(),
        start,
        end,
        skipped: false,
        deps: Vec::new(),
    };
    let top = &doc.els[0].children;
    for (k_top, &it) in top.iter().enumerate() {
        if doc.name(it) != "Item" {
            continue;
        }
        let kw_line = line_of(doc, it, "line");
        match doc.attr(it, "kind").unwrap_or("") {
            "Pragma" => {
                if let Some((k, n)) = canceled(doc.attr(it, "spelling").unwrap_or("")) {
                    count(k, n, &mut thm, &mut def, &mut sch);
                }
            }
            "Theorem-Item" => {
                thm += 1;
                let label = doc
                    .child(it, "Proposition")
                    .and_then(|p| doc.child(p, "Label"));
                let name = label
                    .and_then(|l| doc.attr(l, "spelling"))
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let id = format!("{key}:{}", name.clone().unwrap_or(thm.to_string()));
                // `@proof` ends the theorem (error 203 at `@`) and its
                // proof becomes the next item, a statement without a formula
                let mut roots = vec![it];
                if let Some(&next) = top.get(k_top + 1) {
                    if doc.attr(next, "kind") == Some("Regular-Statement")
                        && doc
                            .child(next, "Proposition")
                            .is_some_and(|p| doc.child(p, "Formula-Error").is_some())
                        && has_at_proof(doc, &[next], lines)
                    {
                        roots.push(next);
                    }
                }
                let end = roots
                    .iter()
                    .map(|&r| line_of(doc, r, "posline"))
                    .max()
                    .unwrap_or(kw_line);
                let mut n = new_node("theorem", id, name, thm, kw_line, kw_line, end);
                let a = notes::read_annotations(lines, kw_line, None, &[]);
                (n.work, n.refs, n.ref_source, n.uses_declared) =
                    (a.work, a.refs, a.ref_source, a.uses_declared);
                n.deps = collect_deps(doc, &roots, &labels);
                n.skipped = has_at_proof(doc, &roots, lines);
                labels.add(doc, label, &n.id);
                nodes.push(n);
            }
            "Scheme-Block-Item" => {
                sch += 1;
                let name = doc
                    .child(it, "Block")
                    .and_then(|b| {
                        doc.els[b]
                            .children
                            .iter()
                            .copied()
                            .find(|&h| doc.attr(h, "kind") == Some("Scheme-Head"))
                    })
                    .and_then(|h| doc.child(h, "Scheme"))
                    .and_then(|s| doc.attr(s, "spelling"))
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let id = format!("{key}:{}", name.clone().unwrap_or(format!("sch{sch}")));
                let mut n = new_node(
                    "scheme",
                    id,
                    name.clone(),
                    sch,
                    kw_line,
                    kw_line,
                    line_of(doc, it, "posline"),
                );
                let a = notes::read_annotations(lines, kw_line, None, &[]);
                (n.work, n.refs, n.ref_source, n.uses_declared) =
                    (a.work, a.refs, a.ref_source, a.uses_declared);
                n.deps = collect_deps(doc, &[it], &labels);
                let head = doc.child(it, "Block").and_then(|b| {
                    doc.els[b]
                        .children
                        .iter()
                        .copied()
                        .find(|&h| doc.attr(h, "kind") == Some("Scheme-Head"))
                });
                n.skipped = has_at_proof(doc, &[it], lines)
                    || head.is_some_and(|h| {
                        at_proof_after(lines, line_of(doc, h, "posline"), line_of(doc, h, "poscol"))
                    });
                if let Some(s) = name {
                    labels.schemes.insert(s, n.id.clone());
                }
                nodes.push(n);
            }
            "Definition-Item" => {
                let Some(block) = doc.child(it, "Block") else {
                    continue;
                };
                let items = &doc.els[block].children;
                let mut new_labels = Vec::new();
                for (k, &d) in items.iter().enumerate() {
                    if doc.attr(d, "kind") == Some("Pragma") {
                        if let Some((kk, n)) = canceled(doc.attr(d, "spelling").unwrap_or("")) {
                            count(kk, n, &mut thm, &mut def, &mut sch);
                        }
                        continue;
                    }
                    let Some(dfs) = doc.child(d, "Definiens") else {
                        continue;
                    };
                    def += 1;
                    let Some(label) = doc.child(dfs, "Label") else {
                        continue;
                    };
                    let Some(name) = doc.attr(label, "spelling").filter(|s| !s.is_empty()) else {
                        continue;
                    };
                    // the definiens with its correctness conditions and properties
                    let mut group = vec![d];
                    for &next in &items[k + 1..] {
                        match doc.attr(next, "kind") {
                            Some("Correctness-Condition" | "Correctness" | "Property") => {
                                group.push(next)
                            }
                            _ => break,
                        }
                    }
                    let item_line = line_of(doc, d, "line");
                    let label_line = line_of(doc, label, "line");
                    let end = group
                        .iter()
                        .map(|&g| line_of(doc, g, "posline"))
                        .max()
                        .unwrap_or(label_line);
                    let start = item_line.min(label_line).max(1);
                    let mut n = new_node(
                        "definition",
                        format!("{key}:{name}"),
                        Some(name.to_string()),
                        def,
                        label_line,
                        start,
                        end.max(label_line),
                    );
                    let inner: Vec<usize> = (start..=label_line).collect();
                    let a = notes::read_annotations(lines, kw_line, Some(item_line), &inner);
                    (n.work, n.refs, n.ref_source, n.uses_declared) =
                        (a.work, a.refs, a.ref_source, a.uses_declared);
                    n.deps = collect_deps(doc, &group, &labels);
                    n.skipped = has_at_proof(doc, &group, lines);
                    new_labels.push((label, n.id.clone()));
                    nodes.push(n);
                }
                // the labels of a definition block are visible after it
                for (l, id) in new_labels {
                    labels.add(doc, Some(l), &id);
                }
            }
            _ => {}
        }
    }
    Ok(nodes)
}

/// The status of every node: `err_lines` are the lines of the errors of
/// the verifier, `None` when the article was not verified
pub fn apply_status(nodes: &mut [Node], err_lines: Option<&[usize]>) {
    for n in nodes {
        n.status = if n.skipped {
            "proof_skipped"
        } else {
            match err_lines {
                None => "unchecked",
                Some(errs) if errs.iter().any(|&l| n.start <= l && l <= n.end) => "error",
                Some(_) => "proved",
            }
        };
    }
}

/// The graph of a set of articles
pub struct Graph<'a> {
    /// sorted by (file, line, id), with the library references of each
    pub nodes: Vec<(&'a Node, Vec<String>)>,
    /// (from, to, kind), sorted
    pub edges: BTreeSet<(String, String, &'static str)>,
    /// (node, reason), sorted
    pub review: BTreeSet<(String, String)>,
}

/// A Python list of strings as `repr` writes it
fn py_list(v: &BTreeSet<String>) -> String {
    let items: Vec<String> = v
        .iter()
        .map(|s| {
            let q = if s.contains('\'') && !s.contains('"') {
                '"'
            } else {
                '\''
            };
            let mut out = String::from(q);
            for c in s.chars() {
                match c {
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\t' => out.push_str("\\t"),
                    c if c == q => {
                        out.push('\\');
                        out.push(c);
                    }
                    c => out.push(c),
                }
            }
            out.push(q);
            out
        })
        .collect();
    format!("[{}]", items.join(", "))
}

pub fn build_graph(arts: &[Article]) -> Graph<'_> {
    let by_article: HashMap<&str, &Article> = arts.iter().map(|a| (a.name.as_str(), a)).collect();
    let node_by_id: BTreeMap<&str, &Node> = arts
        .iter()
        .flat_map(|a| a.nodes.iter())
        .map(|n| (n.id.as_str(), n))
        .collect();
    let mut edges = BTreeSet::new();
    let mut review = BTreeSet::new();
    let mut nodes = Vec::new();
    for a in arts {
        for node in &a.nodes {
            let mut lib = BTreeSet::new();
            let mut proof_targets = BTreeSet::new();
            for dep in &node.deps {
                match dep {
                    Dep::Node(t) => {
                        if *t != node.id {
                            proof_targets.insert(t.clone());
                            edges.insert((node.id.clone(), t.clone(), "proof"));
                        }
                    }
                    Dep::Lib { art, kind, nr } => match by_article.get(art.as_str()) {
                        Some(target_art) => {
                            let want = match kind {
                                RefKind::Theorem => "theorem",
                                RefKind::Def => "definition",
                                RefKind::Scheme => "scheme",
                            };
                            let target = target_art
                                .nodes
                                .iter()
                                .find(|n| n.kind == want && n.number == *nr);
                            match target {
                                None => {
                                    review.insert((
                                        node.id.clone(),
                                        format!(
                                            "odwolanie do brakujacego wezla {}",
                                            Dep::lib_text(art, *kind, *nr)
                                        ),
                                    ));
                                }
                                Some(t) if t.id != node.id => {
                                    edges.insert((node.id.clone(), t.id.clone(), "cross"));
                                }
                                Some(_) => {}
                            }
                        }
                        None => {
                            lib.insert(Dep::lib_text(art, *kind, *nr));
                        }
                    },
                }
            }
            if !node.uses_declared.is_empty() {
                for r in &node.uses_declared {
                    for other in node_by_id.values() {
                        if other.id != node.id && other.refs.contains(r) {
                            edges.insert((node.id.clone(), other.id.clone(), "declared"));
                        }
                    }
                }
                let proof_refs: BTreeSet<String> = proof_targets
                    .iter()
                    .filter_map(|t| node_by_id.get(t.as_str()))
                    .flat_map(|n| n.refs.iter().cloned())
                    .collect();
                let declared: BTreeSet<String> = node.uses_declared.iter().cloned().collect();
                if declared != proof_refs {
                    review.insert((
                        node.id.clone(),
                        format!(
                            "uses_declared != zaleznosci z dowodu: zadeklarowane {}, z dowodu {}",
                            py_list(&declared),
                            py_list(&proof_refs)
                        ),
                    ));
                }
            }
            nodes.push((node, lib.into_iter().collect()));
        }
    }
    nodes.sort_by(|(a, _), (b, _)| (&a.file, a.line, &a.id).cmp(&(&b.file, b.line, &b.id)));
    Graph {
        nodes,
        edges,
        review,
    }
}

/// The JSON of a graph
pub fn graph_json(g: &Graph, source_commit: &str, prover: &[(&str, String)]) -> Json {
    let nodes = g
        .nodes
        .iter()
        .map(|(n, lib)| {
            Json::Obj(vec![
                ("id".into(), Json::str(&n.id)),
                ("kind".into(), Json::str(n.kind)),
                ("file".into(), Json::str(&n.file)),
                ("line".into(), Json::Int(n.line as i64)),
                ("label".into(), Json::opt_str(&n.label)),
                ("number".into(), Json::Int(n.number)),
                ("work".into(), Json::opt_str(&n.work)),
                ("refs".into(), Json::strs(&n.refs)),
                ("ref_source".into(), Json::str(n.ref_source)),
                ("status".into(), Json::str(n.status)),
                ("uses_declared".into(), Json::strs(&n.uses_declared)),
                ("library_refs".into(), Json::strs(lib)),
            ])
        })
        .collect();
    let edges = g
        .edges
        .iter()
        .map(|(f, t, k)| {
            Json::Obj(vec![
                ("from".into(), Json::str(f)),
                ("to".into(), Json::str(t)),
                ("kind".into(), Json::str(k)),
            ])
        })
        .collect();
    let review = g
        .review
        .iter()
        .map(|(n, r)| {
            Json::Obj(vec![
                ("node".into(), Json::str(n)),
                ("reason".into(), Json::str(r)),
            ])
        })
        .collect();
    Json::Obj(vec![
        ("schema".into(), Json::str(SCHEMA)),
        ("system".into(), Json::str("mizar")),
        ("generator".into(), Json::str(GENERATOR)),
        ("source_commit".into(), Json::str(source_commit)),
        (
            "prover".into(),
            Json::Obj(
                prover
                    .iter()
                    .map(|(k, v)| (k.to_string(), Json::str(v)))
                    .collect(),
            ),
        ),
        ("nodes".into(), Json::Arr(nodes)),
        ("edges".into(), Json::Arr(edges)),
        ("review".into(), Json::Arr(review)),
    ])
}

/// The graph in the DOT language of graphviz
pub fn graph_dot(g: &Graph) -> String {
    let mut out = String::from(
        "digraph mizar {\n  rankdir=\"LR\";\n  \
         node [fontname=\"Helvetica\", fontsize=10, style=\"filled\"];\n  \
         edge [color=\"gray35\", arrowsize=0.7];\n",
    );
    // one cluster per article, in the order of the nodes
    let mut arts: Vec<&str> = Vec::new();
    for (n, _) in &g.nodes {
        let a = n.id.split(':').next().unwrap_or("");
        if !arts.contains(&a) {
            arts.push(a);
        }
    }
    for a in arts {
        out.push_str(&format!(
            "  subgraph \"cluster_{0}\" {{\n    label=\"{1}\"; fontname=\"Helvetica\"; \
             style=\"rounded\"; color=\"gray70\";\n",
            dot_esc(a),
            dot_esc(&a.to_uppercase())
        ));
        for (n, _) in g
            .nodes
            .iter()
            .filter(|(n, _)| n.id.split(':').next() == Some(a))
        {
            let shape = match n.kind {
                "definition" => "ellipse",
                "scheme" => "diamond",
                _ => "box",
            };
            // (fill, border): light fill, dark border, so the text stays legible
            let (fill, border) = match n.status {
                "proved" => ("#d8f0d8", "#2e7d32"),
                "proof_skipped" => ("#ffe6c7", "#e65100"),
                "error" => ("#f9d6d5", "#c62828"),
                "unchecked" => ("#eeeeee", "#757575"),
                _ => ("#ffffff", "#000000"),
            };
            let mut label = dot_esc(&n.id);
            if let Some(r) = n.refs.first() {
                label.push_str("\\n");
                label.push_str(&dot_esc(r));
            }
            out.push_str(&format!(
                "    \"{}\" [label=\"{label}\", shape={shape}, fillcolor=\"{fill}\", \
                 color=\"{border}\", tooltip=\"{}:{} {}\"];\n",
                dot_esc(&n.id),
                dot_esc(&n.file),
                n.line,
                n.status
            ));
        }
        out.push_str("  }\n");
    }
    for (f, t, k) in &g.edges {
        let style = match *k {
            "declared" => "dashed",
            "cross" => "bold",
            _ => "solid",
        };
        out.push_str(&format!(
            "  \"{}\" -> \"{}\" [style={style}];\n",
            dot_esc(f),
            dot_esc(t)
        ));
    }
    out.push_str("}\n");
    out
}

/// A string inside the quotes of a DOT attribute
fn dot_esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// `\mizar{art:Label}` for every node with a label, for leanblueprint
pub fn mizar_macros(arts: &[Article]) -> String {
    let mut out = String::new();
    for a in arts {
        for n in &a.nodes {
            if let Some(l) = &n.label {
                out.push_str(&format!("\\mizar{{{}:{l}}}\n", a.key));
            }
        }
    }
    if out.is_empty() {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_canceled_pragmas() {
        assert_eq!(canceled("$CT 2"), Some((RefKind::Theorem, 2)));
        assert_eq!(canceled("$CD"), Some((RefKind::Def, 1)));
        assert_eq!(canceled("$N x"), None);
    }

    #[test]
    fn python_list_repr() {
        let s: BTreeSet<String> = ["(4.1)".to_string(), "it's".to_string()].into();
        assert_eq!(py_list(&s), "['(4.1)', \"it's\"]");
        assert_eq!(py_list(&BTreeSet::new()), "[]");
    }
}

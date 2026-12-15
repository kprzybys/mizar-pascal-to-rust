// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust constr (usrtools/constr.dpr): lists the constructors that an
//! item of the MML library uses.
//!   constr [-f CheckingArticleFileName] \<LibrRef>
//! where \<LibrRef> is ArticleName[:[th|def|sch|exreg|funcreg|condreg] number].
//! The signature of the article's .dco (and of each article in it) gives the
//! constructor ranges; the marked constructors of a theorem/scheme/cluster
//! registration (ConstrCounterObj over its formula, types or cluster) mark
//! the signatures (Mark1DCO) whose names are then printed.

use mizar_kernel::enums::ALL_CONSTRUCTORS_KINDS;
use mizar_kernel::inout::{xml_assert, MizXInStream, ParInStream};
use mizar_kernel::lexicon::IK_FRM_VERUM;
use mizar_kernel::runtime::console::{
    draw_message, draw_mizar_screen, finish_drawing, open_log, out, out_bytes, NOISE,
};
use mizar_kernel::runtime::librenv::init_libr_env;
use mizar_kernel::runtime::mizenv::file_exists;
use mizar_kernel::runtime::monitor::{self, halt};
use mizar_kernel::transfer::{in_constr_counts1, skip_constr_names, Counter, ImpCluster};
use mizar_kernel::xmldict::*;
use mizar_kernel::Kernel;
use mizar_parser::errhan::Errors;
use mizar_tools::fpc;
use std::collections::BTreeSet;

// ---------------------------------------------------------------------
// The library file names

/// LibraryPath (librenv): prel/name.ext in the current directory, else
/// MizFiles/prel/\<first letter of name>/name.ext. `name` is not empty: the
/// Pascal indexes name\[1] (an empty one is an access violation).
fn library_path(mizfiles: &str, name: &[u8], ext: &str) -> Option<String> {
    let name_str = String::from_utf8_lossy(name);
    let local = format!("prel/{name_str}{ext}");
    if file_exists(&local) {
        return Some(local);
    }
    if name.is_empty() {
        // fName[1] of an empty AnsiString: a nil pointer
        fpc::access_violation(2);
    }
    let first = name[0] as char;
    let lib = format!("{mizfiles}prel/{first}/{name_str}{ext}");
    file_exists(&lib).then_some(lib)
}

/// LowerCase (ASCII)
fn lowercase(s: &[u8]) -> Vec<u8> {
    s.iter().map(|c| c.to_ascii_lowercase()).collect()
}

/// UpperCase (ASCII)
fn uppercase(s: &[u8]) -> Vec<u8> {
    s.iter().map(|c| c.to_ascii_uppercase()).collect()
}

fn lossy(s: &[u8]) -> String {
    String::from_utf8_lossy(s).into_owned()
}

/// FileExam (mizenv, with DrawIOResult of mconsole)
fn file_exam(name: &str) {
    if name.is_empty() {
        draw_message("Can't open ' .miz '", "");
        halt(None, 1);
    }
    let code = match std::fs::File::open(name) {
        Ok(_) => 0,
        Err(e) => fpc::errno_code(&e) as u8,
    };
    if code == 0 {
        return;
    }
    // DrawIOResult
    let mut i = code;
    if matches!(i, 2..=6 | 12 | 100) {
        if i == 12 {
            i = 7
        } else if i == 100 {
            i = 8
        }
        // ErrMsg is array[1..6]: 7 and 8 read past it (never matched here)
        let msg = match i {
            2 => "File not found",
            3 => "Path not found",
            4 => "Too many open files",
            5 => "Disk read error",
            6 => "Disk write error",
            _ => "",
        };
        draw_message(msg, &format!("Can't open ' {name} '"));
    } else {
        draw_message(&format!("Can't open ' {name} '"), "");
    }
    halt(None, 1)
}

/// InMMLFileObj.OpenFile: an unreadable file is an EAccessViolation (the
/// reset fails without {$I+}, the parser then reads a nil buffer)
fn open(path: &str) -> MizXInStream {
    match std::fs::read(path) {
        Ok(d) => MizXInStream::open_mml(d),
        Err(_) => fpc::access_violation(3),
    }
}

// ---------------------------------------------------------------------------
// The parameters (InitParams of constr.dpr)

/// LibrRefKind of ref_han
#[derive(Clone, Copy, PartialEq, Eq)]
enum LibrRefKind {
    Th,
    Def,
    Sch,
    Exreg,
    Funcreg,
    Condreg,
}

struct LibrReference {
    /// fStr (the lower-case article name)
    str_: Vec<u8>,
    kind: LibrRefKind,
    nr: i32,
}

fn bad_parameters(msg: &[u8]) -> ! {
    out(NOISE);
    if !msg.is_empty() {
        out("\n");
        out_bytes(msg);
        out("\n\n");
    }
    out("Syntax:  constr [-f CheckingArticleFileName] <LibrRef>\n");
    out("      where <LibrRef> is ArticleName[:[th|def|sch|exreg|funcreg|condreg] number]\n");
    out("\n");
    halt(None, 2)
}

/// InitParams: returns MizFileName (None: not given) and gTheo
fn init_params() -> (Option<Vec<u8>>, LibrReference) {
    use std::os::unix::ffi::OsStringExt;
    let args: Vec<Vec<u8>> = std::env::args_os().skip(1).map(|a| a.into_vec()).collect();
    if args.is_empty() {
        bad_parameters(b"");
    }
    let mut p = args[0].clone();
    // l is 1-based: the next argument is ParamStr(l)
    let mut l = 1usize;
    let mut miz_file_name: Option<Vec<u8>> = None;
    if fpc::pos(b"-f", &p) == 1 {
        p.drain(..2);
        l += 1;
        if p.is_empty() {
            if args.len() < l {
                bad_parameters(b"");
            }
            p = args[l - 1].clone();
            l += 1;
        }
        let ext = extract_file_ext(&p);
        if ext.is_empty() {
            // ArticleExt := '.miz'
        } else {
            p.truncate(p.len() - ext.len());
        }
        miz_file_name = Some(p.clone());
        if args.len() < l {
            bad_parameters(b"");
        }
    }
    let mut lpath = Vec::new();
    for a in &args[l - 1..] {
        lpath.extend_from_slice(a);
    }
    let mut colon = fpc::pos(b":", &lpath);
    if colon == 0 {
        colon = lpath.len() + 1;
        lpath.extend_from_slice(b":0");
    }
    let article_name = lowercase(&lpath[..colon - 1]);
    let mut rest = lpath[colon..].to_vec();
    let kind = if fpc::pos(b"def", &rest) == 1 {
        rest.drain(..3);
        LibrRefKind::Def
    } else if fpc::pos(b"sch", &rest) == 1 {
        rest.drain(..3);
        LibrRefKind::Sch
    } else if fpc::pos(b"th", &rest) == 1 {
        rest.drain(..2);
        LibrRefKind::Th
    } else if fpc::pos(b"exreg", &rest) == 1 {
        rest.drain(..5);
        LibrRefKind::Exreg
    } else if fpc::pos(b"funcreg", &rest) == 1 {
        rest.drain(..7);
        LibrRefKind::Funcreg
    } else if fpc::pos(b"condreg", &rest) == 1 {
        rest.drain(..7);
        LibrRefKind::Condreg
    } else {
        LibrRefKind::Th
    };
    let (nr, code) = fpc::val_int(&rest);
    if code != 0 || nr < 0 {
        if rest.is_empty() || rest == b" " {
            // gSpec := false (never used)
        } else {
            bad_parameters(b"");
        }
    }
    if nr > 255 {
        bad_parameters(b"Too big number");
    }
    (
        miz_file_name,
        LibrReference {
            str_: article_name,
            kind,
            nr,
        },
    )
}

/// ExtractFileExt
fn extract_file_ext(p: &[u8]) -> Vec<u8> {
    let dot = p.iter().rposition(|&c| c == b'.');
    let sep = p.iter().rposition(|&c| c == b'/');
    match dot {
        Some(i) if sep.is_none_or(|j| i > j) => p[i..].to_vec(),
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// TheoremNr of ref_han

fn theorem_nr(r: &LibrReference) -> String {
    let mut s = r.nr.to_string();
    let prefix = match r.kind {
        LibrRefKind::Th => "",
        LibrRefKind::Def => "def ",
        LibrRefKind::Sch => "sch ",
        LibrRefKind::Exreg => "exreg ",
        LibrRefKind::Funcreg => "funcreg ",
        LibrRefKind::Condreg => "condreg ",
    };
    if !prefix.is_empty() {
        s = format!("{prefix}{s}");
    }
    s
}

// ---------------------------------------------------------------------------
// The readers of impobjs

/// GetConstrNames: the ArticleID names of a Signature
fn get_constr_names(s: &mut MizXInStream) -> Vec<Vec<u8>> {
    xml_assert(s.el_is(EL_SIGNATURE));
    let mut names = Vec::new();
    s.next_element_state();
    while !s.at_end() {
        names.push(s.get_attr(AT_NAME));
        s.accept_end_state();
        s.next_element_state();
    }
    s.next_element_state();
    names
}

/// ImpConstrObj: an article of the signature and its (cumulative) bases
struct ImpConstr {
    name: Vec<u8>,
    n_base: [i32; 7],
}

/// ImpMultConstrObj.LoadDCO: the signature names of `path`, then for each
/// its .dco's counts (AddBases2Sgn), cumulative. (The Pascal binary takes
/// any root element here: no XMLASSERT on the first element.)
fn load_dco(mizfiles: &str, path: &str, err: &mut Errors) -> Vec<ImpConstr> {
    let mut s = open(path);
    s.next_element_state();
    s.next_element_state();
    let names = get_constr_names(&mut s);
    let mut sgn: Vec<ImpConstr> = names
        .into_iter()
        .map(|name| ImpConstr {
            name,
            n_base: [0; 7],
        })
        .collect();
    for x in &mut sgn {
        let lower = lowercase(&x.name);
        let Some(p) = library_path(mizfiles, &lower, ".dco") else {
            monitor::run_time_error(808, mizar_parser::Position { line: 1, col: 1 }, err);
        };
        let mut s = open(&p);
        s.next_element_state();
        xml_assert(s.el_is(EL_CONSTRUCTORS));
        s.next_element_state();
        skip_constr_names(&mut s);
        xml_assert(s.el_is(EL_CONSTR_COUNTS));
        s.next_element_state();
        in_constr_counts1(&mut s, &mut x.n_base);
        s.next_element_state();
    }
    for i in 1..sgn.len() {
        for c in ALL_CONSTRUCTORS_KINDS {
            sgn[i].n_base[c.index()] += sgn[i - 1].n_base[c.index()];
        }
    }
    sgn
}

/// TheoremObj (only what constr uses: the kind and the formula)
struct Theorem {
    kind: u8,
    frm: mizar_kernel::correl::Frm,
}

/// ImpTheoremsObj.GetTheorems
fn get_theorems(path: &str, k: &mut Kernel) -> Vec<Theorem> {
    let mut s = open(path);
    s.next_element_state();
    xml_assert(s.el_is(EL_THEOREMS));
    s.next_element_state();
    skip_constr_names(&mut s);
    let mut ths = Vec::new();
    while !s.at_end() {
        xml_assert(s.el_is(EL_THEOREM));
        let kind = *s
            .get_attr(AT_KIND)
            .first()
            .expect("GetAttr(atKind)[1] of an empty string");
        if kind == b'D' && s.get_opt_attr(AT_CONSTR_KIND).is_some() {
            let (mut ck, mut cn) = (0u8, 0i32);
            s.get_lexem_attrs(AT_CONSTR_KIND, AT_CONSTR_NR, &mut ck, &mut cn);
        }
        s.next_element_state();
        let frm = k.in_formula(&mut s);
        ths.push(Theorem { kind, frm });
        s.next_element_state();
    }
    ths
}

/// SchemeObj (a canceled scheme has no types and no premises)
struct Scheme {
    types: Vec<mizar_kernel::correl::Typ>,
    props: Vec<mizar_kernel::correl::Frm>,
}

/// ImpSchemeObj.GetSchemes
fn get_schemes(path: &str, k: &mut Kernel) -> Vec<Scheme> {
    let mut s = open(path);
    s.next_element_state();
    xml_assert(s.el_is(EL_SCHEMES));
    s.next_element_state();
    skip_constr_names(&mut s);
    let mut schs = Vec::new();
    while !s.at_end() {
        if s.el_is(EL_CANCELED) {
            schs.push(Scheme {
                types: Vec::new(),
                props: Vec::new(),
            });
            s.next_element_state();
        } else {
            xml_assert(s.el_is(EL_SCHEME));
            s.next_element_state();
            let types = k.in_arg_types(&mut s);
            let props = k.in_formula_coll(&mut s);
            schs.push(Scheme { types, props });
        }
        s.next_element_state();
    }
    schs
}

/// ImpClustersObj.GetClusters
fn get_clusters(path: &str, k: &mut Kernel) -> Vec<ImpCluster> {
    let mut s = open(path);
    s.next_element_state();
    xml_assert(s.el_is(EL_REGISTRATIONS));
    s.next_element_state();
    skip_constr_names(&mut s);
    let mut cls = Vec::new();
    while !s.at_end() {
        cls.push(match s.el() {
            EL_R_CLUSTER => ImpCluster::R(k.in_rcluster(&mut s)),
            EL_F_CLUSTER => ImpCluster::F(k.in_fcluster(&mut s)),
            EL_C_CLUSTER => ImpCluster::C(k.in_ccluster(&mut s)),
            _ => panic!("RunTimeError 3333: In_Cluster"),
        });
    }
    cls
}

/// The ClusterKind of an ImpCluster
fn cluster_kind(c: &ImpCluster) -> u8 {
    match c {
        ImpCluster::R(_) => b'R', // clRegistered
        ImpCluster::F(_) => b'F', // clFunctor
        ImpCluster::C(_) => b'C', // clConditional
    }
}

// ---------------------------------------------------------------------------
// ImpMultConstrObj's marking and printing

/// AllConstrs (ImpMultConstrObj)
struct AllConstrs {
    imp_sgn: Vec<ImpConstr>,
    sgn_marks: BTreeSet<i32>,
    counts: Counter,
}

impl AllConstrs {
    /// InitMark
    fn init_mark(&mut self) {
        self.sgn_marks = (0..self.imp_sgn.len() as i32).collect();
        self.counts.reset();
    }

    /// Mark1DCO
    fn mark1_dco(&mut self) {
        let mut do_mark1 = false;
        'outer: for c in ALL_CONSTRUCTORS_KINDS {
            let base = self.imp_sgn.first().map_or(0, |x| x.n_base[c.index()]);
            for i in 1..=base {
                if self.counts.marked(c, i) {
                    do_mark1 = true;
                    break 'outer;
                }
            }
        }
        if !do_mark1 {
            self.sgn_marks.remove(&0);
        }
        for j in (1..self.imp_sgn.len()).rev() {
            let hit = ALL_CONSTRUCTORS_KINDS.iter().any(|&c| {
                let from = self.imp_sgn[j - 1].n_base[c.index()];
                let to = self.imp_sgn[j].n_base[c.index()];
                (from + 1..=to).any(|i| self.counts.marked(c, i))
            });
            if !hit {
                self.sgn_marks.remove(&(j as i32));
            }
        }
    }

    /// HasInDom(i) of fSgnMarks
    fn has(&self, i: i32) -> bool {
        self.sgn_marks.contains(&i)
    }
}

/// The collections of the program (MStringCollection: sorted, no
/// duplicates; MSortedStrList for the .sgl names)
#[derive(Default)]
struct PrintState {
    g_ref_global: BTreeSet<Vec<u8>>,
    g_all_global: BTreeSet<Vec<u8>>,
    g_constr: BTreeSet<Vec<u8>>,
}

/// PrintConstrs(refs)
fn print_constrs(all: &AllConstrs, st: &mut PrintState, miz_file_name: Option<&[u8]>, refs: bool) {
    match miz_file_name {
        Some(m) => {
            out(" (with respect to ");
            out_bytes(m);
            out(")\n");
        }
        None => out("\n"),
    }
    for i in 1..all.imp_sgn.len() {
        if !all.has(i as i32) {
            continue;
        }
        let name = &all.imp_sgn[i].name;
        if st.g_constr.is_empty() || !st.g_constr.contains(name) {
            out_bytes(name);
            out("\n");
            if refs {
                st.g_ref_global.insert(name.clone());
            }
            st.g_all_global.insert(name.clone());
        }
    }
}

/// PrintTooBigNumber
fn print_too_big_number(r: &LibrReference) {
    out("\n");
    out("Too big number in ");
    match r.kind {
        LibrRefKind::Th | LibrRefKind::Def => out("theorem "),
        LibrRefKind::Exreg | LibrRefKind::Funcreg | LibrRefKind::Condreg => out("cluster "),
        LibrRefKind::Sch => {}
    }
    out_bytes(&r.str_);
    out(":");
    out(&theorem_nr(r));
    out("\n");
}

/// PrintCanceledTheorem
fn print_canceled_theorem(r: &LibrReference) {
    out("\n");
    out("Theorem ");
    out_bytes(&r.str_);
    out(":");
    out(&theorem_nr(r));
    out(" is canceled\n");
}

/// PrintAllConstructors
fn print_all_constructors(
    all: &mut AllConstrs,
    st: &mut PrintState,
    r: &LibrReference,
    ths: &[Theorem],
    schs: &[Scheme],
    cls: &[ImpCluster],
    miz_file_name: Option<&[u8]>,
) {
    if matches!(r.kind, LibrRefKind::Th | LibrRefKind::Def) {
        let t_kind = if r.kind == LibrRefKind::Def {
            b'D'
        } else {
            b'T'
        };
        let (mut defnr, mut thnr) = (0, 0);
        for t in ths {
            if t.kind != t_kind {
                continue;
            }
            let (add, k) = if t.kind == b'D' {
                defnr += 1;
                ("def ", defnr)
            } else {
                thnr += 1;
                ("", thnr)
            };
            if t.frm.sort == IK_FRM_VERUM {
                continue;
            }
            all.init_mark();
            all.counts.frm(&t.frm);
            all.mark1_dco();
            out("\n");
            out("Constructors for ");
            out_bytes(&uppercase(&r.str_));
            out(":");
            out(add);
            out(&k.to_string());
            print_constrs(all, st, miz_file_name, true);
        }
        out("    ==================================================\n");
    }

    if r.kind == LibrRefKind::Sch {
        for (j, x) in schs.iter().enumerate() {
            all.init_mark();
            all.counts.typ_list(&x.types);
            all.counts.frm_list(&x.props);
            all.mark1_dco();
            out("\n");
            out("Constructors for ");
            out_bytes(&uppercase(&r.str_));
            out(":sch ");
            out(&(j + 1).to_string());
            print_constrs(all, st, miz_file_name, true);
        }
        out("    ==================================================\n");
    }

    if matches!(
        r.kind,
        LibrRefKind::Exreg | LibrRefKind::Funcreg | LibrRefKind::Condreg
    ) {
        let i_kind = match r.kind {
            LibrRefKind::Exreg => b'R',
            LibrRefKind::Funcreg => b'F',
            _ => b'C',
        };
        let (mut enr, mut fnr, mut cnr) = (0, 0, 0);
        for c in cls {
            if cluster_kind(c) != i_kind {
                continue;
            }
            all.init_mark();
            all.counts.cluster(c);
            all.mark1_dco();
            out("\n");
            out("Constructors for ");
            out_bytes(&uppercase(&r.str_));
            out(":");
            let k = cluster_kind(c);
            let (s, n) = match k {
                b'R' => {
                    enr += 1;
                    ("exreg ", enr)
                }
                b'F' => {
                    fnr += 1;
                    ("funcreg ", fnr)
                }
                _ => {
                    cnr += 1;
                    ("condreg ", cnr)
                }
            };
            out(s);
            out(&n.to_string());
            print_constrs(all, st, miz_file_name, false);
        }
        out("    ===================================================\n");
    }

    out("    ==== Constructors for all theorems and schemes ====\n");
    for x in &st.g_ref_global {
        out_bytes(x);
        out("\n");
    }
    out("    ===================================================\n");
    out("    ============ Constructors for all items ===========\n");
    for x in &st.g_all_global {
        out_bytes(x);
        out("\n");
    }
}

/// PrintConstructors(fThe)
fn print_constructors(
    all: &mut AllConstrs,
    st: &mut PrintState,
    r: &LibrReference,
    ths: &[Theorem],
    schs: &[Scheme],
    cls: &[ImpCluster],
    miz_file_name: Option<&[u8]>,
) {
    all.init_mark();
    match r.kind {
        LibrRefKind::Sch => {
            if r.nr as usize > schs.len() {
                print_too_big_number(r);
                return;
            }
            let x = &schs[r.nr as usize - 1];
            all.counts.typ_list(&x.types);
            all.counts.frm_list(&x.props);
        }
        LibrRefKind::Def | LibrRefKind::Th => {
            let t_kind = if r.kind == LibrRefKind::Def {
                b'D'
            } else {
                b'T'
            };
            let mut found = None;
            let mut j = 0;
            for t in ths {
                if t.kind == t_kind {
                    j += 1;
                    if j == r.nr {
                        found = Some(t);
                        break;
                    }
                }
            }
            match found {
                Some(t) => {
                    if t.frm.sort == IK_FRM_VERUM {
                        print_canceled_theorem(r);
                        return;
                    }
                    all.counts.frm(&t.frm);
                }
                None => {
                    print_too_big_number(r);
                    return;
                }
            }
        }
        LibrRefKind::Exreg | LibrRefKind::Funcreg | LibrRefKind::Condreg => {
            let i_kind = match r.kind {
                LibrRefKind::Exreg => b'R',
                LibrRefKind::Funcreg => b'F',
                _ => b'C',
            };
            let mut found = None;
            let mut j = 0;
            for c in cls {
                if cluster_kind(c) == i_kind {
                    j += 1;
                    if j == r.nr {
                        found = Some(c);
                        break;
                    }
                }
            }
            match found {
                Some(c) => all.counts.cluster(c),
                None => {
                    print_too_big_number(r);
                    return;
                }
            }
        }
    }
    all.mark1_dco();
    out("\n");
    out("Constructors for ");
    out_bytes(&uppercase(&r.str_));
    out(":");
    out(&theorem_nr(r));
    match miz_file_name {
        Some(m) => {
            out(" (with respect to ");
            out_bytes(m);
            out(")\n");
        }
        None => out("\n"),
    }
    for i in 1..all.imp_sgn.len() {
        if !all.has(i as i32) {
            continue;
        }
        let name = &all.imp_sgn[i].name;
        if st.g_constr.is_empty() || !st.g_constr.contains(name) {
            out_bytes(name);
            out("\n");
        }
    }
}

// ---------------------------------------------------------------------------
// ReadSGL

fn read_sgl(miz_file_name: Option<&[u8]>, st: &mut PrintState) {
    let Some(m) = miz_file_name else { return };
    let name = [m, b".sgl"].concat();
    file_exam(&lossy(&name));
    let data = fpc::path(&name);
    let data = std::fs::read(data).unwrap_or_else(|e| fpc::io_crash(fpc::errno_code(&e), 1));
    let mut s = ParInStream::open(data);
    let n = s.in_int();
    for _ in 1..=n {
        let l = s.in_string();
        st.g_constr.insert(l);
    }
}

// ---------------------------------------------------------------------------

fn main() {
    let mizfiles = init_libr_env();
    monitor::init_ctrl();
    draw_mizar_screen("Required Constructors Directives");
    let (miz_file_name, r) = init_params();
    monitor::init_exit_proc();
    let mut err = Errors::default();
    monitor::register_errors(&mut err);
    monitor::install_panic_hook();
    monitor::open_errors_or_halt("$err.err");
    // DoCTrans := true: nothing is written here
    if let Err(e) = std::fs::File::create("constr.log") {
        // rewrite(gLogFile) with {$I+}: an unhandled EInOutError
        fpc::io_crash(fpc::errno_code(&e), 1);
    }
    open_log("constr.log");

    let mut k = Kernel::new();
    let mut all = AllConstrs {
        imp_sgn: Vec::new(),
        sgn_marks: BTreeSet::new(),
        counts: Counter::default(),
    };
    let (mut ths, mut schs, mut cls) = (Vec::new(), Vec::new(), Vec::new());
    let path = library_path(
        &mizfiles,
        &r.str_,
        match r.kind {
            LibrRefKind::Exreg | LibrRefKind::Funcreg | LibrRefKind::Condreg => ".dcl",
            LibrRefKind::Th | LibrRefKind::Def => ".the",
            LibrRefKind::Sch => ".sch",
        },
    );
    if let Some(p) = &path {
        all.imp_sgn = load_dco(&mizfiles, p, &mut err);
        match r.kind {
            LibrRefKind::Exreg | LibrRefKind::Funcreg | LibrRefKind::Condreg => {
                cls = get_clusters(p, &mut k)
            }
            LibrRefKind::Th | LibrRefKind::Def => ths = get_theorems(p, &mut k),
            LibrRefKind::Sch => schs = get_schemes(p, &mut k),
        }
    }

    let (e_th, e_sch, e_cl) = (ths.is_empty(), schs.is_empty(), cls.is_empty());
    if e_th && matches!(r.kind, LibrRefKind::Th | LibrRefKind::Def) {
        out("Can't find ");
        out_bytes(&r.str_);
        out(".the,\n");
        out(NOISE);
        return;
    }
    if e_sch && r.kind == LibrRefKind::Sch {
        out("Can't find ");
        out_bytes(&r.str_);
        out(".sch,\n");
        out(NOISE);
        return;
    }
    if e_cl
        && matches!(
            r.kind,
            LibrRefKind::Exreg | LibrRefKind::Funcreg | LibrRefKind::Condreg
        )
    {
        out("Can't find ");
        out_bytes(&r.str_);
        out(".dcl\n");
        out(NOISE);
        return;
    }
    if r.nr == 0 && e_th && e_sch && e_cl {
        out("Can't find any ");
        out_bytes(&r.str_);
        out(".* file,\n");
        out(NOISE);
        return;
    }

    let mut st = PrintState::default();
    read_sgl(miz_file_name.as_deref(), &mut st);
    if r.nr != 0 {
        print_constructors(
            &mut all,
            &mut st,
            &r,
            &ths,
            &schs,
            &cls,
            miz_file_name.as_deref(),
        );
    } else {
        print_all_constructors(
            &mut all,
            &mut st,
            &r,
            &ths,
            &schs,
            &cls,
            miz_file_name.as_deref(),
        );
    }
    // close(gLogFile); erase(gLogFile)
    let _ = std::fs::remove_file("constr.log");
    // EraseErrors
    let _ = std::fs::remove_file("$err.err");
    finish_drawing();
}

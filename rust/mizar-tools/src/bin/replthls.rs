// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! replthls: the library reference changer (libtools/replthls.dpr with
//! ref_han.pas, ref_unit.pas and edt_han.pas): the references of every
//! simple justification are edited as commands of MizFileName.edt, and
//! MizFileName.evl is stored again with the new articles of the theorems
//! directive. The lists of references to substitute come from
//! replthls.doc (first line add/replace, then `ART:nr` lines, a block
//! ended by `;` for each replaced reference).

use mizar_kernel::accom::envhan::{DirectiveKind, EnvironmentDescr, ImpArticleId};
use mizar_kernel::runtime::console::{finish_drawing, init_display_line, out_bytes};
use mizar_kernel::runtime::mizenv;
use mizar_kernel::runtime::monitor;
use mizar_parser::hooks::Hooks;
use mizar_parser::mscanner::{REFERENCE_SORT, SY_BY, SY_DEF_REF};
use mizar_parser::parser::Parser;
use mizar_parser::syntax::BlockKind;
use mizar_parser::Position;
use mizar_tools::edt_han::edt_delete_text;
use mizar_tools::fpc::{self, TextIn, TextOut};
use mizar_tools::ptools;
use std::cmp::Ordering;

/// LibrRefKind (ref_han.pas), in its order (only Th and Def are made here;
/// the order of the others matters to the comparison)
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum LibrRefKind {
    Wrong,
    Th,
    Def,
    Sch,
    Exreg,
    Funcreg,
    Condreg,
    All,
}

/// LibrReference
#[derive(Clone, Debug, PartialEq, Eq)]
struct LibrRef {
    fstr: Vec<u8>,
    kind: LibrRefKind,
    nr: i32,
}

impl LibrRef {
    fn new(fstr: Vec<u8>, kind: LibrRefKind, nr: i32) -> LibrRef {
        LibrRef { fstr, kind, nr }
    }
}

/// LibrRefCollection.Compare (CompNums)
fn libr_cmp(a: &LibrRef, b: &LibrRef) -> Ordering {
    match a.fstr.cmp(&b.fstr) {
        Ordering::Equal => match (a.kind as i32).cmp(&(b.kind as i32)) {
            Ordering::Equal => a.nr.cmp(&b.nr),
            o => o,
        },
        o => o,
    }
}

/// MSortedCollection.Insert (Duplicates = false): the first of equal items
/// stays, a new one goes at the lower bound
fn libr_insert(v: &mut Vec<LibrRef>, r: LibrRef) {
    let i = v.partition_point(|x| libr_cmp(x, &r) == Ordering::Less);
    if i == v.len() || libr_cmp(&v[i], &r) != Ordering::Equal {
        v.insert(i, r);
    }
}

/// Compare2LibrRefs
fn same_ref(a: &LibrRef, b: &LibrRef) -> bool {
    a.fstr == b.fstr && a.kind == b.kind && a.nr == b.nr
}

/// TheoremNr: the number with the kind's prefix (none for a theorem)
fn theorem_nr(r: &LibrRef) -> Vec<u8> {
    let s = r.nr.to_string();
    let pre = match r.kind {
        LibrRefKind::Th => "",
        LibrRefKind::Def => "def ",
        LibrRefKind::Sch => "sch ",
        LibrRefKind::Exreg => "exreg ",
        LibrRefKind::Funcreg => "funcreg ",
        LibrRefKind::Condreg => "condreg ",
        LibrRefKind::Wrong | LibrRefKind::All => "",
    };
    format!("{pre}{s}").into_bytes()
}

/// AllReferencesObj: the local references (AllLocal, unsorted) and the
/// library references (LibRef, sorted)
#[derive(Default)]
struct AllReferences {
    all_local: Vec<Vec<u8>>,
    lib_ref: Vec<LibrRef>,
}

impl AllReferences {
    /// PutLibRef
    fn put_lib_ref(&self, f: &mut TextOut) {
        let first = &self.lib_ref[0];
        f.writeln(
            &[
                &b"i"[..],
                first.fstr.as_slice(),
                b":",
                theorem_nr(first).as_slice(),
            ]
            .concat(),
        );
        for i in 1..self.lib_ref.len() {
            let r = &self.lib_ref[i];
            if r.fstr == self.lib_ref[i - 1].fstr {
                f.writeln(&[&b"i,"[..], theorem_nr(r).as_slice()].concat());
            } else {
                f.writeln(
                    &[
                        &b"i,"[..],
                        r.fstr.as_slice(),
                        b":",
                        theorem_nr(r).as_slice(),
                    ]
                    .concat(),
                );
            }
        }
    }

    /// PrintRefToEdtNotSort
    fn print_ref_to_edt_not_sort(&self, f: &mut TextOut) {
        if !self.all_local.is_empty() {
            f.writeln(&[b"i", self.all_local[0].as_slice()].concat());
            for s in &self.all_local[1..] {
                f.writeln(&[b"i,", s.as_slice()].concat());
            }
        }
        if !self.lib_ref.is_empty() {
            if !self.all_local.is_empty() {
                f.writeln(b"i,");
            }
            self.put_lib_ref(f);
        }
    }
}

struct Repl {
    /// gBlockPtr: the kinds of the block stack (the main block first)
    blocks: Vec<BlockKind>,
    to_correct: bool,
    /// gStartRefPos / gEndRefPos
    start_ref: Position,
    end_ref: Position,
    /// gAllReferences (nil outside a simple justification)
    all_refs: Option<AllReferences>,
    /// gDefOcc
    def_occ: LibrRefKind,
    /// gLibrIdent
    libr_ident: Vec<u8>,
    /// gOption: the first line of replthls.doc
    option: Vec<u8>,
    /// old_coll: the references to be substituted
    old_coll: Vec<LibrRef>,
    /// inp_coll: the lists by which they are substituted
    inp_coll: Vec<Vec<LibrRef>>,
    /// gEdt
    edt: Option<TextOut>,
    env: EnvironmentDescr,
    article_id: String,
    miz_file_name: String,
    /// the frames of a run-time error in ReadInputFile (main -> InitArticle
    /// -> ReadInputFile)
    frames: usize,
}

type P = Parser<Repl>;

/// The doc file's ReadLn(f, s)
fn readln_str(f: &mut TextIn) -> Vec<u8> {
    let s = f.read_str();
    f.readln();
    s
}

/// TrimString: leading and trailing spaces
fn trim_string(s: &[u8]) -> Vec<u8> {
    let mut a = 0;
    let mut b = s.len();
    while a < b && s[a] == b' ' {
        a += 1;
    }
    while b > a && s[b - 1] == b' ' {
        b -= 1;
    }
    s[a..b].to_vec()
}

/// fLine\[l] (1-based): #0 past the end (the string terminator)
fn at(s: &[u8], i: i64) -> u8 {
    if i >= 1 && (i as usize) <= s.len() {
        s[(i - 1) as usize]
    } else {
        0
    }
}

/// SplitLibrReference: the identifier (upper case), the kind and the number
fn split_libr_ref(line: &[u8]) -> (Vec<u8>, LibrRefKind, i32) {
    let l = fpc::pos(b":", line) as i64;
    if l == 0 {
        return (Vec::new(), LibrRefKind::Th, 0);
    }
    // UpperCase(fIdent) as a statement: the function's result is
    // discarded, the identifier keeps its case (a Pascal quirk)
    let ident = trim_string(&fpc::copy(line, 1, l - 1));
    let mut kind = LibrRefKind::Th;
    let mut l = l + 1;
    while at(line, l) == b' ' {
        l += 1;
    }
    if at(line, l) == b'd' {
        kind = LibrRefKind::Def;
        l += 4;
        while at(line, l) == b' ' {
            l += 1;
        }
    }
    let (nr, _code) = fpc::val_int(&trim_string(&fpc::copy(line, l, line.len() as i64)));
    (ident, kind, nr)
}

/// ReadInputFile
fn read_input_file(h: &mut Repl, fname: &[u8]) {
    h.inp_coll.clear();
    h.old_coll.clear();
    let mut f = TextIn::reset(fname).unwrap_or_else(|c| fpc::io_crash(c, h.frames));
    h.option = readln_str(&mut f);
    loop {
        let l = readln_str(&mut f);
        let (s, d, n) = split_libr_ref(&l);
        h.old_coll.push(LibrRef::new(s, d, n));
        let mut list: Vec<LibrRef> = Vec::new();
        loop {
            let l = readln_str(&mut f);
            if l != b";" {
                let (s, d, n) = split_libr_ref(&l);
                libr_insert(&mut list, LibrRef::new(s, d, n));
            }
            if l == b";" {
                break;
            }
        }
        h.inp_coll.push(list);
        if f.eof() {
            break;
        }
    }
}

/// AddTheoremDir: the article in the theorems directive (at 1 1) when it is
/// not there
fn add_theorem_dir(h: &mut Repl, fname: &[u8]) {
    let d = &mut h.env.directive[DirectiveKind::Theorems as usize];
    if !d.iter().any(|a| a.name == fname) {
        d.push(ImpArticleId {
            name: fname.to_vec(),
            pos: Position { line: 1, col: 1 },
        });
    }
}

impl Repl {
    /// ChangeItemObj.ModifyReferences
    fn modify_references(&mut self) {
        let replace = self.option == b"replace";
        let mut arr = [false; 101];
        let mut all_refs = self.all_refs.take().expect("gAllReferences");
        let all = all_refs.lib_ref.len() as i64 - 1;
        let mut removed = vec![false; all_refs.lib_ref.len()];
        for i in 0..=all {
            let i = i as usize;
            for j in 0..self.old_coll.len() {
                if same_ref(&all_refs.lib_ref[i], &self.old_coll[j]) {
                    // the Pascal array has 0..100: a further index writes
                    // out of bounds (not reproduced, recorded)
                    if j <= 100 {
                        arr[j] = true;
                    }
                    if replace {
                        removed[i] = true;
                    }
                    break;
                }
            }
        }
        if replace {
            // Pack
            let mut k = 0;
            all_refs.lib_ref.retain(|_| {
                let keep = !removed[k];
                k += 1;
                keep
            });
        }
        for j in 0..=100usize {
            if !arr[j] {
                continue;
            }
            let list = self.inp_coll[j].clone();
            for r in list {
                add_theorem_dir(self, &r.fstr);
                libr_insert(&mut all_refs.lib_ref, r);
            }
        }
        self.all_refs = Some(all_refs);
    }
}

impl Hooks for Repl {
    const ADDITION: bool = false;

    fn block_pop(p: &mut P) {
        let main = p.hooks.blocks.last() == Some(&BlockKind::BlMain);
        if main {
            let h = &mut p.hooks;
            if let Some(f) = h.edt.take() {
                f.close();
            }
            h.old_coll.clear();
            h.inp_coll.clear();
            // Env.StoreEvl(MizFileName+'.evl'): a file that cannot be
            // opened is a nil dereference in Pascal (RunError 217)
            let name = format!("{}.evl", h.miz_file_name);
            let bytes = h.env.store_evl(h.article_id.as_bytes());
            match TextOut::rewrite(name.as_bytes(), 256) {
                Ok(mut f) => {
                    f.write(&bytes);
                    f.close();
                }
                Err(_) => {
                    // the write of the unopened text file raises EInOutError,
                    // which the exit chain (_Halt_(217)) does not handle: FPC's
                    // report on stderr, then the 217 exit
                    fpc::file_not_open_report(9);
                    monitor::run_error(217, 0, monitor::cur_pos(), Some(ptools::errors()))
                }
            }
        }
        p.hooks.blocks.pop();
    }

    fn create_block(p: &mut P, kind: BlockKind) {
        p.hooks.blocks.push(kind);
    }

    fn start_simple_justification(p: &mut P) {
        let c = p.scan.cur_pos;
        p.hooks.start_ref = Position {
            line: c.line,
            col: c.col - 1,
        };
        p.hooks.all_refs = Some(AllReferences::default());
        p.hooks.to_correct = p.scan.cur_word.kind == SY_BY;
    }

    fn finish_simple_justification(p: &mut P) {
        p.hooks.end_ref = p.scan.prev_pos;
        if p.hooks.to_correct {
            p.hooks.modify_references();
            let start = p.hooks.start_ref;
            let end = p.hooks.end_ref;
            let f = p.hooks.edt.as_mut().expect("gEdt");
            edt_delete_text(f, start, end);
            let a = p.hooks.all_refs.as_ref().expect("gAllReferences");
            if !a.lib_ref.is_empty() || !a.all_local.is_empty() {
                f.writeln(b"iby ");
            }
            a.print_ref_to_edt_not_sort(f);
        }
        p.hooks.all_refs = None;
        p.hooks.to_correct = false;
    }

    fn process_private_reference(p: &mut P) {
        let s = p.scan.cur_word.spelling.clone();
        p.hooks
            .all_refs
            .as_mut()
            .expect("gAllReferences")
            .all_local
            .push(s);
    }

    fn process_def(p: &mut P) {
        p.hooks.def_occ = LibrRefKind::Th;
        if p.scan.cur_word.kind == REFERENCE_SORT && p.scan.cur_word.nr == SY_DEF_REF {
            p.hooks.def_occ = LibrRefKind::Def;
        }
    }

    fn start_library_references(p: &mut P) {
        p.hooks.libr_ident = p.scan.cur_word.spelling.clone();
    }

    fn process_theorem_number(p: &mut P) {
        let nr = p.scan.cur_word.nr;
        let r = LibrRef::new(p.hooks.libr_ident.clone(), p.hooks.def_occ, nr);
        libr_insert(
            &mut p.hooks.all_refs.as_mut().expect("gAllReferences").lib_ref,
            r,
        );
    }
}

fn main() {
    let mizfiles = ptools::init(Some("References Changer"));
    ptools::init_exit_proc();
    let (a, o) = ptools::names(mizfiles);
    ptools::exam(&ptools::miz(&a));
    ptools::open_errors(&a);
    let mut h = Repl {
        blocks: vec![BlockKind::BlMain],
        to_correct: false,
        start_ref: Position { line: 0, col: 0 },
        end_ref: Position { line: 0, col: 0 },
        all_refs: None,
        def_occ: LibrRefKind::Th,
        libr_ident: Vec::new(),
        option: Vec::new(),
        old_coll: Vec::new(),
        inp_coll: Vec::new(),
        edt: None,
        env: EnvironmentDescr::default(),
        article_id: a.article_id.clone(),
        miz_file_name: a.miz_file_name.clone(),
        frames: 3,
    };
    // InitArticle
    let edt_name = format!("{}.edt", a.miz_file_name);
    h.edt =
        Some(TextOut::rewrite(edt_name.as_bytes(), 256).unwrap_or_else(|c| fpc::io_crash(c, 2)));
    let doc = b"replthls.doc";
    if mizenv::file_exists("replthls.doc") {
        read_input_file(&mut h, doc);
    } else {
        out_bytes(b"\n\n");
        out_bytes(b"!!!  File replthls.doc does not exist  !!!\n");
        out_bytes(b"\n\n");
        monitor::halt(Some(ptools::errors()), 20);
    }
    // Env.ReadEnvironment
    let dct_name = format!("{}mizar.dct", a.mizfiles);
    ptools::exam(&dct_name);
    let miz_text = std::fs::read(ptools::miz(&a)).unwrap_or_default();
    let dct = std::fs::read(&dct_name).unwrap_or_default();
    h.env =
        EnvironmentDescr::read_environment(miz_text, dct, o.long_lines, false, ptools::errors());
    init_display_line("Processing");
    ptools::exam(&format!("{}.dct", a.env_file_name));
    ptools::set_progress();
    let p = ptools::parser(&a, &o, h, 3);
    p.parse();
    ptools::finish_scanning(&a, &p.scan);
    out_bytes(b"\n");
    finish_drawing();
    ptools::finish()
}

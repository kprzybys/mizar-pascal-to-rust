// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust transfer (kernel/transfer.dpr, prelhan.pas and the parts of
//! impobjs.pas and inoutmml.pas it uses): the exported files of an
//! article (.dfr .dco .dno .dcl .did .drd .dpr .def .the .sch) are
//! renumbered against its .aco and written to the local library prel/
//! (prel/\<first letter>/ with -p).
//!   transfer article [-p]
//!
//! Each file is read whole, its constructors (ConstrCounterObj) and
//! vocabularies marked, the signatures with a marked constructor kept
//! (ImpMultConstrObj.Renumerate) and the numbers renumbered through
//! gTrans (OutMMLFileObj.Transf with DoCtrans) and SymbolTrans (STrans
//! with DoStrans).

use crate::correl::*;
use crate::enums::{constructor_kind, ConstructorsKind as K, PropertyKind, ALL_CONSTRUCTORS_KINDS};
use crate::identify::{DefPart, Definiens, IdPattern, Identify, PropertyReg, Reduction};
use crate::inout::{xml_assert, MizXInStream};
use crate::iocorrel::{in_vocs, OutVrfFile, Vocabulary, AVAILABLE_SYMBOLS};
use crate::lexicon::*;
use crate::runtime::console::{
    draw_message, draw_mizar_screen, draw_pass, finish_drawing, out, NOISE,
};
use crate::runtime::librenv::init_libr_env;
use crate::runtime::mizenv::{article_names, file_exam, file_exists, Article};
use crate::runtime::monitor;
use crate::runtime::options::get_transf_options;
use crate::xmldict::*;
use crate::Kernel;
use mizar_parser::errhan::Errors;
use mizar_parser::formats::{Format, Formats};
use std::collections::BTreeSet;
use std::io::Write;

/// The count of gTrans and SymbolTrans (MaxRenumNbr-1, MaxRenumNbr =
/// MaxFuncNbr = 15000): an index outside 0..RENUM is RunError 213
const RENUM: usize = 14999;

/// IntSequence.AtPut on a renumbering table
fn at_put(t: &mut [i32], i: i32, v: i32) {
    if i < 0 || i as usize >= t.len() {
        panic!("RunError 213: AtPut({i})");
    }
    t[i as usize] = v;
}

// ---------------------------------------------------------------------
// ConstrCounterObj (inoutmml.pas)

/// ConstrCounterObj: fNbr, per constructor kind the marked numbers
#[derive(Default)]
pub struct Counter {
    nbr: [BTreeSet<i32>; 7],
}

impl Counter {
    pub fn up(&mut self, k: K, nr: i32) {
        self.nbr[k.index()].insert(nr);
    }

    pub fn marked(&self, k: K, nr: i32) -> bool {
        self.nbr[k.index()].contains(&nr)
    }

    pub fn reset(&mut self) {
        for s in &mut self.nbr {
            s.clear();
        }
    }

    pub fn trm_list(&mut self, l: &[Trm]) {
        for t in l {
            self.trm(t);
        }
    }

    pub fn typ_list(&mut self, l: &[Typ]) {
        for t in l {
            self.typ(t);
        }
    }

    pub fn attributes(&mut self, c: &AttrCollection) {
        for a in &c.items {
            self.up(K::Attribute, a.nr);
            self.trm_list(&a.args);
        }
    }

    pub fn typ(&mut self, t: &Typ) {
        self.attributes(&t.lower);
        match t.sort {
            IK_TYP_MODE => {
                self.up(K::Mode, t.mod_nr);
                self.trm_list(&t.args);
            }
            IK_TYP_STRUCT => {
                self.up(K::StructMode, t.mod_nr);
                self.trm_list(&t.args);
            }
            _ => {}
        }
    }

    pub fn frm_list(&mut self, l: &[Frm]) {
        for f in l {
            self.frm(f);
        }
    }

    pub fn frm(&mut self, f: &Frm) {
        match (f.sort, &f.kind) {
            (IK_FRM_NEG, FrmKind::Neg { arg }) => self.frm(arg),
            (IK_FRM_CONJ, FrmKind::Conj { conjuncts }) => self.frm_list(conjuncts),
            (IK_FRM_SCH_PRED, _) => self.trm_list(f.pred().1),
            (IK_FRM_PRIV_PRED, FrmKind::LocPred { args, exp, .. }) => {
                self.trm_list(args);
                self.frm(exp);
            }
            (IK_FRM_ATTR, _) => {
                let (nr, args) = f.pred();
                self.up(K::Attribute, nr);
                self.trm_list(args);
            }
            (IK_FRM_PRED, _) => {
                let (nr, args) = f.pred();
                self.up(K::Predicate, nr);
                self.trm_list(args);
            }
            (IK_FRM_UNIV, FrmKind::Univ { typ, scope, .. }) => {
                self.typ(typ);
                self.frm(scope);
            }
            (IK_FRM_QUAL, FrmKind::Qual { trm, typ }) => {
                self.trm(trm);
                self.typ(typ);
            }
            (
                IK_FRM_FLEX_CONJ,
                FrmKind::Flex {
                    left_orig,
                    right_orig,
                    left_trm,
                    right_trm,
                    expansion,
                },
            ) => {
                self.frm(left_orig);
                self.frm(right_orig);
                self.frm(expansion);
                self.trm(left_trm);
                self.trm(right_trm);
            }
            (IK_FRM_VERUM | IK_ERROR, _) => {}
            _ => panic!("RunTimeError 2499: MarkFrm of sort {}", f.sort),
        }
    }

    pub fn trm(&mut self, t: &Trm) {
        match (t.sort, &t.kind) {
            (IK_TRM_INF_CONST, _) => {
                // InferConstDef is empty in the transferer
                panic!("RunError 201: MarkTrm of an InfConst");
            }
            (IK_TRM_SCH_FUNC, TrmKind::Func { args, .. }) => self.trm_list(args),
            (IK_TRM_PRIV_FUNC, TrmKind::PrivFunc { args, exp, .. }) => {
                self.trm_list(args);
                self.trm(exp);
            }
            (IK_TRM_FUNCTOR, TrmKind::Func { nr, args }) => {
                self.up(K::Functor, *nr);
                self.trm_list(args);
            }
            (IK_TRM_AGGREG, TrmKind::Func { nr, args }) => {
                self.up(K::Aggregate, *nr);
                self.trm_list(args);
            }
            (IK_TRM_SELECTOR, TrmKind::Func { nr, args }) => {
                self.up(K::Selector, *nr);
                self.trm_list(args);
            }
            (
                IK_TRM_FRAENKEL,
                TrmKind::Fraenkel {
                    lambda_args,
                    scope,
                    compr,
                    ..
                },
            ) => {
                self.typ_list(lambda_args);
                self.trm(scope);
                self.frm(compr);
            }
            (IK_TRM_CHOICE, TrmKind::Choice { typ }) => self.typ(typ),
            _ => {}
        }
    }

    /// MarkConstr
    pub fn constr(&mut self, c: &Constr) {
        self.typ_list(&c.primaries);
        if c.kind.is_typed() {
            self.typ(c.typ());
        }
        match c.kind {
            K::StructMode => {
                let st = c.structure.as_ref().unwrap();
                self.typ_list(&st.prefixes);
                for &f in &st.fields {
                    self.up(K::Selector, f);
                }
            }
            K::Aggregate => {
                for &f in &c.aggregate.as_ref().unwrap().aggr_coll {
                    self.up(K::Selector, f);
                }
            }
            _ => {}
        }
        if c.which_constr_nr > 0 {
            self.up(c.kind, c.which_constr_nr);
        }
    }

    /// MarkPatternObj
    pub fn pattern(&mut self, p: &Pattern) {
        self.typ_list(&p.prim_types);
        self.up(constructor_kind(p.rconstr_kind), p.rconstr_nr);
        if let Some(e) = &p.expansion {
            self.typ(e);
        }
    }

    /// MarkClusterObj
    pub fn cluster(&mut self, c: &ImpCluster) {
        match c {
            ImpCluster::R(c) => {
                self.attributes(&c.consequent.lower);
                self.typ_list(&c.primaries);
                self.typ(&c.cluster_type);
            }
            ImpCluster::C(c) => {
                self.attributes(&c.consequent.lower);
                self.typ_list(&c.primaries);
                self.typ(&c.cluster_type);
                self.attributes(&c.antecedent);
            }
            ImpCluster::F(c) => {
                self.attributes(&c.consequent.lower);
                self.typ_list(&c.primaries);
                self.trm(&c.cluster_term);
                if let Some(t) = &c.cluster_type {
                    self.typ(t);
                }
            }
        }
    }

    /// MarkIdentifyObj
    pub fn identify(&mut self, id: &Identify) {
        self.typ_list(&id.primary_list);
        match id.constr_kind {
            IK_TRM_FUNCTOR | IK_FRM_ATTR | IK_FRM_PRED => {
                for p in &id.pattern {
                    match p {
                        IdPattern::Trm(t) => self.trm(t),
                        IdPattern::Frm(f) => self.frm(f),
                    }
                }
            }
            _ => {}
        }
    }

    /// MarkReductionObj
    pub fn reduction(&mut self, r: &Reduction) {
        self.typ_list(&r.primary_list);
        self.trm(&r.terms[0]);
        self.trm(&r.terms[1]);
    }

    /// MarkPropertyObj
    pub fn property(&mut self, p: &PropertyReg) {
        self.typ_list(&p.primary_list);
        if p.property_kind == PropertyKind::Sethood as i32 {
            self.typ(&p.object);
        }
    }

    pub fn def_part(&mut self, p: &DefPart, def_sort: u8) {
        match (def_sort, p) {
            (b'm', DefPart::Frm(f)) => self.frm(f),
            (b'e', DefPart::Trm(t)) => self.trm(t),
            (b'm' | b'e', _) => panic!("MarkDefiniensObj: a part of the wrong sort"),
            _ => {}
        }
    }

    /// MarkDefiniensObj
    pub fn definiens(&mut self, d: &Definiens) {
        self.up(constructor_kind(d.constr_kind), d.constr_nr);
        self.typ_list(&d.primary_list);
        if let Some(a) = &d.assumptions {
            self.frm(a);
        }
        let def = &d.definiens;
        for p in &def.partial_definientia {
            self.def_part(&p.part_definiens, def.def_sort);
            self.frm(&p.guard);
        }
        if let Some(o) = &def.otherwise {
            self.def_part(o, def.def_sort);
        }
    }
}

// ---------------------------------------------------------------------
// ImpMultConstrObj (impobjs.pas)

/// ImpConstrObj: an article of the signature and its constructor counts
/// (cumulative)
struct ImpConstr {
    name: Vec<u8>,
    n_base: [i32; 7],
}

/// ImpMultConstrObj (AllConstrs of prelhan)
struct AllConstrs {
    imp_sgn: Vec<ImpConstr>,
    sgn_marks: BTreeSet<i32>,
    counts: Counter,
    constrs: [Vec<Constr>; 7],
    bases: [usize; 7],
    constr_nbr: [i32; 7],
    gtrans: [Vec<i32>; 7],
}

/// GetConstrNames (only skipped by the transferer)
pub fn skip_constr_names(s: &mut MizXInStream) {
    xml_assert(s.el_is(EL_SIGNATURE));
    s.next_element_state();
    while !s.at_end() {
        s.get_attr(AT_NAME);
        s.accept_end_state();
        s.next_element_state();
    }
    s.next_element_state();
}

/// In_ConstrCounts1
pub fn in_constr_counts1(s: &mut MizXInStream, counts: &mut [i32; 7]) {
    while !s.at_end() {
        xml_assert(s.el_is(EL_CONSTR_COUNT));
        let (mut kind, mut nr) = (0u8, 0);
        s.get_lexem_attrs(AT_KIND, AT_NR, &mut kind, &mut nr);
        counts[constructor_kind(kind).index()] = nr;
        s.accept_end_state();
        s.next_element_state();
    }
}

/// In_ConstrCounts
fn in_constr_counts(s: &mut MizXInStream, counts: &mut [i32; 7]) {
    xml_assert(s.el_is(EL_CONSTR_COUNTS));
    s.next_element_state();
    in_constr_counts1(s, counts);
    s.next_element_state();
}

fn open(path: &str) -> MizXInStream {
    MizXInStream::open_mml(crate::driver::read(path))
}

impl AllConstrs {
    /// GetACO
    fn get_aco(miz: &str) -> AllConstrs {
        let path = format!("{miz}.aco");
        file_exam(&path, None);
        let mut s = open(&path);
        let mut imp_sgn = Vec::new();
        let mut constrs: [Vec<Constr>; 7] = Default::default();
        let mut k = Kernel::new();
        s.next_element_state();
        xml_assert(s.el_is(EL_CONSTRUCTORS));
        s.next_element_state();
        xml_assert(s.el_is(EL_SIGNATURE_WITH_COUNTS));
        s.next_element_state();
        while !s.at_end() {
            xml_assert(s.el_is(EL_CONSTR_COUNTS));
            let name = s.get_attr(AT_NAME);
            let mut n_base = [0; 7];
            s.next_element_state();
            in_constr_counts1(&mut s, &mut n_base);
            imp_sgn.push(ImpConstr { name, n_base });
            s.next_element_state();
        }
        s.next_element_state();
        while !s.at_end() {
            let c = k.in_vrf_constructor1(&mut s);
            constrs[c.kind.index()].push(c);
        }
        let bases = std::array::from_fn(|c| constrs[c].len());
        AllConstrs {
            imp_sgn,
            sgn_marks: BTreeSet::new(),
            counts: Counter::default(),
            constrs,
            bases,
            constr_nbr: [0; 7],
            gtrans: Default::default(),
        }
    }

    /// AddDCO (the .dco exists)
    fn add_dco(&mut self, miz: &str, article_name: &str) {
        let mut s = open(&format!("{miz}.dco"));
        let mut k = Kernel::new();
        s.next_element_state();
        xml_assert(s.el_is(EL_CONSTRUCTORS));
        s.next_element_state();
        skip_constr_names(&mut s);
        in_constr_counts(&mut s, &mut self.constr_nbr);
        while !s.at_end() {
            let c = k.in_vrf_constructor1(&mut s);
            self.constrs[c.kind.index()].push(c);
        }
        let n_base = std::array::from_fn(|c| self.constrs[c].len() as i32);
        self.imp_sgn.push(ImpConstr {
            name: article_name.to_ascii_uppercase().into_bytes(),
            n_base,
        });
    }

    /// InitMark
    fn init_mark(&mut self) {
        self.sgn_marks = (0..self.imp_sgn.len() as i32).collect();
        self.counts.reset();
    }

    /// Mark(fBases)
    fn mark_bases(&mut self) {
        for c in ALL_CONSTRUCTORS_KINDS {
            let l = &self.constrs[c.index()];
            for i in self.bases[c.index()]..l.len() {
                let x = &l[i];
                self.counts.constr(x);
                if x.which_constr_nr > 0 && matches!(x.kind, K::Functor | K::Mode) {
                    let r = &l[(x.which_constr_nr - 1) as usize];
                    self.counts.typ_list(&r.primaries);
                    self.counts.typ(r.typ());
                }
                if x.kind == K::StructMode {
                    self.counts
                        .typ_list(&x.structure.as_ref().unwrap().prefixes);
                }
            }
        }
    }

    /// Mark1Sgn
    fn mark1_sgn(&mut self, j: usize) {
        for c in ALL_CONSTRUCTORS_KINDS {
            let (from, to) = (
                self.imp_sgn[j - 1].n_base[c.index()],
                self.imp_sgn[j].n_base[c.index()],
            );
            for i in from..to {
                self.counts.constr(&self.constrs[c.index()][i as usize]);
            }
        }
    }

    /// Renumerate: the signatures with a marked constructor (from the
    /// last one, marking the constructors of each kept one) and gTrans
    fn renumerate(&mut self) {
        let n = self.imp_sgn.len();
        for j in (1..n).rev() {
            let hit = ALL_CONSTRUCTORS_KINDS.iter().any(|&c| {
                (self.imp_sgn[j - 1].n_base[c.index()] + 1..=self.imp_sgn[j].n_base[c.index()])
                    .any(|i| self.counts.marked(c, i))
            });
            if hit {
                self.mark1_sgn(j);
            } else {
                self.sgn_marks.remove(&(j as i32));
            }
        }
        let mut last = [0i32; 7];
        let mut g: [Vec<i32>; 7] = std::array::from_fn(|_| vec![0; RENUM]);
        self.sgn_marks.insert(0);
        if n > 0 {
            for c in 0..7 {
                for j in 1..=self.imp_sgn[0].n_base[c] {
                    last[c] += 1;
                    at_put(&mut g[c], j, last[c]);
                }
            }
        }
        for i in 1..n {
            if self.sgn_marks.contains(&(i as i32)) {
                for c in 0..7 {
                    for j in self.imp_sgn[i - 1].n_base[c] + 1..=self.imp_sgn[i].n_base[c] {
                        last[c] += 1;
                        at_put(&mut g[c], j, last[c]);
                    }
                }
            }
        }
        self.gtrans = g;
    }

    /// An OutMMLFileObj with DoCtrans
    fn out_file(&self) -> OutVrfFile {
        let mut o = OutVrfFile::open_mml(vec![0; crate::limits::MAX_VAR_NBR + 1]);
        o.gtrans = Some(Box::new(self.gtrans.clone()));
        o
    }

    /// OutMarkedSgn(fImpSgn, fSgnMarks, to)
    fn out_marked_sgn(&self, o: &mut OutVrfFile, to: i32) {
        o.o.el_start0(EL_SIGNATURE);
        for i in 0..=to {
            if self.sgn_marks.contains(&i) {
                o.out_article_name(&self.imp_sgn[i as usize].name);
            }
        }
        o.o.el_end(EL_SIGNATURE);
    }

    /// PutMarked of the .dco
    fn put_dco(&self) -> Vec<u8> {
        let mut o = self.out_file();
        o.o.el_start0(EL_CONSTRUCTORS);
        self.out_marked_sgn(&mut o, self.imp_sgn.len() as i32 - 2);
        o.out_constr_counts(&self.constr_nbr);
        for c in [
            K::Attribute,
            K::Functor,
            K::Mode,
            K::Predicate,
            K::StructMode,
            K::Aggregate,
            K::Selector,
        ] {
            let l = &self.constrs[c.index()];
            for i in self.bases[c.index()]..l.len() {
                o.out_constructor(&l[i], i as i32 + 1);
            }
        }
        o.o.el_end(EL_CONSTRUCTORS);
        o.o.into_bytes()
    }

    /// The common PutMarked of the other files: the root element, the
    /// marked signature (to Count-1) and the items
    fn put_marked(&self, root: &[u8], items: impl FnOnce(&mut OutVrfFile)) -> Vec<u8> {
        let mut o = self.out_file();
        o.o.el_start0(root);
        self.out_marked_sgn(&mut o, self.imp_sgn.len() as i32 - 1);
        items(&mut o);
        o.o.el_end(root);
        o.o.into_bytes()
    }

    /// InitMark, the marking of the items, Renumerate(false)
    fn mark(&mut self, f: impl FnOnce(&mut Counter)) {
        self.init_mark();
        f(&mut self.counts);
        self.renumerate();
    }
}

// ---------------------------------------------------------------------
// The vocabularies and SymbolTrans (ImpFormatsMarkingObj,
// ImpNotationMarkingObj)

/// fDictMarks and fSymbolTrans
struct SymbolTrans {
    dict_marks: Vec<bool>,
    /// per letter 'A'..'Z' (only the AvailableSymbols are set)
    trans: Vec<Vec<i32>>,
}

/// MarkDicts and Renumerate for the formats `formats`
fn symbol_trans(vocs: &[Vocabulary], formats: &[Format]) -> SymbolTrans {
    let ix = |c: u8| (c - b'A') as usize;
    let mut cumul = [0i32; 26];
    let mut old = [0i32; 26];
    let mut dict_marks = vec![false; vocs.len()];
    for (j, v) in vocs.iter().enumerate() {
        for &c in AVAILABLE_SYMBOLS {
            old[ix(c)] = cumul[ix(c)];
            cumul[ix(c)] += v.symbol_cnt[ix(c)] as i32;
        }
        let in_range = |c: u8, nr: i32| {
            AVAILABLE_SYMBOLS.contains(&c) && old[ix(c)] < nr && nr <= cumul[ix(c)]
        };
        for f in formats {
            if in_range(f.kind(), f.nr()) {
                dict_marks[j] = true;
                break;
            }
            if let Format::Bracket { right_symbol, .. } = *f {
                if in_range(b'L', right_symbol) {
                    dict_marks[j] = true;
                    break;
                }
            }
        }
    }
    let mut trans = vec![Vec::new(); 26];
    let mut pos = [0i32; 26];
    let mut last = [0i32; 26];
    for &c in AVAILABLE_SYMBOLS {
        trans[ix(c)] = vec![0; RENUM];
    }
    for (i, v) in vocs.iter().enumerate() {
        for &c in AVAILABLE_SYMBOLS {
            for _ in 0..v.symbol_cnt[ix(c)] {
                pos[ix(c)] += 1;
                if dict_marks[i] {
                    last[ix(c)] += 1;
                    at_put(&mut trans[ix(c)], pos[ix(c)], last[ix(c)]);
                }
            }
        }
    }
    SymbolTrans { dict_marks, trans }
}

impl SymbolTrans {
    /// STrans (SymbolTrans^[kind].Value)
    fn strans(&self, kind: u8, nr: i32) -> i32 {
        let t = &self.trans[(kind - b'A') as usize];
        if t.is_empty() {
            // the IntSequence of a letter not in AvailableSymbols was
            // never initialized (fCount 0)
            panic!("RunError 213: STrans({}, {nr})", kind as char);
        }
        if nr < 0 || nr as usize >= t.len() {
            panic!("RunError 213: STrans({}, {nr})", kind as char);
        }
        t[nr as usize]
    }

    /// The format as Out_Format writes it with DoStrans
    fn format(&self, f: &Format) -> Format {
        let mut f = *f;
        match &mut f {
            Format::Prefix { kind, nr, .. } => {
                let k = if matches!(*kind, b'L' | b'J') {
                    b'G'
                } else {
                    *kind
                };
                *nr = self.strans(k, *nr);
            }
            Format::Infix { kind, nr, .. } => *nr = self.strans(*kind, *nr),
            Format::Bracket {
                nr, right_symbol, ..
            } => {
                *nr = self.strans(b'K', *nr);
                *right_symbol = self.strans(b'L', *right_symbol);
            }
        }
        f
    }

    /// OutMarkedVocs
    fn out_marked_vocs(&self, o: &mut OutVrfFile, vocs: &[Vocabulary]) {
        o.o.el_start0(EL_VOCABULARIES);
        for (v, &m) in vocs.iter().zip(&self.dict_marks) {
            if m {
                o.out_voc_item(v);
            }
        }
        o.o.el_end(EL_VOCABULARIES);
    }
}

// ---------------------------------------------------------------------
// The readers (the Get* constructors of impobjs)

/// The clusters of a .dcl (In_Cluster)
pub enum ImpCluster {
    R(RCluster),
    F(FCluster),
    C(CCluster),
}

/// Opens a file of the article at its root element `root` and skips the
/// signature (GetConstrNames)
fn open_at(path: &str, root: &[u8]) -> MizXInStream {
    let mut s = open(path);
    s.next_element_state();
    xml_assert(s.el_is(root));
    s.next_element_state();
    s
}

/// TheoremObj
struct Theorem {
    kind: u8,
    def_kind: u8,
    def_nr: i32,
    frm: Frm,
}

/// SchemeObj (no types and no premises for a canceled scheme)
struct Scheme {
    types: Vec<Typ>,
    props: Vec<Frm>,
}

// ---------------------------------------------------------------------
// The steps of PRELTransfer (prelhan.pas)

struct Transfer {
    miz: String,
    article_name: String,
    public_libr: bool,
    all: AllConstrs,
}

/// The crash of an I/O error on an output file (rewrite in {$I-}, then
/// the BlockWrite of the buffer): EInOutError "File not open" not handled,
/// i.e. FPC's exception dump and _Halt_(217), "Segmentation fault"
fn io_crash() -> ! {
    draw_message("Segmentation fault", "");
    let mut e = std::io::stderr().lock();
    let mut s = String::from(
        "An unhandled exception occurred at $0000000000000000:\nEInOutError: File not open\n",
    );
    for _ in 0..8 {
        s.push_str("  $0000000000000000\n");
    }
    s.push('\n');
    let _ = e.write_all(s.as_bytes());
    let _ = e.flush();
    crate::runtime::console::close_log();
    std::process::exit(217)
}

/// The crash of reading ParamStr(i)[1] of an empty argument
fn access_violation() -> ! {
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(
        b"An unhandled exception occurred at $0000000000000000:\nEAccessViolation: Access violation\n  $0000000000000000\n  $0000000000000000\n\n",
    );
    let _ = e.flush();
    std::process::exit(217)
}

impl Transfer {
    fn exist(&self, ext: &str) -> bool {
        file_exists(&format!("{}.{ext}", self.miz))
    }

    fn path(&self, ext: &str) -> String {
        format!("{}.{ext}", self.miz)
    }

    /// LibrFileName
    fn libr_file_name(&self, ext: &str) -> String {
        if self.public_libr {
            // ArticleName[1] of an empty name is the byte after the
            // length: never reached, GetACO stops first
            let first: String = self.article_name.chars().take(1).collect();
            format!("prel/{first}/{}.{ext}", self.article_name)
        } else {
            format!("prel/{}.{ext}", self.article_name)
        }
    }

    fn write(&self, ext: &str, data: &[u8]) {
        let name = self.libr_file_name(ext);
        let ok = std::fs::File::create(&name).and_then(|mut f| f.write_all(data));
        if ok.is_err() {
            io_crash();
        }
    }

    /// CreatePREL (the errors of mkdir ignored)
    fn create_prel(&self) {
        let _ = std::fs::create_dir("prel");
        if self.public_libr {
            let first: String = self.article_name.chars().take(1).collect();
            let _ = std::fs::create_dir(format!("prel/{first}"));
        }
    }

    /// Formats
    fn formats(&self) {
        if !self.exist("dfr") {
            return;
        }
        draw_pass("Formats file is transfered into the local library");
        let mut s = open(&self.path("dfr"));
        s.next_element_state();
        xml_assert(s.el_is(EL_FORMATS));
        s.next_element_state();
        let vocs = in_vocs(&mut s);
        let mut formats = Formats::default();
        while !s.at_end() {
            xml_assert(s.el_is(EL_FORMAT));
            formats.collect_format(crate::formats::in_format(&mut s));
        }
        let st = symbol_trans(&vocs, &formats.items);
        let mut o = OutVrfFile::open_mml(vec![0; crate::limits::MAX_VAR_NBR + 1]);
        o.o.el_start0(EL_FORMATS);
        st.out_marked_vocs(&mut o, &vocs);
        for f in &formats.items {
            crate::formats::out_format(&mut o.o, &st.format(f), 0);
        }
        o.o.el_end(EL_FORMATS);
        self.write("dfr", &o.o.into_bytes());
    }

    /// ProcessTYP
    fn process_typ(&mut self) {
        if !self.exist("dco") {
            return;
        }
        self.all.add_dco(&self.miz, &self.article_name);
        self.all.init_mark();
        self.all.mark_bases();
        self.all.renumerate();
        draw_pass("Constructors file is transfered into the local library");
        let data = self.all.put_dco();
        self.write("dco", &data);
    }

    /// Signature
    fn signature(&mut self) {
        if !self.exist("dno") {
            return;
        }
        draw_pass("Notations file is transfered into the local library");
        let mut s = open_at(&self.path("dno"), EL_NOTATIONS);
        skip_constr_names(&mut s);
        let vocs = in_vocs(&mut s);
        let mut k = Kernel::new();
        let mut notation = Vec::new();
        while !s.at_end() {
            xml_assert(s.el_is(EL_PATTERN));
            notation.push(k.in_pattern_with_format(&mut s));
        }
        let formats: Vec<Format> = notation.iter().map(|(_, f)| *f).collect();
        let st = symbol_trans(&vocs, &formats);
        self.all
            .mark(|c| notation.iter().for_each(|(p, _)| c.pattern(p)));
        let data = self.all.put_marked(EL_NOTATIONS, |o| {
            st.out_marked_vocs(o, &vocs);
            for (p, f) in &notation {
                o.out_pattern_with_format(p, &st.format(f));
            }
        });
        self.write("dno", &data);
    }

    /// Clusters
    fn clusters(&mut self) {
        if !self.exist("dcl") {
            return;
        }
        draw_pass("Cluster registrations file is transfered into the local library");
        let mut s = open_at(&self.path("dcl"), EL_REGISTRATIONS);
        skip_constr_names(&mut s);
        let mut k = Kernel::new();
        let mut cls = Vec::new();
        while !s.at_end() {
            cls.push(match s.el() {
                EL_R_CLUSTER => ImpCluster::R(k.in_rcluster(&mut s)),
                EL_F_CLUSTER => ImpCluster::F(k.in_fcluster(&mut s)),
                EL_C_CLUSTER => ImpCluster::C(k.in_ccluster(&mut s)),
                _ => panic!("RunTimeError 3333: In_Cluster"),
            });
        }
        self.all.mark(|c| cls.iter().for_each(|x| c.cluster(x)));
        let data = self.all.put_marked(EL_REGISTRATIONS, |o| {
            for x in &cls {
                match x {
                    ImpCluster::R(c) => o.out_rcluster(c),
                    ImpCluster::F(c) => o.out_fcluster(c),
                    ImpCluster::C(c) => o.out_ccluster(c),
                }
            }
        });
        self.write("dcl", &data);
    }

    /// Identify
    fn identify(&mut self) {
        if !self.exist("did") {
            return;
        }
        draw_pass("Identify registrations file is transfered into the local library");
        let mut s = open_at(&self.path("did"), EL_IDENTIFY_REGISTRATIONS);
        skip_constr_names(&mut s);
        let mut k = Kernel::new();
        let mut ids = Vec::new();
        while !s.at_end() {
            ids.push(k.in_identify(&mut s));
        }
        self.all.mark(|c| ids.iter().for_each(|x| c.identify(x)));
        let data = self.all.put_marked(EL_IDENTIFY_REGISTRATIONS, |o| {
            ids.iter().for_each(|x| o.out_identify(x))
        });
        self.write("did", &data);
    }

    /// Reductions
    fn reductions(&mut self) {
        if !self.exist("drd") {
            return;
        }
        draw_pass("Reduction registrations file is transfered into the local library");
        let mut s = open_at(&self.path("drd"), EL_REDUCTION_REGISTRATIONS);
        skip_constr_names(&mut s);
        let mut k = Kernel::new();
        let mut rs = Vec::new();
        while !s.at_end() {
            rs.push(k.in_reduction(&mut s));
        }
        self.all.mark(|c| rs.iter().for_each(|x| c.reduction(x)));
        let data = self.all.put_marked(EL_REDUCTION_REGISTRATIONS, |o| {
            rs.iter().for_each(|x| o.out_reduction(x))
        });
        self.write("drd", &data);
    }

    /// Properties
    fn properties(&mut self) {
        if !self.exist("dpr") {
            return;
        }
        draw_pass("Properties registrations file is transfered into the local library");
        let mut s = open_at(&self.path("dpr"), EL_PROPERTY_REGISTRATION);
        skip_constr_names(&mut s);
        let mut k = Kernel::new();
        let mut ps = Vec::new();
        while !s.at_end() {
            ps.push(k.in_property_reg(&mut s));
        }
        self.all.mark(|c| ps.iter().for_each(|x| c.property(x)));
        let data = self.all.put_marked(EL_PROPERTY_REGISTRATION, |o| {
            ps.iter().for_each(|x| o.out_property_reg(x))
        });
        self.write("dpr", &data);
    }

    /// Definitions
    fn definitions(&mut self) {
        if !self.exist("def") {
            return;
        }
        draw_pass("Definitions file is transfered into the local library");
        let mut s = open_at(&self.path("def"), EL_DEFINIENTIA);
        skip_constr_names(&mut s);
        let mut k = Kernel::new();
        let mut ds = Vec::new();
        while !s.at_end() {
            ds.push(k.in_vrf_definiens(&mut s));
        }
        self.all.mark(|c| ds.iter().for_each(|x| c.definiens(x)));
        let data = self.all.put_marked(EL_DEFINIENTIA, |o| {
            ds.iter().for_each(|x| o.out_definiens(x, 0))
        });
        self.write("def", &data);
    }

    /// Theorems. lConstr is a local of the loop: a 'D' theorem without
    /// constrkind gets Kind ikError and keeps the previous Nr (not used).
    fn theorems(&mut self) {
        if !self.exist("the") {
            return;
        }
        draw_pass("Theorems file is transfered into the local library");
        let mut s = open_at(&self.path("the"), EL_THEOREMS);
        skip_constr_names(&mut s);
        let mut k = Kernel::new();
        let mut ths = Vec::new();
        let mut cn = 0i32;
        while !s.at_end() {
            xml_assert(s.el_is(EL_THEOREM));
            let kind = *s
                .get_attr(AT_KIND)
                .first()
                .expect("GetAttr(atKind)[1] of an empty string");
            let mut ck = IK_ERROR;
            if kind == b'D' && s.get_opt_attr(AT_CONSTR_KIND).is_some() {
                s.get_lexem_attrs(AT_CONSTR_KIND, AT_CONSTR_NR, &mut ck, &mut cn);
            }
            s.next_element_state();
            let frm = k.in_formula(&mut s);
            ths.push(Theorem {
                kind,
                def_kind: ck,
                def_nr: cn,
                frm,
            });
            s.next_element_state();
        }
        // Mark: the constructor of a definitional theorem is marked as an
        // attribute, whatever its kind
        self.all.mark(|c| {
            for t in &ths {
                c.frm(&t.frm);
                if t.kind == b'D' && t.def_kind != IK_ERROR {
                    c.up(K::Attribute, t.def_nr);
                }
            }
        });
        let data = self.all.put_marked(EL_THEOREMS, |o| {
            for t in &ths {
                o.o.el_start(EL_THEOREM);
                o.o.attr(AT_KIND, &[t.kind]);
                if t.kind == b'D' && t.def_kind != IK_ERROR {
                    o.o.attr(AT_CONSTR_KIND, &[t.def_kind]);
                    let nr = o.tr(constructor_kind(t.def_kind), t.def_nr);
                    o.o.int_attr(AT_CONSTR_NR, nr);
                }
                o.o.attr_end();
                o.out_formula(&t.frm);
                o.o.el_end(EL_THEOREM);
            }
        });
        self.write("the", &data);
    }

    /// Schemes
    fn schemes(&mut self) {
        if !self.exist("sch") {
            return;
        }
        draw_pass("Schemes file is transfered into the local library");
        let mut s = open_at(&self.path("sch"), EL_SCHEMES);
        skip_constr_names(&mut s);
        let mut k = Kernel::new();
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
        self.all.mark(|c| {
            for x in &schs {
                c.typ_list(&x.types);
                c.frm_list(&x.props);
            }
        });
        let data = self.all.put_marked(EL_SCHEMES, |o| {
            // PutImpScheme
            for x in &schs {
                if x.props.is_empty() {
                    o.o.el1(EL_CANCELED);
                } else {
                    o.o.el_start0(EL_SCHEME);
                    o.out_arg_types(&x.types);
                    for f in &x.props {
                        o.out_formula(f);
                    }
                    o.o.el_end(EL_SCHEME);
                }
            }
        });
        self.write("sch", &data);
    }
}

/// The article: GetMizFileName('') over the arguments in order (an empty
/// one before the article crashes)
fn article(mizfiles: String) -> Article {
    let mut names = Vec::new();
    for a in std::env::args().skip(1) {
        if a.is_empty() && names.is_empty() {
            access_violation();
        }
        if !a.starts_with('-') {
            names.push(a);
        }
    }
    match article_names(&names, mizfiles, "") {
        Some(a) => a,
        None => {
            draw_message(
                "Only letters, numbers and _ allowed in Mizar file names",
                "",
            );
            monitor::halt(None, 1)
        }
    }
}

/// transfer.dpr
pub fn main() -> ! {
    let mizfiles = init_libr_env();
    monitor::init_ctrl();
    draw_mizar_screen("Transferer");
    if std::env::args().len() <= 1 {
        out(&format!("{NOISE}Syntax:  transfer  articlename\n"));
        finish_drawing();
        monitor::halt(None, 0);
    }
    let art = article(mizfiles);
    monitor::init_exit_proc();
    monitor::register_errors(Box::leak(Box::default()) as &mut Errors);
    monitor::install_panic_hook();
    let public_libr = get_transf_options();
    // PRELTransfer
    let mut t = Transfer {
        miz: art.miz_file_name.clone(),
        article_name: art.article_name.clone(),
        public_libr,
        all: AllConstrs {
            imp_sgn: Vec::new(),
            sgn_marks: BTreeSet::new(),
            counts: Counter::default(),
            constrs: Default::default(),
            bases: [0; 7],
            constr_nbr: [0; 7],
            gtrans: Default::default(),
        },
    };
    t.create_prel();
    t.formats();
    t.all = AllConstrs::get_aco(&t.miz);
    t.process_typ();
    t.signature();
    t.clusters();
    t.identify();
    t.reductions();
    t.properties();
    t.definitions();
    t.theorems();
    t.schemes();
    finish_drawing();
    monitor::halt(None, 0)
}

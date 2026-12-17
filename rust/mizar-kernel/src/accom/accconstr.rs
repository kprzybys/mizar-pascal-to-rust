// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The constructors and the requirements of Accomodate (acc_han:
//! ProcessConstructors, ChooseConstrutors, OutConstructorsList,
//! SaveAConstructors, SaveConstructors, ProcessRequirements; inlibr:
//! GetSignature, ReadConstructors, the TransMML walkers, InitDCOBases,
//! ReadDCOBases, RestoreDCOBases, ChooseConstr1 and the Chosen*
//! functions; impobjs: GetConstructors, GetRequirements).
//! makeenv only: Localization is false, so every imported constructor is
//! marked.

use super::envhan::{DirectiveKind, EnvironmentDescr};
use crate::builtin::{initial_builtin, REQUIREMENT_COUNT};
use crate::correl::*;
use crate::enums::{
    constructor_kind, constructor_repr, ConstructorsKind as K, ALL_CONSTRUCTORS_KINDS,
};
use crate::inout::{xml_assert, MizXInStream};
use crate::iocorrel::OutVrfFile;
use crate::lexicon::*;
use crate::runtime::console::{logln, logln_bytes};
use crate::runtime::mizenv::file_exists;
use crate::xmldict::*;
use crate::Kernel;
use mizar_parser::errhan::Errors;
use mizar_parser::Position;
use std::cell::Cell;
use std::rc::Rc;

/// RunTimeError(code) at CurPos (ConnectionFault): the caller records it
/// in the .err and exits with 99
#[derive(Debug)]
pub struct RunTimeError {
    pub code: i32,
    pub pos: Position,
}

/// LibraryPath(fName, fExt): prel/fName.fExt in the current directory
/// (then also inserted into LocFilesCollection), else
/// MizFiles/prel/\<first letter>/fName.fExt, else None (MFileExists)
pub fn library_path(
    mizfiles: &str,
    name: &str,
    ext: &str,
    loc_files: &mut Vec<String>,
) -> Option<String> {
    let local = format!("prel/{name}{ext}");
    if file_exists(&local) {
        if !loc_files.contains(&local) {
            loc_files.push(local.clone());
        }
        return Some(local);
    }
    let first = name.chars().next().map(String::from).unwrap_or_default();
    let lib = format!("{mizfiles}prel/{first}/{name}{ext}");
    file_exists(&lib).then_some(lib)
}

pub(super) fn lower(name: &[u8]) -> String {
    String::from_utf8_lossy(name).to_lowercase()
}

/// ImpConstrObj: the name and the bases (gConstrNbr before its
/// constructors)
#[derive(Clone, Debug)]
pub struct ImpConstr {
    pub name: Vec<u8>,
    pub n_base: [i32; 7],
}

/// The head of a .dco: GetConstrNames, In_ConstrCounts, and (when asked)
/// the constructors
struct Dco {
    names: Vec<Vec<u8>>,
    counts: [i32; 7],
    constrs: Vec<Constr>,
}

/// GetConstrNames
pub(super) fn get_constr_names(s: &mut MizXInStream) -> Vec<Vec<u8>> {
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

/// In_ConstrCounts
fn in_constr_counts(s: &mut MizXInStream) -> [i32; 7] {
    let mut counts = [0; 7];
    xml_assert(s.el_is(EL_CONSTR_COUNTS));
    s.next_element_state();
    while !s.at_end() {
        xml_assert(s.el_is(EL_CONSTR_COUNT));
        let (mut kind, mut nr) = (0u8, 0);
        s.get_lexem_attrs(AT_KIND, AT_NR, &mut kind, &mut nr);
        counts[constructor_kind(kind).index()] = nr;
        s.accept_end_state();
        s.next_element_state();
    }
    s.next_element_state();
    counts
}

fn read_dco(path: &str, with_constrs: bool) -> Dco {
    let mut s = MizXInStream::open_mml(crate::driver::read(path));
    s.next_element_state();
    xml_assert(s.el_is(EL_CONSTRUCTORS));
    s.next_element_state();
    let names = get_constr_names(&mut s);
    let counts = in_constr_counts(&mut s);
    let mut constrs = Vec::new();
    if with_constrs {
        let mut k = Kernel::new();
        while !s.at_end() {
            constrs.push(k.in_vrf_constructor1(&mut s));
        }
    }
    Dco {
        names,
        counts,
        constrs,
    }
}

/// ImpRequirementsObj.GetRequirements: the signature and the requirements
/// (kind, constructor number, requirement number); an empty path gives
/// nothing
fn read_dre(path: Option<&str>) -> (Vec<Vec<u8>>, Vec<(u8, i32, i32)>) {
    let Some(path) = path else {
        return (Vec::new(), Vec::new());
    };
    let mut s = MizXInStream::open_mml(crate::driver::read(path));
    s.next_element_state();
    xml_assert(s.el_is(EL_REQUIREMENTS));
    s.next_element_state();
    let names = get_constr_names(&mut s);
    let mut reqs = Vec::new();
    while !s.at_end() {
        xml_assert(s.el_is(EL_REQUIREMENT));
        let (mut kind, mut nr) = (0u8, 0);
        s.get_lexem_attrs(AT_CONSTR_KIND, AT_CONSTR_NR, &mut kind, &mut nr);
        let req_nr = s.get_int_attr(AT_NR);
        reqs.push((kind, nr, req_nr));
        s.accept_end_state();
        s.next_element_state();
    }
    (names, reqs)
}

/// The state of the constructors part of the accommodator
pub struct ConstrState {
    mizfiles: String,
    /// ImpConstr\[0..]: \[0] unused, 1..=imp_nbr the imported signatures,
    /// imp_nbr+1 the sentinel (nBase = gConstrNbr)
    pub imp: Vec<ImpConstr>,
    /// ImpConstrNbr
    pub imp_nbr: usize,
    /// gConstrNbr
    pub constr_nbr: [i32; 7],
    /// Constr\[c] (index 0 a dummy)
    pub constrs: [Vec<Constr>; 7],
    /// gChosen, gRefused (sorted)
    pub chosen: [Vec<i32>; 7],
    pub refused: [Vec<i32>; 7],
    /// gBuiltIn
    pub builtin: [i32; REQUIREMENT_COUNT],
    /// LocFilesCollection
    pub loc_files: Vec<String>,
    /// gTrans
    trans: [Vec<i32>; 7],
    /// gConstrNr (NatSeq, element 0 is 0)
    constr_nr: Vec<usize>,
    /// ImpConstrBase
    imp_base: usize,
    /// ConstructorsBase
    pub(super) constructors_base: usize,
    /// CurPos, shared with the panic hook of the program
    pub cur_pos: Rc<Cell<Position>>,
    /// Localization (naccom, makeenv -n): only the constructors of the
    /// signatures named in the constructors directive are marked
    pub localization: bool,
    /// the names of the constructors directive (for Localization)
    loc_names: Vec<Vec<u8>>,
    /// gInaccessible (sorted)
    pub(super) inaccessible: [Vec<i32>; 7],
}

fn sorted_insert(v: &mut Vec<i32>, x: i32) {
    if let Err(i) = v.binary_search(&x) {
        v.insert(i, x);
    }
}

fn has(v: &[i32], x: i32) -> bool {
    v.binary_search(&x).is_ok()
}

/// ElemNr + 1
fn rank1(v: &[i32], x: i32) -> i32 {
    v.binary_search(&x).map_or(0, |i| i as i32 + 1)
}

impl ConstrState {
    pub fn new(mizfiles: &str) -> ConstrState {
        ConstrState {
            mizfiles: mizfiles.to_string(),
            imp: vec![ImpConstr {
                name: Vec::new(),
                n_base: [0; 7],
            }],
            imp_nbr: 0,
            constr_nbr: [0; 7],
            constrs: init_constructors(),
            chosen: Default::default(),
            refused: Default::default(),
            builtin: initial_builtin(),
            loc_files: Vec::new(),
            trans: Default::default(),
            constr_nr: vec![0],
            imp_base: 0,
            constructors_base: 0,
            cur_pos: Rc::new(Cell::new(Position { line: 1, col: 1 })),
            localization: false,
            loc_names: Vec::new(),
            inaccessible: Default::default(),
        }
    }

    pub(super) fn lib(&mut self, name: &[u8], ext: &str) -> Option<String> {
        library_path(
            &self.mizfiles.clone(),
            &lower(name),
            ext,
            &mut self.loc_files,
        )
    }

    pub(super) fn rte(&self, code: i32) -> RunTimeError {
        RunTimeError {
            code,
            pos: self.cur_pos.get(),
        }
    }

    fn set_imp(&mut self, i: usize, v: ImpConstr) {
        while self.imp.len() <= i {
            self.imp.push(ImpConstr {
                name: Vec::new(),
                n_base: [0; 7],
            });
        }
        self.imp[i] = v;
    }

    fn set_sentinel(&mut self) {
        let v = ImpConstr {
            name: Vec::new(),
            n_base: self.constr_nbr,
        };
        self.set_imp(self.imp_nbr + 1, v);
    }

    fn find_imp(&self, name: &[u8]) -> Option<usize> {
        (1..=self.imp_nbr).find(|&j| self.imp[j].name == name)
    }

    /// AddConstructorsName (IncIndex(ImpConstrNbr, ImpSgnIndex): at most
    /// MaxImpSgnNbr = 400 signatures, OverflowError 922)
    fn add_constructors_name(&mut self, name: &[u8]) {
        assert!(self.imp_nbr < 400, "OverflowError 922");
        self.imp_nbr += 1;
        self.constr_nr.push(self.imp_nbr);
        let v = ImpConstr {
            name: name.to_ascii_uppercase(),
            n_base: [0; 7],
        };
        self.set_imp(self.imp_nbr, v);
    }

    /// InitTrans
    fn init_trans(&mut self) {
        self.trans = std::array::from_fn(|_| vec![0]);
    }

    /// AssignSTables
    fn assign_s_tables(&mut self, i: usize) {
        for c in ALL_CONSTRUCTORS_KINDS {
            let ci = c.index();
            for j in self.imp[i].n_base[ci] + 1..=self.imp[i + 1].n_base[ci] {
                self.trans[ci].push(j);
            }
        }
    }

    /// ProcessConstructors
    pub fn process_constructors(
        &mut self,
        env: &EnvironmentDescr,
        err: &mut Errors,
    ) -> Result<(), RunTimeError> {
        logln("Constructors");
        for d in env.dir(DirectiveKind::Constructors) {
            self.cur_pos.set(d.pos);
            if self.lib(&d.name, ".dco").is_some() {
                self.get_signature(&d.name)?;
            } else {
                err.error(d.pos, 808);
            }
        }
        self.set_sentinel();
        Ok(())
    }

    /// GetSignature (with GetConstructorsNames)
    fn get_signature(&mut self, name: &[u8]) -> Result<(), RunTimeError> {
        let path = self.lib(name, ".dco").unwrap();
        let sgn = read_dco(&path, false).names;
        self.constr_nr = vec![0];
        self.imp_base = self.imp_nbr;
        for n in &sgn {
            match self.find_imp(n) {
                Some(j) => self.constr_nr.push(j),
                None => self.add_constructors_name(n),
            }
        }
        if self.find_imp(name).is_none() {
            self.add_constructors_name(name);
        }
        self.read_constructors()
    }

    /// ReadConstructors
    fn read_constructors(&mut self) -> Result<(), RunTimeError> {
        for imp in self.imp_base + 1..=self.imp_nbr {
            self.imp[imp].n_base = self.constr_nbr;
            let name = self.imp[imp].name.clone();
            let path = self.lib(&name, ".dco");
            let dco = match &path {
                Some(p) => read_dco(p, true),
                None => Dco {
                    names: Vec::new(),
                    counts: [0; 7],
                    constrs: Vec::new(),
                },
            };
            if dco.constrs.is_empty() {
                logln_bytes(&[b"**** Cannot find constructors file: ", &name]);
                return Err(self.rte(808));
            }
            self.init_trans();
            logln(&format!("  <{}", path.unwrap_or_default()));
            for n in &dco.names {
                match (1..imp).find(|&i| self.imp[i].name == *n) {
                    Some(i) => self.assign_s_tables(i),
                    None => {
                        logln_bytes(&[
                            b"**** Cannot find constructors name on constructor list: ",
                            n,
                        ]);
                        return Err(self.rte(825));
                    }
                }
            }
            for c in ALL_CONSTRUCTORS_KINDS {
                let ci = c.index();
                for j in 1..=dco.counts[ci] {
                    self.trans[ci].push(self.constr_nbr[ci] + j);
                }
            }
            for mut c in dco.constrs {
                self.trans_constr(&mut c);
                let ci = c.kind.index();
                let (limit, code) = constr_limit(c.kind);
                assert!(self.constr_nbr[ci] < limit, "OverflowError {code}");
                self.constr_nbr[ci] += 1;
                self.constrs[ci].push(c);
                assert!(
                    self.constr_nbr[ci] as usize == self.constrs[ci].len() - 1,
                    "MizAssert 8001"
                );
            }
        }
        self.set_sentinel();
        Ok(())
    }

    /// gTrans[c].Value(n)
    pub(super) fn tv(&self, c: K, n: i32) -> i32 {
        usize::try_from(n)
            .ok()
            .and_then(|i| self.trans[c.index()].get(i).copied())
            .unwrap_or_else(|| {
                panic!("IntListError coIndexError (RunError 213): gTrans[{c:?}].Value({n})")
            })
    }

    /// The TransMML part of ReadConstructors
    fn trans_constr(&self, c: &mut Constr) {
        for t in &mut c.primaries {
            self.trans_type(t);
        }
        match c.kind {
            K::Functor | K::Attribute | K::Mode => {
                self.trans_type(c.constr_typ.as_mut().unwrap());
                c.which_constr_nr = self.tv(c.kind, c.which_constr_nr);
            }
            K::Predicate => c.which_constr_nr = self.tv(K::Predicate, c.which_constr_nr),
            K::StructMode => {
                let st = c.structure.as_mut().unwrap();
                st.struct_mode_aggr_nr = self.tv(K::Aggregate, st.struct_mode_aggr_nr);
                let mut fields = Vec::new();
                for &f in &st.fields {
                    sorted_insert(&mut fields, self.tv(K::Selector, f));
                }
                st.fields = fields;
                for t in &mut st.prefixes {
                    self.trans_type(t);
                }
            }
            K::Aggregate => {
                self.trans_type(c.constr_typ.as_mut().unwrap());
                let ag = c.aggregate.as_mut().unwrap();
                for f in &mut ag.aggr_coll {
                    *f = self.tv(K::Selector, *f);
                }
            }
            K::Selector => self.trans_type(c.constr_typ.as_mut().unwrap()),
        }
    }

    /// TransMMLType
    pub(super) fn trans_type(&self, t: &mut Typ) {
        for a in &mut t.lower.items {
            a.nr = self.tv(K::Attribute, a.nr);
            for x in &mut a.args {
                self.trans_term(x);
            }
        }
        t.mod_nr = match t.sort {
            IK_TYP_MODE => self.tv(K::Mode, t.mod_nr),
            IK_TYP_STRUCT => self.tv(K::StructMode, t.mod_nr),
            _ => panic!("RunTimeError 1800: TransMMLType of sort {}", t.sort),
        };
        for x in &mut t.args {
            self.trans_term(x);
        }
    }

    /// TransMMLFormula
    pub(super) fn trans_formula(&self, f: &mut Frm) {
        match (f.sort, &mut f.kind) {
            (IK_FRM_NEG, FrmKind::Neg { arg }) => self.trans_formula(arg),
            (IK_FRM_CONJ, FrmKind::Conj { conjuncts }) => {
                for c in conjuncts {
                    self.trans_formula(c);
                }
            }
            (IK_FRM_UNIV, FrmKind::Univ { typ, scope, .. }) => {
                self.trans_type(typ);
                self.trans_formula(scope);
            }
            (IK_FRM_SCH_PRED, FrmKind::Pred { args, .. }) => {
                for x in args {
                    self.trans_term(x);
                }
            }
            (s @ (IK_FRM_ATTR | IK_FRM_PRED), FrmKind::Pred { nr, args }) => {
                *nr = self.tv(
                    if s == IK_FRM_ATTR {
                        K::Attribute
                    } else {
                        K::Predicate
                    },
                    *nr,
                );
                for x in args {
                    self.trans_term(x);
                }
            }
            (IK_FRM_QUAL, FrmKind::Qual { trm, typ }) => {
                self.trans_term(trm);
                self.trans_type(typ);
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
                self.trans_formula(left_orig);
                self.trans_formula(right_orig);
                self.trans_term(left_trm);
                self.trans_term(right_trm);
                self.trans_formula(expansion);
            }
            (IK_FRM_VERUM, _) => {}
            (s, _) => panic!("RunTimeError 1808: TransMMLFormula of sort {s}"),
        }
    }

    /// TransMMLTerm
    pub(super) fn trans_term(&self, t: &mut Trm) {
        match (t.sort, &mut t.kind) {
            (IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_NUMERAL | IK_TRM_IT, _) => {}
            (
                s @ (IK_TRM_FUNCTOR | IK_TRM_AGGREG | IK_TRM_SELECTOR),
                TrmKind::Func { nr, args },
            ) => {
                *nr = self.tv(constructor_kind(s), *nr);
                for x in args {
                    self.trans_term(x);
                }
            }
            (IK_TRM_SCH_FUNC, TrmKind::Func { args, .. }) => {
                for x in args {
                    self.trans_term(x);
                }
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
                for a in lambda_args {
                    self.trans_type(a);
                }
                self.trans_term(scope);
                self.trans_formula(compr);
            }
            (IK_TRM_CHOICE, TrmKind::Choice { typ }) => self.trans_type(typ),
            (s, _) => panic!("RunTimeError 1800: TransMMLTerm of sort {s}"),
        }
    }

    // -----------------------------------------------------------------
    // ChooseConstrutors

    /// gMarked.Marked: the constructors in the range of a signature;
    /// with Localization only the signatures of the constructors
    /// directive count (else the ranges cover 1..gConstrNbr)
    fn marked(&self, c: K, nr: i32) -> bool {
        if !self.localization {
            return (1..=self.constr_nbr[c.index()]).contains(&nr);
        }
        let ci = c.index();
        (1..=self.imp_nbr).any(|l| {
            self.loc_names.contains(&self.imp[l].name)
                && self.imp[l].n_base[ci] < nr
                && nr <= self.imp[l + 1].n_base[ci]
        })
    }

    pub(super) fn is_chosen(&self, c: K, nr: i32) -> bool {
        has(&self.chosen[c.index()], nr)
    }

    fn refuse(&mut self, c: K, nr: i32) {
        sorted_insert(&mut self.refused[c.index()], nr);
    }

    fn constr(&self, c: K, nr: i32) -> Constr {
        self.constrs[c.index()][nr as usize].clone()
    }

    /// ChooseConstrutors
    pub fn choose_constructors(&mut self, env: &EnvironmentDescr) {
        self.loc_names = env
            .dir(DirectiveKind::Constructors)
            .iter()
            .map(|d| d.name.clone())
            .collect();
        self.chosen = Default::default();
        self.refused = Default::default();
        sorted_insert(&mut self.chosen[K::Mode.index()], 1);
        for i in 2..=self.constr_nbr[K::Mode.index()] {
            self.choose(K::Mode, i);
        }
        for c in [
            K::Functor,
            K::Attribute,
            K::Predicate,
            K::Aggregate,
            K::StructMode,
            K::Selector,
        ] {
            for i in 1..=self.constr_nbr[c.index()] {
                self.choose(c, i);
            }
        }
    }

    fn choose(&mut self, c: K, nr: i32) {
        match c {
            K::Aggregate => self.choose_aggregate(nr),
            K::StructMode => self.choose_struct_mode(nr),
            _ => self.choose_constr1(c, nr),
        }
    }

    /// ChooseConstr1
    fn choose_constr1(&mut self, c: K, nr: i32) {
        if self.is_chosen(c, nr) || has(&self.refused[c.index()], nr) {
            return;
        }
        if !self.marked(c, nr) {
            return self.refuse(c, nr);
        }
        let k = self.constr(c, nr);
        if !self.chosen_type_coll(&k.primaries) {
            return self.refuse(c, nr);
        }
        if c.is_typed() && !self.chosen_type(k.typ()) {
            return self.refuse(c, nr);
        }
        if k.which_constr_nr > 0 {
            self.choose_constr1(c, k.which_constr_nr);
            if !self.is_chosen(c, k.which_constr_nr) {
                return self.refuse(c, nr);
            }
        }
        sorted_insert(&mut self.chosen[c.index()], nr);
    }

    /// ChooseAggregate (a failure of the primaries or of the second test
    /// of the type is refused among the attributes, as in Pascal)
    fn choose_aggregate(&mut self, nr: i32) {
        let c = K::Aggregate;
        if self.is_chosen(c, nr) || has(&self.refused[c.index()], nr) {
            return;
        }
        if !self.marked(c, nr) {
            return self.refuse(c, nr);
        }
        let k = self.constr(c, nr);
        if !self.chosen_type(k.typ()) {
            return self.refuse(c, nr);
        }
        if !self.chosen_type_coll(&k.primaries) {
            return self.refuse(K::Attribute, nr);
        }
        if !self.chosen_type(k.typ()) {
            return self.refuse(K::Attribute, nr);
        }
        for &f in &k.aggregate.as_ref().unwrap().aggr_coll {
            self.choose_constr1(K::Selector, f);
            if has(&self.refused[K::Selector.index()], f) {
                return self.refuse(c, nr);
            }
        }
        sorted_insert(&mut self.chosen[c.index()], nr);
    }

    /// ChooseStructMode
    fn choose_struct_mode(&mut self, nr: i32) {
        let c = K::StructMode;
        if self.is_chosen(c, nr) || has(&self.refused[c.index()], nr) {
            return;
        }
        if !self.marked(c, nr) {
            return self.refuse(c, nr);
        }
        let k = self.constr(c, nr);
        if !self.chosen_type_coll(&k.primaries) {
            return self.refuse(c, nr);
        }
        for t in &k.structure.as_ref().unwrap().prefixes {
            if !self.chosen_type(t) {
                return self.refuse(c, nr);
            }
        }
        sorted_insert(&mut self.chosen[c.index()], nr);
    }

    fn chosen_term_list(&mut self, l: &[Trm]) -> bool {
        l.iter().all(|t| self.chosen_term(t))
    }

    fn chosen_type_coll(&mut self, l: &[Typ]) -> bool {
        l.iter().all(|t| self.chosen_type(t))
    }

    /// ChosenCluster
    fn chosen_cluster(&mut self, c: &AttrCollection) -> bool {
        for a in &c.items {
            self.choose_constr1(K::Attribute, a.nr);
            if !self.is_chosen(K::Attribute, a.nr) {
                return false;
            }
        }
        true
    }

    /// ChosenType
    fn chosen_type(&mut self, t: &Typ) -> bool {
        if !self.chosen_cluster(&t.lower) {
            return false;
        }
        match t.sort {
            IK_TYP_STRUCT => {
                self.choose_struct_mode(t.mod_nr);
                if !self.is_chosen(K::StructMode, t.mod_nr) {
                    return false;
                }
            }
            IK_TYP_MODE => {
                self.choose_constr1(K::Mode, t.mod_nr);
                if !self.is_chosen(K::Mode, t.mod_nr) {
                    return false;
                }
            }
            _ => {}
        }
        self.chosen_term_list(&t.args)
    }

    /// ChosenFormula
    fn chosen_formula(&mut self, f: &Frm) -> bool {
        match (f.sort, &f.kind) {
            (IK_FRM_NEG, FrmKind::Neg { arg }) => self.chosen_formula(arg),
            (IK_FRM_CONJ, FrmKind::Conj { conjuncts }) => {
                conjuncts.iter().all(|c| self.chosen_formula(c))
            }
            (IK_FRM_SCH_PRED, FrmKind::Pred { args, .. }) => self.chosen_term_list(args),
            (s @ (IK_FRM_ATTR | IK_FRM_PRED), FrmKind::Pred { nr, args }) => {
                let c = if s == IK_FRM_ATTR {
                    K::Attribute
                } else {
                    K::Predicate
                };
                self.choose_constr1(c, *nr);
                self.is_chosen(c, *nr) && self.chosen_term_list(args)
            }
            (IK_FRM_UNIV, FrmKind::Univ { typ, scope, .. }) => {
                self.chosen_type(typ) && self.chosen_formula(scope)
            }
            (IK_FRM_QUAL, FrmKind::Qual { trm, typ }) => {
                self.chosen_term(trm) && self.chosen_type(typ)
            }
            (IK_FRM_VERUM | IK_ERROR, _) => true,
            _ => false,
        }
    }

    /// ChosenTerm
    fn chosen_term(&mut self, t: &Trm) -> bool {
        match (t.sort, &t.kind) {
            (IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_NUMERAL | IK_TRM_IT, _) => true,
            (IK_TRM_SCH_FUNC, TrmKind::Func { args, .. }) => self.chosen_term_list(args),
            (
                s @ (IK_TRM_FUNCTOR | IK_TRM_AGGREG | IK_TRM_SELECTOR),
                TrmKind::Func { nr, args },
            ) => {
                let c = constructor_kind(s);
                self.choose(c, *nr);
                self.is_chosen(c, *nr) && self.chosen_term_list(args)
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
                self.chosen_type_coll(lambda_args)
                    && self.chosen_term(scope)
                    && self.chosen_formula(compr)
            }
            (IK_TRM_CHOICE, TrmKind::Choice { typ }) => self.chosen_type(typ),
            _ => false,
        }
    }

    // -----------------------------------------------------------------
    // The files

    /// OutConstructorsList: the .sgl and the .cho, and the log of the
    /// imported constructors and of the inaccessible ones
    pub fn out_constructors_list(&mut self, env: &EnvironmentDescr) -> (Vec<u8>, Vec<u8>) {
        let mut sgl = Vec::new();
        sgl.extend_from_slice(format!("{} \n", self.imp_nbr).as_bytes());
        for i in 1..=self.imp_nbr {
            sgl.extend_from_slice(&self.imp[i].name);
            sgl.push(b'\n');
        }
        for i in 1..=self.imp_nbr + 1 {
            let b = &self.imp[i].n_base;
            for c in [
                K::Functor,
                K::Predicate,
                K::Attribute,
                K::Mode,
                K::StructMode,
                K::Aggregate,
                K::Selector,
            ] {
                sgl.extend_from_slice(format!("{} ", b[c.index()]).as_bytes());
            }
            sgl.push(b'\n');
        }
        logln("  The list of all imported constructors");
        let mut l = String::from("   ");
        for c in ALL_CONSTRUCTORS_KINDS {
            l.push_str(&format!("{:>4}", constructor_repr(c) as char));
        }
        logln(&l);
        let in_dir = |n: &[u8]| {
            env.dir(DirectiveKind::Constructors)
                .iter()
                .any(|d| d.name == n)
        };
        for i in 1..=self.imp_nbr {
            let name = &self.imp[i].name;
            logln_bytes(&[b"   ", if in_dir(name) { b"+" } else { b"-" }, name]);
            let (a, b) = (&self.imp[i].n_base, &self.imp[i + 1].n_base);
            let mut l = String::from("   ");
            for c in ALL_CONSTRUCTORS_KINDS {
                let ci = c.index();
                if a[ci] != b[ci] {
                    let d = b[ci] - a[ci];
                    l.push_str(if d < 10 {
                        "  "
                    } else if d < 100 {
                        " "
                    } else {
                        ""
                    });
                    l.push_str(&format!("+{d}"));
                } else {
                    l.push_str("    ");
                }
            }
            logln(&l);
            let mut l = String::from("   ");
            for c in ALL_CONSTRUCTORS_KINDS {
                l.push_str(&format!("{:>4}", b[c.index()]));
            }
            logln(&l);
        }
        let mut cho = Vec::new();
        for c in ALL_CONSTRUCTORS_KINDS {
            let ch = &self.chosen[c.index()];
            cho.push(constructor_repr(c));
            cho.extend_from_slice(format!("{} ", ch.len()).as_bytes());
            for x in ch {
                cho.extend_from_slice(format!("{x} ").as_bytes());
            }
            cho.push(b'\n');
            cho.extend_from_slice(format!("{} \n", self.constr_nbr[c.index()]).as_bytes());
        }
        let mut ua_constr_nbr = 0;
        for c in ALL_CONSTRUCTORS_KINDS {
            if self.refused[c.index()].is_empty() {
                continue;
            }
            if ua_constr_nbr == 0 {
                logln("  Inaccessible Constructors");
                logln("");
            }
            ua_constr_nbr += 1;
            logln(match c {
                K::Mode => "   Modes: M",
                K::StructMode => "   Structural Modes: G",
                K::Attribute => "   Attributes: V",
                K::Predicate => "   Predicates: R",
                K::Functor => "   Functors: K",
                K::Selector => "   Selectors: U",
                K::Aggregate => "   Aggregates: L",
            });
            for nr in self.refused[c.index()].clone() {
                logln(&format!("   -{}", self.constr_ident(env, c, nr)));
                self.init_accessibility();
                self.accessibility_constr(c, nr);
                self.oun_inaccessibility(env);
            }
            logln("");
        }
        (sgl, cho)
    }

    pub(super) fn env_file(&self, el: &[u8], article_id: &[u8]) -> OutVrfFile {
        let mut f = OutVrfFile::open_with_xsl(self.mizfiles.as_bytes());
        f.mml = true;
        f.transf = Some(self.chosen.clone());
        f.o.el_start(el);
        f.o.attr(AT_AID, article_id);
        f.o.miz_quoted_attr(AT_MIZFILES, self.mizfiles.as_bytes());
        f.o.attr_end();
        f
    }

    /// SaveAConstructors: the .aco
    pub fn save_a_constructors(&self, article_id: &[u8]) -> Vec<u8> {
        let mut f = self.env_file(EL_CONSTRUCTORS, article_id);
        f.o.el_start0(EL_SIGNATURE_WITH_COUNTS);
        for i in 1..=self.imp_nbr {
            f.o.el_start(EL_CONSTR_COUNTS);
            f.o.attr(AT_NAME, &self.imp[i].name);
            f.o.attr_end();
            f.out_constr_counts1(&self.imp[i + 1].n_base);
            f.o.el_end(EL_CONSTR_COUNTS);
        }
        f.o.el_end(EL_SIGNATURE_WITH_COUNTS);
        for c in ALL_CONSTRUCTORS_KINDS {
            for i in 1..=self.constr_nbr[c.index()] {
                f.out_constructor(&self.constrs[c.index()][i as usize], i);
            }
        }
        f.o.el_end(EL_CONSTRUCTORS);
        f.o.into_bytes()
    }

    /// SaveConstructors: the .atr
    pub fn save_constructors(&self, article_id: &[u8]) -> Vec<u8> {
        let mut f = self.env_file(EL_CONSTRUCTORS, article_id);
        for c in [
            K::Attribute,
            K::Functor,
            K::Mode,
            K::Predicate,
            K::StructMode,
            K::Aggregate,
            K::Selector,
        ] {
            for i in 1..=self.constr_nbr[c.index()] {
                if self.is_chosen(c, i) {
                    f.out_constructor(&self.constrs[c.index()][i as usize], i);
                }
            }
        }
        f.o.el_end(EL_CONSTRUCTORS);
        f.o.into_bytes()
    }

    // -----------------------------------------------------------------
    // ProcessRequirements

    /// InitDCOBases (with ReadDCOBases) for the file `path` (LibraryPath,
    /// None for '')
    pub(super) fn init_dco_bases(
        &mut self,
        path: Option<&str>,
        names: &[Vec<u8>],
    ) -> Result<(), RunTimeError> {
        logln(&format!("  <{}", path.unwrap_or_default()));
        self.constructors_base = self.imp_nbr;
        self.constr_nr = vec![0];
        self.imp_base = self.imp_nbr;
        for n in names {
            match self.find_imp(n) {
                Some(i) => self.constr_nr.push(i),
                None => self.add_constructors_name(n),
            }
        }
        // ReadDCOBases
        for imp in self.imp_base + 1..=self.imp_nbr {
            self.imp[imp].n_base = self.constr_nbr;
            let name = self.imp[imp].name.clone();
            let Some(path) = self.lib(&name, ".dco") else {
                logln_bytes(&[b"**** Cannot find constructors file: ", &name]);
                return Err(self.rte(804));
            };
            logln(&format!("  <{path}"));
            let dco = read_dco(&path, false);
            for n in &dco.names {
                if !(1..imp).any(|i| self.imp[i].name == *n) {
                    logln_bytes(&[
                        b"**** Cannot find constructors name on constructor list: ",
                        n,
                    ]);
                    return Err(self.rte(825));
                }
            }
            for c in 0..7 {
                self.constr_nbr[c] += dco.counts[c];
            }
        }
        self.set_sentinel();
        if self.imp_nbr != self.constructors_base {
            logln("   The cutting off constructors:");
            for i in self.constructors_base + 1..=self.imp_nbr {
                logln_bytes(&[b"    - ", &self.imp[i].name]);
            }
        }
        self.init_trans();
        for i in 1..self.constr_nr.len() {
            self.assign_s_tables(self.constr_nr[i]);
        }
        Ok(())
    }

    /// RestoreDCOBases: ImpConstr[ConstructorsBase+1] stays (with its name
    /// when it was added, as in Pascal), its nBase is the old gConstrNbr
    pub(super) fn restore_dco_bases(&mut self) {
        self.imp.truncate(self.constructors_base + 2);
        self.imp_nbr = self.constructors_base;
        self.constr_nbr = self.imp[self.imp_nbr + 1].n_base;
    }

    /// The requirements of one directive, until the first error
    fn process_requirements_of(&mut self, reqs: &[(u8, i32, i32)], err: &mut Errors) {
        for &(kind, constr_nr, req_nr) in reqs {
            let c = constructor_kind(kind);
            let nr = self.tv(c, constr_nr);
            // AccessibleConstr
            let accessible = match kind {
                b'M' => nr == 0 || self.is_chosen(c, nr),
                b'K' | b'G' | b'U' | b'L' | b'R' | b'V' => self.is_chosen(c, nr),
                _ => true,
            };
            if !accessible {
                err.error(self.cur_pos.get(), 856);
                logln(&format!(
                    "  Inaccessible requirements for: {}{nr}",
                    kind as char
                ));
                return;
            }
            let l_constr_nr = rank1(&self.chosen[c.index()], nr);
            match usize::try_from(req_nr)
                .ok()
                .filter(|&r| r < REQUIREMENT_COUNT)
            {
                Some(r) => {
                    if self.builtin[r] != 0 && self.builtin[r] != l_constr_nr {
                        err.error(self.cur_pos.get(), 858);
                        return;
                    }
                    self.builtin[r] = l_constr_nr;
                }
                None => {
                    err.error(self.cur_pos.get(), 857);
                    return;
                }
            }
        }
    }

    /// ProcessRequirements: the .ere
    pub fn process_requirements(
        &mut self,
        env: &EnvironmentDescr,
        err: &mut Errors,
    ) -> Result<Vec<u8>, RunTimeError> {
        logln("Requirements");
        for d in env.dir(DirectiveKind::Requirements) {
            self.cur_pos.set(d.pos);
            let path = self.lib(&d.name, ".dre");
            let (names, reqs) = read_dre(path.as_deref());
            if reqs.is_empty() {
                err.error(d.pos, 855);
                continue;
            }
            self.init_dco_bases(path.as_deref(), &names)?;
            self.process_requirements_of(&reqs, err);
            self.restore_dco_bases();
        }
        let mut ere = Vec::new();
        for b in self.builtin {
            ere.extend_from_slice(format!("{b} \n").as_bytes());
        }
        Ok(ere)
    }
}

/// IndexLimit[ConstrIndex(c)] (limits.pas) and the error OverflowError
/// gives (911 + ord of the index): the number of constructors of a kind
/// in the environment
fn constr_limit(c: K) -> (i32, i32) {
    match c {
        K::Predicate => (300, 924),
        K::Functor => (15000, 926),
        K::Mode => (200, 928),
        K::Attribute => (1000, 930),
        K::StructMode | K::Aggregate => (40, 932),
        K::Selector => (100, 934),
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The definitions, equalities, expansions, theorems and schemes of
//! Accomodate (acc_han: ProcessDefinitions, ProcessEqualities,
//! ProcessExpansions, ProcessTheorems, ProcessSchemes; inlibr:
//! TransMMLDefiniens, AccesibleDefiniens, TransMMLFormulaColl,
//! AccessibleFormulaColl; impobjs: ImpDefinientiaObj.GetDefinientia,
//! ImpTheoremsObj.GetTheorems, ImpSchemeObj.GetSchemes): the .dfs, .dfe,
//! .dfx, .eth and .esh.

use super::accconstr::{get_constr_names, ConstrState, RunTimeError};
use super::accdict::Tokens;
use super::accdriver::{phase_done, phase_failed, phase_out};
use super::envhan::{DirectiveKind, EnvironmentDescr};
use crate::correl::*;
use crate::enums::{constructor_kind, ConstructorsKind as K};
use crate::identify::{DefPart, Definiens};
use crate::inout::{xml_assert, MizXInStream};
use crate::lexicon::*;
use crate::runtime::console::{display_line, logln};
use crate::xmldict::*;
use crate::Kernel;
use mizar_parser::errhan::Errors;

/// GetDefinientia: the signature and the definientia (in the file order);
/// an empty path gives nothing
fn read_def(path: Option<&str>) -> (Vec<Vec<u8>>, Vec<Definiens>) {
    let Some(path) = path else {
        return (Vec::new(), Vec::new());
    };
    let mut s = MizXInStream::open_mml(crate::driver::read(path));
    s.next_element_state();
    xml_assert(s.el_is(EL_DEFINIENTIA));
    s.next_element_state();
    let names = get_constr_names(&mut s);
    let mut k = Kernel::new();
    let mut items = Vec::new();
    while !s.at_end() {
        items.push(k.in_vrf_definiens(&mut s));
    }
    (names, items)
}

/// TheoremObj: fTheoKind, fDefConstr (Kind '?' = ikError when none),
/// fTheorem
struct Theorem {
    kind: u8,
    def_kind: u8,
    def_nr: i32,
    frm: Frm,
}

/// GetTheorems. lConstr is a local of the loop: a 'D' theorem without
/// constrkind gets Kind ikError and keeps the previous Nr (never used).
fn read_the(path: Option<&str>) -> (Vec<Vec<u8>>, Vec<Theorem>) {
    let Some(path) = path else {
        return (Vec::new(), Vec::new());
    };
    let mut s = MizXInStream::open_mml(crate::driver::read(path));
    s.next_element_state();
    xml_assert(s.el_is(EL_THEOREMS));
    s.next_element_state();
    let names = get_constr_names(&mut s);
    let mut k = Kernel::new();
    let mut items = Vec::new();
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
        items.push(Theorem {
            kind,
            def_kind: ck,
            def_nr: cn,
            frm,
        });
        s.next_element_state();
    }
    (names, items)
}

/// SchemeObj: fSchTypes, fSchProps (both empty for a canceled scheme)
struct Scheme {
    types: Vec<Typ>,
    props: Vec<Frm>,
}

/// GetSchemes: a Canceled element gives a scheme with no types and no
/// premises/thesis
fn read_sch(path: Option<&str>) -> (Vec<Vec<u8>>, Vec<Scheme>) {
    let Some(path) = path else {
        return (Vec::new(), Vec::new());
    };
    let mut s = MizXInStream::open_mml(crate::driver::read(path));
    s.next_element_state();
    xml_assert(s.el_is(EL_SCHEMES));
    s.next_element_state();
    let names = get_constr_names(&mut s);
    let mut k = Kernel::new();
    let mut items = Vec::new();
    while !s.at_end() {
        if s.el_is(EL_CANCELED) {
            items.push(Scheme {
                types: Vec::new(),
                props: Vec::new(),
            });
            s.next_element_state();
        } else {
            xml_assert(s.el_is(EL_SCHEME));
            s.next_element_state();
            let types = k.in_arg_types(&mut s);
            let props = k.in_formula_coll(&mut s);
            items.push(Scheme { types, props });
        }
        s.next_element_state();
    }
    (names, items)
}

/// ObjectOf in the TokensCollection of LoadDct(EnvFileName): the number
/// and the spelling of the token
fn token_of<'a>(tokens: &'a Tokens, name: &[u8]) -> Option<&'a (u8, i32, Vec<u8>)> {
    tokens.items.iter().find(|t| t.2 == name)
}

impl ConstrState {
    fn trans_def_part(&self, p: &mut DefPart) {
        match p {
            DefPart::Frm(f) => self.trans_formula(f),
            DefPart::Trm(t) => self.trans_term(t),
        }
    }

    fn accessible_def_part(&self, p: &DefPart) -> bool {
        match p {
            DefPart::Frm(f) => self.accessible_formula(f),
            DefPart::Trm(t) => self.accessible_term(t),
        }
    }

    /// TransMMLDefiniens
    fn trans_definiens(&self, d: &mut Definiens) {
        d.constr_nr = self.tv(constructor_kind(d.constr_kind), d.constr_nr);
        self.trans_type_coll(&mut d.primary_list);
        if let Some(a) = &mut d.assumptions {
            self.trans_formula(a);
        }
        if let Some(o) = &mut d.definiens.otherwise {
            self.trans_def_part(o);
        }
        for p in &mut d.definiens.partial_definientia {
            self.trans_def_part(&mut p.part_definiens);
            self.trans_formula(&mut p.guard);
        }
    }

    /// AccesibleDefiniens: the defined constructor is tested only for a
    /// predicate, mode, functor or attribute
    fn accessible_definiens(&self, d: &Definiens) -> bool {
        let c = match d.constr_kind {
            IK_FRM_PRED => Some(K::Predicate),
            IK_TYP_MODE => Some(K::Mode),
            IK_TRM_FUNCTOR => Some(K::Functor),
            IK_FRM_ATTR => Some(K::Attribute),
            _ => None,
        };
        if let Some(c) = c {
            if !self.is_chosen(c, d.constr_nr) {
                return false;
            }
        }
        if !self.accessible_type_coll(&d.primary_list) {
            return false;
        }
        if let Some(a) = &d.assumptions {
            if !self.accessible_formula(a) {
                return false;
            }
        }
        for p in &d.definiens.partial_definientia {
            if !self.accessible_def_part(&p.part_definiens) || !self.accessible_formula(&p.guard) {
                return false;
            }
        }
        if let Some(o) = &d.definiens.otherwise {
            if !self.accessible_def_part(o) {
                return false;
            }
        }
        true
    }

    /// ProcessDefinitions / ProcessEqualities / ProcessExpansions (the same
    /// body on another directive): None when the directive is empty (the
    /// file is erased). Per directive: 805 when the .def has no
    /// definiens, 832 (at CurPos) when none is accessible.
    fn process_definientia(
        &mut self,
        kind: DirectiveKind,
        env: &EnvironmentDescr,
        article_id: &[u8],
        err: &mut Errors,
    ) -> Result<Option<Vec<u8>>, RunTimeError> {
        let dirs = env.dir(kind);
        if dirs.is_empty() {
            return Ok(None);
        }
        logln("Definitions");
        let mut acc: Vec<Definiens> = Vec::new();
        for d in dirs {
            let path = self.lib(&d.name, ".def");
            let (names, mut items) = read_def(path.as_deref());
            if items.is_empty() {
                err.error(d.pos, 805);
                continue;
            }
            self.cur_pos.set(d.pos);
            let mut acc_nbr = 0;
            self.init_dco_bases(path.as_deref(), &names)?;
            for x in &mut items {
                self.trans_definiens(x);
            }
            for x in items {
                if self.accessible_definiens(&x) {
                    acc_nbr += 1;
                    acc.push(x);
                }
            }
            self.restore_dco_bases();
            if acc_nbr == 0 {
                logln("**** Empty directive ****");
                err.error(self.cur_pos.get(), 832);
            }
        }
        let mut f = self.env_file(EL_DEFINIENTIA, article_id);
        for (i, x) in acc.iter().enumerate() {
            f.out_definiens(x, i as i32 + 1);
        }
        f.o.el_end(EL_DEFINIENTIA);
        Ok(Some(f.o.into_bytes()))
    }

    /// ProcessDefinitions: the .dfs (None: erased)
    pub fn process_definitions(
        &mut self,
        env: &EnvironmentDescr,
        article_id: &[u8],
        err: &mut Errors,
    ) -> Result<Option<Vec<u8>>, RunTimeError> {
        self.process_definientia(DirectiveKind::Definitions, env, article_id, err)
    }

    /// ProcessEqualities: the .dfe (None: erased)
    pub fn process_equalities(
        &mut self,
        env: &EnvironmentDescr,
        article_id: &[u8],
        err: &mut Errors,
    ) -> Result<Option<Vec<u8>>, RunTimeError> {
        self.process_definientia(DirectiveKind::Equalities, env, article_id, err)
    }

    /// ProcessExpansions: the .dfx (None: erased)
    pub fn process_expansions(
        &mut self,
        env: &EnvironmentDescr,
        article_id: &[u8],
        err: &mut Errors,
    ) -> Result<Option<Vec<u8>>, RunTimeError> {
        self.process_definientia(DirectiveKind::Expansions, env, article_id, err)
    }

    /// ProcessTheorems: the .eth (None: no theorems directive, erased).
    /// `dct` is the article's .dct as written (LoadDct(EnvFileName)): a
    /// theorem's articlenr and aid are those of the token spelled as the
    /// directive. Every theorem is translated, but only the formula is
    /// tested for accessibility (not the defined constructor, which is
    /// written by Transf, 0 when not chosen). 806 when the .the has no
    /// theorem (after a RestoreDCOBases without InitDCOBases), 833 when
    /// none is accessible.
    pub fn process_theorems(
        &mut self,
        env: &EnvironmentDescr,
        article_id: &[u8],
        dct: &[u8],
        err: &mut Errors,
    ) -> Result<Option<Vec<u8>>, RunTimeError> {
        let dirs = env.dir(DirectiveKind::Theorems);
        if dirs.is_empty() {
            return Ok(None);
        }
        let mut f = self.env_file(EL_THEOREMS, article_id);
        phase_out(&mut f);
        logln("Theorems");
        let tokens = Tokens::load_dct(dct);
        for d in dirs {
            self.cur_pos.set(d.pos);
            display_line(self.cur_pos.get().line, err.error_nbr);
            let path = self.lib(&d.name, ".the");
            let (names, mut items) = read_the(path.as_deref());
            if items.is_empty() {
                self.restore_dco_bases();
                err.error(d.pos, 806);
                continue;
            }
            if let Err(e) = self.init_dco_bases(path.as_deref(), &names) {
                return Err(phase_failed(&f, e));
            }
            for t in &mut items {
                self.trans_formula(&mut t.frm);
                if t.def_kind != IK_ERROR {
                    t.def_nr = self.tv(constructor_kind(t.def_kind), t.def_nr);
                }
            }
            let acc: Vec<bool> = items
                .iter()
                .map(|t| self.accessible_formula(&t.frm))
                .collect();
            self.restore_dco_bases();
            let Some((_, tok_nr, tok_str)) = token_of(&tokens, &d.name) else {
                return Err(phase_failed(&f, self.rte(2382)));
            };
            let (mut def_nr, mut th_nr) = (0, 0);
            for (t, &a) in items.iter().zip(&acc) {
                let cur_nr = if t.kind == b'D' {
                    def_nr += 1;
                    def_nr
                } else {
                    th_nr += 1;
                    th_nr
                };
                if a {
                    f.o.el_start(EL_THEOREM);
                    f.o.int_attr(AT_ARTICLE_NR, *tok_nr);
                    f.o.int_attr(AT_NR, cur_nr);
                    f.o.attr(AT_AID, tok_str);
                    f.o.attr(AT_KIND, &[t.kind]);
                    if t.kind == b'D' && t.def_kind != IK_ERROR {
                        f.o.attr(AT_CONSTR_KIND, &[t.def_kind]);
                        let nr = f.tr(constructor_kind(t.def_kind), t.def_nr);
                        f.o.int_attr(AT_CONSTR_NR, nr);
                    }
                    f.o.attr_end();
                    f.out_formula(&t.frm);
                    f.o.el_end(EL_THEOREM);
                }
            }
            if !acc.contains(&true) {
                logln("**** Empty directive ****");
                err.error(d.pos, 833);
            }
        }
        f.o.el_end(EL_THEOREMS);
        phase_done();
        Ok(Some(f.o.into_bytes()))
    }

    /// ProcessSchemes: the .esh (None: no schemes directive, erased). A
    /// scheme is accessible when its types and its formulas are; a
    /// canceled one (no types, no formulas) always is. 807 when the .sch
    /// has no scheme, 834 (at CurPos) when none is accessible.
    pub fn process_schemes(
        &mut self,
        env: &EnvironmentDescr,
        article_id: &[u8],
        dct: &[u8],
        err: &mut Errors,
    ) -> Result<Option<Vec<u8>>, RunTimeError> {
        let dirs = env.dir(DirectiveKind::Schemes);
        if dirs.is_empty() {
            return Ok(None);
        }
        let mut f = self.env_file(EL_SCHEMES, article_id);
        phase_out(&mut f);
        logln("Schemes");
        let tokens = Tokens::load_dct(dct);
        for d in dirs {
            let path = self.lib(&d.name, ".sch");
            let (names, mut items) = read_sch(path.as_deref());
            if items.is_empty() {
                err.error(d.pos, 807);
                continue;
            }
            self.cur_pos.set(d.pos);
            let mut acc_nbr = 0;
            if let Err(e) = self.init_dco_bases(path.as_deref(), &names) {
                return Err(phase_failed(&f, e));
            }
            for sch in &mut items {
                self.trans_type_coll(&mut sch.types);
                for p in &mut sch.props {
                    self.trans_formula(p);
                }
            }
            for (i, sch) in items.iter().enumerate() {
                if self.accessible_type_coll(&sch.types)
                    && sch.props.iter().all(|p| self.accessible_formula(p))
                {
                    acc_nbr += 1;
                    let Some((_, tok_nr, tok_str)) = token_of(&tokens, &d.name) else {
                        return Err(phase_failed(&f, self.rte(2383)));
                    };
                    f.o.el_start(EL_SCHEME);
                    f.o.int_attr(AT_ARTICLE_NR, *tok_nr);
                    f.o.int_attr(AT_NR, i as i32 + 1);
                    f.o.attr(AT_AID, tok_str);
                    f.o.attr_end();
                    f.out_arg_types(&sch.types);
                    for p in &sch.props {
                        f.out_formula(p);
                    }
                    f.o.el_end(EL_SCHEME);
                }
            }
            self.restore_dco_bases();
            if acc_nbr == 0 {
                logln("**** Empty directive ****");
                err.error(self.cur_pos.get(), 834);
            }
        }
        f.o.el_end(EL_SCHEMES);
        phase_done();
        Ok(Some(f.o.into_bytes()))
    }
}

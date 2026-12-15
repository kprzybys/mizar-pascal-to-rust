// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The log of the inaccessible items (inlibr: InitAccessibility,
//! AccessibilityConstr and the Accessibility* walkers, ImpConstrNr;
//! acc_han: OunInaccessibility). A walk records in gInaccessible the
//! constructors met that are not chosen; it goes into the definition of
//! such a constructor only when its number is at most
//! ImpConstr[ConstructorsBase+1]^.nBase (so in OutConstructorsList, where
//! ConstructorsBase is 0, only the items met directly).

use super::accconstr::ConstrState;
use super::envhan::{DirectiveKind, EnvironmentDescr};
use crate::correl::*;
use crate::enums::{
    constructor_kind, constructor_repr, ConstructorsKind as K, ALL_CONSTRUCTORS_KINDS,
};
use crate::lexicon::*;
use crate::runtime::console::logln;

impl ConstrState {
    /// InitAccessibility
    pub(super) fn init_accessibility(&mut self) {
        self.inaccessible = Default::default();
    }

    /// The common test of the walkers: not yet inaccessible and not
    /// chosen gives an insertion into gInaccessible, and then whether to
    /// go into the definition
    fn mark(&mut self, c: K, nr: i32) -> bool {
        let v = &mut self.inaccessible[c.index()];
        match v.binary_search(&nr) {
            Ok(_) => return false,
            Err(i) => {
                if self.chosen[c.index()].binary_search(&nr).is_ok() {
                    return false;
                }
                v.insert(i, nr);
            }
        }
        nr <= self.imp[self.constructors_base + 1].n_base[c.index()]
    }

    fn constr_at(&self, c: K, nr: i32) -> Constr {
        self.constrs[c.index()]
            .get(nr as usize)
            .cloned()
            .unwrap_or_else(|| panic!("Accessibility: Constr[{c:?}].Items^[{nr}] out of range"))
    }

    /// AccessibilityConstr
    pub(super) fn accessibility_constr(&mut self, c: K, nr: i32) {
        match c {
            K::Mode | K::Functor | K::Attribute | K::Aggregate | K::Selector => {
                let k = self.constr_at(c, nr);
                self.accessibility_constr_typ(&k);
            }
            K::Predicate => {
                let k = self.constr_at(c, nr);
                self.accessibility_typ_coll(&k.primaries);
            }
            K::StructMode => {
                let s = self.constr_at(c, nr);
                let ag = s.structure.as_ref().unwrap().struct_mode_aggr_nr;
                let k = self.constr_at(K::Aggregate, ag);
                self.accessibility_constr_typ(&k);
            }
        }
    }

    /// AccessibilityConstrTyp
    fn accessibility_constr_typ(&mut self, k: &Constr) {
        self.accessibility_typ(k.typ());
        self.accessibility_typ_coll(&k.primaries);
    }

    fn accessibility_trm_list(&mut self, l: &[Trm]) {
        for t in l {
            self.accessibility_trm(t);
        }
    }

    pub(super) fn accessibility_typ_coll(&mut self, l: &[Typ]) {
        for t in l {
            self.accessibility_typ(t);
        }
    }

    /// AccessibilityAttributes (the arguments are not looked at)
    pub(super) fn accessibility_attributes(&mut self, c: &AttrCollection) {
        for a in &c.items {
            if self.mark(K::Attribute, a.nr) {
                let k = self.constr_at(K::Attribute, a.nr);
                self.accessibility_constr_typ(&k);
            }
        }
    }

    /// AccessibilityTyp
    pub(super) fn accessibility_typ(&mut self, t: &Typ) {
        self.accessibility_attributes(&t.lower);
        match t.sort {
            IK_TYP_MODE => {
                self.accessibility_trm_list(&t.args);
                if self.mark(K::Mode, t.mod_nr) {
                    let k = self.constr_at(K::Mode, t.mod_nr);
                    self.accessibility_constr_typ(&k);
                }
            }
            IK_TYP_STRUCT => {
                self.accessibility_trm_list(&t.args);
                if self.mark(K::StructMode, t.mod_nr) {
                    let s = self.constr_at(K::StructMode, t.mod_nr);
                    let st = s.structure.as_ref().unwrap();
                    if self.mark(K::Aggregate, st.struct_mode_aggr_nr) {
                        let k = self.constr_at(K::Aggregate, st.struct_mode_aggr_nr);
                        self.accessibility_constr_typ(&k);
                    }
                    for &f in &st.fields {
                        if self.mark(K::Selector, f) {
                            let k = self.constr_at(K::Selector, f);
                            self.accessibility_typ_coll(&k.primaries);
                            self.accessibility_typ(k.typ());
                        }
                    }
                    for p in &st.prefixes {
                        self.accessibility_typ(p);
                    }
                }
            }
            _ => {}
        }
    }

    /// AccessibilityFrm
    fn accessibility_frm(&mut self, f: &Frm) {
        match (f.sort, &f.kind) {
            (IK_FRM_NEG, FrmKind::Neg { arg }) => self.accessibility_frm(arg),
            (IK_FRM_CONJ, FrmKind::Conj { conjuncts }) => {
                for c in conjuncts {
                    self.accessibility_frm(c);
                }
            }
            (IK_FRM_SCH_PRED, FrmKind::Pred { args, .. }) => self.accessibility_trm_list(args),
            (IK_FRM_ATTR, FrmKind::Pred { nr, args }) => {
                self.accessibility_trm_list(args);
                if self.mark(K::Attribute, *nr) {
                    let k = self.constr_at(K::Attribute, *nr);
                    self.accessibility_constr_typ(&k);
                }
            }
            (IK_FRM_PRED, FrmKind::Pred { nr, args }) => {
                self.accessibility_trm_list(args);
                self.mark(K::Predicate, *nr);
            }
            (IK_FRM_UNIV, FrmKind::Univ { typ, scope, .. }) => {
                self.accessibility_typ(typ);
                self.accessibility_frm(scope);
            }
            (IK_FRM_QUAL, FrmKind::Qual { trm, typ }) => {
                self.accessibility_trm(trm);
                self.accessibility_typ(typ);
            }
            _ => {}
        }
    }

    /// AccessibilityTrm
    pub(super) fn accessibility_trm(&mut self, t: &Trm) {
        match (t.sort, &t.kind) {
            (IK_TRM_SCH_FUNC, TrmKind::Func { args, .. }) => self.accessibility_trm_list(args),
            (s @ (IK_TRM_FUNCTOR | IK_TRM_SELECTOR), TrmKind::Func { nr, args }) => {
                self.accessibility_trm_list(args);
                let c = constructor_kind(s);
                if self.mark(c, *nr) {
                    let k = self.constr_at(c, *nr);
                    self.accessibility_constr_typ(&k);
                }
            }
            (IK_TRM_AGGREG, TrmKind::Func { nr, args }) => {
                self.accessibility_trm_list(args);
                if self.mark(K::Aggregate, *nr) {
                    let ag = self.constr_at(K::Aggregate, *nr);
                    for &f in &ag.aggregate.as_ref().unwrap().aggr_coll {
                        if self.mark(K::Selector, f) {
                            let k = self.constr_at(K::Selector, f);
                            self.accessibility_constr_typ(&k);
                        }
                    }
                    self.accessibility_constr_typ(&ag);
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
                self.accessibility_typ_coll(lambda_args);
                self.accessibility_trm(scope);
                self.accessibility_frm(compr);
            }
            (IK_TRM_CHOICE, TrmKind::Choice { typ }) => self.accessibility_typ(typ),
            _ => {}
        }
    }

    /// ImpConstrNr: the signature whose range has the constructor (0:
    /// none, where Pascal dereferences ImpConstr[0], nil)
    pub(super) fn imp_constr_nr(&self, c: K, nr: i32) -> usize {
        let ci = c.index();
        (1..=self.imp_nbr)
            .find(|&i| self.imp[i].n_base[ci] < nr && nr <= self.imp[i + 1].n_base[ci])
            .unwrap_or(0)
    }

    /// "<sp>" or "*" (in the constructors directive or not), the name,
    /// ":", the kind and the number within the signature
    pub(super) fn constr_ident(&self, env: &EnvironmentDescr, c: K, nr: i32) -> String {
        let i = self.imp_constr_nr(c, nr);
        assert!(i > 0, "ImpConstrNr: ImpConstr[0] is nil ({c:?} {nr})");
        let imp = &self.imp[i];
        let in_dir = env
            .dir(DirectiveKind::Constructors)
            .iter()
            .any(|d| d.name == imp.name);
        format!(
            "{}{}:{}{}",
            if in_dir { ' ' } else { '*' },
            String::from_utf8_lossy(&imp.name),
            constructor_repr(c) as char,
            nr - imp.n_base[c.index()]
        )
    }

    /// OunInaccessibility
    pub(super) fn oun_inaccessibility(&self, env: &EnvironmentDescr) {
        for c in ALL_CONSTRUCTORS_KINDS {
            for &nr in &self.inaccessible[c.index()] {
                logln(&format!("      -{}", self.constr_ident(env, c, nr)));
            }
        }
    }
}

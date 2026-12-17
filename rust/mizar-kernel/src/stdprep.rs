// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the part of kernel/stdprep.pas that sets up the environment of
//! the checker stage: StdBlockObj.InitPrepData with InLibraries (the
//! library theorems of .eth and schemes of .esh), CollectFuncInTrm and
//! CollectConstInEnvConstructors; and (step 2a-2) the handlers of
//! StdBlockObj and StdItemObj as methods of the preparator `Prep`
//! (prephan.rs), with FreeConstDef and RoundUpFurther.

use crate::correl::*;
use crate::enums::{ConstructorsKind, ALL_CONSTRUCTORS_KINDS};
use crate::identify::equals_expansion;
use crate::inout::{xml_assert, MizXInStream};
use crate::justhan::{insert_by_key, SntRef};
use crate::lexicon::*;
use crate::schemhan::{SchRef, SchemeState};
use crate::xmldict::*;
use crate::Kernel;
use mizar_parser::mobjects::{IntSet, NatSet};

/// CollectFuncInTrm: the functors of the term (also as adjusted), not
/// looking into Fraenkel and choice terms
pub fn collect_func_in_trm(tabs: &Tables, t: &Trm, set: &mut NatSet) {
    match t.sort {
        IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_EQ_CONST
        | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR | IK_TRM_IT | IK_TRM_NUMERAL | IK_ERROR => {}
        IK_TRM_FUNCTOR => {
            let (nr, args) = t.func();
            for a in args {
                collect_func_in_trm(tabs, a, set);
            }
            set.insert_elem(nr);
            set.insert_elem(tabs.adjusted_func_nr(t));
        }
        IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_SELECTOR => {
            for a in t.func().1 {
                collect_func_in_trm(tabs, a, set);
            }
        }
        IK_TRM_PRIV_FUNC => {
            for a in t.func().1 {
                collect_func_in_trm(tabs, a, set);
            }
            collect_func_in_trm(tabs, t.func_exp(), set);
        }
        IK_TRM_FRAENKEL | IK_TRM_CHOICE => {}
        s => panic!("RunTimeError 2853: CollectFuncInTrm of sort {s}"),
    }
}

impl Kernel {
    /// CollectConstInEnvConstructors: the inference constants of
    /// NonZeroTyp, of the types of the constructors (the prefixes of the
    /// structures) and of the upper clusters of the consequents of the
    /// clusters. (The types and clusters are collected as copies and
    /// written back; Pascal collects the types in place, which matters
    /// only if a type could reach itself.)
    pub fn collect_const_in_env_constructors(&mut self) {
        let mut t = self.non_zero_typ.clone().expect("NonZeroTyp is nil");
        self.collect_const_in_typ(&mut t);
        self.non_zero_typ = Some(t);
        for c in ALL_CONSTRUCTORS_KINDS {
            for i in 0..self.tabs.constr[c.index()].len() {
                match c {
                    ConstructorsKind::Functor
                    | ConstructorsKind::Mode
                    | ConstructorsKind::Aggregate
                    | ConstructorsKind::Selector => {
                        let mut t = self.tabs.constr[c.index()][i].typ().clone();
                        self.collect_const_in_typ(&mut t);
                        self.tabs.constr[c.index()][i].constr_typ = Some(t);
                    }
                    ConstructorsKind::StructMode => {
                        let st = self.tabs.constr[c.index()][i]
                            .structure
                            .as_ref()
                            .expect("not a structure");
                        let mut l = st.prefixes.clone();
                        self.collect_const_in_typ_list(&mut l);
                        self.tabs.constr[c.index()][i]
                            .structure
                            .as_mut()
                            .unwrap()
                            .prefixes = l;
                    }
                    _ => {}
                }
            }
        }
        for i in 0..self.registered_cluster.len() {
            let old = self.registered_cluster[i].consequent.upper.borrow().clone();
            let new = self.collect_const_in_cluster(&old);
            self.registered_cluster[i].consequent.upper.replace(new);
        }
        for i in 0..self.conditional_cluster.items.len() {
            let cl = self.conditional_cluster.items[i].clone();
            let old = cl.consequent.upper.borrow().clone();
            let new = self.collect_const_in_cluster(&old);
            cl.consequent.upper.replace(new);
        }
        for i in 0..self.functor_cluster.items.len() {
            let cl = self.functor_cluster.items[i].clone();
            let old = cl.consequent.upper.borrow().clone();
            let new = self.collect_const_in_cluster(&old);
            cl.consequent.upper.replace(new);
        }
    }

    /// InLibraries: the referenced theorems (.eth, OrdTheorem and
    /// DefTheorem, with their inference constants collected) and, unless
    /// `only_theorems`, the referenced schemes (.esh, Ord_Scheme). Each
    /// starts with the item (0,0); TheoReferNbr and DefReferNbr are done
    /// (emptied) after the theorems.
    pub fn in_libraries(&mut self, env_file_name: &str, only_theorems: bool) {
        let key_s = |x: &SntRef| x.key;
        let key_sch = |x: &SchRef| x.key;
        self.ord_theorem = vec![SntRef {
            key: (0, 0),
            snt: None,
        }];
        self.def_theorem = vec![SntRef {
            key: (0, 0),
            snt: None,
        }];
        self.ord_scheme = vec![SchRef::init1()];
        if let Ok(buf) = std::fs::read(format!("{env_file_name}.eth")) {
            let mut s = MizXInStream::open(buf);
            s.next_element_state();
            xml_assert(s.el_is(EL_THEOREMS));
            s.next_element_state();
            while !s.at_end() {
                xml_assert(s.el_is(EL_THEOREM));
                let libr_nr = s.get_int_attr(AT_ARTICLE_NR);
                let theo_nr = s.get_int_attr(AT_NR);
                let kind = *s
                    .get_attr(AT_KIND)
                    .first()
                    .expect("GetAttr(atKind)[1] of an empty string");
                s.next_element_state();
                let refs = match kind {
                    b'T' => Some(&self.theo_refer_nbr),
                    b'D' => Some(&self.def_refer_nbr),
                    _ => None,
                };
                if let Some(refs) = refs {
                    if refs.has_in_dom(libr_nr, theo_nr) {
                        // Bound-variable types can differ between imported theorems.
                        self.mark_terms_in_tt_coll();
                        let mut f = self.in_formula(&mut s);
                        self.collect_const_in_frm(&mut f);
                        let r = SntRef {
                            key: (libr_nr, theo_nr),
                            snt: Some(f),
                        };
                        if kind == b'T' {
                            insert_by_key(&mut self.ord_theorem, key_s, r);
                        } else {
                            insert_by_key(&mut self.def_theorem, key_s, r);
                        }
                        self.remove_terms_from_tt_coll();
                    } else {
                        while !s.el_is(EL_THEOREM) {
                            s.next_tag();
                        }
                    }
                }
                s.next_element_state();
            }
        }
        self.theo_refer_nbr.list.clear();
        self.def_refer_nbr.list.clear();
        if only_theorems {
            return;
        }
        if let Ok(buf) = std::fs::read(format!("{env_file_name}.esh")) {
            let mut s = MizXInStream::open(buf);
            s.next_element_state();
            xml_assert(s.el_is(EL_SCHEMES));
            s.next_element_state();
            while !s.at_end() {
                xml_assert(s.el_is(EL_SCHEME));
                let libr_nr = s.get_int_attr(AT_ARTICLE_NR);
                let sch_nr = s.get_int_attr(AT_NR);
                if self.sch_refer_nbr.has_in_dom(libr_nr, sch_nr) {
                    s.next_element_state();
                    let mut r = SchRef::init1();
                    r.key = (libr_nr, sch_nr);
                    self.in_arg_coll_sch_func_typ(&mut s);
                    r.sch_props = self.in_formula_coll(&mut s);
                    // SchTypes.MoveCollection(CurSchFuncTyp)
                    r.sch_types = std::mem::take(&mut self.cur_sch_func_typ);
                    r.sch_state = if !r.sch_props.is_empty() {
                        SchemeState::Quotable
                    } else if libr_nr > 0 {
                        SchemeState::Canceled
                    } else {
                        SchemeState::MissingConstrs
                    };
                    insert_by_key(&mut self.ord_scheme, key_sch, r);
                } else {
                    loop {
                        s.next_tag();
                        if s.el_is(EL_SCHEME) {
                            break;
                        }
                    }
                }
                s.next_element_state();
            }
        }
    }

    /// StdBlockObj.InitPrepData: the environment of the checker stage.
    /// Propositions (propcoll) is created empty by the block objects of
    /// the preparator (not ported yet).
    pub fn std_init_prep_data(&mut self, env_file_name: &str, only_theorems: bool) {
        // InferConstDef.InitSorted(100,CompConstDef), InferConsts.Init(0)
        self.tabs.infer_const_def = Default::default();
        self.infer_consts = IntSet::default();
        self.load_env_constructors(env_file_name);
        self.eq_definientia.clear();
        self.ex_definientia.clear();
        self.load_equalities(env_file_name);
        self.load_expansions(env_file_name);
        self.properties_list.clear();
        self.load_properties_reg(env_file_name);
        self.identifications.clear();
        self.load_identify(env_file_name);
        self.reductions.clear();
        self.load_reductions(env_file_name);

        self.equals = Default::default();
        for i in 0..self.eq_definientia.len() {
            if let Some(fd) = equals_expansion(&self.eq_definientia[i]) {
                let mut set = NatSet::default();
                collect_func_in_trm(&self.tabs, &fd.expansion, &mut set);
                if !set.has_in_dom(fd.pattern.func().0) {
                    let d = &self.eq_definientia[i];
                    let (kind, nr) = (d.constr_kind, d.constr_nr);
                    self.equals.insert_at_lexem(kind, nr, std::rc::Rc::new(fd));
                }
            }
        }
        self.func_ids = Default::default();
        for i in 0..self.identifications.len() {
            let id = &self.identifications[i];
            if id.constr_kind == IK_TRM_FUNCTOR {
                let crate::identify::IdPattern::Trm(p) = &id.pattern[0] else {
                    panic!("a functor identification with a formula pattern")
                };
                let nr = self.tabs.adjusted_nr(ConstructorsKind::Functor, p.func().0);
                self.func_ids.insert_at_lexem(IK_TRM_FUNCTOR, nr, i);
            }
        }

        // The round up of the identifications' primaries: LocArgTyp
        // points to the primaries, so a later one sees the earlier ones
        // rounded up
        for i in 0..self.identifications.len() {
            for j in 0..self.identifications[i].primary_list.len() {
                let prims = self.identifications[i].primary_list.clone();
                self.set_loc_arg_typ(&prims);
                let clu = prims[j].lower.clone();
                let clu = self.round_up_with(clu, &prims[j]);
                std::rc::Rc::make_mut(&mut self.identifications[i]).primary_list[j].upper = clu;
                self.free_term_collection();
            }
        }

        self.collect_const_in_env_constructors();
        // Propositions := new(PropListPtr, Init(MaxLabNbr)): not ported yet
        // LocFuncDef.Init(MaxFuncVarNbr)
        self.loc_func_def.clear();
        self.loc_pred_count = 0;
        self.in_libraries(env_file_name, only_theorems);
    }
}

// ---------------------------------------------------------------------
// The handlers of StdBlockObj and StdItemObj

use crate::limits::{MAX_LAB_NBR, MAX_VAR_NBR};
use crate::mizprep::PrepHooks;
use crate::prephan::{DefCluster, Prep};
use crate::prepobj::{Block, BlockKind, Defined, Item, ItemKind};
use crate::propcoll::{free_items_from, PrepPropos, PropositionKind};
use std::collections::BTreeMap;
use std::rc::Rc;

/// gNonLocalConstNr: the new numbers of the inference constants that
/// FreeConstDef keeps
type NonLocalConstNr = BTreeMap<i32, i32>;

/// RenumNonLocalConst
fn renum_non_local_const(t: &mut Trm, f: &NonLocalConstNr) {
    if t.sort == IK_TRM_INF_CONST {
        if let Some(&n) = f.get(&t.var_nr()) {
            *t.var_nr_mut() = n;
        }
    }
}

impl Kernel {
    /// FreeConstDef: the inference constants from `infer_const_nbr` on
    /// that depend on the constants after `var_nbr` (FixedVar) or on
    /// such inference constants are disposed, the others are inserted
    /// again (sorted by their definitions before the renumbering) and
    /// renumbered; the result is gNonLocalConstNr. The fEqConst of all
    /// constants are renumbered, keeping the numbers below the new count
    /// that are not renumbered (also those of disposed constants).
    /// With `keep` the private functors and predicates of the ending block
    /// are replaced in the constants that stay.
    fn free_const_def(
        &mut self,
        var_nbr: i32,
        infer_const_nbr: i32,
        keep: Option<Privates>,
    ) -> NonLocalConstNr {
        let a = usize::try_from(infer_const_nbr).expect("FreeConstDef: nInferConstNbr is -1");
        let l = &mut self.tabs.infer_const_def;
        let mut old = l.items.split_off(a);
        if let Some(keep) = keep {
            for c in &mut old {
                c.def = copy_exp_trm_outside(&c.def, keep);
                c.typ = copy_exp_typ_outside(&c.typ, keep);
            }
        }
        l.index.retain(|&i| i < a);
        assert!(l.index.len() == a, "MizAssert 3287");
        let mut local = vec![false; old.len()];
        let mut i = 0;
        while i < old.len() {
            if local[i] {
                i += 1;
                continue;
            }
            // CheckForLocalConst
            let occ = std::cell::Cell::new(false);
            let mut check = |t: &mut Trm| match t.sort {
                IK_TRM_CONSTANT if t.var_nr() > var_nbr => occ.set(true),
                IK_TRM_INF_CONST => {
                    let n = t.var_nr() as usize;
                    if n >= a && n - a < local.len() && local[n - a] {
                        occ.set(true);
                    }
                }
                _ => {}
            };
            let mut def = old[i].def.clone();
            within_trm(&mut def, &mut check);
            if !occ.get() {
                let mut typ = old[i].typ.clone();
                within_typ(&mut typ, &mut check);
            }
            if occ.get() {
                local[i] = true;
                i = 0;
            } else {
                i += 1;
            }
        }
        let mut nr = NonLocalConstNr::new();
        for (j, c) in old.into_iter().enumerate() {
            if !local[j] {
                nr.insert((a + j) as i32, self.tabs.infer_const_def.items.len() as i32);
                self.tabs.infer_const_insert(c);
            }
        }
        for c in &mut self.tabs.infer_const_def.items[a..] {
            within_trm(&mut c.def, &mut |t| renum_non_local_const(t, &nr));
            within_typ(&mut c.typ, &mut |t| renum_non_local_const(t, &nr));
        }
        let count = self.tabs.infer_const_def.items.len() as i32;
        for c in &mut self.tabs.infer_const_def.items {
            if c.eq_const.items.iter().any(|x| nr.contains_key(x)) {
                let mut eq = NatSet::default();
                for &x in &c.eq_const.items {
                    if let Some(&n) = nr.get(&x) {
                        eq.insert_elem(n);
                    } else if x < count {
                        eq.insert_elem(x);
                    }
                }
                c.eq_const = eq;
            }
        }
        nr
    }

    /// RoundUpFurther: the types of the inference constants from
    /// `first` on whose arguments were rounded up (`rounded_up`; the
    /// constants rounded up here are not added) are rounded up again,
    /// and those of all numerals
    fn round_up_further(&mut self, first: usize, rounded_up: &NatSet) {
        for i in first..self.tabs.infer_const_def.items.len() {
            let def = self.tabs.infer_const_def.items[i].def.clone();
            match def.sort {
                IK_TRM_FUNCTOR | IK_TRM_SELECTOR | IK_TRM_AGGREG | IK_TRM_SCH_FUNC => {
                    let to_be_rounded =
                        def.func().1.iter().any(|a| {
                            a.sort == IK_TRM_INF_CONST && rounded_up.has_in_dom(a.var_nr())
                        });
                    if !to_be_rounded {
                        continue;
                    }
                    let typ = self.round_up_trm_type(&def);
                    self.tabs.infer_const_def.items[i].typ = typ;
                    self.round_up_const_type(i);
                }
                IK_TRM_NUMERAL => self.round_up_const_type(i),
                _ => {}
            }
        }
    }

    /// The upper cluster of the type of the inference constant `i`
    /// rounded up (CopyCluster, RoundUpWith, CollectConstInCluster)
    fn round_up_const_type(&mut self, i: usize) {
        let typ = self.tabs.infer_const_def.items[i].typ.clone();
        let clu = self.round_up_with(typ.upper.clone(), &typ);
        let clu = self.collect_const_in_cluster(&clu);
        self.tabs.infer_const_def.items[i].typ.upper = clu;
    }
}

impl<C: PrepHooks> Prep<'_, C> {
    /// gPrBlockPtr
    pub fn block(&self) -> &Block {
        self.blocks.last().expect("gPrBlockPtr is nil")
    }

    pub fn block_mut(&mut self) -> &mut Block {
        self.blocks.last_mut().expect("gPrBlockPtr is nil")
    }

    /// gPrBlockPtr^.GetPrevious
    fn parent_mut(&mut self) -> &mut Block {
        let n = self.blocks.len();
        assert!(n >= 2, "GetPrevious: nil dereference");
        &mut self.blocks[n - 2]
    }

    /// gPrBlockPtr^.nCurrItm
    pub fn item(&self) -> &Item {
        self.block().items.last().expect("nCurrItm is nil")
    }

    /// CreateItem (StdItemObj.Init, StartItem)
    pub fn create_item(&mut self, kind: ItemKind) {
        if self.ext.is_some() {
            return self.ext_create_item(kind);
        }
        self.k.mark_terms_in_tt_coll();
        assert!(
            !kind.is_top() || self.block().kind == BlockKind::Main,
            "MizAssert 7002"
        );
        self.block_mut().items.push(Item { kind, item_lab: 0 });
        match kind {
            ItemKind::SchemeTypes => self.k.cur_sch_func_typ.clear(),
            ItemKind::SchemePremises => {
                // SchProps.Insert(nil): the place of the thesis
                let i = self.scheme_index();
                self.k.ord_scheme[i].sch_props = vec![new_incor_frm()];
            }
            _ => {}
        }
    }

    /// FinishLastItem (FinishItem, StdItemObj.Done)
    pub fn finish_last_item(&mut self) {
        if self.ext.is_some() {
            return self.ext_finish_last_item();
        }
        match self.item().kind {
            ItemKind::ConstantDefinition => self.finish_fixed_variable(),
            ItemKind::PrivFuncDefinition => self.finish_priv_func_definition(),
            ItemKind::PrivPredDefinition => self.k.loc_pred_count += 1,
            ItemKind::SchemeTypes => self.finish_scheme_types(),
            ItemKind::Definiens => self.finish_definiens(),
            ItemKind::Identify => self.finish_identify(),
            ItemKind::Reduction => {
                if let Some(r) = self.last_reduction.take() {
                    self.k.reductions.push(r);
                }
            }
            ItemKind::ExistentialCluster => self.finish_existential_cluster(),
            ItemKind::ConditionalCluster => self.finish_conditional_cluster(),
            ItemKind::FunctorCluster => self.finish_functor_cluster(),
            _ => {}
        }
        self.block_mut().items.pop();
        self.k.remove_terms_from_tt_coll();
        self.chk.display_line(self.k);
    }

    /// CreateBlock (StdBlockObj.Init; StartBlock does nothing)
    pub fn create_block(&mut self, kind: BlockKind) {
        if self.ext.is_some() {
            return self.ext_create_block(kind);
        }
        self.k.mark_terms_in_tt_coll();
        let mut b = Block::new(kind);
        let infer_const_nbr = self.k.tabs.infer_const_def.items.len() as i32;
        let loc_func_nbr = self.k.loc_func_def.len() as i32;
        let loc_pred_nbr = self.k.loc_pred_count;
        let prop_nbr = self.k.propositions.count();
        let lab_nbr = self.k.propositions.labeled.len() as i32;
        let p = self.block_mut();
        b.var_nbr = p.var_nbr;
        p.infer_const_nbr = infer_const_nbr;
        p.loc_func_nbr = loc_func_nbr;
        p.loc_pred_nbr = loc_pred_nbr;
        p.prop_nbr = prop_nbr;
        p.lab_nbr = lab_nbr;
        self.blocks.push(b);
    }

    /// KillPBlock (FinishBlock, StdBlockObj.Done)
    pub fn kill_block(&mut self) {
        if self.ext.is_some() {
            return self.ext_kill_block();
        }
        assert!(self.blocks.len() >= 2, "MizAssert 2141");
        self.finish_block();
        let b = self.blocks.pop().unwrap();
        for _ in &b.items {
            self.k.remove_terms_from_tt_coll();
        }
        let p = self.block_mut();
        p.infer_const_nbr = -1;
        p.loc_func_nbr = -1;
        p.loc_pred_nbr = -1;
        p.prop_nbr = -1;
        p.lab_nbr = -1;
        self.k.remove_terms_from_tt_coll();
        self.chk.display_line(self.k);
    }

    /// StdBlockObj.FinishBlock
    fn finish_block(&mut self) {
        let n = self.blocks.len();
        let (pv, pi, pl, ppred, pp, plab) = {
            let p = &self.blocks[n - 2];
            (
                p.var_nbr,
                p.infer_const_nbr,
                p.loc_func_nbr,
                p.loc_pred_nbr,
                p.prop_nbr,
                p.lab_nbr,
            )
        };
        for k in pv + 1..=self.block().var_nbr {
            let v = &mut self.k.fixed_var[k as usize];
            v.typ = None;
            v.def = None;
        }
        self.k.propositions.free_props_and_labs(pp, plab);
        // PASCAL-ERROR 8 (PASCAL_ERRORS.md): the numbers of the defpreds and
        // deffuncs of this block are used again after it, so in what stays
        // they are replaced by their expansions
        // (for the thesis see `expand_ended_privates`)
        let keep = (self.block().kind == BlockKind::Diffuse
            || self.k.loc_func_def.len() as i32 > pl
            || self.k.loc_pred_count > ppred)
            .then_some(Privates {
                preds: ppred,
                funcs: pl,
            });
        self.k.loc_pred_count = ppred;
        free_items_from(&mut self.k.loc_func_def, pl);
        match self.block().kind {
            BlockKind::Main => {}
            BlockKind::Definition | BlockKind::Registration => {
                let nr = self.k.free_const_def(pv, pi, keep);
                let defined = self.block().defined.clone();
                for d in defined {
                    self.renum_defined(d, &nr);
                }
            }
            BlockKind::Notation | BlockKind::Case | BlockKind::Suppose | BlockKind::CaseList => {
                self.k.tabs.infer_const_def.free_items_from(pi);
            }
            BlockKind::Proof => {
                self.k.tabs.infer_const_def.free_items_from(pi);
                C::finish_quotable_block(self);
            }
            BlockKind::Diffuse => {
                let nr = self.k.free_const_def(pv, pi, keep);
                let th = self.block_mut().thesis.as_mut().expect("nThesis is nil");
                within_frm(th, &mut |t| renum_non_local_const(t, &nr));
                C::finish_quotable_block(self);
            }
            BlockKind::PublicScheme => self.finish_public_scheme(pi),
        }
    }

    /// The renumbering of FinishDefinition and FinishRegistration of an
    /// object of nDefined (WithinCluster, or the constructor's types)
    fn renum_defined(&mut self, d: Defined, nr: &NonLocalConstNr) {
        let p = &mut |t: &mut Trm| renum_non_local_const(t, nr);
        match d {
            Defined::RCluster(i) => {
                let c = &mut self.k.registered_cluster[i];
                within_attr_coll(c.consequent.upper.get_mut(), p);
                for t in &mut c.primaries {
                    within_typ(t, p);
                }
                within_typ(&mut c.cluster_type, p);
            }
            Defined::CCluster(i) => {
                let c = Rc::get_mut(&mut self.k.conditional_cluster.items[i])
                    .expect("ConditionalCluster item shared");
                within_attr_coll(c.consequent.upper.get_mut(), p);
                for t in &mut c.primaries {
                    within_typ(t, p);
                }
                within_typ(&mut c.cluster_type, p);
                within_attr_coll(&mut c.antecedent, p);
            }
            Defined::FCluster(i) => {
                let c = Rc::get_mut(&mut self.k.functor_cluster.items[i])
                    .expect("FunctorCluster item shared");
                within_attr_coll(c.consequent.upper.get_mut(), p);
                for t in &mut c.primaries {
                    within_typ(t, p);
                }
                within_trm(&mut c.cluster_term, p);
                if let Some(t) = &mut c.cluster_type {
                    within_typ(t, p);
                }
            }
            Defined::Constr(kind, i) => {
                let c = &mut self.k.tabs.constr[kind.index()][i];
                for t in &mut c.primaries {
                    within_typ(t, p);
                }
                if let Some(t) = &mut c.constr_typ {
                    within_typ(t, p);
                }
                if let Some(st) = &mut c.structure {
                    for t in &mut st.prefixes {
                        within_typ(t, p);
                    }
                }
            }
        }
    }

    /// StdBlockObj.FinishQuotableBlock: the block's thesis becomes a
    /// proposition (with the block's label)
    pub fn std_finish_quotable_block(&mut self) {
        let b = self.block_mut();
        if b.thesis_kind == PropositionKind::Unknown {
            assert!(b.kind == BlockKind::Diffuse, "MizAssert 7005");
            b.thesis_kind = PropositionKind::DiffuseResult;
        }
        let label = b.label;
        let prop = PrepPropos::new(
            label,
            cp_frm(b.thesis.as_ref().expect("nThesis is nil")),
            b.start_pos,
            b.thesis_kind,
        );
        if label != 0 {
            assert!(
                self.k.propositions.get_last_lab() + 1 == label,
                "MizAssert 2532"
            );
            self.k.propositions.insert_labeled(prop);
        } else {
            self.k.propositions.insert_unlabeled(prop);
        }
    }

    /// The index of Scheme(0, nSchLab) in Ord_Scheme
    fn scheme_index(&self) -> usize {
        crate::justhan::object_of(&self.k.ord_scheme, |s| s.key, 0, self.block().sch_lab)
            .expect("Scheme(0, nSchLab) is nil")
    }

    /// FinishPublicScheme: the inference constants in the scheme's types
    /// and propositions are expanded (with IncBounVarNbr)
    fn finish_public_scheme(&mut self, parent_infer_const_nbr: i32) {
        let i = self.scheme_index();
        let k = &mut *self.k;
        let tabs = &k.tabs;
        let sch = &mut k.ord_scheme[i];
        let mut bvn = k.bound_var_nbr;
        for t in &mut sch.sch_types {
            within_typ_inc(t, &mut bvn, &mut |x, n| expand_infer_consts(tabs, x, n));
        }
        for f in &mut sch.sch_props {
            within_frm_inc(f, &mut bvn, &mut |x, n| expand_infer_consts(tabs, x, n));
        }
        k.tabs
            .infer_const_def
            .free_items_from(parent_infer_const_nbr);
        k.cur_sch_func_typ.clear();
        let b = self.block();
        let state = if b.sch_lab == 0 {
            SchemeState::Unquotable
        } else if b.sch_err_occ {
            SchemeState::ErrorOccurred
        } else {
            SchemeState::Quotable
        };
        self.k.ord_scheme[i].sch_state = state;
    }

    /// ProcessSchemeLabel
    pub fn process_scheme_label(&mut self) {
        if self.ext.is_some() {
            return self.ext_process_scheme_label();
        }
        assert!(
            self.block().kind == BlockKind::PublicScheme,
            "MizAssert 7007"
        );
        let lab = self.cur_nr;
        self.block_mut().sch_lab = lab;
        let mut s = SchRef::init1();
        s.key = (0, lab);
        s.sch_state = SchemeState::BeingProved;
        insert_by_key(&mut self.k.ord_scheme, |x: &SchRef| x.key, s);
    }

    /// ProcessBlockPosition
    pub fn process_block_position(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let pos = self.k.cur_pos;
        self.block_mut().start_pos = pos;
    }

    /// ProcessBlockLabel: a proof takes its proposition from the list
    pub fn process_block_label(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let label = self.cur_nr;
        self.block_mut().label = label;
        let proof = self.block().kind == BlockKind::Proof;
        if proof {
            let prop = self.k.propositions.extract_current();
            let b = self.block_mut();
            b.thesis_kind = prop.kind;
            b.thesis = Some(prop.sentence);
            self.parent_mut().prop_nbr -= 1;
        }
        if label != 0 {
            if proof {
                self.parent_mut().lab_nbr -= 1;
            }
            self.k.propositions.skip_block_label();
            assert!(
                label == self.k.propositions.get_last_lab(),
                "MizAssert 2532"
            );
        }
    }

    /// FinishBlockThesis
    pub fn finish_block_thesis(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let f = self.last_formula.take().expect("nLastFormula is nil");
        let b = self.blocks.last_mut().unwrap();
        if let Some(th) = &b.thesis {
            assert!(
                b.kind == BlockKind::Proof && eq_frm(&self.k.tabs, th, &f),
                "MizAssert 7005"
            );
            self.last_formula = Some(f);
        } else {
            b.thesis = Some(f);
        }
    }

    /// PASCAL-ERROR 8 (PASCAL_ERRORS.md): the thesis of a `now`, read at its
    /// end, can have private functors and predicates of this block and of
    /// the blocks in it, which have ended. They are replaced by their
    /// expansions, before their numbers are used to find their types.
    pub fn expand_ended_privates(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let p = &self.blocks[self.blocks.len() - 2];
        let keep = Privates {
            preds: p.loc_pred_nbr,
            funcs: p.loc_func_nbr,
        };
        let f = self.last_formula.as_mut().expect("nLastFormula is nil");
        *f = copy_exp_frm_outside(f, keep);
    }

    /// ProcessProposition
    pub fn process_proposition(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let p = self
            .last_proposition
            .as_mut()
            .expect("nLastProposition is nil");
        self.k.collect_const_in_frm(&mut p.sentence);
    }

    /// ProcessFormula
    pub fn process_formula(&mut self) {
        if self.ext.is_some() {
            return;
        }
        self.k
            .collect_const_in_frm(self.last_formula.as_mut().unwrap());
    }

    /// ProcessTerm
    pub fn process_term(&mut self) {
        if self.ext.is_some() {
            return;
        }
        self.k
            .collect_const_in_trm(self.last_term.as_mut().unwrap());
    }

    /// ProcessType
    pub fn process_type(&mut self) {
        if self.ext.is_some() {
            return;
        }
        self.k
            .collect_const_in_typ(self.last_type.as_mut().unwrap());
    }

    /// ProcessTypeList
    pub fn process_type_list(&mut self) {
        if self.ext.is_some() {
            return;
        }
        self.k
            .collect_const_in_typ_list(self.last_type_list.as_mut().unwrap());
    }

    /// ProcessIterSteps
    pub fn process_iter_steps(&mut self) {
        if self.ext.is_some() {
            return;
        }
        for s in self.last_iter_steps.as_mut().unwrap() {
            self.k.collect_const_in_trm(&mut s.equated_trm);
        }
    }

    /// ProcessProperty
    pub fn process_property(&mut self) {
        if self.ext.is_some() {
            return;
        }
        if let Some(p) = &mut self.last_property {
            self.k.collect_const_in_typ(&mut p.object);
        }
    }

    /// ProcessRCluster, ProcessCCluster, ProcessFCluster (the cluster is
    /// put into nDefined when its Finish handler puts it into its list)
    pub fn process_cluster(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let upper = match &self.last_def_cluster {
            None => return,
            Some(DefCluster::R(c)) => &c.consequent.upper,
            Some(DefCluster::C(c)) => &c.consequent.upper,
            Some(DefCluster::F(c)) => &c.consequent.upper,
        };
        let old = upper.borrow().clone();
        let new = self.k.collect_const_in_cluster(&old);
        match &self.last_def_cluster {
            Some(DefCluster::R(c)) => c.consequent.upper.replace(new),
            Some(DefCluster::C(c)) => c.consequent.upper.replace(new),
            Some(DefCluster::F(c)) => c.consequent.upper.replace(new),
            None => unreachable!(),
        };
    }

    /// ProcessConstructor (the constructor is in Constr already)
    pub fn process_constructor(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let (kind, i) = self.last_constructor.expect("nLastConstructor is nil");
        self.block_mut().defined.push(Defined::Constr(kind, i));
        let c = &self.k.tabs.constr[kind.index()][i];
        match kind {
            ConstructorsKind::Functor
            | ConstructorsKind::Mode
            | ConstructorsKind::Selector
            | ConstructorsKind::Aggregate => {
                let mut t = c.typ().clone();
                self.k.collect_const_in_typ(&mut t);
                self.k.tabs.constr[kind.index()][i].constr_typ = Some(t);
            }
            ConstructorsKind::StructMode => {
                let mut l = c
                    .structure
                    .as_ref()
                    .expect("not a structure")
                    .prefixes
                    .clone();
                self.k.collect_const_in_typ_list(&mut l);
                self.k.tabs.constr[kind.index()][i]
                    .structure
                    .as_mut()
                    .unwrap()
                    .prefixes = l;
            }
            _ => {}
        }
    }

    /// StdItemObj.ProcessLabel
    pub fn process_label(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let lab = self.cur_nr;
        self.block_mut()
            .items
            .last_mut()
            .expect("nCurrItm is nil")
            .item_lab = lab;
        if lab != 0 {
            assert!(lab as usize <= MAX_LAB_NBR, "MizAssert 2529");
            assert!(
                self.k.propositions.get_last_lab() + 1 == lab,
                "MizAssert 2530"
            );
        }
    }

    /// FinishQuotableProposition
    pub fn finish_quotable_proposition(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let p = self
            .last_proposition
            .take()
            .expect("nLastProposition is nil");
        let lab = self.item().item_lab;
        assert!(lab == p.lab_nr, "MizAssert 7005");
        if lab != 0 {
            self.k.propositions.insert_labeled(p);
        } else {
            self.k.propositions.insert_unlabeled(p);
        }
    }

    /// FinishUnquotableProposition
    pub fn finish_unquotable_proposition(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let p = self
            .last_proposition
            .take()
            .expect("nLastProposition is nil");
        self.k.propositions.insert_unlabeled(p);
    }

    /// InsertConstantType
    fn insert_constant_type(&mut self, typ: Typ) {
        let b = self.block_mut();
        b.var_nbr += 1;
        let n = b.var_nbr;
        assert!(n as usize <= MAX_VAR_NBR, "MizAssert 2535");
        let v = &mut self.k.fixed_var[n as usize];
        v.typ = Some(typ);
        v.def = None;
    }

    /// FinishFixedVariable (also FinishConstantDefinition)
    pub fn finish_fixed_variable(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let t = self.last_type.take().expect("nLastType is nil");
        self.insert_constant_type(t);
    }

    /// StartReconsideredTerm, StartExemplifyingTerm
    pub fn start_reconsidered_term(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let t = self.last_type.as_ref().expect("nLastType is nil").clone();
        self.insert_constant_type(t);
    }

    pub fn start_exemplifying_term(&mut self) {
        self.start_reconsidered_term();
    }

    /// FinishReconsideredTerm, FinishExemplifyingTerm (ProcessConstantDef)
    pub fn finish_reconsidered_term(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let n = self.block().var_nbr as usize;
        self.k.fixed_var[n].def = self.last_term.take();
    }

    pub fn finish_exemplifying_term(&mut self) {
        self.finish_reconsidered_term();
    }

    /// FinishPrivFuncDefinition
    fn finish_priv_func_definition(&mut self) {
        let f = FuncDef {
            id: 0,
            primaries: self.last_type_list.take().expect("nLastTypeList is nil"),
            func_def: self.last_term.take().expect("nLastTerm is nil"),
            func_typ: self.last_type.take().expect("nLastType is nil"),
        };
        self.k.loc_func_def.push(f);
    }

    /// StartIterEquality
    pub fn start_iter_equality(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let t = self.last_term.take();
        self.block_mut().left_side = t;
    }

    /// FinishSchFuncSegment
    pub fn finish_sch_func_segment(&mut self) {
        let t = self.last_type.take().expect("nLastType is nil");
        self.k.cur_sch_func_typ.push(t);
    }

    /// FinishSchemeTypes (`move`: SchTypes shares the items of
    /// CurSchFuncTyp, which nothing changes before the block ends)
    fn finish_scheme_types(&mut self) {
        let i = self.scheme_index();
        self.k.ord_scheme[i].sch_types = self.k.cur_sch_func_typ.clone();
    }

    /// FinishSchemePremise
    pub fn finish_scheme_premise(&mut self) {
        if self.ext.is_some() {
            return self.ext_finish_scheme_premise();
        }
        let f = self.k.propositions.get_curr_prop().sentence.clone();
        if f.sort == IK_ERROR {
            self.block_mut().sch_err_occ = true;
        }
        let i = self.scheme_index();
        self.k.ord_scheme[i].sch_props.push(cp_frm(&f));
    }

    /// FinishSchemeThesis
    pub fn finish_scheme_thesis(&mut self) {
        if self.ext.is_some() {
            return self.ext_finish_scheme_thesis();
        }
        let f = self.k.propositions.get_curr_prop().sentence.clone();
        if f.sort == IK_ERROR {
            self.block_mut().sch_err_occ = true;
        }
        let i = self.scheme_index();
        let props = &mut self.k.ord_scheme[i].sch_props;
        assert!(!props.is_empty(), "SchProps.AtPut: index out of range");
        props[0] = cp_frm(&f);
    }

    /// FinishDefiniens
    fn finish_definiens(&mut self) {
        let d = self.last_definiens.take().expect("nLastDefiniens is nil");
        self.k.eq_definientia.push(d.clone());
        self.k.ex_definientia.push(d.clone());
        let Some(e) = equals_expansion(&d) else {
            return;
        };
        // (the pattern is incorrect after an error in the definition; Pascal
        // reads a number from it nevertheless)
        if e.expansion.sort == IK_ERROR || e.pattern.sort == IK_ERROR {
            return;
        }
        let mut set = NatSet::default();
        collect_func_in_trm(&self.k.tabs, &e.expansion, &mut set);
        if set.has_in_dom(e.pattern.func().0) {
            return;
        }
        for i in 0..self.k.tabs.infer_const_def.items.len() {
            let def = &self.k.tabs.infer_const_def.items[i].def;
            if def.sort != IK_TRM_FUNCTOR {
                continue;
            }
            let (func, args) = self.k.tabs.adjust_trm(def);
            if d.constr_nr != func {
                continue;
            }
            let args = args.to_vec();
            if let Some(mut t) = self.k.expand_trm_if_equal(&e, &args) {
                let bvn = self.k.bound_var_nbr;
                self.k.bound_var_nbr = 0;
                self.k.collect_const_in_trm(&mut t);
                self.k.bound_var_nbr = bvn;
                assert!(t.sort == IK_TRM_INF_CONST, "MizAssert 4369");
                self.k.tabs.infer_const_def.items[i]
                    .eq_const
                    .insert_elem(t.var_nr());
            }
        }
        self.k
            .equals
            .insert_at_lexem(d.constr_kind, d.constr_nr, Rc::new(e));
    }

    /// FinishIdentify
    fn finish_identify(&mut self) {
        let Some(id) = self.last_identify.take() else {
            return;
        };
        let id = Rc::new(id);
        self.k.identifications.push(Rc::clone(&id));
        if id.constr_kind != IK_TRM_FUNCTOR {
            return;
        }
        let crate::identify::IdPattern::Trm(p0) = &id.pattern[0] else {
            panic!("a functor identification with a formula pattern")
        };
        for i in 0..self.k.tabs.infer_const_def.items.len() {
            if self.k.tabs.infer_const_def.items[i].def.sort != IK_TRM_FUNCTOR {
                continue;
            }
            reset_subst(&mut self.k.subst);
            let def = self.k.tabs.infer_const_def.items[i].def.clone();
            if es_trm(&self.k.tabs, &mut self.k.subst, p0, &def)
                && self.k.check_loci_types(&id.primary_list)
            {
                let mut widening = true;
                for &(x, y) in &id.eq_args {
                    assert!(self.k.subst[y as usize].is_none(), "MizAssert 3931");
                    let wider = id.primary_list[(x - 1) as usize].clone();
                    if !self.k.tabs.is_wider_than(
                        &id.primary_list[(y - 1) as usize],
                        wider,
                        self.k.bound_var_nbr,
                    ) {
                        widening = false;
                        break;
                    }
                    let sx = self.k.subst[x as usize]
                        .clone()
                        .expect("FinishIdentify: nil dereference");
                    self.k.subst[y as usize] = Some(Rc::new(copy_term(
                        &sx,
                        &mut CopyCtx::plain(self.k.bound_var_nbr),
                    )));
                }
                if widening {
                    let crate::identify::IdPattern::Trm(p1) = &id.pattern[1] else {
                        panic!("a functor identification with a formula pattern")
                    };
                    let mut t = self.k.inst_subst_trm(p1);
                    let bvn = self.k.bound_var_nbr;
                    self.k.bound_var_nbr = 0;
                    self.k.collect_const_in_trm(&mut t);
                    self.k.bound_var_nbr = bvn;
                    assert!(t.sort == IK_TRM_INF_CONST, "MizAssert 4369");
                    self.k.tabs.infer_const_def.items[i]
                        .eq_const
                        .insert_elem(t.var_nr());
                }
            }
            reset_subst(&mut self.k.subst);
        }
        let nr = self
            .k
            .tabs
            .adjusted_nr(ConstructorsKind::Functor, p0.func().0);
        let idx = self.k.identifications.len() - 1;
        self.k.func_ids.insert_at_lexem(id.constr_kind, nr, idx);
    }

    /// FinishExistentialCluster
    fn finish_existential_cluster(&mut self) {
        let Some(DefCluster::R(c)) = self.last_def_cluster.take() else {
            return;
        };
        self.k.registered_cluster.push(c);
        let i = self.k.registered_cluster.len() - 1;
        self.block_mut().defined.push(Defined::RCluster(i));
    }

    /// FinishConditionalCluster: the types of the inference constants
    /// are rounded up with the new cluster
    fn finish_conditional_cluster(&mut self) {
        let Some(DefCluster::C(c)) = self.last_def_cluster.take() else {
            return;
        };
        let k = &mut *self.k;
        k.conditional_cluster.insert(&k.tabs, c);
        let ci = k.conditional_cluster.items.len() - 1;
        self.blocks
            .last_mut()
            .unwrap()
            .defined
            .push(Defined::CCluster(ci));
        let cl = Rc::clone(&k.conditional_cluster.items[ci]);
        let mut first = None;
        let mut rounded_up = NatSet::default();
        for i in 0..k.tabs.infer_const_def.items.len() {
            let typ = k.tabs.infer_const_def.items[i].typ.clone();
            if !k.tabs.typ_reachable(&cl.cluster_type, &typ) {
                continue;
            }
            reset_subst(&mut k.subst);
            if cl
                .antecedent
                .is_subset_of_es(&k.tabs, &mut k.subst, &typ.upper, true)
                && !cl
                    .consequent
                    .upper
                    .borrow()
                    .is_subset_of(&typ.upper, |a, b| attr_equals(&k.tabs, a, b))
            {
                if let Some(l_typ) = k
                    .tabs
                    .widening_of_ref(&cl.cluster_type, &typ, k.bound_var_nbr)
                {
                    if comp_es_typ(&k.tabs, &mut k.subst, &cl.cluster_type, &l_typ, false)
                        && cl.cluster_type.lower.is_subset_of_es(
                            &k.tabs,
                            &mut k.subst,
                            &l_typ.upper,
                            true,
                        )
                        && k.check_loci_types(&cl.primaries)
                    {
                        let mut clu = typ.upper.clone();
                        let snap = k.subst.clone();
                        let inst = inst_of_subst(&snap);
                        let mut ctx = CopyCtx::inst(&inst, k.bound_var_nbr);
                        clu.enlarge_by(&k.tabs, &cl.consequent.upper.borrow(), &mut ctx);
                        if !clu.consistent {
                            k.err_imm(5);
                        }
                        let clu = k.round_up_with(clu, &typ);
                        let clu = k.collect_const_in_cluster(&clu);
                        k.tabs.infer_const_def.items[i].typ.upper = clu;
                        first.get_or_insert(i);
                        rounded_up.insert_elem(i as i32);
                    }
                }
            }
            reset_subst(&mut k.subst);
        }
        if let Some(first) = first {
            k.round_up_further(first, &rounded_up);
        }
        let mut t = k.non_zero_typ.take().expect("NonZeroTyp is nil");
        k.typ_round_up(&mut t);
        k.non_zero_typ = Some(t);
    }

    /// FinishFunctorCluster
    fn finish_functor_cluster(&mut self) {
        let Some(DefCluster::F(c)) = self.last_def_cluster.take() else {
            return;
        };
        let k = &mut *self.k;
        k.functor_cluster.insert(&k.tabs, c);
        let ci = k.functor_cluster.items.len() - 1;
        self.blocks
            .last_mut()
            .unwrap()
            .defined
            .push(Defined::FCluster(ci));
        let fc = Rc::clone(&k.functor_cluster.items[ci]);
        let mut first = None;
        let mut rounded_up = NatSet::default();
        for i in 0..k.tabs.infer_const_def.items.len() {
            let def = k.tabs.infer_const_def.items[i].def.clone();
            if k.tabs.cmp_func_trm(&fc.cluster_term, &def) != 0 {
                continue;
            }
            let typ = k.tabs.infer_const_def.items[i].typ.clone();
            let clu = std::cell::RefCell::new(typ.upper.clone());
            k.round_up_with_fcluster(&fc, &def, &typ, &clu);
            let clu = clu.into_inner();
            if !clu.consistent {
                k.err_imm(5);
            }
            let clu = k.round_up_with(clu, &typ);
            let clu = k.collect_const_in_cluster(&clu);
            k.tabs.infer_const_def.items[i].typ.upper = clu;
            first.get_or_insert(i);
            rounded_up.insert_elem(i as i32);
        }
        if let Some(first) = first {
            k.round_up_further(first, &rounded_up);
        }
    }
}

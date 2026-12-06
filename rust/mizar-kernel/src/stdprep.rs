//! Port of the part of kernel/stdprep.pas that sets up the environment of
//! the checker stage: StdBlockObj.InitPrepData with InLibraries (the
//! library theorems of .eth and schemes of .esh), CollectFuncInTrm and
//! CollectConstInEnvConstructors. The block and item objects (the rest of
//! the preparator) are not ported yet.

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
                        let st = self.tabs.constr[c.index()][i].structure.as_ref().expect("not a structure");
                        let mut l = st.prefixes.clone();
                        self.collect_const_in_typ_list(&mut l);
                        self.tabs.constr[c.index()][i].structure.as_mut().unwrap().prefixes = l;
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
        self.ord_theorem = vec![SntRef { key: (0, 0), snt: None }];
        self.def_theorem = vec![SntRef { key: (0, 0), snt: None }];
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
                let kind = *s.get_attr(AT_KIND).first().expect("GetAttr(atKind)[1] of an empty string");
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
        self.in_libraries(env_file_name, only_theorems);
    }
}

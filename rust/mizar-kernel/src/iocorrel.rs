// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the parts of kernel/iocorrel.pas that load the environment
//! (InEnvFileObj, i.e. the InVRFFileObj readers with the InMMLFileObj
//! and InEnvFileObj overrides; Load_EnvConstructors, LoadDefinitions,
//! LoadPropertiesReg) and of the writer OutVRFFileObj (Transf is the
//! identity there) for what the environment contains, with the
//! OutMMLFileObj overrides and InMMLFileObj.In_Vocs that the exporter uses.

use crate::builtin::{
    init_reverse_requirements, REQUIREMENT_COUNT, RQ_ELEMENT, RQ_OMEGA, RQ_POSITIVE, RQ_SET_MODE,
    RQ_ZERO,
};
use crate::correl::*;
use crate::enums::{
    constructor_kind, constructor_repr, prop_bit, ConstructorsKind, ALL_PROPERTY_KINDS,
};
use crate::identify::{
    Def, DefPart, Definiens, IdPattern, Identify, PartDef, PropertyReg, Reduction,
};
use crate::inout::{assert_end, xml_assert, MizInStream, MizXInStream, MizXOutStream};
use crate::justhan::{Inference, IterStep, Reference};
use crate::lexicon::*;
use crate::xmldict::*;
use crate::Kernel;
use mizar_parser::Position;
use std::cell::RefCell;

/// XVarEl2Kind
fn x_var_el_2_kind(el: &[u8]) -> u8 {
    match el {
        EL_LOCUS_VAR => IK_TRM_LOCUS,
        EL_VAR => IK_TRM_BOUND,
        EL_CONST => IK_TRM_CONSTANT,
        EL_INF_CONST => IK_TRM_INF_CONST,
        EL_FREE_VAR => IK_TRM_FREE_VAR,
        EL_LAMBDA_VAR => IK_TRM_LAMBDA_VAR,
        EL_NUM => IK_TRM_NUMERAL,
        _ => unreachable!(),
    }
}

/// XVarTrm2El (other sorts give an undefined result in Pascal)
fn x_var_trm_2_el(sort: u8) -> &'static [u8] {
    match sort {
        IK_TRM_LOCUS => EL_LOCUS_VAR,
        IK_TRM_BOUND => EL_VAR,
        IK_TRM_CONSTANT => EL_CONST,
        IK_TRM_INF_CONST => EL_INF_CONST,
        IK_TRM_FREE_VAR => EL_FREE_VAR,
        IK_TRM_LAMBDA_VAR => EL_LAMBDA_VAR,
        IK_TRM_NUMERAL => EL_NUM,
        s => panic!("XVarTrm2El of sort {s}"),
    }
}

/// UnexpectedElem
pub(crate) fn unexpected_elem(el: &[u8], err: i32) -> ! {
    panic!(
        "RunTimeError {}: UnexpectedElem {}",
        err,
        String::from_utf8_lossy(el)
    )
}

/// FileExam: a missing file is a fatal error
fn file_exam(name: &str) -> Vec<u8> {
    std::fs::read(name).unwrap_or_else(|e| panic!("Can't open {name}: {e}"))
}

// ---------------------------------------------------------------------
// Readers

impl Kernel {
    /// In_TermList: ends at the end tag or at a non-term element
    fn in_term_list(&mut self, s: &mut MizXInStream) -> TrmList {
        let mut l = Vec::new();
        while !s.at_end() && is_term_el(s.el()) {
            l.push(self.in_term(s));
        }
        l
    }

    /// In_Attr
    fn in_attr(&mut self, s: &mut MizXInStream) -> Attr {
        xml_assert(s.el_is(EL_ADJECTIVE));
        let mut neg = 1;
        let nr = s.get_int_attr(AT_NR);
        if s.get_opt_attr(AT_VALUE).is_some() {
            neg = (s.get_attr(AT_VALUE) == b"true") as u8;
        }
        s.next_element_state();
        let args = self.in_term_list(s);
        assert_end(s);
        s.next_element_state();
        Attr {
            nr,
            neg,
            args,
            patt_nr: 0,
        }
    }

    /// In_AttrColl (InVRFFileObj's, which InEnvFileObj uses: a sorted
    /// insertion)
    fn in_attr_coll(&mut self, s: &mut MizXInStream) -> AttrCollection {
        xml_assert(s.el_is(EL_CLUSTER));
        let mut c = AttrCollection::new();
        s.next_element_state();
        while !s.at_end() {
            let a = self.in_attr(s);
            if s.mml {
                // InMMLFileObj.In_AttrColl: AtInsert(Count)
                c.items.push(a);
            } else {
                c.insert(&self.tabs, a);
            }
        }
        s.next_element_state();
        c
    }

    /// InEnvFileObj.In_Type: the upper cluster is a copy of the lower one,
    /// after the clusters are loaded (AfterClusters) enlarged by the
    /// mother mode's upper cluster and rounded up (with the type whose
    /// upper cluster is still the lower one).
    pub fn in_type(&mut self, s: &mut MizXInStream) -> Typ {
        if s.vrf {
            return self.in_vrf_type(s);
        }
        xml_assert(s.el_is(EL_TYP));
        let (mut kind, mut nr) = (0u8, 0i32);
        s.get_lexem_attrs(AT_KIND, AT_NR, &mut kind, &mut nr);
        if kind == b'L' {
            kind = IK_TYP_STRUCT;
        }
        assert!(
            kind == IK_TYP_MODE || kind == IK_TYP_STRUCT,
            "MizAssert 2036"
        );
        s.next_element_state();
        let clu = self.in_attr_coll(s);
        let args = self.in_term_list(s);
        let mut typ = new_typ(kind, clu.clone(), clu, nr, args);
        assert_end(s);
        s.next_element_state();
        let mut clu2 = typ.lower.clone();
        if self.after_clusters {
            if kind == IK_TYP_MODE {
                let r = self.tabs.at(ConstructorsKind::Mode, nr).typ();
                let cl = inst_cluster(&r.upper, &typ.args, self.bound_var_nbr);
                clu2.enlarge_by(&self.tabs, &cl, &mut CopyCtx::plain(self.bound_var_nbr));
            }
            clu2 = self.round_up_with(clu2, &typ);
        }
        typ.upper = clu2;
        typ
    }

    /// InVRFFileObj.In_Type: both clusters are read; 'errortyp' is an
    /// incorrect type with empty clusters
    fn in_vrf_type(&mut self, s: &mut MizXInStream) -> Typ {
        xml_assert(s.el_is(EL_TYP));
        let (mut kind, mut nr) = (0u8, 0i32);
        s.get_lexem_attrs(AT_KIND, AT_NR, &mut kind, &mut nr);
        if kind == b'L' {
            kind = IK_TYP_STRUCT;
        }
        s.next_element_state();
        let typ = match kind {
            IK_TYP_MODE | IK_TYP_STRUCT => {
                let lower = self.in_attr_coll(s);
                let upper = self.in_attr_coll(s);
                let args = self.in_term_list(s);
                new_typ(kind, lower, upper, nr, args)
            }
            b'e' => new_typ(
                IK_ERROR,
                AttrCollection::new(),
                AttrCollection::new(),
                nr,
                Vec::new(),
            ),
            _ => panic!("RunTimeError 2036"),
        };
        assert_end(s);
        s.next_element_state();
        typ
    }

    /// In_QualFormula
    fn in_qual_formula(&mut self, s: &mut MizXInStream) -> Frm {
        s.next_element_state();
        let t = self.in_term(s);
        let typ = self.in_type(s);
        new_qual_frm(t, typ)
    }

    /// BoundVar[BoundVarNbr] := aTyp
    fn set_bound_var(&mut self, typ: &Typ) {
        let n = self.bound_var_nbr;
        let slot = usize::try_from(n)
            .ok()
            .and_then(|i| self.bound_var.get_mut(i))
            .unwrap_or_else(|| panic!("BoundVar index {n} out of range"));
        *slot = Some(typ.clone());
    }

    /// In_UnivFormula
    fn in_univ_formula(&mut self, s: &mut MizXInStream) -> Frm {
        s.next_element_state();
        self.bound_var_nbr += 1;
        let typ = self.in_type(s);
        self.set_bound_var(&typ);
        let scope = self.in_formula(s);
        let f = new_univ(typ, scope);
        self.bound_var_nbr -= 1;
        f
    }

    /// In_FlexFormula
    fn in_flex_formula(&mut self, s: &mut MizXInStream) -> Frm {
        s.next_element_state();
        let lo = self.in_formula(s);
        let ro = self.in_formula(s);
        let mut lt = self.in_term(s);
        let mut rt = self.in_term(s);
        let mut d = self.in_formula(s);
        if self.correct_flex_limits {
            crate::ellipses::correct_limits(&self.tabs, (&lo, &ro), (&mut lt, &mut rt), &mut d);
        }
        new_flex_frm(lo, ro, d, lt, rt)
    }

    /// InMMLFileObj.In_ConjFormula: the conjuncts as they are (no
    /// flattening, no simplification of 0 or 1 conjuncts)
    fn in_conj_formula(&mut self, s: &mut MizXInStream) -> Frm {
        if s.vrf {
            return self.in_vrf_conj_formula(s);
        }
        s.next_element_state();
        let mut l = Vec::new();
        while !s.at_end() && is_frm_el(s.el()) {
            l.push(self.in_formula(s));
        }
        let f = new_conj_frm_obj(l);
        assert_end(s);
        f
    }

    /// InVRFFileObj.In_ConjFormula: verum conjuncts are dropped, the
    /// conjuncts of conjunctions appended (NewConjFrm)
    fn in_vrf_conj_formula(&mut self, s: &mut MizXInStream) -> Frm {
        s.next_element_state();
        let mut l = Vec::new();
        while !s.at_end() {
            let f = self.in_formula(s);
            match f.sort {
                IK_FRM_VERUM => {}
                IK_FRM_CONJ => match f.kind {
                    FrmKind::Conj { conjuncts } => l.extend(conjuncts),
                    _ => unreachable!(),
                },
                _ => l.push(f),
            }
        }
        new_conj_frm(l)
    }

    /// In_NegFormula
    fn in_neg_formula(&mut self, s: &mut MizXInStream) -> Frm {
        s.next_element_state();
        let f = self.in_formula(s);
        new_neg_dis(f)
    }

    /// In_PredFormula
    fn in_pred_formula(&mut self, s: &mut MizXInStream) -> Frm {
        let (mut kind, mut nr) = (0u8, 0i32);
        s.get_lexem_attrs(AT_KIND, AT_NR, &mut kind, &mut nr);
        s.next_element_state();
        let args = self.in_term_list(s);
        new_pred_frm(kind, nr, args, 0)
    }

    /// In_LocPredFormula
    fn in_loc_pred_formula(&mut self, s: &mut MizXInStream) -> Frm {
        let nr = s.get_int_attr(AT_NR);
        s.next_element_state();
        let args = self.in_term_list(s);
        let f = self.in_formula(s);
        new_loc_pred_frm(nr, args, f)
    }

    /// In_UniqFormula
    fn in_uniq_formula(&mut self, s: &mut MizXInStream) -> Frm {
        let f = if s.el_is(EL_VERUM) {
            new_verum()
        } else {
            new_incor_frm()
        };
        s.accept_end_state();
        f
    }

    /// In_Formula
    pub fn in_formula(&mut self, s: &mut MizXInStream) -> Frm {
        let f = match s.el() {
            EL_NOT => self.in_neg_formula(s),
            EL_AND => self.in_conj_formula(s),
            EL_FOR => self.in_univ_formula(s),
            EL_PRED => self.in_pred_formula(s),
            EL_PRIV_PRED => self.in_loc_pred_formula(s),
            EL_IS => self.in_qual_formula(s),
            EL_FLEX => self.in_flex_formula(s),
            EL_VERUM | EL_ERROR_FRM => self.in_uniq_formula(s),
            el => unexpected_elem(el, 2037),
        };
        s.next_element_state();
        f
    }

    /// In_VarTerm
    fn in_var_term(&mut self, s: &mut MizXInStream) -> Trm {
        let t = new_var_trm(x_var_el_2_kind(s.el()), s.get_int_attr(AT_NR));
        s.accept_end_state();
        t
    }

    /// In_FuncTerm
    fn in_func_term(&mut self, s: &mut MizXInStream) -> Trm {
        let (mut kind, mut nr) = (0u8, 0i32);
        s.get_lexem_attrs(AT_KIND, AT_NR, &mut kind, &mut nr);
        s.next_element_state();
        let args = self.in_term_list(s);
        let t = new_loc_func_trm(kind, nr, args);
        assert_end(s);
        t
    }

    /// In_PrivFuncTerm
    fn in_priv_func_term(&mut self, s: &mut MizXInStream) -> Trm {
        let nr = s.get_int_attr(AT_NR);
        s.next_element_state();
        let exp = self.in_term(s);
        let args = self.in_term_list(s);
        let t = new_priv_func_trm(nr, args, exp);
        assert_end(s);
        t
    }

    /// In_FraenkelTerm
    fn in_fraenkel_term(&mut self, s: &mut MizXInStream) -> Trm {
        let bvn = self.bound_var_nbr;
        s.next_element_state();
        let mut args = Vec::new();
        while !s.at_end() && s.el_is(EL_TYP) {
            self.bound_var_nbr += 1;
            let typ = self.in_type(s);
            self.set_bound_var(&typ);
            args.push(typ);
        }
        let scope = self.in_term(s);
        let compr = self.in_formula(s);
        let t = new_fraenkel_trm(scope, compr, args);
        self.bound_var_nbr = bvn;
        assert_end(s);
        t
    }

    /// In_ChoiceTerm
    fn in_choice_term(&mut self, s: &mut MizXInStream) -> Trm {
        s.next_element_state();
        let t = new_choice_trm(self.in_type(s));
        assert_end(s);
        t
    }

    /// In_UniqTerm
    fn in_uniq_term(&mut self, s: &mut MizXInStream) -> Trm {
        let t = if s.el_is(EL_IT) {
            new_it_trm()
        } else {
            new_incor_trm()
        };
        s.accept_end_state();
        t
    }

    /// In_Term
    pub fn in_term(&mut self, s: &mut MizXInStream) -> Trm {
        let t = match s.el() {
            EL_LOCUS_VAR | EL_VAR | EL_CONST | EL_INF_CONST | EL_FREE_VAR | EL_LAMBDA_VAR
            | EL_NUM => self.in_var_term(s),
            EL_FUNC => self.in_func_term(s),
            EL_PRIV_FUNC => self.in_priv_func_term(s),
            EL_FRAENKEL => self.in_fraenkel_term(s),
            EL_CHOICE => self.in_choice_term(s),
            EL_IT | EL_ERROR_TRM => self.in_uniq_term(s),
            el => unexpected_elem(el, 2038),
        };
        s.next_element_state();
        t
    }

    /// In_TypeColl / In_TypeList: ends at the end tag or at a non-type
    fn in_type_list(&mut self, s: &mut MizXInStream) -> Vec<Typ> {
        let mut l = Vec::new();
        while !s.at_end() && s.el_is(EL_TYP) {
            l.push(self.in_type(s));
        }
        l
    }

    /// In_ArgColl / In_ArgList
    pub fn in_arg_types(&mut self, s: &mut MizXInStream) -> Vec<Typ> {
        xml_assert(s.el_is(EL_ARG_TYPES));
        s.next_element_state();
        let l = self.in_type_list(s);
        assert_end(s);
        s.next_element_state();
        l
    }

    /// In_Constructor1
    fn in_constructor1(&mut self, s: &mut MizXInStream) -> Constr {
        xml_assert(s.el_is(EL_CONSTRUCTOR));
        let kind = constructor_kind(
            *s.get_attr(AT_KIND)
                .first()
                .expect("GetAttr(atKind)[1] of an empty string"),
        );
        let nr = s.get_int_attr(AT_NR);
        let aid = s.get_attr(AT_AID);
        let mut c = Constr::new(kind, nr, aid);
        s.get_opt_int_attr(AT_REDEF_NR, &mut c.which_constr_nr);
        let mut superfluous = 0;
        if s.get_opt_int_attr(AT_SUPERFLUOUS, &mut superfluous) {
            c.superfluous = superfluous as u8;
        }
        // uninitialized in Pascal when absent (then unused)
        let mut struct_mode_aggr_nr = 0;
        s.get_opt_int_attr(AT_STRUCT_MODE_AGGR_NR, &mut struct_mode_aggr_nr);
        let mut aggreg_base = 0;
        s.get_opt_int_attr(AT_AGGREG_BASE, &mut aggreg_base);
        s.next_element_state();
        if s.el_is(EL_PROPERTIES) {
            c.first_arg = s.get_int_attr(AT_PROPERTY_ARG1);
            c.second_arg = s.get_int_attr(AT_PROPERTY_ARG2);
            s.next_element_state();
            while !s.at_end() {
                c.properties |= prop_bit(xml_elem_2_prop(s.el()));
                s.accept_end_state();
                s.next_element_state();
            }
            s.next_element_state();
        }
        c.primaries = self.in_arg_types(s);
        if kind.is_typed() {
            c.constr_typ = Some(self.in_type(s));
        }
        if kind == ConstructorsKind::StructMode {
            let mut prefixes = Vec::new();
            while s.el_is(EL_TYP) {
                prefixes.push(self.in_type(s));
            }
            xml_assert(s.el_is(EL_FIELDS));
            let mut fields: Vec<i32> = Vec::new();
            s.next_element_state();
            while !s.at_end() {
                let f = s.get_int_attr(AT_NR);
                if let Err(i) = fields.binary_search(&f) {
                    fields.insert(i, f);
                }
                s.accept_end_state();
                s.next_element_state();
            }
            s.next_element_state();
            let st = c.structure.as_mut().unwrap();
            st.struct_mode_aggr_nr = struct_mode_aggr_nr;
            st.prefixes = prefixes;
            st.fields = fields;
        }
        if kind == ConstructorsKind::Aggregate {
            xml_assert(s.el_is(EL_FIELDS));
            let mut coll = Vec::new();
            s.next_element_state();
            while !s.at_end() {
                coll.push(s.get_int_attr(AT_NR));
                s.accept_end_state();
                s.next_element_state();
            }
            s.next_element_state();
            let ag = c.aggregate.as_mut().unwrap();
            ag.aggreg_base = aggreg_base;
            ag.aggr_coll = coll;
        }
        s.next_element_state();
        c
    }

    /// The beginning of the InMMLFileObj.In_?Cluster readers: aid, nr; an
    /// ErrorCluster (a nil cluster in Pascal) is not supported.
    fn in_cluster_head(&mut self, s: &mut MizXInStream) -> (Vec<u8>, i32) {
        let aid = s.get_attr(AT_AID);
        let nr = s.get_int_attr(AT_NR);
        s.next_element_state();
        assert!(
            !s.el_is(EL_ERROR_CLUSTER),
            "ErrorCluster in the environment (a nil cluster in Pascal) is not supported"
        );
        (aid, nr)
    }

    /// InMMLFileObj.In_RCluster
    pub fn in_rcluster(&mut self, s: &mut MizXInStream) -> RCluster {
        let (article, abs_nr) = self.in_cluster_head(s);
        let primaries = self.in_arg_types(s);
        let cluster_type = self.in_type(s);
        let lower = self.in_attr_coll(s);
        let upper = RefCell::new(lower.clone());
        assert_end(s);
        s.next_element_state();
        RCluster {
            abs_nr,
            article,
            primaries,
            consequent: ClusterRec { lower, upper },
            cluster_type,
        }
    }

    /// InMMLFileObj.In_CCluster
    pub fn in_ccluster(&mut self, s: &mut MizXInStream) -> CCluster {
        let (article, abs_nr) = self.in_cluster_head(s);
        let primaries = self.in_arg_types(s);
        let antecedent = self.in_attr_coll(s);
        let cluster_type = self.in_type(s);
        let lower = self.in_attr_coll(s);
        let upper = RefCell::new(lower.clone());
        assert_end(s);
        s.next_element_state();
        CCluster {
            abs_nr,
            article,
            primaries,
            antecedent,
            consequent: ClusterRec { lower, upper },
            cluster_type,
        }
    }

    /// InMMLFileObj.In_FCluster
    pub fn in_fcluster(&mut self, s: &mut MizXInStream) -> FCluster {
        let (article, abs_nr) = self.in_cluster_head(s);
        let primaries = self.in_arg_types(s);
        let cluster_term = self.in_term(s);
        let lower = self.in_attr_coll(s);
        let upper = RefCell::new(lower.clone());
        let cluster_type = if s.el_is(EL_TYP) {
            Some(self.in_type(s))
        } else {
            None
        };
        assert_end(s);
        s.next_element_state();
        FCluster {
            abs_nr,
            article,
            primaries,
            consequent: ClusterRec { lower, upper },
            cluster_term,
            cluster_type,
        }
    }

    /// In_PropertyReg (In_ArgList does not set LocArgTyp)
    pub(crate) fn in_property_reg(&mut self, s: &mut MizXInStream) -> PropertyReg {
        xml_assert(s.el_is(EL_PROPERTY));
        let article = s.get_attr(AT_AID);
        let abs_nr = s.get_int_attr(AT_NR);
        let property_kind = s.get_int_attr(AT_X);
        s.next_element_state();
        let primary_list = self.in_arg_types(s);
        let object = self.in_type(s);
        assert_end(s);
        s.next_element_state();
        PropertyReg {
            abs_nr,
            article,
            primary_list,
            property_kind,
            object,
        }
    }

    /// In_IntSeq
    fn in_int_seq(&mut self, s: &mut MizXInStream, el: &[u8]) -> Vec<i32> {
        xml_assert(s.el_is(el));
        let mut v = Vec::new();
        s.next_element_state();
        while !s.at_end() {
            v.push(s.get_int_attr(AT_X));
            s.accept_end_state();
            s.next_element_state();
        }
        s.next_element_state();
        v
    }

    /// A formula ('m') or a term ('e') of a definiens
    fn in_def_part(&mut self, s: &mut MizXInStream, def_sort: u8) -> DefPart {
        match def_sort {
            b'm' => DefPart::Frm(self.in_formula(s)),
            b'e' => DefPart::Trm(self.in_term(s)),
            k => panic!("In_Def: DefSort {k} (an uninitialized pointer in Pascal)"),
        }
    }

    /// In_Def
    fn in_def(&mut self, s: &mut MizXInStream) -> Def {
        let def_sort = *s
            .get_attr(AT_KIND)
            .first()
            .expect("GetAttr(atKind)[1] of an empty string");
        s.next_element_state();
        let mut partial = Vec::new();
        while !s.at_end() && s.el_is(EL_PARTIAL_DEF) {
            s.next_element_state();
            let part_definiens = self.in_def_part(s, def_sort);
            let guard = self.in_formula(s);
            partial.push(PartDef {
                part_definiens,
                guard,
            });
            s.next_element_state();
        }
        let mut otherwise = None;
        if !s.at_end() && (is_frm_el(s.el()) || is_term_el(s.el())) {
            otherwise = Some(self.in_def_part(s, def_sort));
        }
        assert_end(s);
        s.next_element_state();
        Def {
            def_sort,
            partial_definientia: partial,
            otherwise,
        }
    }

    /// In_EnvDefiniens: LocArgTyp[k] is set to the k-th argument type
    /// as it is read
    fn in_env_definiens(&mut self, s: &mut MizXInStream) -> Definiens {
        xml_assert(s.el_is(EL_DEFINIENS));
        let (mut kind, mut nr) = (0u8, 0i32);
        s.get_lexem_attrs(AT_CONSTR_KIND, AT_CONSTR_NR, &mut kind, &mut nr);
        let article = s.get_attr(AT_AID);
        let def_nr = s.get_int_attr(AT_DEF_NR);
        s.next_element_state();
        let mut prims: Vec<Typ> = Vec::new();
        while s.el_is(EL_TYP) {
            let typ = self.in_type(s);
            prims.push(typ);
            let k = prims.len();
            assert!(k < self.loc_arg_typ.len(), "LocArgTyp overflow");
            self.loc_arg_typ[k] = Some(prims[k - 1].clone());
        }
        let essentials = self.in_int_seq(s, EL_ESSENTIALS);
        let assum = if is_frm_el(s.el()) {
            self.in_formula(s)
        } else {
            new_verum()
        };
        let def = self.in_def(s);
        assert_end(s);
        s.next_element_state();
        Definiens {
            constr_kind: kind,
            constr_nr: nr,
            def_nr,
            article,
            primary_list: prims,
            lab_id: 0,
            essentials,
            assumptions: Some(assum),
            definiens: def,
        }
    }
}

impl Kernel {
    /// In_FormulaColl: ends at the end tag or at a non-formula element
    pub fn in_formula_coll(&mut self, s: &mut MizXInStream) -> Vec<Frm> {
        let mut l = Vec::new();
        while !s.at_end() && is_frm_el(s.el()) {
            l.push(self.in_formula(s));
        }
        l
    }

    /// In_IntRel
    fn in_int_rel(&mut self, s: &mut MizXInStream, el: &[u8]) -> Vec<(i32, i32)> {
        xml_assert(s.el_is(el));
        let mut r = Vec::new();
        s.next_element_state();
        while !s.at_end() {
            xml_assert(s.el_is(EL_PAIR));
            crate::identify::rel_assign(&mut r, s.get_int_attr(AT_X), s.get_int_attr(AT_Y));
            s.accept_end_state();
            s.next_element_state();
        }
        s.next_element_state();
        r
    }

    /// In_Identify (In_TypeColl does not set LocArgTyp); an
    /// ErrorIdentify (a nil identification in Pascal) is not supported
    pub(crate) fn in_identify(&mut self, s: &mut MizXInStream) -> Identify {
        xml_assert(s.el_is(EL_IDENTIFY));
        let article = s.get_attr(AT_AID);
        let abs_nr = s.get_int_attr(AT_NR);
        let kind = *s
            .get_attr(AT_CONSTR_KIND)
            .first()
            .expect("GetAttr(atConstrKind)[1] of an empty string");
        s.next_element_state();
        assert!(
            !s.el_is(EL_ERROR_IDENTIFY),
            "ErrorIdentify in the environment (a nil identification in Pascal) is not supported"
        );
        let primary_list = self.in_type_list(s);
        let pattern = match kind {
            IK_TRM_FUNCTOR => {
                let l = self.in_term(s);
                let r = self.in_term(s);
                [IdPattern::Trm(l), IdPattern::Trm(r)]
            }
            IK_FRM_ATTR | IK_FRM_PRED => {
                let l = self.in_formula(s);
                let r = self.in_formula(s);
                [IdPattern::Frm(l), IdPattern::Frm(r)]
            }
            k => panic!("In_Identify: constrkind {k} (uninitialized patterns in Pascal)"),
        };
        let eq_args = self.in_int_rel(s, EL_EQ_ARGS);
        assert_end(s);
        s.next_element_state();
        Identify {
            abs_nr,
            article,
            constr_kind: kind,
            primary_list,
            pattern,
            eq_args,
        }
    }

    /// In_Reduction; an ErrorReduction (a nil reduction in Pascal) is not
    /// supported
    pub(crate) fn in_reduction(&mut self, s: &mut MizXInStream) -> Reduction {
        xml_assert(s.el_is(EL_REDUCTION));
        let article = s.get_attr(AT_AID);
        let abs_nr = s.get_int_attr(AT_NR);
        s.next_element_state();
        assert!(
            !s.el_is(EL_ERROR_REDUCTION),
            "ErrorReduction in the environment (a nil reduction in Pascal) is not supported"
        );
        let primary_list = self.in_type_list(s);
        let l = self.in_term(s);
        let r = self.in_term(s);
        assert_end(s);
        s.next_element_state();
        Reduction {
            abs_nr,
            article,
            primary_list,
            terms: [l, r],
        }
    }

    /// In_ArgColl(CurSchFuncTyp): the types are added to CurSchFuncTyp
    /// as they are read, so the later ones see the earlier ones
    pub fn in_arg_coll_sch_func_typ(&mut self, s: &mut MizXInStream) {
        xml_assert(s.el_is(EL_ARG_TYPES));
        s.next_element_state();
        self.cur_sch_func_typ.clear();
        while !s.at_end() && s.el_is(EL_TYP) {
            let t = self.in_type(s);
            self.cur_sch_func_typ.push(t);
        }
        assert_end(s);
        s.next_element_state();
    }
}

// ---------------------------------------------------------------------
// The loaders

impl Kernel {
    /// gTermCollection.FreeAll
    pub fn free_term_collection(&mut self) {
        self.term_collection.clear();
    }

    /// Load_EnvConstructors: the requirements (.ere), the constructors
    /// (.atr), the clusters (.ecl), then the rounding up of NonZeroTyp,
    /// of the registered and functor clusters and of the types of the
    /// modes, functors and selectors.
    pub fn load_env_constructors(&mut self, env_file_name: &str) {
        self.after_clusters = false;
        self.term_collection.clear();
        // InitConstructors
        self.bound_var_nbr = 0;
        self.tabs.constr = init_constructors();
        self.registered_cluster.clear();
        self.functor_cluster = FClusterList::default();
        self.conditional_cluster = Default::default();

        let mut ere = MizInStream::open(file_exam(&format!("{env_file_name}.ere")));
        for r in 0..REQUIREMENT_COUNT {
            self.tabs.builtin[r] = ere.in_int();
        }
        self.rev_req = init_reverse_requirements(&self.tabs.builtin);

        let b = self.tabs.builtin;
        let mut non_zero = if b[RQ_ELEMENT] != 0 && b[RQ_OMEGA] != 0 {
            let omega = new_func_trm(b[RQ_OMEGA], Vec::new());
            // NewTrmList of an incorrect term would be InCorrTrmList
            assert!(omega.sort != IK_ERROR);
            new_standard_typ(
                IK_TYP_MODE,
                AttrCollection::new(),
                AttrCollection::new(),
                b[RQ_ELEMENT],
                vec![omega],
            )
        } else {
            new_typ(
                IK_TYP_MODE,
                AttrCollection::new(),
                AttrCollection::new(),
                b[RQ_SET_MODE],
                Vec::new(),
            )
        };
        self.non_zero_typ = Some(non_zero.clone());

        // Constructors
        let mut s = MizXInStream::open(file_exam(&format!("{env_file_name}.atr")));
        s.next_element_state();
        xml_assert(s.el_is(EL_CONSTRUCTORS));
        s.next_element_state();
        while !s.at_end() {
            let c = self.in_constructor1(&mut s);
            self.tabs.constr[c.kind.index()].push(c);
        }

        // Clusters
        let mut s = MizXInStream::open(file_exam(&format!("{env_file_name}.ecl")));
        s.next_element_state();
        xml_assert(s.el_is(EL_REGISTRATIONS));
        s.next_element_state();
        while !s.at_end() {
            xml_assert(is_cluster_el(s.el()));
            match s.el() {
                EL_R_CLUSTER => {
                    let c = self.in_rcluster(&mut s);
                    self.registered_cluster.push(c);
                }
                EL_F_CLUSTER => {
                    let c = self.in_fcluster(&mut s);
                    self.functor_cluster.insert(&self.tabs, c);
                }
                _ => {
                    let c = self.in_ccluster(&mut s);
                    self.conditional_cluster.insert(&self.tabs, c);
                }
            }
        }

        for t in self.loc_arg_typ.iter_mut() {
            *t = None;
        }

        // The round up of the upper clusters
        let mut clu = AttrCollection::new();
        if b[RQ_ZERO] != 0 {
            clu.insert_attr(&self.tabs, b[RQ_ZERO], 0, Vec::new());
        }
        if b[RQ_ELEMENT] > 0 && b[RQ_OMEGA] > 0 && b[RQ_POSITIVE] > 0 {
            clu.insert_attr(&self.tabs, b[RQ_POSITIVE], 1, Vec::new());
        }
        let clu = self.round_up_with(clu, &non_zero);
        non_zero.upper = clu;
        self.non_zero_typ = Some(non_zero);
        self.free_term_collection();

        for k in 0..self.registered_cluster.len() {
            let n = self.registered_cluster[k].primaries.len();
            for l in 0..n {
                let prims = self.registered_cluster[k].primaries.clone();
                self.set_loc_arg_typ(&prims);
                let clu = prims[l].upper.clone();
                let clu = self.round_up_with(clu, &prims[l]);
                self.registered_cluster[k].primaries[l].upper = clu;
                self.free_term_collection();
            }
            let prims = self.registered_cluster[k].primaries.clone();
            self.set_loc_arg_typ(&prims);
            let typ = self.registered_cluster[k].cluster_type.clone();
            let clu = self.registered_cluster[k].consequent.upper.take();
            let clu = self.round_up_with(clu, &typ);
            self.registered_cluster[k].consequent.upper.replace(clu);
            self.free_term_collection();
        }

        for k in 0..self.functor_cluster.items.len() {
            let fc = self.functor_cluster.items[k].clone();
            self.set_loc_arg_typ(&fc.primaries);
            let typ = match &fc.cluster_type {
                None => self.round_up_trm_type(&fc.cluster_term),
                Some(t) => t.clone(),
            };
            fc.consequent.upper.borrow_mut().enlarge_by(
                &self.tabs,
                &typ.upper,
                &mut CopyCtx::plain(self.bound_var_nbr),
            );
            // rounded up in place: the rounding up reads this cluster
            self.round_up_cluster(&fc.consequent.upper, &typ);
            self.free_term_collection();
        }

        for c in [
            ConstructorsKind::Mode,
            ConstructorsKind::Functor,
            ConstructorsKind::Selector,
        ] {
            for k in 1..self.tabs.constr[c.index()].len() {
                self.round_up_constr(c, k);
                self.free_term_collection();
            }
        }
        // gTermCollection.Done
        self.free_term_collection();
        self.after_clusters = true;
    }

    /// LoadDefinitions (.dfs, if it exists)
    pub fn load_definitions(&mut self, env_file_name: &str) {
        let l = self.load_definientia(&format!("{env_file_name}.dfs"));
        self.definientia.extend(l);
    }

    /// The loaders of the definientia files (LoadDefinitions,
    /// LoadEqualities, LoadExpansions: .dfs, .dfe, .dfx, if it exists)
    fn load_definientia(&mut self, name: &str) -> Vec<Definiens> {
        let mut res = Vec::new();
        let Ok(buf) = std::fs::read(name) else {
            return res;
        };
        let mut s = MizXInStream::open(buf);
        s.next_element_state();
        xml_assert(s.el_is(EL_DEFINIENTIA));
        s.next_element_state();
        while !s.at_end() {
            let d = self.in_env_definiens(&mut s);
            res.push(d);
            self.free_term_collection();
        }
        res
    }

    /// LoadEqualities (.dfe, if it exists)
    pub fn load_equalities(&mut self, env_file_name: &str) {
        let l = self.load_definientia(&format!("{env_file_name}.dfe"));
        self.eq_definientia.extend(l);
    }

    /// LoadExpansions (.dfx, if it exists)
    pub fn load_expansions(&mut self, env_file_name: &str) {
        let l = self.load_definientia(&format!("{env_file_name}.dfx"));
        self.ex_definientia.extend(l);
    }

    /// LoadIdentify (.eid, if it exists)
    pub fn load_identify(&mut self, env_file_name: &str) {
        let Ok(buf) = std::fs::read(format!("{env_file_name}.eid")) else {
            return;
        };
        let mut s = MizXInStream::open(buf);
        s.next_element_state();
        xml_assert(s.el_is(EL_IDENTIFY_REGISTRATIONS));
        s.next_element_state();
        while !s.at_end() {
            let i = self.in_identify(&mut s);
            self.identifications.push(std::rc::Rc::new(i));
            self.free_term_collection();
        }
    }

    /// LoadReductions (.erd, if it exists)
    pub fn load_reductions(&mut self, env_file_name: &str) {
        let Ok(buf) = std::fs::read(format!("{env_file_name}.erd")) else {
            return;
        };
        let mut s = MizXInStream::open(buf);
        s.next_element_state();
        xml_assert(s.el_is(EL_REDUCTION_REGISTRATIONS));
        s.next_element_state();
        while !s.at_end() {
            let r = self.in_reduction(&mut s);
            self.reductions.push(r);
            self.free_term_collection();
        }
    }

    /// LoadPropertiesReg (.epr, if it exists)
    pub fn load_properties_reg(&mut self, env_file_name: &str) {
        let Ok(buf) = std::fs::read(format!("{env_file_name}.epr")) else {
            return;
        };
        let mut s = MizXInStream::open(buf);
        s.next_element_state();
        xml_assert(s.el_is(EL_PROPERTY_REGISTRATION));
        s.next_element_state();
        while !s.at_end() {
            let p = self.in_property_reg(&mut s);
            self.properties_list.push(p);
            self.free_term_collection();
        }
    }
}

// ---------------------------------------------------------------------
// The writer (OutVRFFileObj)

/// OutVRFFileObj (Transf is the identity), or with `mml` its descendant
/// OutMMLFileObj. OutMMLFileObj.Transf is
/// gTrans when DoCtrans is true; analyzer.pas (ANALYZER_REPORT) sets
/// DoCtrans to false in Analyze and nothing in the exporter sets it back,
/// so there too it is the identity.
pub struct OutVrfFile {
    pub o: MizXOutStream,
    /// FixedVar\[i].nIdent (correl), which Out_VarTerm writes for the
    /// constants (1-based)
    pub fixed_var_ident: Vec<i32>,
    /// OutMMLFileObj: Out_Type(WithId) writes no upper cluster, the
    /// cluster writers no upper cluster of the consequent
    pub mml: bool,
    /// nExpandInferConsts (true by default): Out_Term writes an InfConst
    /// as its definition (fDef), otherwise as the variable (Out_VarTerm)
    pub expand_infer_consts: bool,
    /// InferConstDef.Items^\[i]^.fDef (correl), which Out_Term writes
    /// for an InfConst when expand_infer_consts is set; the caller keeps
    /// it up to date (a global in Pascal, as FixedVar\[i].nIdent)
    pub infer_const_def: Vec<Trm>,
    /// OutEnvFileObj.Transf (the accommodator's .aco/.atr writer): per
    /// constructor kind (index) the sorted gChosen set; a number is
    /// written as its rank there plus one (0 when not chosen). None:
    /// the identity of OutVRFFileObj/OutMMLFileObj.
    pub transf: Option<[Vec<i32>; 7]>,
    /// OutMMLFileObj.Transf with DoCtrans set (the transferer): gTrans,
    /// per constructor kind (index) the table of new numbers (an
    /// IntSequence: a number outside it is RunError 213). None: not set.
    pub gtrans: Option<Box<[Vec<i32>; 7]>>,
}

impl OutVrfFile {
    pub fn open() -> OutVrfFile {
        OutVrfFile {
            o: MizXOutStream::open(),
            fixed_var_ident: vec![0; crate::limits::MAX_VAR_NBR + 1],
            mml: false,
            expand_infer_consts: true,
            infer_const_def: Vec::new(),
            transf: None,
            gtrans: None,
        }
    }

    /// OutMMLFileObj.OpenFile; `fixed_var_ident` is FixedVar\[i].nIdent
    /// (a global in Pascal)
    pub fn open_mml(fixed_var_ident: Vec<i32>) -> OutVrfFile {
        OutVrfFile {
            o: MizXOutStream::open(),
            fixed_var_ident,
            mml: true,
            expand_infer_consts: true,
            infer_const_def: Vec::new(),
            transf: None,
            gtrans: None,
        }
    }

    /// OpenFileWithXSL
    pub fn open_with_xsl(miz_files: &[u8]) -> OutVrfFile {
        let mut f = OutVrfFile::open();
        f.o.out_string(b"<?xml-stylesheet type=\"text/xml\" href=\"file://");
        f.o.out_string(miz_files);
        f.o.out_string(b"miz.xml\"?>\n");
        f
    }

    /// Transf
    pub(crate) fn tr(&self, kind: ConstructorsKind, nr: i32) -> i32 {
        if let Some(g) = &self.gtrans {
            let t = &g[kind.index()];
            if nr < 0 || nr as usize >= t.len() {
                panic!("RunError 213: gTrans[{}].Value({nr})", kind.index());
            }
            return t[nr as usize];
        }
        match &self.transf {
            None => nr,
            Some(t) => t[kind.index()]
                .binary_search(&nr)
                .map_or(0, |i| i as i32 + 1),
        }
    }

    /// Out_PosAsAttrs
    pub fn out_pos_as_attrs(&mut self, pos: Position) {
        self.o.int_attr(AT_LINE, pos.line);
        self.o.int_attr(AT_COL, pos.col);
    }

    /// Out_Propos
    pub fn out_propos(&mut self, nr: i32, id: i32, pos: Position, f: &Frm) {
        self.o.el_start(EL_PROPOSITION);
        self.out_pos_as_attrs(pos);
        if nr > 0 {
            self.o.int_attr(AT_NR, nr);
            self.o.int_attr(AT_VID, id);
        }
        self.o.attr_end();
        self.out_formula(f);
        self.o.el_end(EL_PROPOSITION);
    }

    /// Out_Pair
    pub fn out_pair(&mut self, x: i32, y: i32) {
        self.o.el_start(EL_PAIR);
        self.o.int_attr(AT_X, x);
        self.o.int_attr(AT_Y, y);
        self.o.el_end0();
    }

    /// Out_NatFunc
    pub fn out_nat_func(&mut self, el: &[u8], f: &[(i32, i32)]) {
        if f.is_empty() {
            self.o.el1(el);
            return;
        }
        self.o.el_start0(el);
        for &(x, y) in f {
            self.out_pair(x, y);
        }
        self.o.el_end(el);
    }

    /// Out_EndPos
    pub fn out_end_pos(&mut self, pos: Position) {
        self.o.el_start(EL_END_POSITION);
        self.out_pos_as_attrs(pos);
        self.o.el_end0();
    }

    /// Out_Inference
    pub fn out_inference(&mut self, inf: &Inference) {
        if inf.infer_sort == IK_ERROR {
            self.o.el1(EL_ERROR_INF);
            return;
        }
        if inf.infer_sort == IK_BLC_IGNORE_PROOF {
            self.o.el1(EL_SKIPPED_PROOF);
            return;
        }
        let el = if inf.infer_sort == IK_INF_BY {
            self.o.el_start(EL_BY);
            if inf.linked {
                self.o.attr(AT_LINKED, b"true");
            }
            EL_BY
        } else {
            self.o.el_start(EL_FROM);
            self.o.int_attr(AT_ARTICLE_NR, inf.sch_file_nr);
            self.o.int_attr(AT_NR, inf.scheme_nr);
            EL_FROM
        };
        self.out_pos_as_attrs(inf.pos);
        if inf.references.is_empty() {
            self.o.el_end0();
            return;
        }
        self.o.attr_end();
        for r in &inf.references {
            self.o.el_start(EL_REF);
            match *r {
                Reference::Private {
                    lab_nr,
                    lab_id,
                    pos,
                } => {
                    self.o.int_attr(AT_NR, lab_nr);
                    if lab_id != 0 {
                        self.o.int_attr(AT_VID, lab_id);
                    }
                    self.out_pos_as_attrs(pos);
                }
                Reference::Theorem {
                    article_nr,
                    theo_nr,
                    pos,
                } => {
                    self.o.int_attr(AT_NR, theo_nr);
                    self.o.int_attr(AT_ARTICLE_NR, article_nr);
                    self.o.attr(AT_KIND, b"T");
                    self.out_pos_as_attrs(pos);
                }
                Reference::Definition {
                    article_nr,
                    def_nr,
                    pos,
                } => {
                    self.o.int_attr(AT_NR, def_nr);
                    self.o.int_attr(AT_ARTICLE_NR, article_nr);
                    self.o.attr(AT_KIND, b"D");
                    self.out_pos_as_attrs(pos);
                }
            }
            self.o.el_end0();
        }
        self.o.el_end(el);
    }

    /// Out_IterStep
    pub fn out_iter_step(&mut self, step: &IterStep) {
        self.o.el_start0(EL_ITER_STEP);
        self.out_term(&step.equated_trm);
        self.out_inference(&step.inference);
        self.o.el_end(EL_ITER_STEP);
    }

    /// Out_TermList
    pub fn out_term_list(&mut self, l: &[Trm]) {
        for t in l {
            self.out_term(t);
        }
    }

    /// Out_Attr
    pub fn out_attr(&mut self, a: &Attr) {
        self.o.el_start(EL_ADJECTIVE);
        self.o
            .int_attr(AT_NR, self.tr(ConstructorsKind::Attribute, a.nr));
        if a.neg == 0 {
            self.o.attr(AT_VALUE, b"false");
        }
        if a.patt_nr != 0 {
            self.o.int_attr(AT_PID, a.patt_nr);
        }
        if a.args.is_empty() {
            self.o.el_end0();
        } else {
            self.o.attr_end();
            self.out_term_list(&a.args);
            self.o.el_end(EL_ADJECTIVE);
        }
    }

    /// Out_AttrColl
    pub fn out_attr_coll(&mut self, c: &AttrCollection) {
        self.o.el_start(EL_CLUSTER);
        if c.items.is_empty() {
            self.o.el_end0();
            return;
        }
        self.o.attr_end();
        for a in &c.items {
            self.out_attr(a);
        }
        self.o.el_end(EL_CLUSTER);
    }

    /// Out_Type
    pub fn out_type(&mut self, t: &Typ) {
        self.out_type_with_id(t, 0);
    }

    /// Out_TypeWithId
    pub fn out_type_with_id(&mut self, t: &Typ, var_id: i32) {
        if self.mml {
            self.out_mml_type_with_id(t, var_id);
            return;
        }
        self.o.el_start(EL_TYP);
        match t.sort {
            IK_TYP_MODE | IK_TYP_STRUCT => {
                self.o.attr(AT_KIND, &[t.sort]);
                // ConstructorKind of 'G' (a structure type) is coAggregate
                let nr = self.tr(constructor_kind(t.sort), t.mod_nr);
                self.o.int_attr(AT_NR, nr);
                if t.patt_nr != 0 {
                    self.o.int_attr(AT_PID, t.patt_nr);
                }
                if var_id != 0 {
                    self.o.int_attr(AT_VID, var_id);
                }
                self.o.attr_end();
                self.out_attr_coll(&t.lower);
                self.out_attr_coll(&t.upper);
                self.out_term_list(&t.args);
                self.o.el_end(EL_TYP);
            }
            IK_ERROR => {
                self.o.attr(AT_KIND, b"errortyp");
                self.o.int_attr(AT_NR, 0);
                self.o.attr_end();
                self.o.el_end(EL_TYP);
            }
            s => panic!("RunTimeError 2039: Out_Type of sort {s}"),
        }
    }

    /// OutMMLFileObj.Out_TypeWithId: no upper cluster, and no case for
    /// the incorrect type (its kind fails in ConstructorKind)
    fn out_mml_type_with_id(&mut self, t: &Typ, var_id: i32) {
        self.o.el_start(EL_TYP);
        self.o.attr(AT_KIND, &[t.sort]);
        // ConstructorKind of 'G' (a structure type) is coAggregate
        let nr = self.tr(constructor_kind(t.sort), t.mod_nr);
        self.o.int_attr(AT_NR, nr);
        if t.patt_nr != 0 {
            self.o.int_attr(AT_PID, t.patt_nr);
        }
        if var_id != 0 {
            self.o.int_attr(AT_VID, var_id);
        }
        self.o.attr_end();
        self.out_attr_coll(&t.lower);
        self.out_term_list(&t.args);
        self.o.el_end(EL_TYP);
    }

    /// Out_TypeList
    pub fn out_type_list(&mut self, l: &[Typ]) {
        for t in l {
            self.out_type(t);
        }
    }

    /// Out_Formula
    pub fn out_formula(&mut self, f: &Frm) {
        match &f.kind {
            FrmKind::Neg { arg } if f.sort == IK_FRM_NEG => {
                self.start_with_pid(EL_NOT, f.patt_nr);
                self.out_formula(arg);
                self.o.el_end(EL_NOT);
            }
            FrmKind::Conj { conjuncts } if f.sort == IK_FRM_CONJ => {
                self.start_with_pid(EL_AND, f.patt_nr);
                for c in conjuncts {
                    self.out_formula(c);
                }
                self.o.el_end(EL_AND);
            }
            FrmKind::Pred { nr, args }
                if matches!(f.sort, IK_FRM_SCH_PRED | IK_FRM_ATTR | IK_FRM_PRED) =>
            {
                self.o.el_start(EL_PRED);
                self.o.attr(AT_KIND, &[f.sort]);
                let nr = if f.sort != IK_FRM_SCH_PRED {
                    self.tr(constructor_kind(f.sort), *nr)
                } else {
                    *nr
                };
                self.o.int_attr(AT_NR, nr);
                if f.patt_nr != 0 {
                    self.o.int_attr(AT_PID, f.patt_nr);
                }
                if args.is_empty() {
                    self.o.el_end0();
                    return;
                }
                self.o.attr_end();
                self.out_term_list(args);
                self.o.el_end(EL_PRED);
            }
            FrmKind::LocPred { nr, args, exp } if f.sort == IK_FRM_PRIV_PRED => {
                self.o.el_start(EL_PRIV_PRED);
                self.o.int_attr(AT_NR, *nr);
                self.o.attr_end();
                self.out_term_list(args);
                self.out_formula(exp);
                self.o.el_end(EL_PRIV_PRED);
            }
            FrmKind::Univ { var_id, typ, scope } if f.sort == IK_FRM_UNIV => {
                if f.patt_nr != 0 || *var_id != 0 {
                    self.o.el_start(EL_FOR);
                    self.o.int_attr(AT_PID, f.patt_nr);
                    self.o.int_attr(AT_VID, *var_id);
                    self.o.attr_end();
                } else {
                    self.o.el_start0(EL_FOR);
                }
                self.out_type(typ);
                self.out_formula(scope);
                self.o.el_end(EL_FOR);
            }
            FrmKind::Qual { trm, typ } if f.sort == IK_FRM_QUAL => {
                self.o.el_start0(EL_IS);
                self.out_term(trm);
                self.out_type(typ);
                self.o.el_end(EL_IS);
            }
            FrmKind::Flex {
                left_orig,
                right_orig,
                left_trm,
                right_trm,
                expansion,
            } if matches!(f.sort, IK_FRM_FLEX_CONJ | IK_FRM_FLEX_DISJ) => {
                self.start_with_pid(EL_FLEX, f.patt_nr);
                self.out_formula(left_orig);
                self.out_formula(right_orig);
                self.out_term(left_trm);
                self.out_term(right_trm);
                self.out_formula(expansion);
                self.o.el_end(EL_FLEX);
            }
            _ if f.sort == IK_FRM_VERUM => self.o.el1(EL_VERUM),
            _ if f.sort == IK_ERROR => self.o.el1(EL_ERROR_FRM),
            // the other sorts are not written
            _ => {}
        }
    }

    /// `<el>` or `<el pid="..">` when the pattern number is nonzero
    fn start_with_pid(&mut self, el: &[u8], patt_nr: i32) {
        if patt_nr != 0 {
            self.o.el_start(el);
            self.o.int_attr(AT_PID, patt_nr);
            self.o.attr_end();
        } else {
            self.o.el_start0(el);
        }
    }

    /// Out_Term
    pub fn out_term(&mut self, t: &Trm) {
        match t.sort {
            IK_TRM_INF_CONST if self.expand_infer_consts => {
                let nr = t.var_nr();
                let def = usize::try_from(nr)
                    .ok()
                    .and_then(|i| self.infer_const_def.get(i))
                    .unwrap_or_else(|| panic!("Out_Term: InferConstDef index {nr} out of range"))
                    .clone();
                self.out_term(&def);
            }
            IK_TRM_INF_CONST => {
                self.o.el_start(x_var_trm_2_el(t.sort));
                self.o.int_attr(AT_NR, t.var_nr());
                self.o.el_end0();
            }
            IK_TRM_CONSTANT => {
                self.o.el_start(x_var_trm_2_el(t.sort));
                self.o.int_attr(AT_NR, t.var_nr());
                self.o
                    .int_attr(AT_VID, self.fixed_var_ident[t.var_nr() as usize]);
                self.o.el_end0();
            }
            IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR | IK_TRM_NUMERAL => {
                self.o.el_start(x_var_trm_2_el(t.sort));
                self.o.int_attr(AT_NR, t.var_nr());
                self.o.el_end0();
            }
            IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_FUNCTOR | IK_TRM_SELECTOR => {
                let (nr, args) = t.func();
                self.o.el_start(EL_FUNC);
                self.o.attr(AT_KIND, &[t.sort]);
                let nr = if t.sort != IK_TRM_SCH_FUNC {
                    self.tr(constructor_kind(t.sort), nr)
                } else {
                    nr
                };
                self.o.int_attr(AT_NR, nr);
                if t.patt_nr != 0 {
                    self.o.int_attr(AT_PID, t.patt_nr);
                }
                if args.is_empty() {
                    self.o.el_end0();
                    return;
                }
                self.o.attr_end();
                self.out_term_list(args);
                self.o.el_end(EL_FUNC);
            }
            IK_TRM_PRIV_FUNC => {
                let (nr, args) = t.func();
                self.o.el_start(EL_PRIV_FUNC);
                self.o.int_attr(AT_NR, nr);
                self.o.attr_end();
                self.out_term(t.func_exp());
                self.out_term_list(args);
                self.o.el_end(EL_PRIV_FUNC);
            }
            IK_TRM_FRAENKEL => {
                let TrmKind::Fraenkel {
                    lambda_args,
                    scope,
                    compr,
                    idents,
                } = &t.kind
                else {
                    unreachable!()
                };
                self.o.el_start0(EL_FRAENKEL);
                assert!(idents.len() == lambda_args.len(), "MizAssert 2583");
                for (typ, id) in lambda_args.iter().zip(idents) {
                    self.out_type_with_id(typ, *id);
                }
                self.out_term(scope);
                self.out_formula(compr);
                self.o.el_end(EL_FRAENKEL);
            }
            IK_TRM_QUA => {
                let TrmKind::Qua { trm, typ } = &t.kind else {
                    unreachable!()
                };
                self.o.el_start0(EL_QUA_TRM);
                self.out_term(trm);
                self.out_type(typ);
                self.o.el_end(EL_QUA_TRM);
            }
            IK_TRM_CHOICE => {
                let TrmKind::Choice { typ } = &t.kind else {
                    unreachable!()
                };
                self.o.el_start0(EL_CHOICE);
                self.out_type(typ);
                self.o.el_end(EL_CHOICE);
            }
            IK_TRM_IT => self.o.el1(EL_IT),
            IK_ERROR => self.o.el1(EL_ERROR_TRM),
            s => panic!("RunTimeError 2041: Out_Term of sort {s}"),
        }
    }

    /// Out_ArgTypes
    pub fn out_arg_types(&mut self, l: &[Typ]) {
        if l.is_empty() {
            self.o.el1(EL_ARG_TYPES);
        } else {
            self.o.el_start0(EL_ARG_TYPES);
            self.out_type_list(l);
            self.o.el_end(EL_ARG_TYPES);
        }
    }

    fn out_cluster_head(&mut self, el: &[u8], article: &[u8], abs_nr: i32) {
        self.o.el_start(el);
        self.o.attr(AT_AID, article);
        self.o.int_attr(AT_NR, abs_nr);
        self.o.attr_end();
    }

    /// Out_RCluster (OutMMLFileObj: without the upper cluster of the
    /// consequent)
    pub fn out_rcluster(&mut self, c: &RCluster) {
        self.out_cluster_head(EL_R_CLUSTER, &c.article, c.abs_nr);
        self.out_arg_types(&c.primaries);
        self.out_type(&c.cluster_type);
        self.out_attr_coll(&c.consequent.lower);
        if !self.mml {
            self.out_attr_coll(&c.consequent.upper.borrow());
        }
        self.o.el_end(EL_R_CLUSTER);
    }

    /// Out_CCluster (OutMMLFileObj: without the upper cluster of the
    /// consequent)
    pub fn out_ccluster(&mut self, c: &CCluster) {
        self.out_cluster_head(EL_C_CLUSTER, &c.article, c.abs_nr);
        self.out_arg_types(&c.primaries);
        self.out_attr_coll(&c.antecedent);
        self.out_type(&c.cluster_type);
        self.out_attr_coll(&c.consequent.lower);
        if !self.mml {
            self.out_attr_coll(&c.consequent.upper.borrow());
        }
        self.o.el_end(EL_C_CLUSTER);
    }

    /// Out_FCluster (OutMMLFileObj: without the upper cluster of the
    /// consequent)
    pub fn out_fcluster(&mut self, c: &FCluster) {
        self.out_cluster_head(EL_F_CLUSTER, &c.article, c.abs_nr);
        self.out_arg_types(&c.primaries);
        self.out_term(&c.cluster_term);
        self.out_attr_coll(&c.consequent.lower);
        if !self.mml {
            self.out_attr_coll(&c.consequent.upper.borrow());
        }
        if let Some(t) = &c.cluster_type {
            self.out_type(t);
        }
        self.o.el_end(EL_F_CLUSTER);
    }

    /// Out_PropertyReg
    pub fn out_property_reg(&mut self, p: &PropertyReg) {
        self.o.el_start(EL_PROPERTY);
        self.o.attr(AT_AID, &p.article);
        self.o.int_attr(AT_NR, p.abs_nr);
        self.o.int_attr(AT_X, p.property_kind);
        self.o.attr_end();
        self.out_arg_types(&p.primary_list);
        self.out_type(&p.object);
        self.o.el_end(EL_PROPERTY);
    }

    /// Out_Int
    pub fn out_int(&mut self, i: i32) {
        self.o.el_start(EL_INT);
        self.o.int_attr(AT_X, i);
        self.o.el_end0();
    }

    /// Out_Constructor (rel_nr 0: not written)
    pub fn out_constructor(&mut self, c: &Constr, rel_nr: i32) {
        self.o.el_start(EL_CONSTRUCTOR);
        self.o.attr(AT_KIND, &[constructor_repr(c.kind)]);
        self.o.int_attr(AT_NR, c.abs_nr);
        self.o.attr(AT_AID, &c.article);
        if rel_nr != 0 {
            self.o.int_attr(AT_REL_NR, rel_nr);
        }
        match c.kind {
            ConstructorsKind::StructMode => {
                let st = c.structure.as_ref().unwrap();
                // Transf(fConstrKind, ..): by the structure modes, not the aggregates
                self.o.int_attr(
                    AT_STRUCT_MODE_AGGR_NR,
                    self.tr(c.kind, st.struct_mode_aggr_nr),
                );
                self.o.attr_end();
                self.out_constr_types(c);
                self.out_type_list(&st.prefixes);
                self.out_fields(&st.fields);
            }
            ConstructorsKind::Aggregate => {
                let ag = c.aggregate.as_ref().unwrap();
                self.o.int_attr(AT_AGGREG_BASE, ag.aggreg_base);
                self.o.attr_end();
                self.out_constr_types(c);
                self.out_fields(&ag.aggr_coll);
            }
            _ => {
                if c.which_constr_nr > 0 {
                    self.o
                        .int_attr(AT_REDEF_NR, self.tr(c.kind, c.which_constr_nr));
                    self.o.int_attr(AT_SUPERFLUOUS, c.superfluous as i32);
                }
                self.o.attr_end();
                if c.properties != 0 {
                    self.o.el_start(EL_PROPERTIES);
                    self.o.int_attr(AT_PROPERTY_ARG1, c.first_arg);
                    self.o.int_attr(AT_PROPERTY_ARG2, c.second_arg);
                    self.o.attr_end();
                    for p in ALL_PROPERTY_KINDS {
                        if c.has_property(p) {
                            self.o.el1(prop_2_xml_elem(p));
                        }
                    }
                    self.o.el_end(EL_PROPERTIES);
                }
                self.out_constr_types(c);
            }
        }
        self.o.el_end(EL_CONSTRUCTOR);
    }

    /// Out_ConstrTypes of Out_Constructor
    fn out_constr_types(&mut self, c: &Constr) {
        self.out_arg_types(&c.primaries);
        if c.kind.is_typed() {
            self.out_type(c.typ());
        }
    }

    fn out_fields(&mut self, fields: &[i32]) {
        self.o.el_start0(EL_FIELDS);
        for &f in fields {
            self.o.el_start(EL_FIELD);
            self.o
                .int_attr(AT_NR, self.tr(ConstructorsKind::Selector, f));
            self.o.el_end0();
        }
        self.o.el_end(EL_FIELDS);
    }

    /// Out_IntSeq
    pub fn out_int_seq(&mut self, el: &[u8], seq: &[i32]) {
        if seq.is_empty() {
            self.o.el1(el);
        } else {
            self.o.el_start0(el);
            for &i in seq {
                self.out_int(i);
            }
            self.o.el_end(el);
        }
    }

    fn out_def_part(&mut self, p: &DefPart, def_sort: u8, err: i32) {
        match (def_sort, p) {
            (b'm', DefPart::Frm(f)) => self.out_formula(f),
            (b'e', DefPart::Trm(t)) => self.out_term(t),
            _ => panic!("RunTimeError {err}"),
        }
    }

    /// Out_DefObj
    pub fn out_def_obj(&mut self, d: &Def) {
        self.o.el_start(EL_DEF_MEANING);
        self.o.attr(AT_KIND, &[d.def_sort]);
        self.o.attr_end();
        for p in &d.partial_definientia {
            self.o.el_start0(EL_PARTIAL_DEF);
            self.out_def_part(&p.part_definiens, d.def_sort, 2541);
            self.out_formula(&p.guard);
            self.o.el_end(EL_PARTIAL_DEF);
        }
        if let Some(o) = &d.otherwise {
            self.out_def_part(o, d.def_sort, 2542);
        }
        self.o.el_end(EL_DEF_MEANING);
    }

    /// Out_Definiens (rel_nr 0: not written)
    pub fn out_definiens(&mut self, d: &Definiens, rel_nr: i32) {
        self.o.el_start(EL_DEFINIENS);
        self.o.attr(AT_CONSTR_KIND, &[d.constr_kind]);
        let nr = self.tr(constructor_kind(d.constr_kind), d.constr_nr);
        self.o.int_attr(AT_CONSTR_NR, nr);
        self.o.attr(AT_AID, &d.article);
        self.o.int_attr(AT_DEF_NR, d.def_nr);
        if d.lab_id != 0 {
            self.o.int_attr(AT_VID, d.lab_id);
        }
        if rel_nr != 0 {
            self.o.int_attr(AT_REL_NR, rel_nr);
        }
        self.o.attr_end();
        self.out_type_list(&d.primary_list);
        self.out_int_seq(EL_ESSENTIALS, &d.essentials);
        if let Some(a) = &d.assumptions {
            if a.sort != IK_FRM_VERUM {
                self.out_formula(a);
            }
        }
        self.out_def_obj(&d.definiens);
        self.o.el_end(EL_DEFINIENS);
    }
}

impl Kernel {
    /// InVRFFileObj.In_Pattern (as InEnvFileObj reads it: the types are
    /// rounded up)
    fn in_pattern(&mut self, s: &mut MizXInStream) -> Pattern {
        let nr = s.get_int_attr(AT_NR);
        let aid = s.get_attr(AT_AID);
        let (mut lk, mut ln) = (0u8, 0i32);
        s.get_lexem_attrs(AT_KIND, AT_FORMAT_NR, &mut lk, &mut ln);
        let (mut ck, mut cn) = (0u8, 0i32);
        s.get_lexem_attrs(AT_CONSTR_KIND, AT_CONSTR_NR, &mut ck, &mut cn);
        let ant = s
            .get_opt_attr(AT_ANTONYMIC)
            .unwrap_or_else(|| b"false".to_vec());
        let kind = crate::enums::notat_kind(lk);
        let mut redef_nr = 0;
        if let Some(r) = s.get_opt_attr(AT_REDEF_NR) {
            // Val: an invalid number leaves 0 (not in the environments)
            redef_nr = std::str::from_utf8(&r)
                .ok()
                .and_then(|x| x.parse().ok())
                .unwrap_or(0);
        }
        s.next_element_state();
        let mut prim_types: Vec<Typ> = Vec::new();
        s.next_element_state();
        while !s.at_end() && s.el_is(EL_TYP) {
            let t = self.in_type(s);
            prim_types.push(t.clone());
            self.loc_arg_typ[prim_types.len()] = Some(t);
        }
        assert!(s.at_end(), "MizAssert 7500 (errElRedundant)");
        s.next_element_state();
        let visible = self.in_int_seq(s, EL_VISIBLE);
        let mut expansion = None;
        if !s.at_end() {
            xml_assert(s.el_is(EL_EXPANSION));
            s.next_element_state();
            expansion = Some(self.in_type(s));
            s.next_element_state();
        }
        assert!(s.at_end(), "MizAssert 7500 (errElRedundant)");
        s.next_element_state();
        Pattern {
            kind,
            article: aid,
            abs_nr: nr,
            form_nr: ln,
            rconstr_kind: ck,
            rconstr_nr: cn,
            redef_nr,
            prim_types,
            visible,
            antonymic: ant == b"true",
            expansion,
        }
    }

    /// InMMLFileObj.In_PatternWithFormat (of a .dno): the pattern (its
    /// fFormNr 0) and its format
    pub(crate) fn in_pattern_with_format(
        &mut self,
        s: &mut MizXInStream,
    ) -> (Pattern, mizar_parser::formats::Format) {
        let nr = s.get_int_attr(AT_NR);
        let aid = s.get_attr(AT_AID);
        let (mut ck, mut cn) = (0u8, 0i32);
        s.get_lexem_attrs(AT_CONSTR_KIND, AT_CONSTR_NR, &mut ck, &mut cn);
        let ant = s
            .get_opt_attr(AT_ANTONYMIC)
            .unwrap_or_else(|| b"false".to_vec());
        let kind = crate::enums::notat_kind(
            *s.get_attr(AT_KIND)
                .first()
                .expect("GetAttr(atKind)[1] of an empty string"),
        );
        let mut redef_nr = 0;
        if let Some(r) = s.get_opt_attr(AT_REDEF_NR) {
            // Val: an invalid number leaves 0 (not in the library)
            redef_nr = std::str::from_utf8(&r)
                .ok()
                .and_then(|x| x.parse().ok())
                .unwrap_or(0);
        }
        s.next_element_state();
        let format = crate::formats::in_format(s);
        let prim_types = self.in_arg_types(s);
        let visible = self.in_int_seq(s, EL_VISIBLE);
        let mut expansion = None;
        if !s.at_end() {
            xml_assert(s.el_is(EL_EXPANSION));
            s.next_element_state();
            expansion = Some(self.in_type(s));
            s.next_element_state();
        }
        assert!(s.at_end(), "MizAssert 7500 (errElRedundant)");
        s.next_element_state();
        let p = Pattern {
            kind,
            article: aid,
            abs_nr: nr,
            form_nr: 0,
            rconstr_kind: ck,
            rconstr_nr: cn,
            redef_nr,
            prim_types,
            visible,
            antonymic: ant == b"true",
            expansion,
        };
        (p, format)
    }

    /// LoadSGN: the patterns (.eno) into Notat
    pub fn load_sgn(&mut self, env_file_name: &str) {
        let mut s = MizXInStream::open(file_exam(&format!("{env_file_name}.eno")));
        s.next_element_state();
        xml_assert(s.el_is(EL_NOTATIONS));
        s.next_element_state();
        for n in self.notat.iter_mut() {
            n.clear();
        }
        while !s.at_end() {
            xml_assert(s.el_is(EL_PATTERN));
            let p = self.in_pattern(&mut s);
            self.notat[p.kind.index()].push(p);
            self.free_term_collection();
        }
        for (i, n) in self.notat.iter().enumerate() {
            self.notat_base[i] = n.len();
        }
    }
}

/// NotationRepr
pub fn notation_repr(k: crate::enums::NotationKind) -> u8 {
    use crate::enums::NotationKind::*;
    match k {
        Functor => b'K',
        Attribute => b'V',
        Mode => b'M',
        Predicate => b'R',
        StructMode => b'L',
        Aggregate => b'G',
        Selector => b'U',
        ForgetFunctor => b'J',
    }
}

// The writers of the definitional blocks (step 2b-2)
impl OutVrfFile {
    /// Out_ErrCluster (ArticleID is `article`)
    pub fn out_err_cluster(&mut self, el: &[u8], article: &[u8]) {
        self.o.el_start(el);
        self.o.attr(AT_AID, article);
        self.o.int_attr(AT_NR, 0);
        self.o.attr_end();
        self.o.el1(EL_ERROR_CLUSTER);
        self.o.el_end(el);
    }

    /// Out_IntRel
    pub fn out_int_rel(&mut self, el: &[u8], rel: &[(i32, i32)]) {
        if rel.is_empty() {
            self.o.el1(el);
        } else {
            self.o.el_start0(el);
            for &(x, y) in rel {
                self.out_pair(x, y);
            }
            self.o.el_end(el);
        }
    }

    /// Out_Identify
    pub fn out_identify(&mut self, id: &Identify) {
        self.o.el_start(EL_IDENTIFY);
        self.o.attr(AT_AID, &id.article);
        self.o.int_attr(AT_NR, id.abs_nr);
        self.o.attr(AT_CONSTR_KIND, &[id.constr_kind]);
        self.o.attr_end();
        self.out_type_list(&id.primary_list);
        for p in &id.pattern {
            match p {
                IdPattern::Trm(t) => self.out_term(t),
                IdPattern::Frm(f) => self.out_formula(f),
            }
        }
        self.out_int_rel(EL_EQ_ARGS, &id.eq_args);
        self.o.el_end(EL_IDENTIFY);
    }

    /// Out_Reduction
    pub fn out_reduction(&mut self, r: &Reduction) {
        self.o.el_start(EL_REDUCTION);
        self.o.attr(AT_AID, &r.article);
        self.o.int_attr(AT_NR, r.abs_nr);
        self.o.attr_end();
        self.out_type_list(&r.primary_list);
        self.out_term(&r.terms[0]);
        self.out_term(&r.terms[1]);
        self.o.el_end(EL_REDUCTION);
    }

    /// Out_Pattern (rel_nr 0: not written); nothing for a pattern with
    /// the format 0
    pub fn out_pattern(&mut self, p: &Pattern, rel_nr: i32) {
        if p.form_nr == 0 {
            return;
        }
        self.o.el_start(EL_PATTERN);
        self.o.attr(AT_KIND, &[notation_repr(p.kind)]);
        self.o.int_attr(AT_NR, p.abs_nr);
        self.o.attr(AT_AID, &p.article);
        self.o.int_attr(AT_FORMAT_NR, p.form_nr);
        self.o.attr(AT_CONSTR_KIND, &[p.rconstr_kind]);
        // Transf(ConstructorKind(Kind), Nr); ConstructorKind fails on
        // other kinds
        let nr = self.tr(constructor_kind(p.rconstr_kind), p.rconstr_nr);
        self.o.int_attr(AT_CONSTR_NR, nr);
        if p.antonymic {
            self.o.attr(AT_ANTONYMIC, b"true");
        }
        if rel_nr != 0 {
            self.o.int_attr(AT_REL_NR, rel_nr);
        }
        if p.redef_nr != 0 {
            self.o.int_attr(AT_REDEF_NR, p.redef_nr);
        }
        self.o.attr_end();
        self.out_arg_types(&p.prim_types);
        self.out_int_seq(EL_VISIBLE, &p.visible);
        if let Some(e) = &p.expansion {
            self.o.el_start0(EL_EXPANSION);
            self.out_type(e);
            self.o.el_end(EL_EXPANSION);
        }
        self.o.el_end(EL_PATTERN);
    }
}

// ---------------------------------------------------------------------
// InMMLFileObj.In_Vocs and the OutMMLFileObj writers of the exporter

/// A vocabulary of a .vcl file: its name and the AbsVocabularyObj's
/// fSymbolCnt (SymbolCounters, array['A'..'Z'] of word)
pub struct Vocabulary {
    pub name: Vec<u8>,
    pub symbol_cnt: [u16; 26],
}

/// InMMLFileObj.In_Vocs (at the Vocabularies element): the vocabularies
/// in the order of the file (MStringList unsorted). The counts of a kind
/// are added up (inc, wrapping as a word); a kind outside 'A'..'Z' is out
/// of the range of the array (no range check in Pascal, a panic here).
pub fn in_vocs(s: &mut MizXInStream) -> Vec<Vocabulary> {
    xml_assert(s.el_is(EL_VOCABULARIES));
    let mut vocs = Vec::new();
    s.next_element_state();
    while !s.at_end() && s.el_is(EL_VOCABULARY) {
        s.next_element_state();
        let name = s.get_attr(AT_NAME);
        s.accept_end_state();
        s.next_element_state();
        let mut symbol_cnt = [0u16; 26];
        while !s.at_end() && s.el_is(EL_SYMBOL_COUNT) {
            // lLex is uninitialized in Pascal; the attributes are always
            // present
            let (mut kind, mut nr) = (0u8, 0i32);
            s.get_lexem_attrs(AT_KIND, AT_NR, &mut kind, &mut nr);
            assert!(
                kind.is_ascii_uppercase(),
                "SymbolCounters index {kind} out of range"
            );
            let c = &mut symbol_cnt[(kind - b'A') as usize];
            *c = c.wrapping_add(nr as u16);
            s.accept_end_state();
            s.next_element_state();
        }
        vocs.push(Vocabulary { name, symbol_cnt });
        s.next_element_state();
    }
    s.next_element_state();
    vocs
}

/// Reads the vocabularies of EnvFileName.vcl (FileExam, OpenFile,
/// NextElementState, In_Vocs), as SaveFormats and SaveSignature do
pub fn read_vocs(env_file_name: &str) -> Vec<Vocabulary> {
    let mut s = MizXInStream::open(file_exam(&format!("{env_file_name}.vcl")));
    s.next_element_state();
    in_vocs(&mut s)
}

/// AvailableSymbols (dicthan)
pub const AVAILABLE_SYMBOLS: &[u8] = b"GKLMORUV";

impl OutVrfFile {
    /// OutMMLFileObj.Out_ArticleName
    pub fn out_article_name(&mut self, name: &[u8]) {
        self.o.el_start(EL_ARTICLE_I_D);
        self.o.attr(AT_NAME, name);
        self.o.el_end0();
    }

    /// OutMMLFileObj.OutSgn: `cur_article` is UpperCase(ArticleName) when
    /// WriteCurArticle is set and some Constr\[c].Count > ConstrBase\[c].
    /// With no imported signature the element is empty, and the current
    /// article is not written either.
    pub fn out_sgn(&mut self, imp_sgn: &[Vec<u8>], cur_article: Option<&[u8]>) {
        if imp_sgn.is_empty() {
            self.o.el1(EL_SIGNATURE);
            return;
        }
        self.o.el_start0(EL_SIGNATURE);
        for name in imp_sgn {
            self.out_article_name(name);
        }
        if let Some(a) = cur_article {
            self.out_article_name(a);
        }
        self.o.el_end(EL_SIGNATURE);
    }

    /// OutMMLFileObj.OutConstrCounts
    pub fn out_constr_counts(&mut self, counts: &[i32; 7]) {
        self.o.el_start0(EL_CONSTR_COUNTS);
        self.out_constr_counts1(counts);
        self.o.el_end(EL_CONSTR_COUNTS);
    }

    /// OutMMLFileObj.OutConstrCounts1
    pub fn out_constr_counts1(&mut self, counts: &[i32; 7]) {
        for c in crate::enums::ALL_CONSTRUCTORS_KINDS {
            if counts[c.index()] != 0 {
                self.o.el_start(EL_CONSTR_COUNT);
                self.o.attr(AT_KIND, &[constructor_repr(c)]);
                self.o.int_attr(AT_NR, counts[c.index()]);
                self.o.el_end0();
            }
        }
    }

    /// OutMMLFileObj.Out_VocItem
    pub fn out_voc_item(&mut self, v: &Vocabulary) {
        self.o.el_start0(EL_VOCABULARY);
        self.out_article_name(&v.name);
        for &c in AVAILABLE_SYMBOLS {
            self.o.el_start(EL_SYMBOL_COUNT);
            self.o.attr(AT_KIND, &[c]);
            self.o
                .int_attr(AT_NR, v.symbol_cnt[(c - b'A') as usize] as i32);
            self.o.el_end0();
        }
        self.o.el_end(EL_VOCABULARY);
    }

    /// OutMMLFileObj.Out_Vocs
    pub fn out_vocs(&mut self, vocs: &[Vocabulary]) {
        self.o.el_start0(EL_VOCABULARIES);
        for v in vocs {
            self.out_voc_item(v);
        }
        self.o.el_end(EL_VOCABULARIES);
    }

    /// OutMMLFileObj.Out_PatternWithFormat (no formatnr and no relnr, and
    /// unlike Out_Pattern also for a pattern with the format 0)
    pub fn out_pattern_with_format(&mut self, p: &Pattern, format: &mizar_parser::formats::Format) {
        self.o.el_start(EL_PATTERN);
        self.o.attr(AT_KIND, &[notation_repr(p.kind)]);
        self.o.int_attr(AT_NR, p.abs_nr);
        self.o.attr(AT_AID, &p.article);
        self.o.attr(AT_CONSTR_KIND, &[p.rconstr_kind]);
        let nr = self.tr(constructor_kind(p.rconstr_kind), p.rconstr_nr);
        self.o.int_attr(AT_CONSTR_NR, nr);
        if p.antonymic {
            self.o.attr(AT_ANTONYMIC, b"true");
        }
        if p.redef_nr != 0 {
            self.o.int_attr(AT_REDEF_NR, p.redef_nr);
        }
        self.o.attr_end();
        crate::formats::out_format(&mut self.o, format, 0);
        self.out_arg_types(&p.prim_types);
        self.out_int_seq(EL_VISIBLE, &p.visible);
        if let Some(e) = &p.expansion {
            self.o.el_start0(EL_EXPANSION);
            self.out_type(e);
            self.o.el_end(EL_EXPANSION);
        }
        self.o.el_end(EL_PATTERN);
    }
}

// ---------------------------------------------------------------------
// The readers of InVRFFileObj that only the checker stage uses (the
// article's .xml); In_Type and In_ConjFormula are above (`s.vrf`).

/// GetPosAttrs
pub fn get_pos_attrs(s: &MizXInStream) -> Position {
    Position {
        line: s.get_int_attr(AT_LINE),
        col: s.get_int_attr(AT_COL),
    }
}

impl Kernel {
    /// The beginning of the InVRFFileObj.In_?Cluster readers: aid, nr;
    /// None for an ErrorCluster (a nil cluster), which is skipped
    fn in_vrf_cluster_head(&mut self, s: &mut MizXInStream) -> Option<(Vec<u8>, i32)> {
        let aid = s.get_attr(AT_AID);
        let nr = s.get_int_attr(AT_NR);
        s.next_element_state();
        if s.el_is(EL_ERROR_CLUSTER) {
            s.accept_end_state();
            s.accept_end_state();
            s.next_element_state();
            return None;
        }
        Some((aid, nr))
    }

    /// InVRFFileObj.In_RCluster (both clusters of the consequent read)
    pub fn in_vrf_rcluster(&mut self, s: &mut MizXInStream) -> Option<RCluster> {
        let (article, abs_nr) = self.in_vrf_cluster_head(s)?;
        let primaries = self.in_arg_types(s);
        let cluster_type = self.in_type(s);
        let lower = self.in_attr_coll(s);
        let upper = RefCell::new(self.in_attr_coll(s));
        assert_end(s);
        s.next_element_state();
        Some(RCluster {
            abs_nr,
            article,
            primaries,
            consequent: ClusterRec { lower, upper },
            cluster_type,
        })
    }

    /// InVRFFileObj.In_CCluster
    pub fn in_vrf_ccluster(&mut self, s: &mut MizXInStream) -> Option<CCluster> {
        let (article, abs_nr) = self.in_vrf_cluster_head(s)?;
        let primaries = self.in_arg_types(s);
        let antecedent = self.in_attr_coll(s);
        let cluster_type = self.in_type(s);
        let lower = self.in_attr_coll(s);
        let upper = RefCell::new(self.in_attr_coll(s));
        assert_end(s);
        s.next_element_state();
        Some(CCluster {
            abs_nr,
            article,
            primaries,
            antecedent,
            consequent: ClusterRec { lower, upper },
            cluster_type,
        })
    }

    /// InVRFFileObj.In_FCluster
    pub fn in_vrf_fcluster(&mut self, s: &mut MizXInStream) -> Option<FCluster> {
        let (article, abs_nr) = self.in_vrf_cluster_head(s)?;
        let primaries = self.in_arg_types(s);
        let cluster_term = self.in_term(s);
        let lower = self.in_attr_coll(s);
        let upper = RefCell::new(self.in_attr_coll(s));
        let cluster_type = if s.el_is(EL_TYP) {
            Some(self.in_type(s))
        } else {
            None
        };
        assert_end(s);
        s.next_element_state();
        Some(FCluster {
            abs_nr,
            article,
            primaries,
            consequent: ClusterRec { lower, upper },
            cluster_term,
            cluster_type,
        })
    }

    /// InVRFFileObj.In_Identify: None for an ErrorIdentify
    pub fn in_vrf_identify(&mut self, s: &mut MizXInStream) -> Option<Identify> {
        xml_assert(s.el_is(EL_IDENTIFY));
        let article = s.get_attr(AT_AID);
        let abs_nr = s.get_int_attr(AT_NR);
        let kind = *s
            .get_attr(AT_CONSTR_KIND)
            .first()
            .expect("GetAttr(atConstrKind)[1] of an empty string");
        s.next_element_state();
        if s.el_is(EL_ERROR_IDENTIFY) {
            s.accept_end_state();
            s.accept_end_state();
            s.next_element_state();
            return None;
        }
        let primary_list = self.in_type_list(s);
        let pattern = match kind {
            IK_TRM_FUNCTOR => {
                let l = self.in_term(s);
                let r = self.in_term(s);
                [IdPattern::Trm(l), IdPattern::Trm(r)]
            }
            IK_FRM_ATTR | IK_FRM_PRED => {
                let l = self.in_formula(s);
                let r = self.in_formula(s);
                [IdPattern::Frm(l), IdPattern::Frm(r)]
            }
            k => panic!("In_Identify: constrkind {k} (uninitialized patterns in Pascal)"),
        };
        let eq_args = self.in_int_rel(s, EL_EQ_ARGS);
        assert_end(s);
        s.next_element_state();
        Some(Identify {
            abs_nr,
            article,
            constr_kind: kind,
            primary_list,
            pattern,
            eq_args,
        })
    }

    /// InVRFFileObj.In_Reduction: None for an ErrorReduction
    pub fn in_vrf_reduction(&mut self, s: &mut MizXInStream) -> Option<Reduction> {
        xml_assert(s.el_is(EL_REDUCTION));
        let article = s.get_attr(AT_AID);
        let abs_nr = s.get_int_attr(AT_NR);
        s.next_element_state();
        if s.el_is(EL_ERROR_REDUCTION) {
            s.accept_end_state();
            s.accept_end_state();
            s.next_element_state();
            return None;
        }
        let primary_list = self.in_type_list(s);
        let l = self.in_term(s);
        let r = self.in_term(s);
        assert_end(s);
        s.next_element_state();
        Some(Reduction {
            abs_nr,
            article,
            primary_list,
            terms: [l, r],
        })
    }

    /// InVRFFileObj.In_PropertyReg
    pub fn in_vrf_property_reg(&mut self, s: &mut MizXInStream) -> PropertyReg {
        self.in_property_reg(s)
    }

    /// InVRFFileObj.In_Constructor1
    pub fn in_vrf_constructor1(&mut self, s: &mut MizXInStream) -> Constr {
        self.in_constructor1(s)
    }

    /// InVRFFileObj.In_Pattern (LocArgTyp\[k] is the k-th type; in Pascal
    /// a pointer into the pattern, which the preparator disposes)
    pub fn in_vrf_pattern(&mut self, s: &mut MizXInStream) -> Pattern {
        self.in_pattern(s)
    }

    /// InVRFFileObj.In_TypeList
    pub fn in_vrf_type_list(&mut self, s: &mut MizXInStream) -> Vec<Typ> {
        self.in_type_list(s)
    }

    /// InVRFFileObj.In_Definiens (In_TypeColl: LocArgTyp is not set)
    pub fn in_vrf_definiens(&mut self, s: &mut MizXInStream) -> Definiens {
        xml_assert(s.el_is(EL_DEFINIENS));
        let (mut kind, mut nr) = (0u8, 0i32);
        s.get_lexem_attrs(AT_CONSTR_KIND, AT_CONSTR_NR, &mut kind, &mut nr);
        let article = s.get_attr(AT_AID);
        let def_nr = s.get_int_attr(AT_DEF_NR);
        s.next_element_state();
        let primary_list = self.in_type_list(s);
        let essentials = self.in_int_seq(s, EL_ESSENTIALS);
        let assum = if is_frm_el(s.el()) {
            self.in_formula(s)
        } else {
            new_verum()
        };
        let definiens = self.in_def(s);
        assert_end(s);
        s.next_element_state();
        Definiens {
            constr_kind: kind,
            constr_nr: nr,
            def_nr,
            article,
            primary_list,
            lab_id: 0,
            essentials,
            assumptions: Some(assum),
            definiens,
        }
    }
}

/// InVRFFileObj.In_Inference. For an ErrorInf, nPos is not set (heap
/// garbage in Pascal; the default position here).
pub fn in_inference(s: &mut MizXInStream) -> Inference {
    let mut inf = Inference::default();
    xml_assert(s.el_is(EL_BY) || s.el_is(EL_FROM) || s.el_is(EL_ERROR_INF));
    if s.el_is(EL_ERROR_INF) {
        inf.infer_sort = IK_ERROR;
        s.accept_end_state();
        s.next_element_state();
        return inf;
    }
    if s.el_is(EL_BY) {
        inf.infer_sort = IK_INF_BY;
        if let Some(l) = s.get_opt_attr(AT_LINKED) {
            inf.linked = l == b"true";
        }
    } else {
        inf.infer_sort = IK_INF_FROM;
        inf.sch_file_nr = s.get_int_attr(AT_ARTICLE_NR);
        inf.scheme_nr = s.get_int_attr(AT_NR);
    }
    inf.pos = get_pos_attrs(s);
    s.next_element_state();
    while !s.at_end() {
        xml_assert(s.el_is(EL_REF));
        let kind = s.get_opt_attr(AT_KIND);
        let nr = s.get_int_attr(AT_NR);
        let r = match kind {
            None => {
                let pos = get_pos_attrs(s);
                Reference::Private {
                    lab_nr: nr,
                    lab_id: 0,
                    pos,
                }
            }
            Some(k) => {
                let article_nr = s.get_int_attr(AT_ARTICLE_NR);
                let pos = get_pos_attrs(s);
                if k[0] == b'T' {
                    Reference::Theorem {
                        article_nr,
                        theo_nr: nr,
                        pos,
                    }
                } else {
                    Reference::Definition {
                        article_nr,
                        def_nr: nr,
                        pos,
                    }
                }
            }
        };
        s.accept_end_state();
        s.next_element_state();
        inf.references.push(r);
    }
    s.next_element_state();
    inf
}

impl Kernel {
    /// InVRFFileObj.In_IterStep
    pub fn in_iter_step(&mut self, s: &mut MizXInStream) -> IterStep {
        xml_assert(s.el_is(EL_ITER_STEP));
        s.next_element_state();
        let equated_trm = self.in_term(s);
        let inference = in_inference(s);
        s.next_element_state();
        IterStep {
            inference,
            equated_trm,
        }
    }
}

/// InVRFFileObj.In_NatFunc (the pairs are not needed)
pub fn in_nat_func(s: &mut MizXInStream, el: &[u8]) -> Vec<(i32, i32)> {
    xml_assert(s.el_is(el));
    let mut f = Vec::new();
    s.next_element_state();
    while !s.at_end() {
        xml_assert(s.el_is(EL_PAIR));
        f.push((s.get_int_attr(AT_X), s.get_int_attr(AT_Y)));
        s.accept_end_state();
        s.next_element_state();
    }
    s.next_element_state();
    f
}

/// InVRFFileObj.In_EndPos
pub fn in_end_pos(s: &mut MizXInStream) -> Position {
    xml_assert(s.el_is(EL_END_POSITION));
    let p = get_pos_attrs(s);
    s.accept_end_state();
    s.next_element_state();
    p
}

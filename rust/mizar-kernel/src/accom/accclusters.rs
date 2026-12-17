// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The clusters of Accomodate (acc_han: ProcessClusters; inlibr:
//! TransMMLCluster, TransMMLTypeColl and the Accessible* functions;
//! impobjs: ImpClustersObj.GetClusters): the .ecl.

use super::accconstr::{get_constr_names, ConstrState, RunTimeError};
use super::envhan::{DirectiveKind, EnvironmentDescr};
use crate::correl::*;
use crate::enums::ConstructorsKind as K;
use crate::inout::{xml_assert, MizXInStream};
use crate::lexicon::*;
use crate::runtime::console::logln;
use crate::xmldict::*;
use crate::Kernel;
use std::cell::RefCell;

/// A cluster of a .dcl (In_Cluster)
enum ImpCluster {
    R(RCluster),
    F(FCluster),
    C(CCluster),
}

/// ImpClustersObj.GetClusters: the signature and the clusters (in the
/// file order); an empty path gives nothing
fn read_dcl(path: Option<&str>) -> (Vec<Vec<u8>>, Vec<ImpCluster>) {
    let Some(path) = path else {
        return (Vec::new(), Vec::new());
    };
    let mut s = MizXInStream::open_mml(crate::driver::read(path));
    s.next_element_state();
    xml_assert(s.el_is(EL_REGISTRATIONS));
    s.next_element_state();
    let names = get_constr_names(&mut s);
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
    (names, cls)
}

/// The result of ProcessClusters
pub struct Clusters {
    /// The .ecl
    pub ecl: Vec<u8>,
    /// gAccRegistrations: per registrations directive, whether a cluster
    /// of it had accessible primaries and type (809/831 later)
    pub acc_registrations: Vec<bool>,
}

impl ConstrState {
    /// TransMMLCluster
    fn trans_cluster(&self, c: &mut AttrCollection) {
        for a in &mut c.items {
            a.nr = self.tv(K::Attribute, a.nr);
            for x in &mut a.args {
                self.trans_term(x);
            }
        }
    }

    pub(super) fn trans_type_coll(&self, l: &mut [Typ]) {
        for t in l {
            self.trans_type(t);
        }
    }

    fn accessible_term_list(&self, l: &[Trm]) -> bool {
        l.iter().all(|t| self.accessible_term(t))
    }

    pub(super) fn accessible_type_coll(&self, l: &[Typ]) -> bool {
        l.iter().all(|t| self.accessible_type(t))
    }

    /// AccessibleCluster
    fn accessible_cluster(&self, c: &AttrCollection) -> bool {
        c.items
            .iter()
            .all(|a| self.is_chosen(K::Attribute, a.nr) && self.accessible_term_list(&a.args))
    }

    /// AccessibleType (false for a sort other than a mode or a structure)
    pub(super) fn accessible_type(&self, t: &Typ) -> bool {
        if !self.accessible_cluster(&t.lower) {
            return false;
        }
        match t.sort {
            IK_TYP_STRUCT => {
                self.is_chosen(K::StructMode, t.mod_nr) && self.accessible_term_list(&t.args)
            }
            IK_TYP_MODE => self.is_chosen(K::Mode, t.mod_nr) && self.accessible_term_list(&t.args),
            _ => false,
        }
    }

    /// AccessibleFormula (of a flex conjunction only the two original
    /// formulas)
    pub(super) fn accessible_formula(&self, f: &Frm) -> bool {
        match (f.sort, &f.kind) {
            (IK_FRM_NEG, FrmKind::Neg { arg }) => self.accessible_formula(arg),
            (IK_FRM_CONJ, FrmKind::Conj { conjuncts }) => {
                conjuncts.iter().all(|c| self.accessible_formula(c))
            }
            (IK_FRM_SCH_PRED, FrmKind::Pred { args, .. }) => self.accessible_term_list(args),
            (IK_FRM_ATTR, FrmKind::Pred { nr, args }) => {
                self.is_chosen(K::Attribute, *nr) && self.accessible_term_list(args)
            }
            (IK_FRM_PRED, FrmKind::Pred { nr, args }) => {
                self.is_chosen(K::Predicate, *nr) && self.accessible_term_list(args)
            }
            (IK_FRM_UNIV, FrmKind::Univ { typ, scope, .. }) => {
                self.accessible_type(typ) && self.accessible_formula(scope)
            }
            (IK_FRM_QUAL, FrmKind::Qual { trm, typ }) => {
                self.accessible_term(trm) && self.accessible_type(typ)
            }
            (
                IK_FRM_FLEX_CONJ,
                FrmKind::Flex {
                    left_orig,
                    right_orig,
                    ..
                },
            ) => self.accessible_formula(left_orig) && self.accessible_formula(right_orig),
            (IK_FRM_VERUM | IK_ERROR, _) => true,
            (s, _) => panic!("RunTimeError 2207: AccessibleFormula of sort {s}"),
        }
    }

    /// AccessibleTerm
    pub(super) fn accessible_term(&self, t: &Trm) -> bool {
        match (t.sort, &t.kind) {
            (IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_NUMERAL | IK_TRM_IT, _) => true,
            (IK_TRM_SCH_FUNC, TrmKind::Func { args, .. }) => self.accessible_term_list(args),
            (
                s @ (IK_TRM_FUNCTOR | IK_TRM_AGGREG | IK_TRM_SELECTOR),
                TrmKind::Func { nr, args },
            ) => {
                self.is_chosen(crate::enums::constructor_kind(s), *nr)
                    && self.accessible_term_list(args)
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
                self.accessible_type_coll(lambda_args)
                    && self.accessible_term(scope)
                    && self.accessible_formula(compr)
            }
            (IK_TRM_CHOICE, TrmKind::Choice { typ }) => self.accessible_type(typ),
            (s, _) => panic!("RunTimeError 2208: AccessibleTerm of sort {s}"),
        }
    }

    /// ProcessClusters: the clusters of the registrations directives, the
    /// accessible ones in the .ecl (in the order of insertion: existential,
    /// functor, conditional). The numbers given to them are those of
    /// ProcessClusters: an existential cluster counts all the clusters of
    /// its .dcl, a functor or a conditional one only those of its kind.
    pub fn process_clusters(
        &mut self,
        env: &EnvironmentDescr,
        article_id: &[u8],
    ) -> Result<Clusters, RunTimeError> {
        let mut reg: Vec<RCluster> = Vec::new();
        let mut func: Vec<FCluster> = Vec::new();
        let mut cond: Vec<CCluster> = Vec::new();
        let dirs = env.dir(DirectiveKind::Registrations);
        logln("Registrations");
        let mut acc_registrations = vec![false; dirs.len()];
        for (i, d) in dirs.iter().enumerate() {
            let path = self.lib(&d.name, ".dcl");
            let (names, mut cls) = read_dcl(path.as_deref());
            if cls.is_empty() {
                continue;
            }
            self.cur_pos.set(d.pos);
            let mut acc_nbr = 0;
            self.init_dco_bases(path.as_deref(), &names)?;
            for c in &mut cls {
                match c {
                    ImpCluster::R(r) => {
                        self.trans_cluster(&mut r.consequent.lower);
                        self.trans_type_coll(&mut r.primaries);
                        self.trans_type(&mut r.cluster_type);
                    }
                    ImpCluster::F(f) => {
                        self.trans_cluster(&mut f.consequent.lower);
                        self.trans_type_coll(&mut f.primaries);
                        self.trans_term(&mut f.cluster_term);
                        if let Some(t) = &mut f.cluster_type {
                            self.trans_type(t);
                        }
                    }
                    ImpCluster::C(c) => {
                        self.trans_cluster(&mut c.antecedent);
                        self.trans_type_coll(&mut c.primaries);
                        self.trans_type(&mut c.cluster_type);
                        self.trans_cluster(&mut c.consequent.lower);
                    }
                }
            }
            let (mut reg_nr, mut fun_nr, mut cond_nr) = (0, 0, 0);
            let mut inacc_nbr = 0;
            for c in cls {
                reg_nr += 1;
                // the clusters not inserted go to label 1: the log of
                // their inaccessible constructors
                let rejected = match c {
                    ImpCluster::R(r) => {
                        if self.accessible_type_coll(&r.primaries)
                            && self.accessible_type(&r.cluster_type)
                        {
                            acc_nbr += 1;
                        }
                        if self.accessible_type_coll(&r.primaries)
                            && self.accessible_type(&r.cluster_type)
                            && self.accessible_cluster(&r.consequent.lower)
                        {
                            let lower = r.consequent.lower;
                            reg.push(RCluster {
                                abs_nr: reg_nr,
                                article: d.name.clone(),
                                primaries: r.primaries,
                                consequent: ClusterRec {
                                    upper: RefCell::new(lower.clone()),
                                    lower,
                                },
                                cluster_type: r.cluster_type,
                            });
                            None
                        } else {
                            Some(ImpCluster::R(r))
                        }
                    }
                    ImpCluster::F(f) => {
                        fun_nr += 1;
                        let mut ok = false;
                        if self.accessible_type_coll(&f.primaries)
                            && self.accessible_term(&f.cluster_term)
                        {
                            let ty_ok = f
                                .cluster_type
                                .as_ref()
                                .is_none_or(|t| self.accessible_type(t));
                            if ty_ok {
                                acc_nbr += 1;
                                ok = self.accessible_cluster(&f.consequent.lower);
                            }
                        }
                        if ok {
                            let lower = f.consequent.lower;
                            func.push(FCluster {
                                abs_nr: fun_nr,
                                article: d.name.clone(),
                                primaries: f.primaries,
                                consequent: ClusterRec {
                                    upper: RefCell::new(lower.clone()),
                                    lower,
                                },
                                cluster_term: f.cluster_term,
                                cluster_type: f.cluster_type,
                            });
                            None
                        } else {
                            Some(ImpCluster::F(f))
                        }
                    }
                    ImpCluster::C(c) => {
                        cond_nr += 1;
                        let mut ok = false;
                        if self.accessible_type_coll(&c.primaries)
                            && self.accessible_type(&c.cluster_type)
                        {
                            acc_nbr += 1;
                            ok = self.accessible_cluster(&c.antecedent)
                                && self.accessible_cluster(&c.consequent.lower);
                        }
                        if ok {
                            let lower = c.consequent.lower;
                            cond.push(CCluster {
                                abs_nr: cond_nr,
                                article: d.name.clone(),
                                primaries: c.primaries,
                                antecedent: c.antecedent,
                                consequent: ClusterRec {
                                    upper: RefCell::new(lower.clone()),
                                    lower,
                                },
                                cluster_type: c.cluster_type,
                            });
                            None
                        } else {
                            Some(ImpCluster::C(c))
                        }
                    }
                };
                let Some(c) = rejected else { continue };
                inacc_nbr += 1;
                if inacc_nbr == 1 {
                    logln("  Inaccessible Clusters");
                    logln("");
                }
                self.init_accessibility();
                match &c {
                    ImpCluster::R(r) => {
                        logln(&format!("   Existential Cluster: {}", reg.len()));
                        self.accessibility_typ_coll(&r.primaries);
                        self.accessibility_typ(&r.cluster_type);
                        self.accessibility_attributes(&r.consequent.lower);
                    }
                    ImpCluster::F(f) => {
                        logln(&format!("   Functor Cluster: {}", func.len()));
                        self.accessibility_typ_coll(&f.primaries);
                        self.accessibility_trm(&f.cluster_term);
                        self.accessibility_attributes(&f.consequent.lower);
                    }
                    ImpCluster::C(c) => {
                        logln(&format!("   Conditional Cluster: {}", cond.len()));
                        self.accessibility_typ_coll(&c.primaries);
                        self.accessibility_typ(&c.cluster_type);
                        self.accessibility_attributes(&c.consequent.lower);
                        self.accessibility_attributes(&c.antecedent);
                    }
                }
                self.oun_inaccessibility(env);
                self.init_accessibility();
                logln("");
            }
            if acc_nbr != 0 {
                acc_registrations[i] = true;
            }
            self.restore_dco_bases();
        }
        let mut f = self.env_file(EL_REGISTRATIONS, article_id);
        for c in &reg {
            f.out_rcluster(c);
        }
        for c in &func {
            f.out_fcluster(c);
        }
        for c in &cond {
            f.out_ccluster(c);
        }
        f.o.el_end(EL_REGISTRATIONS);
        Ok(Clusters {
            ecl: f.o.into_bytes(),
            acc_registrations,
        })
    }
}

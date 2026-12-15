// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/roundcl.pas: MCondClList, the conditional clusters
//! indexed by the attributes of their antecedents, and the rounding up of
//! a cluster (RoundUpCluster) by graph chasing.

use crate::correl::{
    attr_equals, comp_es_typ, inst_of_subst, reset_subst, AttrCollection, CCluster, CopyCtx,
    Tables, Typ,
};
use crate::limits::MAX_ATTR_NBR;
use crate::Kernel;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// MCondClList
#[derive(Debug)]
pub struct CondClList {
    pub items: Vec<Rc<CCluster>>,
    /// nAttrClusters[neg][adjusted attribute nr]: the (sorted) indices of
    /// the clusters with that attribute in the antecedent
    pub attr_clusters: [Vec<Vec<usize>>; 2],
    /// nInitClFire: the antecedent counts
    pub init_cl_fire: Vec<i32>,
    /// The (sorted) indices of the clusters with an empty antecedent: the
    /// first jobs of every RoundUpCluster (kept here, not recounted)
    pub init_jobs: Vec<usize>,
}

impl Default for CondClList {
    fn default() -> Self {
        CondClList {
            items: Vec::new(),
            attr_clusters: [
                vec![Vec::new(); MAX_ATTR_NBR + 1],
                vec![Vec::new(); MAX_ATTR_NBR + 1],
            ],
            init_cl_fire: Vec::new(),
            init_jobs: Vec::new(),
        }
    }
}

/// NatSet.InsertElem (sorted, no duplicates)
fn insert_elem(set: &mut Vec<usize>, x: usize) {
    if let Err(i) = set.binary_search(&x) {
        set.insert(i, x);
    }
}

impl CondClList {
    /// Insert (InsertExt + AddExtObject)
    pub fn insert(&mut self, tabs: &Tables, cl: CCluster) {
        let k = self.items.len();
        for a in &cl.antecedent.items {
            let nr = tabs.adjusted_attr_nr(a);
            assert!(
                (1..=MAX_ATTR_NBR as i32).contains(&nr),
                "nAttrClusters index {nr} out of range (no range check in Pascal)"
            );
            insert_elem(&mut self.attr_clusters[a.neg as usize][nr as usize], k);
        }
        self.init_cl_fire.push(cl.antecedent.items.len() as i32);
        if cl.antecedent.items.is_empty() {
            self.init_jobs.push(k);
        }
        self.items.push(Rc::new(cl));
    }
}

/// CountAdjAttrs: the counts of the adjusted attribute numbers, per
/// negation (NatFunc.Up)
fn count_adj_attrs(tabs: &Tables, clu: &AttrCollection) -> [BTreeMap<i32, i32>; 2] {
    let mut res = [BTreeMap::new(), BTreeMap::new()];
    for a in &clu.items {
        *res[a.neg as usize]
            .entry(tabs.adjusted_attr_nr(a))
            .or_insert(0) += 1;
    }
    res
}

impl Kernel {
    /// TryRounding: whether the conditional cluster applies to the
    /// cluster `cl` of `typ`; then its consequent is added to `cl` (which
    /// can become inconsistent).
    fn try_rounding(&mut self, cond: &CCluster, typ: &Typ, cl: &RefCell<AttrCollection>) -> bool {
        let mut result = false;
        if !self.tabs.typ_reachable(&cond.cluster_type, typ) {
            return false;
        }
        reset_subst(&mut self.subst);
        let applies =
            cond.antecedent
                .is_subset_of_es(&self.tabs, &mut self.subst, &cl.borrow(), true)
                && !cond
                    .consequent
                    .upper
                    .borrow()
                    .is_subset_of(&cl.borrow(), |a, b| attr_equals(&self.tabs, a, b));
        if applies {
            if let Some(l_typ) =
                self.tabs
                    .widening_of_ref(&cond.cluster_type, typ, self.bound_var_nbr)
            {
                if comp_es_typ(
                    &self.tabs,
                    &mut self.subst,
                    &cond.cluster_type,
                    &l_typ,
                    false,
                ) && cond.cluster_type.lower.is_subset_of_es(
                    &self.tabs,
                    &mut self.subst,
                    &l_typ.upper,
                    true,
                ) && self.check_loci_types(&cond.primaries)
                {
                    let snap = self.subst.clone();
                    let inst = inst_of_subst(&snap);
                    let mut ctx = CopyCtx::inst(&inst, self.bound_var_nbr);
                    cl.borrow_mut().enlarge_by(
                        &self.tabs,
                        &cond.consequent.upper.borrow(),
                        &mut ctx,
                    );
                    result = true;
                }
            }
        }
        reset_subst(&mut self.subst);
        result
    }

    /// MCondClList.RoundUpCluster(aCluster, aTyp): the conditional
    /// clusters are tried while the cluster is consistent, the one with
    /// the largest index first among those whose antecedent attributes
    /// have all been seen (lJobs); a cluster that adds attributes makes
    /// the clusters with them in the antecedent fire again.
    pub fn round_up_cluster(&mut self, cl: &RefCell<AttrCollection>, typ: &Typ) {
        let mut cl_fire = self.conditional_cluster.init_cl_fire.clone();
        let mut jobs: Vec<usize> = self.conditional_cluster.init_jobs.clone();
        let mut old: [BTreeMap<i32, i32>; 2] = [BTreeMap::new(), BTreeMap::new()];
        // HandleUsageAndFire
        let handle = |this: &Kernel,
                      cl_fire: &mut Vec<i32>,
                      jobs: &mut Vec<usize>,
                      old: &mut [BTreeMap<i32, i32>; 2]| {
            let new = count_adj_attrs(&this.tabs, &cl.borrow());
            for neg in 0..2 {
                for (&adj, &val) in &new[neg] {
                    if old[neg].get(&adj).is_none_or(|&o| o < val) {
                        let list = this.conditional_cluster.attr_clusters[neg]
                            .get(adj as usize)
                            .unwrap_or_else(|| panic!("nAttrClusters index {adj} out of range"));
                        for &k in list {
                            cl_fire[k] -= 1;
                            if cl_fire[k] <= 0 {
                                insert_elem(jobs, k);
                            }
                        }
                    }
                }
            }
            *old = new;
        };
        handle(self, &mut cl_fire, &mut jobs, &mut old);
        while cl.borrow().consistent {
            let Some(last) = jobs.pop() else { break };
            let cond = self.conditional_cluster.items[last].clone();
            if self.try_rounding(&cond, typ, cl) {
                handle(self, &mut cl_fire, &mut jobs, &mut old);
            }
        }
    }
}

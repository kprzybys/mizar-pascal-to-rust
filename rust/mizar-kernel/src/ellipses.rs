// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/ellipses.pas: ProcessEllipses (the flexary
//! conjunctions and disjunctions).
//!
//! Only what ProcessEllipses reaches is ported (ExpandFlex,
//! ExpandFlexAsTrue/False are for the checker).
//!
//! The Pascal TTermPair holds pointers to the term slots (`^TrmPtr`) of
//! the two copied formulas, through which the differing subterms are
//! finally replaced. Here a slot is a path of steps from the root of the
//! formula; since StartCollection and the subterm collections walk both
//! formulas in parallel with the same indices, one path addresses the
//! slot in both formulas. The pairs live in an arena (`Vec<TermPair>`)
//! and the collections (StartCollection, nArgs, PathsCollection,
//! ResultsCollection) hold indices into it; nPredPair is the index of
//! the parent pair.

use crate::correl::*;
use crate::lexicon::*;
use crate::Kernel;

/// Requirement ords not in builtin.rs: rqLessOrEqual (15), rqNatural (29)
const RQ_LESS_OR_EQUAL: usize = 15;
const RQ_NATURAL: usize = 29;
use crate::builtin::{RQ_EQUALS_TO, RQ_SET_MODE};

/// One step from a formula, type or term to one of its parts.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// NegArg
    Neg,
    /// Conjuncts.Items^[k]
    Conj(usize),
    /// QualTrm (a term slot)
    QualTrm,
    /// QualTyp
    QualTyp,
    /// PredArgs (of predicates, attributes, scheme and private
    /// predicates; a term slot)
    PredArg(usize),
    /// PredExp of a private predicate
    LocPredExp,
    /// Quantified
    UnivTyp,
    /// Scope
    UnivScope,
    /// nLeftOrigFrm, nRightOrigFrm
    FlexLeft,
    FlexRight,
    /// ModArgs (a term slot)
    TypArg(usize),
    /// LowerCluster^.Items[i]^.fAttrArgs[k], UpperCluster... (term slots)
    LowerArg(usize, usize),
    UpperArg(usize, usize),
    /// FuncArgs (also of private functors; a term slot)
    FuncArg(usize),
    /// ChoiceTyp^.ModArgs (a term slot)
    ChoiceArg(usize),
}

enum Node<'a> {
    F(&'a Frm),
    Y(&'a Typ),
    T(&'a Trm),
}

/// The term in the slot `path` of `f` (a nil dereference, or an index
/// past the end of a list, panics)
fn trm_at<'a>(f: &'a Frm, path: &[Step]) -> &'a Trm {
    let mut n = Node::F(f);
    for s in path {
        n = match (n, *s) {
            (Node::F(f), Step::Neg) => Node::F(f.neg_arg_ref()),
            (Node::F(f), Step::Conj(k)) => match &f.kind {
                FrmKind::Conj { conjuncts } => Node::F(&conjuncts[k]),
                _ => unreachable!(),
            },
            (Node::F(f), Step::QualTrm) => match &f.kind {
                FrmKind::Qual { trm, .. } => Node::T(trm),
                _ => unreachable!(),
            },
            (Node::F(f), Step::QualTyp) => match &f.kind {
                FrmKind::Qual { typ, .. } => Node::Y(typ),
                _ => unreachable!(),
            },
            (Node::F(f), Step::PredArg(k)) => Node::T(&f.pred().1[k]),
            (Node::F(f), Step::LocPredExp) => Node::F(f.pred_exp_ref()),
            (Node::F(f), Step::UnivTyp) => match &f.kind {
                FrmKind::Univ { typ, .. } => Node::Y(typ),
                _ => unreachable!(),
            },
            (Node::F(f), Step::UnivScope) => match &f.kind {
                FrmKind::Univ { scope, .. } => Node::F(scope),
                _ => unreachable!(),
            },
            (Node::F(f), Step::FlexLeft) => match &f.kind {
                FrmKind::Flex { left_orig, .. } => Node::F(left_orig),
                _ => unreachable!(),
            },
            (Node::F(f), Step::FlexRight) => match &f.kind {
                FrmKind::Flex { right_orig, .. } => Node::F(right_orig),
                _ => unreachable!(),
            },
            (Node::Y(y), Step::TypArg(k)) => Node::T(&y.args[k]),
            (Node::Y(y), Step::LowerArg(i, k)) => Node::T(&y.lower.items[i].args[k]),
            (Node::Y(y), Step::UpperArg(i, k)) => Node::T(&y.upper.items[i].args[k]),
            (Node::T(t), Step::FuncArg(k)) => Node::T(&t.func().1[k]),
            (Node::T(t), Step::ChoiceArg(k)) => match &t.kind {
                TrmKind::Choice { typ } => Node::T(&typ.args[k]),
                _ => unreachable!(),
            },
            _ => unreachable!("bad path step {s:?}"),
        };
    }
    match n {
        Node::T(t) => t,
        _ => unreachable!("a path to a non-term"),
    }
}

/// The term slot `path` of `f` for writing; None when a term on the way
/// has been replaced (by an earlier replacement of an enclosing slot), so
/// that in Pascal the slot belongs to a term no longer in the formula.
fn trm_at_mut<'a>(f: &'a mut Frm, path: &[Step]) -> Option<&'a mut Trm> {
    enum NodeMut<'a> {
        F(&'a mut Frm),
        Y(&'a mut Typ),
        T(&'a mut Trm),
    }
    let mut n = NodeMut::F(f);
    for s in path {
        n = match (n, *s) {
            (NodeMut::F(f), step) => match (&mut f.kind, step) {
                (FrmKind::Neg { arg }, Step::Neg) => NodeMut::F(arg),
                (FrmKind::Conj { conjuncts }, Step::Conj(k)) => NodeMut::F(conjuncts.get_mut(k)?),
                (FrmKind::Qual { trm, .. }, Step::QualTrm) => NodeMut::T(trm),
                (FrmKind::Qual { typ, .. }, Step::QualTyp) => NodeMut::Y(typ),
                (FrmKind::Pred { args, .. } | FrmKind::LocPred { args, .. }, Step::PredArg(k)) => {
                    NodeMut::T(args.get_mut(k)?)
                }
                (FrmKind::LocPred { exp, .. }, Step::LocPredExp) => NodeMut::F(exp),
                (FrmKind::Univ { typ, .. }, Step::UnivTyp) => NodeMut::Y(typ),
                (FrmKind::Univ { scope, .. }, Step::UnivScope) => NodeMut::F(scope),
                (FrmKind::Flex { left_orig, .. }, Step::FlexLeft) => NodeMut::F(left_orig),
                (FrmKind::Flex { right_orig, .. }, Step::FlexRight) => NodeMut::F(right_orig),
                _ => return None,
            },
            (NodeMut::Y(y), Step::TypArg(k)) => NodeMut::T(y.args.get_mut(k)?),
            (NodeMut::Y(y), Step::LowerArg(i, k)) => {
                NodeMut::T(y.lower.items.get_mut(i)?.args.get_mut(k)?)
            }
            (NodeMut::Y(y), Step::UpperArg(i, k)) => {
                NodeMut::T(y.upper.items.get_mut(i)?.args.get_mut(k)?)
            }
            (NodeMut::T(t), step) => match (&mut t.kind, step) {
                (TrmKind::Func { args, .. } | TrmKind::PrivFunc { args, .. }, Step::FuncArg(k)) => {
                    NodeMut::T(args.get_mut(k)?)
                }
                (TrmKind::Choice { typ }, Step::ChoiceArg(k)) => NodeMut::T(typ.args.get_mut(k)?),
                _ => return None,
            },
            _ => return None,
        };
    }
    match n {
        NodeMut::T(t) => Some(t),
        _ => None,
    }
}

fn with_step(path: &[Step], s: Step) -> Vec<Step> {
    let mut p = path.to_vec();
    p.push(s);
    p
}

/// TTermPair: nTerm1, nTerm2 (the slot `path` in both formulas), nArgs,
/// nPredPair
struct TermPair {
    path: Vec<Step>,
    args: Option<Vec<usize>>,
    pred: Option<usize>,
}

/// The state of the unit: the pairs and StartCollection,
/// PathsCollection, ResultsCollection, with the two copied formulas.
struct Ellipses<'a> {
    frm1: &'a Frm,
    frm2: &'a Frm,
    pairs: Vec<TermPair>,
    start: Vec<usize>,
    paths: Vec<usize>,
    results: Vec<Option<usize>>,
}

impl Ellipses<'_> {
    fn new_pair(&mut self, path: Vec<Step>, pred: Option<usize>) -> usize {
        self.pairs.push(TermPair {
            path,
            args: None,
            pred,
        });
        self.pairs.len() - 1
    }

    fn t1(&self, p: usize) -> &Trm {
        trm_at(self.frm1, &self.pairs[p].path)
    }

    fn t2(&self, p: usize) -> &Trm {
        trm_at(self.frm2, &self.pairs[p].path)
    }

    /// InsertTermsToStartCollection: the list of the first formula
    /// decides the length (a shorter second list is a nil dereference)
    fn insert_terms(&mut self, len1: usize, len2: usize, mk: impl Fn(usize) -> Vec<Step>) {
        for k in 0..len1 {
            assert!(k < len2, "InsertTermsToStartCollection: nil dereference");
            let p = self.new_pair(mk(k), None);
            self.start.push(p);
        }
    }

    /// CollectTermsFromAdjectives
    fn collect_adjs(&mut self, a1: &Attr, a2: &Attr, mk: impl Fn(usize) -> Vec<Step>) {
        if a1.nr == a2.nr && a1.neg == a2.neg {
            self.insert_terms(a1.args.len(), a2.args.len(), mk);
        }
    }

    /// CollectTermsFromTypes. Quirk: the attributes are paired by their
    /// position in the clusters (not by number); a second cluster shorter
    /// than the first is read past its end in Pascal (here a panic).
    fn collect_typ(&mut self, y1: &Typ, y2: &Typ, path: &[Step]) {
        if y1.sort != y2.sort {
            return;
        }
        if (y1.sort == IK_TYP_MODE || y1.sort == IK_TYP_STRUCT) && y1.mod_nr == y2.mod_nr {
            self.insert_terms(y1.args.len(), y2.args.len(), |k| {
                with_step(path, Step::TypArg(k))
            });
            for (i, a1) in y1.lower.items.iter().enumerate() {
                let a2 = y2
                    .lower
                    .items
                    .get(i)
                    .expect("CollectTermsFromTypes: Items past Count");
                self.collect_adjs(a1, a2, |k| with_step(path, Step::LowerArg(i, k)));
            }
            for (i, a1) in y1.upper.items.iter().enumerate() {
                let a2 = y2
                    .upper
                    .items
                    .get(i)
                    .expect("CollectTermsFromTypes: Items past Count");
                self.collect_adjs(a1, a2, |k| with_step(path, Step::UpperArg(i, k)));
            }
        }
    }

    /// CollectTermsFromFormulas. Quirk: no SkipLocPred (unlike
    /// EllipsesEqFrm), and conjunctions are paired by position with the
    /// count of the first one (a shorter second one, possible when
    /// EllipsesEqFrm flattened them, is read past its end in Pascal; here
    /// a panic).
    fn collect_frm(&mut self, f1: &Frm, f2: &Frm, path: &[Step]) {
        if f1.sort != f2.sort {
            return;
        }
        match (&f1.kind, &f2.kind) {
            (FrmKind::Neg { arg: a1 }, FrmKind::Neg { arg: a2 }) => {
                self.collect_frm(a1, a2, &with_step(path, Step::Neg))
            }
            (FrmKind::Conj { conjuncts: c1 }, FrmKind::Conj { conjuncts: c2 }) => {
                for (k, a) in c1.iter().enumerate() {
                    let b = c2
                        .get(k)
                        .expect("CollectTermsFromFormulas: Items past Count");
                    self.collect_frm(a, b, &with_step(path, Step::Conj(k)));
                }
            }
            (FrmKind::Qual { typ: y1, .. }, FrmKind::Qual { typ: y2, .. }) => {
                let p = self.new_pair(with_step(path, Step::QualTrm), None);
                self.start.push(p);
                self.collect_typ(y1, y2, &with_step(path, Step::QualTyp));
            }
            (FrmKind::Pred { args: a1, .. }, FrmKind::Pred { args: a2, .. })
                if matches!(f1.sort, IK_FRM_PRED | IK_FRM_SCH_PRED | IK_FRM_ATTR) =>
            {
                // Quirk: the predicate numbers are not compared
                self.insert_terms(a1.len(), a2.len(), |k| with_step(path, Step::PredArg(k)));
            }
            (
                FrmKind::LocPred {
                    args: a1, exp: e1, ..
                },
                FrmKind::LocPred {
                    args: a2, exp: e2, ..
                },
            ) => {
                self.insert_terms(a1.len(), a2.len(), |k| with_step(path, Step::PredArg(k)));
                self.collect_frm(e1, e2, &with_step(path, Step::LocPredExp));
            }
            (
                FrmKind::Univ {
                    typ: y1, scope: s1, ..
                },
                FrmKind::Univ {
                    typ: y2, scope: s2, ..
                },
            ) => {
                self.collect_typ(y1, y2, &with_step(path, Step::UnivTyp));
                self.collect_frm(s1, s2, &with_step(path, Step::UnivScope));
            }
            (
                FrmKind::Flex {
                    left_orig: l1,
                    right_orig: r1,
                    ..
                },
                FrmKind::Flex {
                    left_orig: l2,
                    right_orig: r2,
                    ..
                },
            ) => {
                self.collect_frm(l1, l2, &with_step(path, Step::FlexLeft));
                self.collect_frm(r1, r2, &with_step(path, Step::FlexRight));
            }
            _ if matches!(f1.sort, IK_FRM_VERUM | IK_FRM_THESIS | IK_ERROR) => {}
            _ => panic!(
                "RunTimeError 2610: CollectTermsFromFormulas of sort {}",
                f1.sort
            ),
        }
    }

    /// PrepareSubtermsCollection. Quirk: of choice terms only the
    /// arguments of the mode are paired (not the clusters: "klastry
    /// opracowac"); private functors are paired by their arguments.
    fn prepare_subterms(&mut self, p: usize) {
        let (t1, t2) = (self.t1(p), self.t2(p));
        let n = match t1.sort {
            IK_TRM_LOCUS | IK_TRM_BOUND | IK_TRM_CONSTANT | IK_TRM_INF_CONST | IK_TRM_EQ_CONST
            | IK_TRM_FREE_VAR | IK_TRM_LAMBDA_VAR | IK_TRM_NUMERAL | IK_TRM_FRAENKEL
            | IK_TRM_IT | IK_ERROR => return,
            IK_TRM_CHOICE => {
                if t1.sort != t2.sort {
                    return;
                }
                let (TrmKind::Choice { typ: y1 }, TrmKind::Choice { typ: y2 }) =
                    (&t1.kind, &t2.kind)
                else {
                    unreachable!()
                };
                if y1.mod_nr != y2.mod_nr {
                    return;
                }
                assert!(
                    y1.args.len() <= y2.args.len(),
                    "PrepareSubtermsCollection: nil dereference"
                );
                y1.args.len()
            }
            IK_TRM_SCH_FUNC | IK_TRM_AGGREG | IK_TRM_PRIV_FUNC | IK_TRM_SELECTOR
            | IK_TRM_FUNCTOR => {
                if t1.sort != t2.sort {
                    return;
                }
                let ((n1, a1), (n2, a2)) = (t1.func(), t2.func());
                if n1 != n2 {
                    return;
                }
                assert!(
                    a1.len() <= a2.len(),
                    "PrepareSubtermsCollection: nil dereference"
                );
                a1.len()
            }
            s => panic!("RunTimeError 2150: PrepareSubtermsCollection of sort {s}"),
        };
        let choice = t1.sort == IK_TRM_CHOICE;
        let mut args = Vec::with_capacity(n);
        for k in 0..n {
            let step = if choice {
                Step::ChoiceArg(k)
            } else {
                Step::FuncArg(k)
            };
            let path = with_step(&self.pairs[p].path, step);
            args.push(self.new_pair(path, Some(p)));
        }
        self.pairs[p].args = Some(args.clone());
        for a in args {
            self.prepare_subterms(a);
        }
    }

    /// PreparePathsCollection: the leaves (pairs without nArgs) whose
    /// terms differ (StrictEqTrm)
    fn prepare_paths(&mut self, tabs: &Tables, coll: &[usize]) {
        for &p in coll {
            if let Some(args) = &self.pairs[p].args {
                let args = args.clone();
                self.prepare_paths(tabs, &args);
            } else if !strict_eq_trm(tabs, self.t1(p), self.t2(p)) {
                self.paths.push(p);
            }
        }
    }

    /// PrepareStructure
    fn prepare_structure(&mut self, tabs: &Tables) {
        for i in 0..self.start.len() {
            self.prepare_subterms(self.start[i]);
        }
        let start = self.start.clone();
        self.prepare_paths(tabs, &start);
        // ResultsCollection^.Count:=PathsCollection^.Count (the items
        // are set by FindDifference before they are read)
        self.results = vec![None; self.paths.len()];
    }
}

impl Kernel {
    /// NewNaturalCluster: the cluster {natural}
    fn new_natural_cluster(&self) -> AttrCollection {
        let mut c = AttrCollection::new();
        c.insert_attr(&self.tabs, self.tabs.rq(RQ_NATURAL), 1, Vec::new());
        c
    }

    /// HasNaturalAdjective (GetTrmType may insert the term into
    /// gTermCollection)
    fn has_natural_adjective(&mut self, t: &Trm) -> bool {
        let nat = self.new_natural_cluster();
        let typ = self.get_trm_type(t);
        let tabs = &self.tabs;
        nat.is_subset_of(&typ.upper, |a, b| strict_eq_attr(tabs, a, b))
    }

    /// ComparePairs: all four terms natural (evaluated left to right,
    /// with short-circuit, as GetTrmType has side effects) and the
    /// corresponding terms strictly equal
    fn compare_pairs(&mut self, e: &Ellipses, p0: usize, p: usize) -> bool {
        if !(self.has_natural_adjective(e.t1(p0))
            && self.has_natural_adjective(e.t2(p0))
            && self.has_natural_adjective(e.t1(p))
            && self.has_natural_adjective(e.t2(p)))
        {
            return false;
        }
        strict_eq_trm(&self.tabs, e.t1(p0), e.t1(p)) && strict_eq_trm(&self.tabs, e.t2(p0), e.t2(p))
    }

    /// FindDifference: the first ancestor (or itself) of the first path
    /// such that every other path has an ancestor (or itself, nearest
    /// first) with the same natural terms; ResultsCollection gets the
    /// pairs found. Nil when there are no paths or no such ancestor.
    fn find_difference(&mut self, e: &mut Ellipses) -> Option<usize> {
        let mut ok = true;
        if e.paths.is_empty() {
            return None;
        }
        let mut p0 = Some(e.paths[0]);
        e.results[0] = p0;
        while let Some(q0) = p0 {
            for a in 1..e.paths.len() {
                ok = false;
                let mut p = Some(e.paths[a]);
                while let Some(q) = p {
                    if self.compare_pairs(e, q0, q) {
                        e.results[a] = Some(q);
                        ok = true;
                        break;
                    }
                    p = e.pairs[q].pred;
                }
                if !ok {
                    break;
                }
            }
            if ok {
                break; // different differences
            }
            p0 = e.pairs[q0].pred;
            e.results[0] = p0;
        }
        p0
    }

    /// ProcessEllipses: the flexary conjunction (`conj`) or disjunction
    /// of `f1` and `f2` (the analyzed arguments).
    pub fn process_ellipses(&mut self, f1: Frm, f2: Frm, conj: bool) -> Frm {
        if f1.sort == IK_ERROR || f2.sort == IK_ERROR {
            self.err_imm(280); // incorrect arguments
            return new_incor_frm();
        }
        if self.tabs.rq(RQ_NATURAL) == 0 {
            self.err_imm(281); // requirements NUMERALS required
            return new_incor_frm();
        }
        if self.tabs.rq(RQ_LESS_OR_EQUAL) == 0 {
            self.err_imm(282); // requirements REAL required
            return new_incor_frm();
        }
        let mut frm1 = cp_frm(&f1);
        let frm2 = cp_frm(&f2);
        if strict_eq_frm(&self.tabs, &frm1, &frm2) {
            self.err_imm(283);
            return new_incor_frm();
        }
        if !ellipses_eq_frm(&self.tabs, &frm1, &frm2) {
            self.err_imm(284); // different shapes of formulas
            return new_incor_frm();
        }
        let mut e = Ellipses {
            frm1: &frm1,
            frm2: &frm2,
            pairs: Vec::new(),
            start: Vec::new(),
            paths: Vec::new(),
            results: Vec::new(),
        };
        e.collect_frm(&frm1, &frm2, &[]);
        e.prepare_structure(&self.tabs);
        let Some(pair) = self.find_difference(&mut e) else {
            self.err_imm(285); // too many differences
            return new_incor_frm();
        };
        if !self.has_natural_adjective(e.t1(pair)) {
            self.err_imm(286); // natural missing in left guard
            return new_incor_frm();
        } else if !self.has_natural_adjective(e.t2(pair)) {
            self.err_imm(287); // natural missing in right guard
            return new_incor_frm();
        }
        let left_guard = copy_term(e.t1(pair), &mut CopyCtx::plain(self.bound_var_nbr));
        let right_guard = copy_term(e.t2(pair), &mut CopyCtx::plain(self.bound_var_nbr));

        let loci_nr = self.bound_var_nbr + 1; // gLociNr

        // The slots of ResultsCollection get the locus gLociNr, in order.
        // When a slot lies inside the term of an earlier replaced slot,
        // Pascal writes into the dropped term: no effect (trm_at_mut gives
        // None). The slots of the second copy are written in Pascal too,
        // but that copy is not used afterwards, so they are skipped.
        let result_paths: Vec<Vec<Step>> = e
            .results
            .iter()
            .map(|r| {
                e.pairs[r.expect("ResultsCollection item not set")]
                    .path
                    .clone()
            })
            .collect();
        drop(e);
        for path in &result_paths {
            if let Some(slot) = trm_at_mut(&mut frm1, path) {
                *slot = new_var_trm(IK_TRM_LOCUS, PLACE);
            }
        }

        // PASCAL-ERROR 14 (PASCAL_ERRORS.md): Pascal replaces only the
        // collected slots. The parts it does not collect (the expansion of
        // a private functor, an inner flexary formula with its expansion
        // and limits, the clusters of a choice term, a private predicate
        // against its expansion) kept the text of the left formula, so the
        // expansion did not speak of the right one. Here the whole body is
        // compared with the right formula: every difference must be the
        // pair of the limits and gets the variable, else error 285.
        {
            let g = Generalize {
                tabs: &self.tabs,
                left: &left_guard,
                right: &right_guard,
            };
            if !g.frm(&mut frm1, &frm2) {
                self.err_imm(285); // too many differences
                return new_incor_frm();
            }
        }

        // the type: natural set (both clusters {natural}), rounded up
        let mut typ = new_standard_typ(
            IK_TYP_MODE,
            self.new_natural_cluster(),
            self.new_natural_cluster(),
            self.tabs.rq(RQ_SET_MODE),
            Vec::new(),
        );
        self.typ_round_up(&mut typ);

        let leq = self.tabs.rq(RQ_LESS_OR_EQUAL);
        // t1 <= i, i <= t2 (PredFrmObj.Init: pattern number 0); the
        // expansion gets copies, the flexary formula the guard terms
        let left_guard_frm = new_pred_frm(
            IK_FRM_PRED,
            leq,
            vec![left_guard.clone(), new_var_trm(IK_TRM_LOCUS, PLACE)],
            0,
        );
        let right_guard_frm = new_pred_frm(
            IK_FRM_PRED,
            leq,
            vec![new_var_trm(IK_TRM_LOCUS, PLACE), right_guard.clone()],
            0,
        );

        let scope = if conj { new_neg(frm1) } else { frm1 };
        let mut expansion = new_expansion(
            typ,
            cp_frm(&left_guard_frm),
            cp_frm(&right_guard_frm),
            scope,
        );
        within_frm(&mut expansion, &mut |t: &mut Trm| inc_bound_var(t, loci_nr));
        // PASCAL-ERROR 9 (PASCAL_ERRORS.md): in Pascal every locus becomes
        // the new bound variable, also the arguments $1, $2... of a defpred
        within_frm(&mut expansion, &mut |t: &mut Trm| {
            loci_to_bound_var(t, loci_nr)
        });
        if conj {
            new_flex_frm(f1, f2, expansion, left_guard, right_guard)
        } else {
            new_neg(new_flex_frm(
                new_neg(f1),
                new_neg(f2),
                expansion,
                left_guard,
                right_guard,
            ))
        }
    }
}

/// The limits L and R of a flex-conjunction read from the library, taken
/// again from its original formulas: the terms at the place where the
/// expansion has its variable. Two files of the library as distributed,
/// flexary1.the and eulrpart.the, have limits with wrong numbers of bound
/// variables (written by an older exporter; `PASCAL_ERRORS.md`, "Files of
/// the library"). A formula of another shape is left as it is.
pub fn correct_limits(
    tabs: &Tables,
    (left_orig, right_orig): (&Frm, &Frm),
    (left_trm, right_trm): (&mut Trm, &mut Trm),
    expansion: &mut Frm,
) {
    let FrmKind::Univ { scope, .. } = &mut expansion.kind else {
        return;
    };
    let FrmKind::Neg { arg } = &mut scope.kind else {
        return;
    };
    let FrmKind::Conj { conjuncts } = &mut arg.kind else {
        return;
    };
    if conjuncts.len() < 3 {
        return;
    }
    let (guards, body) = conjuncts.split_at_mut(2);
    let FrmKind::Pred { args: upper, .. } = &guards[1].kind else {
        return;
    };
    let Some(v) = upper
        .first()
        .filter(|t| t.sort == IK_TRM_BOUND)
        .map(|t| t.var_nr())
    else {
        return;
    };
    for (orig, trm, guard, arg) in [(left_orig, left_trm, 0, 0), (right_orig, right_trm, 1, 1)] {
        let neg = new_neg(cp_frm(orig));
        let orig_body = match &neg.kind {
            FrmKind::Conj { conjuncts } => &conjuncts[..],
            _ => std::slice::from_ref(&neg),
        };
        if orig_body.len() != body.len() {
            continue;
        }
        let Some(limit) = body
            .iter()
            .zip(orig_body)
            .find_map(|(b, o)| place_in_frm(b, o, v))
        else {
            continue;
        };
        if !strict_eq_trm(tabs, limit, trm) {
            *trm = limit.clone();
        }
        let mut limit = limit.clone();
        within_trm(&mut limit, &mut |t: &mut Trm| inc_bound_var(t, v));
        if let FrmKind::Pred { args, .. } = &mut guards[guard].kind {
            if args.len() == 2 && !strict_eq_trm(tabs, &limit, &args[arg]) {
                args[arg] = limit;
            }
        }
    }
}

/// The term of `o` at the first place where `b`, of the same shape, has
/// the bound variable `v`
fn place_in_frm<'a>(b: &Frm, o: &'a Frm, v: i32) -> Option<&'a Trm> {
    if b.sort != o.sort {
        return None;
    }
    match (&b.kind, &o.kind) {
        (FrmKind::Neg { arg: a }, FrmKind::Neg { arg: c }) => place_in_frm(a, c, v),
        (FrmKind::Conj { conjuncts: a }, FrmKind::Conj { conjuncts: c }) if a.len() == c.len() => {
            a.iter().zip(c).find_map(|(x, y)| place_in_frm(x, y, v))
        }
        (FrmKind::Pred { args: a, .. }, FrmKind::Pred { args: c, .. })
        | (FrmKind::LocPred { args: a, .. }, FrmKind::LocPred { args: c, .. }) => {
            place_in_list(a, c, v)
        }
        (FrmKind::Qual { trm: a, .. }, FrmKind::Qual { trm: c, .. }) => place_in_trm(a, c, v),
        (FrmKind::Univ { scope: a, .. }, FrmKind::Univ { scope: c, .. }) => place_in_frm(a, c, v),
        _ => None,
    }
}

fn place_in_list<'a>(b: &[Trm], o: &'a [Trm], v: i32) -> Option<&'a Trm> {
    if b.len() != o.len() {
        return None;
    }
    b.iter().zip(o).find_map(|(x, y)| place_in_trm(x, y, v))
}

fn place_in_trm<'a>(b: &Trm, o: &'a Trm, v: i32) -> Option<&'a Trm> {
    if b.sort == IK_TRM_BOUND && b.var_nr() == v {
        return Some(o);
    }
    if b.sort != o.sort {
        return None;
    }
    match (&b.kind, &o.kind) {
        (TrmKind::Func { args: a, .. }, TrmKind::Func { args: c, .. })
        | (TrmKind::PrivFunc { args: a, .. }, TrmKind::PrivFunc { args: c, .. }) => {
            place_in_list(a, c, v)
        }
        _ => None,
    }
}

/// The body of the expansion (`b`, a copy of the left formula with the
/// variable already at the collected places) against the right formula:
/// all parts are walked, also those that ProcessEllipses does not collect.
struct Generalize<'a> {
    tabs: &'a Tables,
    left: &'a Trm,
    right: &'a Trm,
}

impl Generalize<'_> {
    fn is_place(t: &Trm) -> bool {
        t.sort == IK_TRM_LOCUS && t.var_nr() == PLACE
    }

    fn trm(&self, b: &mut Trm, r: &Trm) -> bool {
        if Self::is_place(b) {
            return strict_eq_trm(self.tabs, r, self.right);
        }
        if strict_eq_trm(self.tabs, b, self.left) && strict_eq_trm(self.tabs, r, self.right) {
            *b = new_var_trm(IK_TRM_LOCUS, PLACE);
            return true;
        }
        if strict_eq_trm(self.tabs, b, r) {
            return true;
        }
        // a private functor against another term: its expansion
        let same_priv = match (&b.kind, &r.kind) {
            (
                TrmKind::PrivFunc {
                    nr: n1, args: a1, ..
                },
                TrmKind::PrivFunc {
                    nr: n2, args: a2, ..
                },
            ) => n1 == n2 && a1.len() == a2.len(),
            _ => false,
        };
        if !same_priv {
            if let TrmKind::PrivFunc { exp, .. } = &r.kind {
                return self.trm(b, exp);
            }
            if let TrmKind::PrivFunc { exp, .. } = &mut b.kind {
                let e = std::mem::replace(&mut **exp, new_var_trm(IK_TRM_LOCUS, PLACE));
                *b = e;
                return self.trm(b, r);
            }
        }
        if b.sort != r.sort {
            return false;
        }
        match (&mut b.kind, &r.kind) {
            (TrmKind::Func { nr: n1, args: a1 }, TrmKind::Func { nr: n2, args: a2 }) => {
                n1 == n2 && self.list(a1, a2)
            }
            (
                TrmKind::PrivFunc {
                    args: a1, exp: e1, ..
                },
                TrmKind::PrivFunc {
                    args: a2, exp: e2, ..
                },
            ) => self.list(a1, a2) && self.trm(e1, e2),
            (TrmKind::Choice { typ: y1 }, TrmKind::Choice { typ: y2 }) => self.typ(y1, y2),
            _ => false,
        }
    }

    fn list(&self, b: &mut [Trm], r: &[Trm]) -> bool {
        b.len() == r.len() && b.iter_mut().zip(r).all(|(x, y)| self.trm(x, y))
    }

    fn cluster(&self, b: &mut AttrCollection, r: &AttrCollection) -> bool {
        b.items.len() == r.items.len()
            && b.items
                .iter_mut()
                .zip(&r.items)
                .all(|(x, y)| x.nr == y.nr && x.neg == y.neg && self.list(&mut x.args, &y.args))
    }

    fn typ(&self, b: &mut Typ, r: &Typ) -> bool {
        if b.sort != r.sort {
            return false;
        }
        if b.sort != IK_TYP_MODE && b.sort != IK_TYP_STRUCT {
            return true; // an error type
        }
        b.mod_nr == r.mod_nr
            && self.cluster(&mut b.lower, &r.lower)
            && self.cluster(&mut b.upper, &r.upper)
            && self.list(&mut b.args, &r.args)
    }

    fn frm(&self, b: &mut Frm, r: &Frm) -> bool {
        // a private predicate against another formula: its expansion
        let same_priv = match (&b.kind, &r.kind) {
            (
                FrmKind::LocPred {
                    nr: n1, args: a1, ..
                },
                FrmKind::LocPred {
                    nr: n2, args: a2, ..
                },
            ) => n1 == n2 && a1.len() == a2.len(),
            _ => false,
        };
        if !same_priv {
            if let FrmKind::LocPred { exp, .. } = &r.kind {
                return self.frm(b, exp);
            }
            if let FrmKind::LocPred { exp, .. } = &mut b.kind {
                let e = std::mem::replace(&mut **exp, new_incor_frm());
                *b = e;
                return self.frm(b, r);
            }
        }
        if b.sort != r.sort {
            return false;
        }
        match (&mut b.kind, &r.kind) {
            (FrmKind::Uniq, FrmKind::Uniq) => true,
            (FrmKind::Neg { arg: a1 }, FrmKind::Neg { arg: a2 }) => self.frm(a1, a2),
            (FrmKind::Conj { conjuncts: c1 }, FrmKind::Conj { conjuncts: c2 }) => {
                c1.len() == c2.len() && c1.iter_mut().zip(c2).all(|(x, y)| self.frm(x, y))
            }
            (FrmKind::Qual { trm: t1, typ: y1 }, FrmKind::Qual { trm: t2, typ: y2 }) => {
                self.trm(t1, t2) && self.typ(y1, y2)
            }
            (FrmKind::Pred { nr: n1, args: a1 }, FrmKind::Pred { nr: n2, args: a2 }) => {
                n1 == n2 && self.list(a1, a2)
            }
            (
                FrmKind::LocPred {
                    args: a1, exp: e1, ..
                },
                FrmKind::LocPred {
                    args: a2, exp: e2, ..
                },
            ) => self.list(a1, a2) && self.frm(e1, e2),
            (
                FrmKind::Univ {
                    typ: y1, scope: s1, ..
                },
                FrmKind::Univ {
                    typ: y2, scope: s2, ..
                },
            ) => self.typ(y1, y2) && self.frm(s1, s2),
            (
                FrmKind::Flex {
                    left_orig: l1,
                    right_orig: r1,
                    left_trm: lt1,
                    right_trm: rt1,
                    expansion: e1,
                },
                FrmKind::Flex {
                    left_orig: l2,
                    right_orig: r2,
                    left_trm: lt2,
                    right_trm: rt2,
                    expansion: e2,
                },
            ) => {
                self.frm(l1, l2)
                    && self.frm(r1, r2)
                    && self.trm(lt1, lt2)
                    && self.trm(rt1, rt2)
                    && self.frm(e1, e2)
            }
            _ => false,
        }
    }
}

/// NewExpansion: for x being fTyp holds not (fLeftGuardFrm &
/// fRightGuardFrm & fFrm)
fn new_expansion(typ: Typ, left_guard: Frm, right_guard: Frm, f: Frm) -> Frm {
    new_univ(typ, new_neg(new_conj(new_conj(left_guard, right_guard), f)))
}

/// IncBoundVar
fn inc_bound_var(t: &mut Trm, loci_nr: i32) {
    if t.sort == IK_TRM_BOUND {
        let nr = t.var_nr_mut();
        if *nr >= loci_nr {
            *nr += 1;
        }
    }
}

/// The number of the locus that marks the places of the new variable; no
/// argument has it
const PLACE: i32 = i32::MAX;

/// LociToBoundVar
fn loci_to_bound_var(t: &mut Trm, loci_nr: i32) {
    if t.sort == IK_TRM_LOCUS && t.var_nr() == PLACE {
        t.sort = IK_TRM_BOUND;
        *t.var_nr_mut() = loci_nr;
    }
}

/// EllipsesEqAttr: the numbers and the negations (not the arguments)
fn ellipses_eq_attr(a1: &Attr, a2: &Attr) -> bool {
    a1.nr == a2.nr && a1.neg == a2.neg
}

/// EllipsesEqTyp: the modes and the clusters (EllipsesEqAttr), not the
/// arguments
pub fn ellipses_eq_typ(t1: &Typ, t2: &Typ) -> bool {
    if t1.sort != t2.sort {
        return false;
    }
    match t1.sort {
        IK_TYP_MODE | IK_TYP_STRUCT => {
            t1.mod_nr == t2.mod_nr && equal_clusters(t1, t2, ellipses_eq_attr)
        }
        IK_ERROR => true,
        s => panic!("RunTimeError 2004: EllipsesEqTyp of sort {s}"),
    }
}

/// EllipsesEqFrm: the shapes of the formulas (no terms are compared;
/// flexary formulas without their expansions)
pub fn ellipses_eq_frm(tabs: &Tables, f1: &Frm, f2: &Frm) -> bool {
    let f1 = skip_loc_pred(f1);
    let f2 = skip_loc_pred(f2);
    if f1.sort != f2.sort {
        return false;
    }
    match f1.sort {
        IK_FRM_VERUM | IK_FRM_THESIS => true,
        IK_FRM_NEG => ellipses_eq_frm(tabs, f1.neg_arg_ref(), f2.neg_arg_ref()),
        IK_FRM_QUAL => {
            let (FrmKind::Qual { typ: y1, .. }, FrmKind::Qual { typ: y2, .. }) =
                (&f1.kind, &f2.kind)
            else {
                panic!("EllipsesEqFrm: bad qualifying formula")
            };
            ellipses_eq_typ(y1, y2)
        }
        IK_FRM_CONJ => {
            let (FrmKind::Conj { conjuncts: c1 }, FrmKind::Conj { conjuncts: c2 }) =
                (&f1.kind, &f2.kind)
            else {
                panic!("EllipsesEqFrm: bad conjunction")
            };
            if c1.len() == c2.len() {
                return c1.iter().zip(c2).all(|(a, b)| ellipses_eq_frm(tabs, a, b));
            }
            let (l1, l2) = (flatten_conjuncts(c1), flatten_conjuncts(c2));
            l1.len() == l2.len() && l1.iter().zip(&l2).all(|(a, b)| ellipses_eq_frm(tabs, a, b))
        }
        IK_FRM_SCH_PRED | IK_FRM_PRIV_PRED | IK_FRM_ATTR => f1.pred().0 == f2.pred().0,
        IK_FRM_PRED => {
            let (n1, a1) = f1.pred();
            let (n2, a2) = f2.pred();
            if n1 != n2 {
                return false;
            }
            if n1 == tabs.rq(RQ_EQUALS_TO) {
                // Pascal takes the two arguments of both sides (unused)
                assert!(
                    a1.len() >= 2 && a2.len() >= 2,
                    "EllipsesEqFrm: nil dereference"
                );
            }
            true
        }
        IK_FRM_UNIV => {
            let (
                FrmKind::Univ {
                    typ: y1, scope: s1, ..
                },
                FrmKind::Univ {
                    typ: y2, scope: s2, ..
                },
            ) = (&f1.kind, &f2.kind)
            else {
                panic!("EllipsesEqFrm: bad universal formula")
            };
            ellipses_eq_typ(y1, y2) && ellipses_eq_frm(tabs, s1, s2)
        }
        IK_FRM_FLEX_CONJ => {
            let (
                FrmKind::Flex {
                    left_orig: l1,
                    right_orig: r1,
                    ..
                },
                FrmKind::Flex {
                    left_orig: l2,
                    right_orig: r2,
                    ..
                },
            ) = (&f1.kind, &f2.kind)
            else {
                panic!("EllipsesEqFrm: bad flex formula")
            };
            ellipses_eq_frm(tabs, l1, l2) && ellipses_eq_frm(tabs, r1, r2)
        }
        IK_ERROR => true,
        s => panic!("RunTimeError 2047: EllipsesEqFrm of sort {s}"),
    }
}

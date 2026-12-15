// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of tests/test_schemes_soundness.dpr: the same scheme-matching
//! cases against the Rust port of kernel/schemes.pas (Kernel::schematize),
//! printing the same per-case lines. No golden file is read here.

use mizar_kernel::builtin::{RQ_ANY, RQ_EQUALS_TO};
use mizar_kernel::correl::{
    init_constructors, new_conj, new_loc_pred_frm, new_neg, new_pred_frm, new_standard_typ,
    new_univ, new_var_trm, AttrCollection, Constr, Frm, Typ,
};
use mizar_kernel::enums::ConstructorsKind;
use mizar_kernel::lexicon::*;
use mizar_kernel::schemhan::{SchRef, SchemeState};
use mizar_kernel::Kernel;
use mizar_parser::Position;
use std::fmt::Write;

/// MkObjTyp: NewStandardTyp(ikTypMode, NewEmptyCluster, NewEmptyCluster, 1, nil)
fn mk_obj_typ() -> Typ {
    new_standard_typ(
        IK_TYP_MODE,
        AttrCollection::new(),
        AttrCollection::new(),
        1,
        Vec::new(),
    )
}

/// MkVar
fn mk_var(nr: i32) -> mizar_kernel::correl::Trm {
    new_var_trm(IK_TRM_BOUND, nr)
}

/// MkEqXX: x = x with the built-in "=" predicate (gBuiltIn[rqEqualsTo],
/// which InitHidden sets to 1 -- as in the .dpr, not the requirement
/// number itself)
fn mk_eq_xx(var_nr: i32) -> Frm {
    new_pred_frm(IK_FRM_PRED, 1, vec![mk_var(var_nr), mk_var(var_nr)], 0)
}

/// MkSchP
fn mk_sch_p(pred_nr: i32, var_nr: i32) -> Frm {
    new_pred_frm(
        IK_FRM_SCH_PRED,
        pred_nr,
        vec![mk_var(var_nr), mk_var(var_nr)],
        0,
    )
}

/// MkPriv
fn mk_priv(pred_nr: i32, var_nr: i32, exp: Frm) -> Frm {
    new_loc_pred_frm(pred_nr, vec![mk_var(var_nr)], exp)
}

/// MkForall
fn mk_forall(scope: Frm) -> Frm {
    new_univ(mk_obj_typ(), scope)
}

/// MkExists = NewNeg(MkForall(NewNeg(aBody)))
fn mk_exists(body: Frm) -> Frm {
    new_neg(mk_forall(new_neg(body)))
}

/// InitHidden
fn init_hidden(k: &mut Kernel) {
    k.stop_on_error = false;
    k.term_collection.clear();
    k.tabs.constr = init_constructors();

    let mut mode = Constr::new(ConstructorsKind::Mode, 1, b"HIDDEN".to_vec());
    mode.constr_typ = Some(mk_obj_typ());
    k.tabs.constr[ConstructorsKind::Mode.index()].push(mode);
    k.tabs.builtin[RQ_ANY] = 1;

    k.tabs.constr[ConstructorsKind::Predicate.index()].push(Constr::new(
        ConstructorsKind::Predicate,
        1,
        b"HIDDEN".to_vec(),
    ));
    k.tabs.builtin[RQ_EQUALS_TO] = 1;
}

/// Check: the Pascal helper of the .dpr
#[allow(clippy::too_many_arguments)]
fn check(
    k: &mut Kernel,
    out: &mut impl Write,
    name: &str,
    sch_props: Vec<Frm>,
    inst_props: Vec<Frm>,
    expect_ok: bool,
    expect_err: i32,
    passed: &mut i32,
    failed: &mut i32,
) {
    let sch = SchRef {
        key: (0, 1),
        sch_types: Vec::new(),
        sch_props,
        sch_state: SchemeState::Quotable,
    };

    k.err.error_nbr = 0;
    k.err.list.clear();
    k.err.text.clear();
    k.cur_pos = Position { line: 1, col: 1 };
    // RefPos[1..PremNbr]: the .dpr leaves it unset; only the error
    // numbers are printed, so any position is equivalent.
    k.ref_pos = vec![Position { line: 1, col: 1 }; inst_props.len()];

    k.schematize(&sch, &inst_props);

    let error_nbr = k.err.error_nbr;
    let last_err_nr = k.err.list.last().map(|e| e.1).unwrap_or(0);
    let ok = if expect_ok {
        error_nbr == 0
    } else if expect_err > 0 {
        error_nbr > 0 && last_err_nr == expect_err
    } else {
        error_nbr > 0
    };

    if ok {
        *passed += 1;
        writeln!(
            out,
            "PASS: {name} (ErrorNbr={error_nbr}, LastErrNr={last_err_nr})"
        )
        .unwrap();
    } else {
        *failed += 1;
        writeln!(
            out,
            "FAIL: {name} (ErrorNbr={error_nbr}, LastErrNr={last_err_nr})"
        )
        .unwrap();
    }
}

/// Runs the cases of the .dpr, writing its lines to `out`; returns the
/// number of failed checks.
pub fn run_cases(out: &mut impl Write) -> i32 {
    let mut k = Kernel::new();
    init_hidden(&mut k);
    let (mut passed, mut failed) = (0, 0);

    // Soundness bug 1: first bind of scheme predicate under negation must
    // store -PredNr.
    check(
        &mut k,
        out,
        "reject (ex x st x<>x) from (ex x st x=x) via negated first bind",
        vec![mk_exists(mk_sch_p(1, 1)), mk_exists(mk_sch_p(1, 1))],
        vec![mk_exists(new_neg(mk_eq_xx(1))), mk_exists(mk_eq_xx(1))],
        false,
        24,
        &mut passed,
        &mut failed,
    );
    check(
        &mut k,
        out,
        "reject (for x holds x<>x) from (for x holds x=x) via negated first bind",
        vec![mk_forall(mk_sch_p(1, 1)), mk_forall(mk_sch_p(1, 1))],
        vec![mk_forall(new_neg(mk_eq_xx(1))), mk_forall(mk_eq_xx(1))],
        false,
        24,
        &mut passed,
        &mut failed,
    );

    // Soundness bug 2: unfolding private predicates must preserve
    // stripped negation.
    check(
        &mut k,
        out,
        "reject (for x holds not Q[x]) from (for x holds x=x) when Q[x] <=> x=x",
        vec![mk_forall(mk_eq_xx(1))],
        vec![mk_forall(new_neg(mk_priv(1, 1, mk_eq_xx(1))))],
        false,
        0,
        &mut passed,
        &mut failed,
    );
    check(
        &mut k,
        out,
        "reject (ex x st not Q[x]) from (ex x st x=x) when Q[x] <=> x=x",
        vec![mk_exists(mk_eq_xx(1))],
        vec![mk_exists(new_neg(mk_priv(1, 1, mk_eq_xx(1))))],
        false,
        0,
        &mut passed,
        &mut failed,
    );
    check(
        &mut k,
        out,
        "reject chained private pred with wrong polarity (not Q1, Q1<=>Q2<=>x=x)",
        vec![mk_forall(mk_eq_xx(1))],
        vec![mk_forall(new_neg(mk_priv(
            1,
            1,
            mk_priv(2, 1, mk_eq_xx(1)),
        )))],
        false,
        0,
        &mut passed,
        &mut failed,
    );
    check(
        &mut k,
        out,
        "reject alternating private pred with wrong polarity (not Q1, Q1<=>not Q2, Q2<=>x<>x)",
        vec![mk_forall(mk_eq_xx(1))],
        vec![mk_forall(new_neg(mk_priv(
            1,
            1,
            new_neg(mk_priv(2, 1, new_neg(mk_eq_xx(1)))),
        )))],
        false,
        0,
        &mut passed,
        &mut failed,
    );
    check(
        &mut k,
        out,
        "reject negated scheme matching positive chained private pred (x<>x vs Q1<=>Q2<=>x=x)",
        vec![mk_forall(new_neg(mk_eq_xx(1)))],
        vec![mk_forall(mk_priv(1, 1, mk_priv(2, 1, mk_eq_xx(1))))],
        false,
        0,
        &mut passed,
        &mut failed,
    );

    // Valid instantiations must succeed.
    check(
        &mut k,
        out,
        "accept consistent positive bind (P := =)",
        vec![mk_exists(mk_sch_p(1, 1)), mk_exists(mk_sch_p(1, 1))],
        vec![mk_exists(mk_eq_xx(1)), mk_exists(mk_eq_xx(1))],
        true,
        0,
        &mut passed,
        &mut failed,
    );
    check(
        &mut k,
        out,
        "accept consistent negated bind (P := <>)",
        vec![
            mk_forall(new_neg(mk_sch_p(1, 1))),
            mk_forall(new_neg(mk_sch_p(1, 1))),
        ],
        vec![mk_forall(mk_eq_xx(1)), mk_forall(mk_eq_xx(1))],
        true,
        0,
        &mut passed,
        &mut failed,
    );
    check(
        &mut k,
        out,
        "accept mixed-polarity negated bind (not (P & not P) with P := <>)",
        vec![mk_forall(new_neg(new_conj(
            mk_sch_p(1, 1),
            new_neg(mk_sch_p(1, 1)),
        )))],
        vec![mk_forall(new_neg(new_conj(
            new_neg(mk_eq_xx(1)),
            mk_eq_xx(1),
        )))],
        true,
        0,
        &mut passed,
        &mut failed,
    );
    check(
        &mut k,
        out,
        "accept positive private pred (x=x vs Q<=>x=x)",
        vec![mk_forall(mk_eq_xx(1))],
        vec![mk_forall(mk_priv(1, 1, mk_eq_xx(1)))],
        true,
        0,
        &mut passed,
        &mut failed,
    );
    check(
        &mut k,
        out,
        "accept double-negated private pred (x=x vs not R, R<=>x<>x)",
        vec![mk_forall(mk_eq_xx(1))],
        vec![mk_forall(new_neg(mk_priv(1, 1, new_neg(mk_eq_xx(1)))))],
        true,
        0,
        &mut passed,
        &mut failed,
    );
    check(
        &mut k,
        out,
        "accept negated scheme matching negated private pred (x<>x vs R<=>x<>x)",
        vec![mk_forall(new_neg(mk_eq_xx(1)))],
        vec![mk_forall(mk_priv(1, 1, new_neg(mk_eq_xx(1))))],
        true,
        0,
        &mut passed,
        &mut failed,
    );
    check(
        &mut k,
        out,
        "accept chained double-negated private pred (x=x vs not Q1, Q1<=>Q2<=>x<>x)",
        vec![mk_forall(mk_eq_xx(1))],
        vec![mk_forall(new_neg(mk_priv(
            1,
            1,
            mk_priv(2, 1, new_neg(mk_eq_xx(1))),
        )))],
        true,
        0,
        &mut passed,
        &mut failed,
    );

    writeln!(out, "Summary: {passed} passed, {failed} failed.").unwrap();
    failed
}

fn main() {
    let mut out = String::new();
    let failed = run_cases(&mut out);
    print!("{out}");
    if failed > 0 {
        std::process::exit(1);
    }
}

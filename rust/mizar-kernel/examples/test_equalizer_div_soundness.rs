// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of tests/test_equalizer_div_soundness.dpr: the same integer
//! division cases against the Rust port of kernel/equalizer.pas
//! (Kernel::equate), printing the same per-case lines. No golden file is
//! read here.

use mizar_kernel::builtin::{init_reverse_requirements, RQ_ANY, RQ_EQUALS_TO, RQ_SET_MODE};
use mizar_kernel::correl::{
    init_constructors, new_eq_frm, new_func_trm, new_standard_typ, new_var_trm, AttrCollection,
    ConstDef, Constr, FClusterList, InferConstDefList, Trm, Typ,
};
use mizar_kernel::enums::{prop_bit, ConstructorsKind, PropertyKind};
use mizar_kernel::lexicon::*;
use mizar_kernel::prechecker::Eval;
use mizar_kernel::roundcl::CondClList;
use mizar_kernel::Kernel;
use mizar_numbers::int_to_complex;
use std::fmt::Write;

/// rqDiv (Ord in Requirement; not named in builtin.rs)
const RQ_DIV: usize = 35;

/// MkIntTyp: NewStandardTyp(ikTypMode, NewEmptyCluster, NewEmptyCluster, 3, nil)
fn mk_int_typ() -> Typ {
    new_standard_typ(
        IK_TYP_MODE,
        AttrCollection::new(),
        AttrCollection::new(),
        3,
        Vec::new(),
    )
}

/// MkObjTyp of the mode entries
fn mk_mode_typ(mod_nr: i32) -> Typ {
    new_standard_typ(
        IK_TYP_MODE,
        AttrCollection::new(),
        AttrCollection::new(),
        mod_nr,
        Vec::new(),
    )
}

/// InitEqualizerEnv
fn init_equalizer_env(k: &mut Kernel) {
    k.stop_on_error = false;
    k.term_collection.clear();
    k.tabs.constr = init_constructors();
    k.registered_cluster.clear();
    k.functor_cluster = FClusterList::default();
    k.conditional_cluster = CondClList::default();
    k.reductions.clear();
    k.tabs.infer_const_def = InferConstDefList::default();

    // Mode 1: object (rqAny), Mode 2: set (rqSetMode), Mode 3: Integer
    let mut mode = Constr::new(ConstructorsKind::Mode, 1, b"HIDDEN".to_vec());
    mode.constr_typ = Some(mk_mode_typ(1));
    k.tabs.constr[ConstructorsKind::Mode.index()].push(mode);
    k.tabs.builtin[RQ_ANY] = 1;

    let mut mode = Constr::new(ConstructorsKind::Mode, 2, b"HIDDEN".to_vec());
    mode.constr_typ = Some(mk_mode_typ(1));
    k.tabs.constr[ConstructorsKind::Mode.index()].push(mode);
    k.tabs.builtin[RQ_SET_MODE] = 2;

    let mut mode = Constr::new(ConstructorsKind::Mode, 3, b"INT_1".to_vec());
    mode.constr_typ = Some(mk_mode_typ(2));
    k.tabs.constr[ConstructorsKind::Mode.index()].push(mode);

    // Predicate 1: "=" (rqEqualsTo, reflexive & symmetric)
    let mut pred = Constr::new(ConstructorsKind::Predicate, 1, b"HIDDEN".to_vec());
    pred.properties = prop_bit(PropertyKind::Reflexivity) | prop_bit(PropertyKind::Symmetry);
    pred.first_arg = 1;
    pred.second_arg = 2;
    k.tabs.constr[ConstructorsKind::Predicate.index()].push(pred);
    k.tabs.builtin[RQ_EQUALS_TO] = 1;

    // Functor 1: "div" (rqDiv)
    let mut func = Constr::new(ConstructorsKind::Functor, 1, b"INT_1".to_vec());
    func.constr_typ = Some(mk_int_typ());
    k.tabs.constr[ConstructorsKind::Functor.index()].push(func);
    k.tabs.builtin[RQ_DIV] = 1;

    k.rev_req = init_reverse_requirements(&k.tabs.builtin);
    k.non_zero_typ = Some(mk_int_typ());
}

/// AddIntConst: inserts a ConstDef and returns its index
fn add_int_const(k: &mut Kernel, next: &mut i32, determined: bool, val: i32) -> i32 {
    *next += 1;
    let mut def = ConstDef::new(new_var_trm(IK_TRM_CONSTANT, *next), mk_int_typ());
    if determined {
        def.determined = true;
        def.numeric_value = int_to_complex(val);
    }
    k.tabs.infer_const_insert(def);
    (k.tabs.infer_const_def.items.len() - 1) as i32
}

/// MkConstTrm
fn mk_const_trm(idx: i32) -> Trm {
    new_var_trm(IK_TRM_INF_CONST, idx)
}

/// MkDiv
fn mk_div(left: Trm, right: Trm) -> Trm {
    new_func_trm(1, vec![left, right])
}

/// CheckEquate
#[allow(clippy::too_many_arguments)]
fn check_equate(
    k: &mut Kernel,
    out: &mut impl Write,
    name: &str,
    frm: mizar_kernel::correl::Frm,
    eval_val: i32,
    expect_contr: bool,
    passed: &mut i32,
    failed: &mut i32,
) {
    k.pre.basic.clear();
    k.pre.basic.push(frm);
    let eval: Eval = vec![(0, eval_val)];

    k.bound_var_nbr = 0;
    k.equate(&eval);
    let contr = k.eq.contr;
    let ok = if expect_contr { contr > 0 } else { contr == 0 };

    if ok {
        *passed += 1;
        writeln!(out, "PASS: {name} (Contr={contr})").unwrap();
    } else {
        *failed += 1;
        writeln!(
            out,
            "FAIL: {name} (Contr={contr}, expected Contr {expect_contr})"
        )
        .unwrap();
    }
}

/// CheckEquate on NewEqFrm(left, right)
#[allow(clippy::too_many_arguments)]
fn check_eq(
    k: &mut Kernel,
    out: &mut impl Write,
    name: &str,
    left: Trm,
    right: Trm,
    eval_val: i32,
    expect_contr: bool,
    passed: &mut i32,
    failed: &mut i32,
) {
    let frm = new_eq_frm(&k.tabs, left, right);
    check_equate(k, out, name, frm, eval_val, expect_contr, passed, failed);
}

/// Runs the cases of the .dpr, writing its lines to `out`; returns the
/// number of failed checks.
pub fn run_cases(out: &mut impl Write) -> i32 {
    let mut k = Kernel::new();
    init_equalizer_env(&mut k);
    let mut next = 0;
    let (mut passed, mut failed) = (0, 0);

    let c0 = add_int_const(&mut k, &mut next, true, 0);
    let c1 = add_int_const(&mut k, &mut next, true, 1);
    let c2 = add_int_const(&mut k, &mut next, true, 2);
    let c3 = add_int_const(&mut k, &mut next, true, 3);
    let c5 = add_int_const(&mut k, &mut next, true, 5);
    let c_neg7 = add_int_const(&mut k, &mut next, true, -7);
    let c_neg4 = add_int_const(&mut k, &mut next, true, -4);
    let c_x = add_int_const(&mut k, &mut next, false, 0);

    // Valid 1 (first, with clean TrmS): symbolic x div 1 = x is TRUE.
    check_eq(
        &mut k,
        out,
        "prove symbolic x div 1 = x",
        mk_div(mk_const_trm(c_x), mk_const_trm(c1)),
        mk_const_trm(c_x),
        0,
        true,
        &mut passed,
        &mut failed,
    );

    // Soundness 1: 1 div 2 = 1 is FALSE, so its negation must not be refuted.
    check_eq(
        &mut k,
        out,
        "do not refute not(1 div 2 = 1)",
        mk_div(mk_const_trm(c1), mk_const_trm(c2)),
        mk_const_trm(c1),
        0,
        false,
        &mut passed,
        &mut failed,
    );

    // Soundness 2: 1 div 0 = 1 is FALSE, so its negation must not be refuted.
    check_eq(
        &mut k,
        out,
        "do not refute not(1 div 0 = 1)",
        mk_div(mk_const_trm(c1), mk_const_trm(c0)),
        mk_const_trm(c1),
        0,
        false,
        &mut passed,
        &mut failed,
    );

    // Soundness 3: 1 div 2 = 0 is TRUE, so assuming it must not derive
    // contradiction.
    check_eq(
        &mut k,
        out,
        "do not derive contradiction from true premise (1 div 2 = 0)",
        mk_div(mk_const_trm(c1), mk_const_trm(c2)),
        mk_const_trm(c0),
        1,
        false,
        &mut passed,
        &mut failed,
    );

    // Soundness 4: symbolic x div 2 = x is FALSE.
    check_eq(
        &mut k,
        out,
        "do not refute not(x div 2 = x)",
        mk_div(mk_const_trm(c_x), mk_const_trm(c2)),
        mk_const_trm(c_x),
        0,
        false,
        &mut passed,
        &mut failed,
    );

    // Valid 2: 1 div 2 = 0 is TRUE.
    check_eq(
        &mut k,
        out,
        "prove 1 div 2 = 0",
        mk_div(mk_const_trm(c1), mk_const_trm(c2)),
        mk_const_trm(c0),
        0,
        true,
        &mut passed,
        &mut failed,
    );

    // Valid 3: 5 div 1 = 5 is TRUE.
    check_eq(
        &mut k,
        out,
        "prove 5 div 1 = 5",
        mk_div(mk_const_trm(c5), mk_const_trm(c1)),
        mk_const_trm(c5),
        0,
        true,
        &mut passed,
        &mut failed,
    );

    // Valid 4: (-7) div 2 = -4 (floor division in INT_1).
    check_eq(
        &mut k,
        out,
        "prove (-7) div 2 = -4",
        mk_div(mk_const_trm(c_neg7), mk_const_trm(c2)),
        mk_const_trm(c_neg4),
        0,
        true,
        &mut passed,
        &mut failed,
    );

    // Valid 5: assuming false 2 div 1 = 3 derives contradiction.
    check_eq(
        &mut k,
        out,
        "refute false premise (2 div 1 = 3)",
        mk_div(mk_const_trm(c2), mk_const_trm(c1)),
        mk_const_trm(c3),
        1,
        true,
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

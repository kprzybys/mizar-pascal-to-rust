// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! kernel/builtin.pas: the requirements (gBuiltIn) and gRevReq.

use crate::limits::MAX_FUNC_NBR;

/// The number of values of Requirement (rqNone .. rqPrime)
pub const REQUIREMENT_COUNT: usize = 41;

// The Requirement values used here (Ord of the enumeration)
pub const RQ_NONE: usize = 0;
pub const RQ_ANY: usize = 1;
pub const RQ_SET_MODE: usize = 2;
pub const RQ_EQUALS_TO: usize = 3;
pub const RQ_BELONGS_TO: usize = 4;
pub const RQ_ELEMENT: usize = 7;
pub const RQ_REAL_ADD: usize = 13;
pub const RQ_REAL_MULT: usize = 14;
pub const RQ_REAL_NEG: usize = 22;
pub const RQ_REAL_INV: usize = 23;
pub const RQ_REAL_DIFF: usize = 24;
pub const RQ_REAL_DIV: usize = 25;
pub const RQ_POSITIVE: usize = 27;
pub const RQ_IMAGINARY_UNIT: usize = 30;
pub const RQ_OMEGA: usize = 32;
pub const RQ_ZERO_NUMBER: usize = 33;
pub const RQ_ZERO: usize = 34;

/// FunctorRequirement (as Ords): rqEmptySet, rqPowerSet, rqRealAdd,
/// rqRealMult, rqSucc, rqUnion, rqIntersection, rqSubtraction,
/// rqSymmetricDifference, rqRealNeg, rqRealInv, rqRealDiff, rqRealDiv,
/// rqImaginaryUnit, rqOmega, rqZeroNumber, rqDiv, rqMod, rqLCM, rqGCD
pub const FUNCTOR_REQUIREMENT: [usize; 20] = [
    6, 8, 13, 14, 16, 17, 18, 19, 20, 22, 23, 24, 25, 30, 32, 33, 35, 36, 38, 39,
];

/// The initial value of gBuiltIn: (0,1,2,0,...)
pub fn initial_builtin() -> [i32; REQUIREMENT_COUNT] {
    let mut b = [0; REQUIREMENT_COUNT];
    b[RQ_ANY] = 1;
    b[RQ_SET_MODE] = 2;
    b
}

/// InitReverseRequirements: gRevReq[0..MaxFuncNbr] (as Requirement Ords).
/// An index outside the array is a write out of bounds in Pascal (no
/// range checks); here a panic.
pub fn init_reverse_requirements(builtin: &[i32; REQUIREMENT_COUNT]) -> Vec<usize> {
    let mut rev = vec![RQ_NONE; MAX_FUNC_NBR + 1];
    for r in 0..REQUIREMENT_COUNT {
        if FUNCTOR_REQUIREMENT.contains(&r) {
            rev[builtin[r] as usize] = r;
        }
    }
    rev
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of tests/test_numbers_soundness.dpr: the same cases against the
//! Rust functions of mizar-numbers (the ones that replaced numbers.pas),
//! printing the same per-case lines. No golden file is read here.

use mizar_numbers::{div_pos, diva, divides, gcd, lcm};
use std::fmt::Write;

struct Checker {
    passed: i32,
    failed: i32,
}

impl Checker {
    /// CheckEq
    fn eq(&mut self, out: &mut impl Write, name: &str, got: &str, want: &str) {
        if got == want {
            self.passed += 1;
            writeln!(out, "PASS: {name} (got=\"{got}\")").unwrap();
        } else {
            self.failed += 1;
            writeln!(out, "FAIL: {name} (got=\"{got}\", want=\"{want}\")").unwrap();
        }
    }

    /// CheckBool (Write of a Pascal boolean: TRUE / FALSE)
    fn boolean(&mut self, out: &mut impl Write, name: &str, got: bool, want: bool) {
        if got == want {
            self.passed += 1;
            writeln!(out, "PASS: {name} (got={})", pascal_bool(got)).unwrap();
        } else {
            self.failed += 1;
            writeln!(
                out,
                "FAIL: {name} (got={}, want={})",
                pascal_bool(got),
                pascal_bool(want)
            )
            .unwrap();
        }
    }
}

fn pascal_bool(b: bool) -> &'static str {
    if b {
        "TRUE"
    } else {
        "FALSE"
    }
}

/// Runs the cases of the .dpr, writing its lines to `out`; returns the
/// number of failed checks.
pub fn run_cases(out: &mut impl Write) -> i32 {
    let mut c = Checker {
        passed: 0,
        failed: 0,
    };

    // Soundness regressions: previously returned '1' instead of '0'.
    c.eq(out, "LCM(0, 0) = 0", &lcm("0", "0"), "0");
    c.eq(out, "LCM(-0, 0) = 0", &lcm("-0", "0"), "0");
    c.eq(out, "_Div(0, 0) = 0", &div_pos("0", "0"), "0");
    c.eq(out, "DivA(0, 0) = 0", &diva("0", "0"), "0");
    c.eq(out, "_Div(5, 0) = 0", &div_pos("5", "0"), "0");
    c.eq(out, "DivA(-5, 0) = 0", &diva("-5", "0"), "0");

    // Positive regression checks.
    c.eq(out, "LCM(0, 5) = 0", &lcm("0", "5"), "0");
    c.eq(out, "LCM(5, 0) = 0", &lcm("5", "0"), "0");
    c.eq(out, "LCM(-6, 4) = 12", &lcm("-6", "4"), "12");
    c.eq(out, "LCM(12, 18) = 36", &lcm("12", "18"), "36");
    c.eq(out, "GCD(0, 0) = 0", &gcd("0", "0"), "0");
    c.eq(out, "GCD(0, -5) = 5", &gcd("0", "-5"), "5");
    c.eq(out, "GCD(-6, 4) = 2", &gcd("-6", "4"), "2");
    c.eq(out, "DivA(-7, 2) = -3", &diva("-7", "2"), "-3");
    c.eq(out, "_Div(1000, 25) = 40", &div_pos("1000", "25"), "40");
    c.eq(out, "_Div(7, 7) = 1", &div_pos("7", "7"), "1");
    c.boolean(out, "Divides(0, 0) = true", divides("0", "0"), true);
    c.boolean(out, "Divides(0, 5) = false", divides("0", "5"), false);

    writeln!(out, "Summary: {} passed, {} failed.", c.passed, c.failed).unwrap();
    c.failed
}

fn main() {
    let mut out = String::new();
    let failed = run_cases(&mut out);
    print!("{out}");
    if failed > 0 {
        std::process::exit(1);
    }
}

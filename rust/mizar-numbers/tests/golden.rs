// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The port must reproduce the Pascal original exactly: every call of
//! tests/numbers/cases.txt must give the line recorded in expected.txt
//! (written by the Pascal numdrv, see tests/numbers/check.sh).

use std::fs;
use std::path::Path;

#[test]
fn matches_pascal_golden_output() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/numbers");
    let cases = fs::read_to_string(dir.join("cases.txt")).expect("cases.txt");
    let expected = fs::read_to_string(dir.join("expected.txt")).expect("expected.txt");
    let cases: Vec<&str> = cases.lines().filter(|l| !l.trim().is_empty()).collect();
    let expected: Vec<&str> = expected.lines().collect();
    assert_eq!(
        cases.len(),
        expected.len(),
        "cases.txt and expected.txt differ in length"
    );

    let mut mismatches = Vec::new();
    for (case, want) in cases.iter().zip(&expected) {
        let got = mizar_numbers::driver::call(case)
            .unwrap_or_else(|e| panic!("{}: {}", case, e))
            .expect("non-blank line");
        if got != *want {
            mismatches.push(format!(
                "{}\n  expected: {}\n  actual:   {}",
                case, want, got
            ));
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} of {} calls differ, first ones:\n{}",
        mismatches.len(),
        cases.len(),
        mismatches
            .iter()
            .take(10)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

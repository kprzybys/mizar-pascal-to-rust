// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Runs the cases of examples/test_equalizer_div_soundness.rs (the port of
//! tests/test_equalizer_div_soundness.dpr) and compares the output with the
//! stored Pascal output tests/soundness_golden/test_equalizer_div_soundness.txt.

#[path = "../examples/test_equalizer_div_soundness.rs"]
#[allow(dead_code)]
mod cases;

#[test]
fn matches_pascal_golden() {
    let mut out = String::new();
    let failed = cases::run_cases(&mut out);

    let golden = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/soundness_golden/test_equalizer_div_soundness.txt"
    ));
    assert_eq!(out, golden, "output differs from the stored Pascal output");
    assert_eq!(failed, 0, "a case failed");
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! reliters (libtools/reliters.dpr): Irrelevant Iterative Steps Detector,
//! two subsequent steps of an iterative equality combined (itr_prep,
//! gFullChecking true).
//!   reliters \[-options] article \[environ]

use mizar_kernel::itr_prep::RelIters;
use mizar_kernel::verfinit::review_article;

fn main() {
    let mut t = RelIters::new(true);
    review_article("Irrelevant Iterative Steps Detector", "Checker ", &mut t)
}

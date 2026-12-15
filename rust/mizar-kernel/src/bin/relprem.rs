// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! relprem (usrtools/relprem.dpr): Irrelevant Premises Detector, each
//! reference of a `by` inference left out alone (relpprep::RelevantPremises).
//!   relprem \[-options] article \[environ]

use mizar_kernel::relpprep::{RelPrem, RelPremMode};
use mizar_kernel::verfinit::review_article;

fn main() {
    let mut t = RelPrem::new(RelPremMode::Relevant);
    review_article("Irrelevant Premises Detector", "Checker ", &mut t)
}

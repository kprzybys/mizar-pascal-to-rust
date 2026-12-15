// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! chkrprem (libtools/chkrprem.dpr): Irrelevant Premises Detector from the
//! right-hand side, a greedy maximal set of references left out
//! (relpprep::FindRelPrem).
//!   chkrprem \[-options] article \[environ]

use mizar_kernel::relpprep::{RelPrem, RelPremMode};
use mizar_kernel::verfinit::review_article;

fn main() {
    let mut t = RelPrem::new(RelPremMode::FindRight);
    review_article(
        "Irrelevant Premises Detector (from the right hand side)",
        "Checker ",
        &mut t,
    )
}

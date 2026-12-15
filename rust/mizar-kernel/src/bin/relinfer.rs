// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! relinfer (libtools/relinfer.dpr): Irrelevant Inferences Detector, in
//! each inference a linked step or a private reference replaced by its
//! own references (inf_prep).
//!   relinfer \[-options] article \[environ]

use mizar_kernel::inf_prep::RelInfer;
use mizar_kernel::verfinit::review_article;

fn main() {
    let mut t = RelInfer::new();
    review_article("Irrelevant Inferences Detector", "Checker ", &mut t)
}

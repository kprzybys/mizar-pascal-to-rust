// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust verifier (kernel/verifier.dpr): see verfinit.
//!   verifier \[-q -p -a -c -l -s -u -x] article \[environ]

fn main() {
    mizar_kernel::verfinit::msm_verify_article("Verifier based on More Strict Mizar Processor")
}

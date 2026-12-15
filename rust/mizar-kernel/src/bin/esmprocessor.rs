// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust esmprocessor (base/esmprocessor.dpr): see wsmproc.
//!   esmprocessor \[-options] article \[environ]

fn main() {
    mizar_kernel::wsmproc::msmprocessor(true)
}

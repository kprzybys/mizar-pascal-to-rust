// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the accommodator (makeenv/accom: kernel/envhan, acc_han and the
//! units they use). Built sub-step by sub-step, see PORTING_NOTES.md.

pub mod accaccess;
pub mod accclusters;
pub mod accconstr;
pub mod accdict;
pub mod accdriver;
pub mod accidentify;
pub mod accnotation;
pub mod acctheorems;
pub mod dicthan;
pub mod envhan;

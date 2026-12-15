// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/schemhan.pas: the schemes the checker stage can quote
//! (SchRefItem in Ord_Scheme) and their state.

use crate::correl::{Frm, Typ};

/// SchemeStateKind
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchemeState {
    Canceled,
    /// used to be PremNbr = -3
    MissingConstrs,
    /// used to be PremNbr = -2
    BeingProved,
    /// used to be PremNbr = -1
    ErrorOccurred,
    /// used to be PremNbr = -1
    Unquotable,
    /// only this kind can be used
    Quotable,
}

/// SchRefItem (fKey is (article number, scheme number))
#[derive(Clone, Debug)]
pub struct SchRef {
    pub key: (i32, i32),
    pub sch_types: Vec<Typ>,
    pub sch_props: Vec<Frm>,
    pub sch_state: SchemeState,
}

impl SchRef {
    /// SchRefItem.Init1
    pub fn init1() -> SchRef {
        SchRef {
            key: (0, 0),
            sch_types: Vec::new(),
            sch_props: Vec::new(),
            sch_state: SchemeState::ErrorOccurred,
        }
    }
}

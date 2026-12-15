// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The constants of kernel/limits.pas that the ported code uses.

pub const MAX_ARG_NBR: usize = 13;
pub const MAX_INST_TRM_NBR: usize = 26;
pub const MAX_ATTR_NBR: usize = 1000;
pub const MAX_FUNC_NBR: usize = 15000;
pub const MAX_VAR_NBR: usize = 650;
pub const MAX_ELEM_NBR: usize = 20;
pub const MAX_FUNC_VAR_NBR: usize = 50;
pub const MAX_PRED_VAR_NBR: usize = 40;
pub const MAX_RES_NBR: usize = 50;
pub const MAX_LAB_NBR: usize = 3000;
pub const MAX_REF_NBR: usize = 100;
pub const MAX_PREM_NBR: usize = MAX_REF_NBR + 2;
// PASCAL-ERROR 4 (PASCAL_ERRORS.md): 10 in Pascal, less than the analyzer allows
pub const MAX_SCH_FUNC_NBR: usize = 50;
pub const MAX_SCH_PRED_NBR: usize = 10;

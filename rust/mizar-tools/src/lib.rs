// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The addtools and the parser-based tools of the Mizar system in Rust: errflag, addfmsg, remflags,
//! chkerr (step R2.1 of docs/PORTING_HISTORY.md), edtfile and prune with the
//! editor of libtools/edt_han.pas (step R2.2). One binary per tool in
//! src/bin; the run-time pieces they share live here:
//! - `fpc`     the Free Pascal text files as these programs use them
//!   (reset/rewrite/append, read of integers, strings and chars, eof,
//!   eoln, seekeof, readln, buffered writes), IOResult/InOutRes and the
//!   unhandled-exception report of a run-time error (RC 217)
//! - `names`   ParamStr, GetFileExtName, GetMizFileName, FileExam with
//!   DrawIOResult (the article names as bytes)
//! - `edt_han` EditFile, the editor of edtfile
//! - `ptools`  the parser-based tools' shared start-up, errors, edit
//!   collection and `.$er` reader (absedt, chklab, inacc, refrem,
//!   renthlab, dellink, unhereby; step R3)
//!
//! The console, the version strings, librenv and the exit procedure come
//! from `mizar_kernel::runtime`. Behaviour (bugs and crashes included) is
//! the Pascal one; see PORTING_NOTES.md and PASCAL_QUIRKS.md.

/// MizarArchitect, the graph of the theorems of articles (not part of Mizar 8.2.1)
pub mod architect;
pub mod edt_han;
pub mod env;
pub mod fpc;
pub mod names;
pub mod ptools;
pub mod voc;

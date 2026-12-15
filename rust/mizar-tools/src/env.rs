// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Helpers of the environment/vocabulary tools (step R4): LoadPrf as FPC's
//! text file reads it.

use crate::fpc::{self, TextIn};
use mizar_kernel::runtime::monitor;
use mizar_parser::Position;

/// LoadPrf: three sizes, then the values of the three arrays, each read as
/// an integer. A missing .prf is EInOutError File not found, garbage
/// Invalid input (the unhandled exception of `frames` backtrace lines, the
/// exit procedure reporting it at CurPos 1 0: StartScaner ran before).
pub fn read_prf(name: &[u8], frames: usize) -> (Vec<i32>, Vec<i32>, Vec<i32>) {
    let prf_name = crate::names::cat(name, b".prf");
    let mut prf = match TextIn::reset(&prf_name) {
        Ok(f) => f,
        Err(code) => {
            monitor::set_cur_pos(Position { line: 1, col: 0 });
            fpc::io_crash(code, frames)
        }
    };
    let m = prf.read_int();
    fpc::iocheck(frames);
    let s = prf.read_int();
    fpc::iocheck(frames);
    let p = prf.read_int();
    fpc::iocheck(frames);
    let mut read = |n: i32| {
        let mut v = vec![0];
        for _ in 0..n {
            v.push(prf.read_int());
            fpc::iocheck(frames);
        }
        v
    };
    (read(m), read(s), read(p))
}

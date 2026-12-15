// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust chkerr (addtools/chkerr.dpr): exit code 1 when name.err is not
//! empty (only blanks and line ends), 0 when it is.

use mizar_kernel::runtime::console::out_bytes;
use mizar_kernel::runtime::monitor::halt;
use mizar_tools::fpc::{self, TextIn};
use mizar_tools::names::{args, cat, get_miz_file_name};

fn main() {
    if args().is_empty() {
        halt(None, 1);
    }
    let m = get_miz_file_name(b"", 2);
    let err_name = cat(&m.miz_file_name, b".err");
    let mut f = match TextIn::reset(&err_name) {
        Ok(f) => f,
        Err(_) => {
            out_bytes(&cat(b"\x07\x07Can't open ", &cat(&err_name, b"\n")));
            halt(None, 2)
        }
    };
    let e = f.seekeof();
    fpc::iocheck(1);
    if !e {
        halt(None, 1);
    }
    halt(None, 0)
}

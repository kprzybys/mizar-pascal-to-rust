// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust remflags (addtools/remflags.dpr): removes the "::>" lines
//! (error flags) from the article.

use mizar_kernel::runtime::console::{draw_mizar_screen, finish_drawing, out, out_bytes, NOISE};
use mizar_kernel::runtime::monitor::halt;
use mizar_tools::fpc::{self, TextIn, TextOut};
use mizar_tools::names::{args, cat, get_miz_file_name};

/// ListingBuff: array[0..$6000] of char
const LISTING_BUF: usize = 0x6001;

fn main() {
    if args().is_empty() {
        out(NOISE);
        draw_mizar_screen("Remove Error Flags");
        out("Syntax:  remflags  articlename\n");
        finish_drawing();
        halt(None, 1);
    }
    let m = get_miz_file_name(b"", 2);
    let src_name = cat(&m.miz_file_name, &m.article_ext);
    let mut source = match TextIn::reset(&src_name) {
        Ok(f) => f,
        Err(_) => {
            out_bytes(&cat(b"\x07Can't open ", &cat(&m.miz_file_name, b"\n")));
            halt(None, 2)
        }
    };
    let lst_name = cat(&m.miz_file_name, b".$$$");
    let mut listing =
        TextOut::rewrite(&lst_name, LISTING_BUF).unwrap_or_else(|c| fpc::io_crash(c, 1));
    let mut rm = 0u32;
    loop {
        let e = source.eof();
        fpc::iocheck(1);
        if e {
            break;
        }
        let b = source.read_str();
        fpc::iocheck(1);
        source.readln();
        fpc::iocheck(1);
        if fpc::pos(b"::>", &b) != 1 {
            listing.writeln(&b);
        } else {
            rm += 1;
        }
    }
    drop(source);
    listing.close();
    if rm == 0 {
        fpc::erase(&lst_name, 1);
    } else {
        fpc::erase(&src_name, 1);
        fpc::rename(&lst_name, &src_name, 1);
    }
    halt(None, 0)
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Test driver for the formats port: reads a .frm file and stores it again
//! (LoadFormats then StoreFormats), for comparison with the Pascal pair.
//!   fmtdrv INPUT.frm OUTPUT.frx
fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let [_, input, output] = args.as_slice() else {
        panic!("usage: fmtdrv INPUT.frm OUTPUT.frx");
    };
    let formats = mizar_parser::formats::Formats::load(&std::fs::read(input)?);
    std::fs::write(output, formats.store())
}

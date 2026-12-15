// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Rust counterpart of tests/numbers/numdrv.dpr: reads calls from standard
//! input and writes their results to standard output, one line per call.

use std::io::{self, BufRead, BufWriter, Write};

fn main() {
    let stdin = io::stdin();
    let mut out = BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line.expect("numdrv: cannot read standard input");
        match mizar_numbers::driver::call(&line) {
            Ok(Some(result)) => writeln!(out, "{}", result).expect("numdrv: cannot write"),
            Ok(None) => {}
            Err(message) => {
                out.flush().ok();
                eprintln!("numdrv: {}", message);
                std::process::exit(2);
            }
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! unhereby: hereby -> thus now (libtools/unhereby.dpr): every `hereby`
//! is error 705 and its replacement by `thus now` goes to MizFileName.edt;
//! the scanner alone, no parser.

use mizar_kernel::runtime::console::{finish_drawing, out};
use mizar_kernel::runtime::version::{copyright, pc_mizar_version_str};
use mizar_parser::mscanner::{EOT, SY_HEREBY};
use mizar_tools::fpc::{self, TextOut};
use mizar_tools::ptools;

fn main() {
    let mizfiles = ptools::init(None);
    out(&format!("hereby -> thus now, {}\n", pc_mizar_version_str()));
    out(&format!("{}\n", copyright()));
    ptools::init_exit_proc();
    let (a, o) = ptools::names(mizfiles);
    ptools::exam(&ptools::miz(&a));
    ptools::open_errors(&a);
    out("Parsing");
    ptools::exam(&format!("{}.dct", a.env_file_name));
    let s = Box::leak(Box::new(ptools::scanner(&a, &o, 3)));
    ptools::track_scanner(s);
    // ProcessText
    let n = format!("{}.edt", a.miz_file_name);
    let mut edt = TextOut::rewrite(n.as_bytes(), 256).unwrap_or_else(|c| fpc::io_crash(c, 3));
    s.read_token(ptools::errors());
    while s.cur_word.kind != EOT {
        if s.cur_word.kind == SY_HEREBY {
            let c = s.cur_pos;
            ptools::errors().error(c, 705);
            edt.write(format!("d{} {} {} {}\n", c.line, c.col - 5, c.line, c.col).as_bytes());
            edt.write(b"ithus now\n");
        }
        s.read_token(ptools::errors());
    }
    edt.close();
    ptools::finish_scanning(&a, s);
    finish_drawing();
    ptools::finish()
}

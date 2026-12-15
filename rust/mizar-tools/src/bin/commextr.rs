// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust commextr (addtools/commextr.dpr): the comments of the
//! environment description (.evd) into article.cmm, every line from its
//! first "::" on.
//!   commextr article
//! No options are read: an option argument is only skipped by
//! GetMizFileName.

use mizar_kernel::runtime::console::out;
use mizar_kernel::runtime::monitor;
use mizar_kernel::runtime::version::copyright;
use mizar_tools::fpc::{self, TextIn, TextOut};
use mizar_tools::names::{cat, file_exam, get_miz_file_name};

fn main() {
    // The unit initializations: monitor's InitCtrl (no librenv here)
    monitor::init_ctrl();
    out(&format!(
        "Comments Extractor,  Version 1.0  {}\n",
        copyright()
    ));
    if std::env::args_os().len() == 1 {
        out("Syntax:  COMMEXTR ArticleName\n\n");
    }
    // GetMizFileName('.evd'): an empty parameter is an access violation
    // reported from 2 frames (InitExitProc is called after this)
    let name = get_miz_file_name(b".evd", 2);
    monitor::init_exit_proc();
    let evd = cat(&name.miz_file_name, &name.article_ext);
    file_exam(&evd);
    out(&format!(
        "Processing {}\n\n",
        String::from_utf8_lossy(&evd)
    ));
    let cmm_name = cat(&name.miz_file_name, b".cmm");
    // reset(InFile) and rewrite(CMM) as text files (the buffers of the
    // Pascal SetTextBuf: $6000 and $1000)
    let mut infile = match TextIn::reset(&evd) {
        Ok(f) => f,
        Err(c) => fpc::io_crash(c, 1),
    };
    let mut cmm = match TextOut::rewrite(&cmm_name, 0x1000) {
        Ok(f) => f,
        Err(c) => fpc::io_crash(c, 1),
    };
    // while not seekeof(InFile) do readln(InFile,Line); x:=Pos('::',Line);
    // if x > 0 then writeln(CMM,copy(Line,x,length(Line)))
    while !infile.seekeof() {
        let line = infile.read_str();
        infile.readln();
        if let Some(x) = line.windows(2).position(|w| w == b"::") {
            cmm.writeln(&line[x..]);
        }
    }
    // a read error (the .evd is a directory) surfaces as an unhandled
    // EInOutError at the first read
    let c = fpc::ioresult();
    if c != 0 {
        fpc::io_crash(c, 1);
    }
    cmm.close();
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust mglue (addtools/mglue.dpr): glues the environment description
//! (.evd, up to a ^Z) and the text proper (.tpr) into the article's .miz.
//!   mglue article
//! No options are read: an option argument is only skipped by
//! GetMizFileName.

use mizar_kernel::runtime::console::out;
use mizar_kernel::runtime::monitor;
use mizar_kernel::runtime::version::copyright;
use mizar_kernel::runtime::version::pc_mizar_version_str;
use mizar_tools::fpc;
use mizar_tools::names::{cat, file_exam, get_miz_file_name};
use std::io::Read;
use std::io::Write;

/// BuffSize: the BlockRead size ($E000 + 1, the array 0..$E000 of char)
const BUFF_SIZE: usize = 0xE001;

/// BlockRead/BlockWrite of an untyped file: an error is the unhandled
/// EInOutError of the {$I+} check (one backtrace line in the golden)
fn crash(e: &std::io::Error) -> ! {
    fpc::io_crash(fpc::errno_code(e), 1)
}

fn open_read(name: &[u8]) -> std::fs::File {
    match std::fs::File::open(fpc::path(name)) {
        Ok(f) => f,
        Err(e) => crash(&e),
    }
}

fn open_write(name: &[u8]) -> std::fs::File {
    match std::fs::File::create(fpc::path(name)) {
        Ok(f) => f,
        Err(e) => crash(&e),
    }
}

fn main() {
    // The unit initializations: monitor's InitCtrl (mglue does not use
    // librenv: MIZFILES is never read)
    monitor::init_ctrl();
    out(&format!(
        "Mglue, {}\n{}\n",
        pc_mizar_version_str(),
        copyright()
    ));
    if std::env::args_os().len() == 1 {
        out("Syntax:  mglue ArticleName\n\n");
        monitor::halt(None, 1);
    }
    // GetMizFileName(''): an empty parameter is an access violation
    // (ParamStr(i)[1]) reported from 2 frames
    let name = get_miz_file_name(b"", 2);
    let evd = cat(&name.miz_file_name, b".evd");
    let tpr = cat(&name.miz_file_name, b".tpr");
    let miz = cat(&name.miz_file_name, b".miz");
    file_exam(&evd);
    file_exam(&tpr);
    out(&format!(
        "Processing {}\n",
        String::from_utf8_lossy(&name.miz_file_name)
    ));
    monitor::init_exit_proc();
    let mut target = open_write(&miz);
    {
        let mut source = open_read(&evd);
        let mut buf = vec![0u8; BUFF_SIZE];
        loop {
            let num_read = match source.read(&mut buf) {
                Ok(n) => n,
                Err(e) => crash(&e),
            };
            // for i:=NumRead downto 1 do if Buffer[i] = ^Z then
            //   begin NumRead:=i; goto 1 end
            // (Buffer[0] is not checked)
            let mut num_read = num_read;
            // a full read makes Pascal check Buffer[BuffSize+1], past the
            // array (no range check); its value cannot be reproduced, so
            // the last element of the array is the last one checked here
            let mut i = num_read.min(buf.len() - 1);
            while i >= 1 {
                if buf[i] == 0x1A {
                    num_read = i;
                    break;
                }
                i -= 1;
            }
            if let Err(e) = target.write_all(&buf[..num_read]) {
                crash(&e);
            }
            if num_read == 0 {
                break;
            }
        }
    }
    {
        let mut source = open_read(&tpr);
        let mut buf = vec![0u8; BUFF_SIZE];
        loop {
            let num_read = match source.read(&mut buf) {
                Ok(n) => n,
                Err(e) => crash(&e),
            };
            if let Err(e) = target.write_all(&buf[..num_read]) {
                crash(&e);
            }
            if num_read == 0 {
                break;
            }
        }
    }
    if let Err(e) = target.flush() {
        crash(&e);
    }
}

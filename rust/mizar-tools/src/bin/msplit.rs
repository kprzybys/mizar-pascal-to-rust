// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust msplit (addtools/msplit.dpr): splits an article into the
//! environment description (.evd, up to the `begin`) and the text proper
//! (.tpr).
//!   msplit [-l] article
//! Errors go to article.err; on an error the program halts with 1 and the
//! buffered .err text is lost (the Pascal halt does not flush it).

use mizar_kernel::runtime::console::{draw_message, out};
use mizar_kernel::runtime::librenv::init_libr_env;
use mizar_kernel::runtime::monitor;
use mizar_kernel::runtime::options::Options;
use mizar_kernel::runtime::version::{copyright, pc_mizar_version_str};
use mizar_parser::errhan::Errors;
use mizar_parser::mscanner::{MScanner, EOT, SY_BEGIN, SY_ENVIRON};
use mizar_parser::Position;
use mizar_tools::fpc::{self, TextIn, TextOut};
use mizar_tools::names::{cat, file_exam, get_miz_file_name};

/// FPC's report of an unhandled run-time error (no InitExitProc here): the
/// message, the backtrace and a blank line on stderr, exit code `code`
fn runtime_error(code: i32, frames: usize) -> ! {
    let z = "$0000000000000000";
    let mut s = format!("Runtime error {code} at {z}\n");
    for _ in 0..frames {
        s.push_str(&format!("  {z}\n"));
    }
    s.push('\n');
    use std::io::Write;
    let _ = std::io::stderr().write_all(s.as_bytes());
    std::process::exit(code)
}

fn read_source(name: &[u8]) -> Vec<u8> {
    match std::fs::read(fpc::path(name)) {
        Ok(v) => v,
        Err(_) => runtime_error(2, 4),
    }
}

fn main() {
    let mizfiles = init_libr_env();
    monitor::init_ctrl();
    out(&format!(
        "Msplit, {}\n{}\n",
        pc_mizar_version_str(),
        copyright()
    ));
    if std::env::args_os().len() == 1 {
        out("Syntax:  msplit [-l] ArticleName\n\n");
    }
    // GetOptions (before the names: ArticleExt is still empty), then
    // GetMizFileName('.miz')
    let opt = Options::get("");
    let name = get_miz_file_name(b".miz", 2);
    let miz_name = cat(&name.miz_file_name, &name.article_ext);
    // FileExam(MizFileName+'.miz') - the literal extension, before OpenErrors
    file_exam(&cat(&name.miz_file_name, b".miz"));
    out(&format!(
        "Processing {}.miz\n",
        String::from_utf8_lossy(&name.miz_file_name)
    ));
    // OpenErrors(MizFileName)
    let err_name = cat(&name.miz_file_name, b".err");
    if std::fs::write(fpc::path(&err_name), b"").is_err() {
        draw_message(
            &format!(
                "Can't open errors file '{}' for writing",
                String::from_utf8_lossy(&err_name)
            ),
            "",
        );
        monitor::halt(None, 1);
    }
    // FileExam(MizFiles+'mizar.dct')
    let dct_name = cat(mizfiles.as_bytes(), b"mizar.dct");
    file_exam(&dct_name);
    // InitSourceFile(MizFileName+ArticleExt, MizFiles+'mizar')
    let source = read_source(&miz_name);
    let dct = read_source(&dct_name);
    let mut scan = MScanner::init_scanning(source, dct, b"0 0 0", opt.long_lines);
    let mut err = Errors::default();
    scan.read_token(&mut err);
    if scan.cur_word.kind != SY_ENVIRON {
        err.error(scan.cur_pos, 212);
    }
    while scan.cur_word.kind != SY_BEGIN && scan.cur_word.kind != EOT {
        scan.read_token(&mut err);
    }
    if scan.cur_word.kind != SY_BEGIN {
        err.error(scan.cur_pos, 213);
    }
    let mut pos_begin: Position = scan.cur_pos;
    pos_begin.col -= 4;
    // CloseSourceFile
    drop(scan);
    // The .err text stays in the buffer: the Pascal halt does not flush it
    if err.error_nbr == 1 {
        out("**** One error detected.\n");
        std::process::exit(1);
    } else if err.error_nbr > 1 {
        out(&format!("**** {} error(s) detected.\n", err.error_nbr));
        std::process::exit(1);
    }
    // SourceText := MizFileName+'.miz' (not ArticleExt)
    let source_name = cat(&name.miz_file_name, b".miz");
    let mut source = match TextIn::reset(&source_name) {
        Ok(f) => f,
        Err(c) => fpc::io_crash(c, 1),
    };
    let evd_name = cat(&name.miz_file_name, b".evd");
    let mut target = match TextOut::rewrite(&evd_name, 0x6000) {
        Ok(f) => f,
        Err(c) => fpc::io_crash(c, 1),
    };
    let mut line_nbr = 1;
    let mut source_line = source.read_str();
    source.readln();
    while line_nbr < pos_begin.line {
        target.writeln(&source_line);
        source_line = source.read_str();
        source.readln();
        line_nbr += 1;
    }
    if pos_begin.col > 1 {
        let n = (pos_begin.col - 1) as usize;
        // EmptyLine
        let mut empty = true;
        for k in 1..=n {
            let c = if k <= source_line.len() {
                source_line[k - 1]
            } else {
                0
            };
            if c != b' ' {
                empty = false;
                break;
            }
        }
        if !empty {
            target.writeln(&source_line[..n.min(source_line.len())]);
        }
        // delete(SourceLine,1,PosBegin.Col-1)
        source_line.drain(..n.min(source_line.len()));
    }
    target.close();
    let tpr_name = cat(&name.miz_file_name, b".tpr");
    let mut target = match TextOut::rewrite(&tpr_name, 0x6000) {
        Ok(f) => f,
        Err(c) => fpc::io_crash(c, 1),
    };
    target.writeln(&source_line);
    while !source.eof() {
        source_line = source.read_str();
        source.readln();
        target.writeln(&source_line);
    }
    target.close();
}

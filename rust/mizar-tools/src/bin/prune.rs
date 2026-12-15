// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust prune (addtools/prune.dpr): writes name.$-$, the article
//! without trailing spaces and, with the options, without comments (-c)
//! and empty lines (-l); exit code 1 when nothing was pruned.

use mizar_kernel::runtime::console::{out, out_bytes};
use mizar_kernel::runtime::monitor::halt;
use mizar_kernel::runtime::version::copyright;
use mizar_tools::fpc::{self, TextIn, TextOut};
use mizar_tools::names::{args, cat, file_exam, get_miz_file_name};

/// OutFileBuf: array[1..$6000] of char
const OUT_BUF: usize = 0x6000;

fn main() {
    out(&format!("Pruner,  Version 2.0  {}\n", copyright()));
    let a = args();
    if a.is_empty() {
        out("Syntax:  prune ArticleName [-[lc]]\n\nOptions:\n   -l  Remove empty lines\n   -c  Remove comments\n\n");
        halt(None, 2);
    }
    let m = get_miz_file_name(b".miz", 2);
    let target = cat(&m.miz_file_name, b".$-$");
    let mut rem_empty = false;
    let mut rem_comments = false;
    let mut pruning = false;
    if a.len() > 1 {
        let mut options = a[1].clone();
        if options.is_empty() {
            fpc::access_violation(1);
        }
        if options[0] != b'-' {
            if a.len() > 2 {
                options = a[2].clone();
                if options.is_empty() {
                    fpc::access_violation(1);
                }
                if options[0] != b'-' {
                    options.clear();
                }
            } else {
                options.clear();
            }
        }
        rem_empty = options.contains(&b'l');
        rem_comments = options.contains(&b'c');
    }
    let src_name = cat(&m.miz_file_name, &m.article_ext);
    file_exam(&src_name);
    let mut l = src_name.clone();
    l.extend_from_slice(b" => ");
    l.extend_from_slice(&target);
    l.push(b'\n');
    out_bytes(&l);
    let mut inf = TextIn::reset(&src_name).unwrap_or_else(|c| fpc::io_crash(c, 1));
    let mut outf = TextOut::rewrite(&target, OUT_BUF).unwrap_or_else(|c| fpc::io_crash(c, 1));
    let mut empty_lines = 0i32;
    loop {
        let e = inf.eof();
        fpc::iocheck(1);
        if e {
            break;
        }
        let mut line = inf.read_str();
        fpc::iocheck(1);
        inf.readln();
        fpc::iocheck(1);
        if rem_comments {
            let c = fpc::pos(b"::", &line);
            if c > 0 {
                line.truncate(c - 1);
                pruning = true;
            }
        }
        if !line.is_empty() {
            // while Line[length(Line)] = ' ': Line[0] of the emptied string
            // is an access violation
            while line.last() == Some(&b' ') {
                line.pop();
                pruning = true;
                if line.is_empty() {
                    fpc::access_violation(1);
                }
            }
        }
        if line.is_empty() {
            empty_lines += 1;
        } else {
            if empty_lines > 0 {
                if rem_empty {
                    pruning = true;
                } else {
                    for _ in 0..empty_lines {
                        outf.writeln(b"");
                    }
                    empty_lines = 0;
                }
            }
            outf.writeln(&line);
        }
    }
    drop(inf);
    outf.close();
    if !pruning {
        halt(None, 1);
    }
    halt(None, 0)
}

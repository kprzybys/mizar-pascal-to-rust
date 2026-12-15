// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust edtfile (addtools/edtfile.dpr): applies the instructions of
//! name.edt to the article, writing name.$-$ (edt_han).
//!   edtfile ArticleName [-c] [-79]

use mizar_kernel::runtime::console::{draw_mizar_screen, finish_drawing, out, out_bytes};
use mizar_kernel::runtime::librenv::init_libr_env;
use mizar_kernel::runtime::monitor::{halt, init_ctrl, init_exit_proc};
use mizar_tools::edt_han::edit_file;
use mizar_tools::names::{args, cat, file_exam, get_miz_file_name};

fn main() {
    init_libr_env();
    init_ctrl();
    draw_mizar_screen("Editor");
    let a = args();
    if a.is_empty() {
        out("Syntax:  edtfile ArticleName [-c] [-79]\n");
        halt(None, 1);
    }
    init_exit_proc();
    let m = get_miz_file_name(b".miz", 3);
    let target = cat(&m.miz_file_name, b".$-$");
    let src_name = cat(&m.miz_file_name, &m.article_ext);
    file_exam(&src_name);
    file_exam(&cat(&m.miz_file_name, b".edt"));
    let mut l = src_name.clone();
    l.extend_from_slice(b" => ");
    l.extend_from_slice(&target);
    l.push(b'\n');
    out_bytes(&l);
    let opt = |s: &[u8]| a.len() > 1 && (a[1] == s || (a.len() > 2 && a[2] == s));
    let copying = !opt(b"-c");
    let force_short_lines = !opt(b"-79");
    edit_file(&src_name, &target, copying, force_short_lines, 2);
    finish_drawing();
    halt(None, 0)
}

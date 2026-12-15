// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust createvd (libtools/createvd.dpr): the environment description
//! (.evd) of an article from its environment (.evl), preceded by the
//! comments of article.cmm.
//!   createvd article \[environ]

use mizar_kernel::accom::envhan::{DirectiveKind, EnvironmentDescr};
use mizar_kernel::runtime::console::{draw_article_name, draw_mizar_screen, finish_drawing};
use mizar_kernel::runtime::librenv::init_libr_env;
use mizar_kernel::runtime::monitor;
use mizar_parser::errhan::Errors;
use mizar_tools::fpc::{self, TextIn, TextOut};
use mizar_tools::names::{cat, file_exam, get_environ_name, get_miz_file_name};

fn main() {
    // The unit initializations: librenv (CheckCompatibility) through
    // envhan, then monitor
    let _mizfiles = init_libr_env();
    monitor::init_ctrl();
    draw_mizar_screen("Creating Environment Description");
    monitor::init_exit_proc();
    // GetMizFileName('.evl'); GetEnvironName
    let name = get_miz_file_name(b".evl", 2);
    let env_file_name = get_environ_name(&name.miz_file_name, 2);
    let mut err = Errors::default();
    monitor::register_errors(&mut err);
    monitor::install_panic_hook();
    draw_article_name(&String::from_utf8_lossy(&name.miz_file_name));
    // assign(Target,MizFileName+'.evd'); rewrite
    let evd_name = cat(&name.miz_file_name, b".evd");
    let mut target = match TextOut::rewrite(&evd_name, 0x1000) {
        Ok(t) => t,
        Err(c) => fpc::io_crash(c, 1),
    };
    // CopyComments: if MFileExists(MizFileName+'.cmm')
    let cmm_name = cat(&name.miz_file_name, b".cmm");
    let cmm_is_file = std::fs::metadata(fpc::path(&cmm_name)).is_ok_and(|m| m.is_file());
    if cmm_is_file {
        if let Ok(mut cmm) = TextIn::reset(&cmm_name) {
            while !cmm.eof() {
                let line = cmm.read_str();
                cmm.readln();
                target.writeln(&line);
            }
            target.writeln(b"");
        }
    }
    target.writeln(b"environ");
    target.writeln(b"");
    // Env.LoadEvl(EnvFileName+ArticleExt)
    let evl_name = cat(&env_file_name, &name.article_ext);
    file_exam(&evl_name);
    let data = match std::fs::read(fpc::path(&evl_name)) {
        Ok(v) => v,
        // a directory: the XML reader's nil pointer (access violation)
        Err(_) => fpc::access_violation(3),
    };
    let env = EnvironmentDescr::load_evl(data);
    // PrintDirectives in the order of createvd.dpr
    let mut col: usize = 0;
    for d in [
        DirectiveKind::Vocabularies,
        DirectiveKind::Notations,
        DirectiveKind::Constructors,
        DirectiveKind::Registrations,
        DirectiveKind::Requirements,
        DirectiveKind::Definitions,
        DirectiveKind::Equalities,
        DirectiveKind::Expansions,
        DirectiveKind::Theorems,
        DirectiveKind::Schemes,
    ] {
        print_directives(
            &mut target,
            &mut col,
            env.dir(d).iter().map(|a| a.name.as_slice()).collect(),
            d.name(),
        );
    }
    target.writeln(b"");
    target.close();
    finish_drawing();
}

/// WriteString(aStr, fTail)
fn write_string(target: &mut TextOut, col: &mut usize, s: &[u8], f_tail: usize) {
    let mut a_str = vec![b' '];
    a_str.extend_from_slice(s);
    if *col + a_str.len() + f_tail <= 79 {
        target.write(&a_str);
        *col += a_str.len();
    } else {
        target.writeln(b"");
        target.blanks(5);
        target.write(&a_str);
        *col = a_str.len() + 5;
    }
}

/// PrintDirectives
fn print_directives(target: &mut TextOut, col: &mut usize, items: Vec<&[u8]>, dir_name: &[u8]) {
    if items.is_empty() {
        return;
    }
    let mut first = 0;
    if items[0] == b"HIDDEN" {
        first = 1;
        if items.len() == 1 {
            return;
        }
    }
    target.write(b" ");
    target.write(dir_name);
    *col = dir_name.len() + 1;
    for item in &items[first..items.len() - 1] {
        write_string(target, col, item, 1);
        target.write(b",");
        *col += 1;
    }
    write_string(target, col, items[items.len() - 1], 1);
    target.writeln(b";");
}

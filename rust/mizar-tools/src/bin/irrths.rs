// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust irrths (usrtools/irrths.dpr): reports the `theorems` and
//! `schemes` directives of the environment that the article text does not
//! use (errors 706 and 707) and drops them from name.$ev.
//!   irrths \[-q -l -s ...] article \[environ] \[-a]
//! The text is scanned from `begin` on: an MML identifier (token kind 'A')
//! marks its number in ImpTheorems, an identifier after `from` (kind 'I')
//! marks it in ImpSchemes. With -a (ParamStr(2) or ParamStr(3)) the
//! environment is read from name.$ev instead of name.evl.

use mizar_kernel::accom::envhan::{DirectiveKind, EnvironmentDescr};
use mizar_kernel::runtime::console::{
    display_line, draw_mizar_screen, finish_drawing, init_display_line, out, set_quiet,
};
use mizar_kernel::runtime::librenv::init_libr_env;
use mizar_kernel::runtime::monitor::{self, halt};
use mizar_kernel::runtime::options::Options;
use mizar_parser::errhan::Errors;
use mizar_parser::mobjects::NatSet;
use mizar_parser::mscanner::{MScanner, EOT, SY_BEGIN, SY_FROM};
use mizar_scanner::Tokens;
use mizar_tools::env;
use mizar_tools::fpc::{self, TextIn};
use mizar_tools::names::{cat, file_exam, get_environ_name, get_miz_file_name};

/// MMLIdentifier ({A #65}) and Identifier ({I #73})
const MML_IDENTIFIER: u8 = b'A';
const IDENTIFIER: u8 = b'I';

fn main() {
    let mizfiles = init_libr_env();
    monitor::init_ctrl();
    draw_mizar_screen("Irrelevant 'theorems' & 'schemes' Detector");
    let name = get_miz_file_name(b".miz", 3);
    let env_file_name = get_environ_name(&name.miz_file_name, 2);
    let article_id = name.article_name.to_ascii_uppercase();
    let article_ext = String::from_utf8_lossy(&name.article_ext).into_owned();
    let opt = Options::get(&article_ext);
    set_quiet(opt.quiet);
    // InitExitProc (after the names and the options, as in the program)
    monitor::init_exit_proc();
    let mut err = Errors::default();
    if opt.stop_on_error {
        err.stop_on_error = Some(monitor::stop_on_error);
    }
    monitor::register_errors(&mut err);
    monitor::install_panic_hook();
    let miz = cat(&name.miz_file_name, &name.article_ext);
    file_exam(&miz);
    let err_name = cat(&name.miz_file_name, b".err");
    monitor::open_errors_or_halt(&String::from_utf8_lossy(&err_name));

    // InitArticle: -a as ParamStr(2) (ParamCount 2) or ParamStr(3)
    let args: Vec<Vec<u8>> = std::env::args_os()
        .skip(1)
        .map(|a| {
            use std::os::unix::ffi::OsStringExt;
            a.into_vec()
        })
        .collect();
    let use_ev = if args.len() == 2 {
        args[1] == b"-a"
    } else {
        args.len() > 2 && args[2] == b"-a"
    };
    let evl_name = cat(&env_file_name, if use_ev { b".$ev" } else { b".evl" });
    file_exam(&evl_name);
    let evl = match std::fs::read(fpc::path(&evl_name)) {
        Ok(d) => d,
        Err(e) => fpc::io_crash(fpc::errno_code(&e), 1),
    };
    let mut env = EnvironmentDescr::load_evl(evl);
    let mut imp_theorems = NatSet::default();
    let mut imp_schemes = NatSet::default();

    // ProcessText
    init_display_line("Scanning");
    let dct_name = cat(&env_file_name, b".dct");
    fn read_or_run_error(p: &[u8], err: &mut Errors) -> Vec<u8> {
        match std::fs::read(fpc::path(p)) {
            Ok(v) => v,
            Err(_) => monitor::run_error(2, 0, monitor::cur_pos(), Some(err)),
        }
    }
    let source = read_or_run_error(&miz, &mut err);
    let dct = read_or_run_error(&dct_name, &mut err);
    // InitScanning(MizFileName+ArticleExt, EnvFileName); no LoadPrf
    let mut scan = MScanner::init_scanning(source, dct, b"0 0 0", opt.long_lines);
    // LoadPrf(EnvFileName) at CurPos 1 0 (StartScaner)
    monitor::set_cur_pos(scan.cur_pos);
    let (m, s, p) = env::read_prf(&env_file_name, 4);
    scan.mode_max_args = m;
    scan.struct_mode_max_args = s;
    scan.pred_max_args = p;
    scan.read_token(&mut err);
    while scan.cur_word.kind != SY_BEGIN && scan.cur_word.kind != EOT {
        scan.read_token(&mut err);
    }
    while scan.cur_word.kind != EOT {
        monitor::set_cur_pos(scan.cur_pos);
        if scan.cur_pos.line % 4 == 0 {
            display_line(scan.cur_pos.line, err.error_nbr);
        }
        match scan.cur_word.kind {
            MML_IDENTIFIER => {
                display_line(scan.cur_pos.line, err.error_nbr);
                imp_theorems.insert_elem(scan.cur_word.nr);
            }
            SY_FROM => {
                scan.read_token(&mut err);
                if scan.cur_word.kind != IDENTIFIER {
                    display_line(scan.cur_pos.line, err.error_nbr);
                    imp_schemes.insert_elem(scan.cur_word.nr);
                }
            }
            _ => {}
        }
        scan.read_token(&mut err);
    }
    monitor::set_cur_pos(scan.cur_pos);
    // FinishScanning: EnvFileName.idx
    let idx = scan.finish_scanning(&article_id, mizfiles.as_bytes());
    let idx_name = cat(&env_file_name, b".idx");
    if let Err(e) = std::fs::write(fpc::path(&idx_name), idx) {
        fpc::io_crash(fpc::errno_code(&e), 1);
    }

    // FinishArticle: LoadDct, the lines "<kind><nr> <spelling>" of
    // EnvFileName.dct as FPC's text file reads them
    let mut dct = match TextIn::reset(&dct_name) {
        Ok(f) => f,
        Err(code) => fpc::io_crash(code, 3),
    };
    let mut tokens = Tokens::default();
    loop {
        let e = dct.seekeof();
        fpc::iocheck(3);
        if e {
            break;
        }
        let kind = dct.read_char();
        fpc::iocheck(3);
        let nr = dct.read_int();
        fpc::iocheck(3);
        let _dummy = dct.read_char();
        fpc::iocheck(3);
        let spelling = dct.read_str();
        fpc::iocheck(3);
        dct.readln();
        fpc::iocheck(3);
        tokens.insert(kind, nr, spelling);
    }
    // lToken^.fLexem.Nr with lToken = ObjectOf(fStr): a nil lToken is an
    // access violation (assertions are off)
    let token_nr = |spelling: &[u8]| -> i32 {
        match tokens.search(spelling) {
            Some(i) => tokens.items[i].1,
            None => fpc::access_violation(2),
        }
    };
    let mut irr_the = 0;
    let mut irr_sch = 0;
    for d in [DirectiveKind::Theorems, DirectiveKind::Schemes] {
        let k = d as usize;
        let (set, code) = if d == DirectiveKind::Theorems {
            (&imp_theorems, 706)
        } else {
            (&imp_schemes, 707)
        };
        let mut keep = vec![true; env.directive[k].len()];
        for i in 0..env.directive[k].len() {
            let item = &env.directive[k][i];
            if !set.has_in_dom(token_nr(&item.name)) {
                err.error(item.pos, code);
                keep[i] = false;
                if d == DirectiveKind::Theorems {
                    irr_the += 1;
                } else {
                    irr_sch += 1;
                }
            }
        }
        let mut i = 0;
        env.directive[k].retain(|_| {
            i += 1;
            keep[i - 1]
        });
    }
    if irr_the > 0 || irr_sch > 0 {
        let ev = cat(&env_file_name, b".$ev");
        let stored = env.store_evl(&article_id);
        if let Err(e) = std::fs::write(fpc::path(&ev), stored) {
            fpc::io_crash(fpc::errno_code(&e), 1);
        }
    }
    out("\n");
    if irr_the == 1 {
        out("**** One irrelevant 'theorems' directive detected.\n");
    } else if irr_the > 1 {
        out(&format!(
            "**** {irr_the} irrelevant 'theorems' directives detected.\n"
        ));
    }
    if irr_sch == 1 {
        out("**** One irrelevant 'schemes' directive detected.\n");
    } else if irr_sch > 1 {
        out(&format!(
            "**** {irr_sch} irrelevant 'schemes' directives detected.\n"
        ));
    }
    finish_drawing();
    halt(Some(&err), 0)
}

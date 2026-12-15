// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust tokenizer (usrtools/tokenizer.dpr): writes every token of the
//! article (the scanner's tokens after the first, EOT included) with its
//! spelling and position to EnvFileName.tok, and the identifier dictionary
//! to EnvFileName.idx.
//!   tokenizer \[-q -l -s ...] article \[environ]
//! No Mizar screen, no .err file: the errors of the scanner only count.

use mizar_kernel::runtime::console::{out, set_quiet};
use mizar_kernel::runtime::librenv::init_libr_env;
use mizar_kernel::runtime::monitor;
use mizar_kernel::runtime::options::Options;
use mizar_kernel::xmldict::{AT_SPELLING, EL_TOKEN, EL_TOKENS};
use mizar_parser::errhan::Errors;
use mizar_parser::mscanner::{MScanner, EOT};
use mizar_parser::xml::XmlOutStream;
use mizar_parser::Position;
use mizar_tools::env;
use mizar_tools::fpc;
use mizar_tools::names::{cat, file_exam, get_environ_name, get_miz_file_name};

fn main() {
    // The unit initializations (librenv, monitor), then InitExitProc first
    // of the program body (unlike envget/irrths): a crash prints its
    // _Halt_ message even before the names
    let mizfiles = init_libr_env();
    monitor::init_ctrl();
    monitor::init_exit_proc();
    let name = get_miz_file_name(b".miz", 3);
    let env_file_name = get_environ_name(&name.miz_file_name, 2);
    let article_id = name.article_name.to_ascii_uppercase();
    let article_ext = String::from_utf8_lossy(&name.article_ext).into_owned();
    let opt = Options::get(&article_ext);
    set_quiet(opt.quiet);
    let mut err = Errors::default();
    if opt.stop_on_error {
        err.stop_on_error = Some(monitor::stop_on_error);
    }
    monitor::register_errors(&mut err);
    monitor::install_panic_hook();
    let miz = cat(&name.miz_file_name, &name.article_ext);
    let dct_name = cat(&env_file_name, b".dct");
    // FileExam(MizFileName+ArticleExt); FileExam(EnvFileName+'.dct')
    file_exam(&miz);
    file_exam(&dct_name);
    // InitScanning(MizFileName+ArticleExt, EnvFileName)
    fn read_or_run_error(p: &[u8], err: &mut Errors) -> Vec<u8> {
        match std::fs::read(fpc::path(p)) {
            Ok(v) => v,
            Err(_) => monitor::run_error(2, 0, monitor::cur_pos(), Some(err)),
        }
    }
    let source = read_or_run_error(&miz, &mut err);
    let dct = read_or_run_error(&dct_name, &mut err);
    let mut scan = MScanner::init_scanning(source, dct, b"0 0 0", opt.long_lines);
    // LoadPrf(EnvFileName) at CurPos 1 0 (StartScaner)
    monitor::set_cur_pos(scan.cur_pos);
    let (m, s, p) = env::read_prf(&env_file_name, 3);
    scan.mode_max_args = m;
    scan.struct_mode_max_args = s;
    scan.pred_max_args = p;

    // ProcessArticle: AddToken stores gScanner^.fLexem (the token after
    // CurWord), so the first one is skipped and EOT is the last stored
    let mut words: Vec<(Vec<u8>, Position)> = Vec::new();
    let add_token =
        |scan: &mut MScanner, err: &mut Errors, words: &mut Vec<(Vec<u8>, Position)>| {
            scan.read_token(err);
            words.push((scan.ahead_word.spelling.clone(), scan.ahead_pos));
        };
    add_token(&mut scan, &mut err, &mut words);
    while scan.cur_word.kind != EOT {
        add_token(&mut scan, &mut err, &mut words);
    }

    // WriteTOCfile
    let mut o = XmlOutStream::open();
    o.out_x_el_start0(EL_TOKENS);
    for (spelling, pos) in &words {
        o.out_x_el_start(EL_TOKEN);
        o.out_x_quoted_attr(AT_SPELLING, spelling);
        o.out_pos_as_attrs(*pos);
        o.out_x_el_end0();
    }
    o.out_x_el_end(EL_TOKENS);
    let tok_name = cat(&env_file_name, b".tok");
    if std::fs::write(fpc::path(&tok_name), &o.out).is_err() {
        // OpenFile's failed rewrite leaves InOutRes set; the writes are
        // then no-ops and Done's Close reports 103 'File not open' (the
        // golden's 7 backtrace lines for a read-only directory)
        fpc::io_crash(103, 7);
    }

    // FinishScanning: EnvFileName.idx, then FinishDrawing
    let idx = scan.finish_scanning(&article_id, mizfiles.as_bytes());
    let idx_name = cat(&env_file_name, b".idx");
    if let Err(e) = std::fs::write(fpc::path(&idx_name), idx) {
        fpc::io_crash(fpc::errno_code(&e), 1);
    }
    out("\n");
    // the exit procedure: _Halt_(ExitCode), 1 when the scanner counted errors
    monitor::halt(Some(&err), 0)
}

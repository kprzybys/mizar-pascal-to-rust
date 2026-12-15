// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust envget (libtools/envget.dpr): reads the environment of an
//! article (the part before `begin`) and stores it as name.evl.
//!   envget article \[environ]
//! It is makeenv's phase 1 (ReadEnvironment) without options: no -h, so
//! InsertHiddenFiles is false, no -l (LongLines false). Errors go to
//! name.err; the .evl is written even when the environment has errors and
//! the exit code is then 1.

use mizar_kernel::accom::envhan::EnvironmentDescr;
use mizar_kernel::runtime::console::{
    draw_errors_msg, draw_mizar_screen, finish_drawing, out_bytes,
};
use mizar_kernel::runtime::librenv::init_libr_env;
use mizar_kernel::runtime::monitor::{self, halt};
use mizar_parser::errhan::Errors;
use mizar_tools::fpc;
use mizar_tools::names::{cat, file_exam, get_environ_name, get_miz_file_name};

fn main() {
    // The unit initializations: librenv (CheckCompatibility of mml.ini)
    // before monitor's InitCtrl, as in the uses clauses
    let mizfiles = init_libr_env();
    monitor::init_ctrl();
    draw_mizar_screen("Environment Dumper");
    // GetArticleName; GetEnvironName (ParamStr(i)[1] of an empty argument is
    // an access violation: 3 frames in GetMizFileName, 2 in GetEnvironName)
    let name = get_miz_file_name(b".miz", 3);
    let env_file_name = get_environ_name(&name.miz_file_name, 2);
    let article_id = name.article_name.to_ascii_uppercase();
    let miz = cat(&name.miz_file_name, &name.article_ext);
    // FileExam(MizFileName+ArticleExt); DrawArticleName
    file_exam(&miz);
    out_bytes(&cat(b"Processing: ", &cat(&miz, b"\n")));
    // InitExitProc; OpenErrors(MizFileName)
    monitor::init_exit_proc();
    let err_name = cat(&name.miz_file_name, b".err");
    monitor::open_errors_or_halt(&String::from_utf8_lossy(&err_name));
    // FileExam(MizFiles+MML+'.vct'); LocFilesCollection.Insert (no effect
    // before Accomodate)
    let vct = cat(mizfiles.as_bytes(), b"mml.vct");
    file_exam(&vct);
    let mut err = Errors::default();
    // Env.ReadEnvironment: FileExam(MizFiles+'mizar.dct'),
    // FileExam(MizFileName+ArticleExt), then InitScanning: a file that
    // cannot be read (a directory) is RunError(2)
    let dct_name = cat(mizfiles.as_bytes(), b"mizar.dct");
    file_exam(&dct_name);
    file_exam(&miz);
    let read_or_run_error = |p: &[u8], err: &mut Errors| -> Vec<u8> {
        match std::fs::read(fpc::path(p)) {
            Ok(v) => v,
            Err(_) => monitor::run_error(2, 0, monitor::cur_pos(), Some(err)),
        }
    };
    let dct = read_or_run_error(&dct_name, &mut err);
    let source = read_or_run_error(&miz, &mut err);
    let env = EnvironmentDescr::read_environment(source, dct, false, false, &mut err);
    // Env.StoreEvl(EnvFileName+'.evl')
    let evl_name = cat(&env_file_name, b".evl");
    let evl = env.store_evl(&article_id);
    if let Err(e) = std::fs::write(fpc::path(&evl_name), evl) {
        // rewrite of XMLOutStreamObj.OpenFile without {$I-}: an unhandled
        // EInOutError (the number of frames is not verified)
        fpc::io_crash(fpc::errno_code(&e), 1);
    }
    // CloseErrors; DrawErrorsMsg(ErrorNbr); FinishDrawing
    draw_errors_msg(err.error_nbr);
    finish_drawing();
    // The exit procedure: _Halt_(ExitCode), 1 when errors were counted
    halt(Some(&err), 0)
}

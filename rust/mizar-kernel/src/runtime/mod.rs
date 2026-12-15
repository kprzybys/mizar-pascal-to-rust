// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The run-time of the stand-alone Mizar programs (makeenv, accom,
//! naccom; verifier, exporter, transfer): what the Pascal programs take
//! from base/ for their start, console and end.
//! - `version`  pcmizver: version and copyright strings
//! - `librenv`  InitLibrEnv (MizFiles: $MIZFILES or the program's
//!   directory) and CheckCompatibility of mml.ini
//! - `mizenv`   the article's names (GetArticleName, GetEnvironName),
//!   FileExam, EnvFileExam, GetFileTime
//! - `options`  GetOptions (-q -p -a -c -l -s -u -x), GetTransfOptions
//! - `console`  mconsole (DrawMizarScreen, InitDisplayLine/DisplayLine,
//!   DrawPass, DrawTime, DrawMessage, ...) and the log file
//! - `mtime`    TimeMark, ReportTime, gStartTime
//! - `monitor`  OpenErrors/CloseErrors, Halt and RunError through the exit
//!   procedure _Halt_, the panic hook, the SIGINT/SIGQUIT/SIGTERM handler
//!
//! The order of the start follows the Pascal program: the unit
//! initializations (librenv's CheckCompatibility before monitor's
//! InitCtrl, as in the uses clauses of the accommodator programs), then
//! the program's body (DrawMizarScreen, GetArticleName, GetEnvironName,
//! FileExam, InitExitProc, OpenErrors, ...).

pub mod console;
pub mod librenv;
pub mod mizenv;
pub mod monitor;
pub mod mtime;
pub mod options;
pub mod version;

/// EmptyParameterList: Noise, "****  Empty Parameter List ? ****" and
/// Halt(2) (through _Halt_ when the exit procedure is armed)
pub fn empty_parameter_list() -> ! {
    console::out(&format!(
        "{}\n****  Empty Parameter List ? ****\n",
        console::NOISE
    ));
    monitor::halt(None, 2)
}

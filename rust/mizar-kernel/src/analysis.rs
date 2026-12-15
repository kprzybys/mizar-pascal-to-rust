// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The analyzer and checker stages as plain Rust (kernel/analyzer.pas
//! Analyze, the exporter's steps from SaveFormats to SaveProperties of
//! kernel/extunit.pas, and the verifier's InitPrepData and Prepare with
//! ClassicalChecker). kernel/rsanalyzer.pas and kernel/rschecker.pas, the
//! C bridges that F1b deleted, used to wrap this.
//!
//! The analysis owns MizFileName.xml and keeps the errors, in the order
//! they were found, for the caller to report. The checker stage is
//! prepstage::check (see verfinit::check_with), which takes its hooks
//! directly.
//!
//! The run-time errors of errhan (OverflowError, MizAssert, RunTimeError,
//! panics "OverflowError N" and so on here) end the program through its
//! exit procedure, which reports the error number at CurPos. The panic
//! hook, from `analyze` to `Analysis::close`, calls `crash_cb` with the
//! exit code (97, 98, 99), the error number and CurPos; during Analyze it
//! first writes what the report's buffer had flushed of .xml and hands the
//! errors found so far to `error_cb`. Any other panic (a nil dereference or
//! an index out of range of the Pascal, which has no numbered error) is
//! passed as exit code 216, the General Protection fault a nil dereference
//! gives in Pascal. `crash_cb` must not return (it ends the program as
//! errhan does). With StopOnError the analysis stops at its first error in
//! the same way: the hook writes .xml and hands the errors to `error_cb`,
//! whose Error halts the program.
//!
//! The files the Pascal checks with FileExam (EnvFileName.ere, .atr, .ecl,
//! .eno for Analyze, .vcl, .cho, .sgl for the exporter) are checked by the
//! caller, so that a missing one ends the program as FileExam does; see
//! `Analysis::export` for .cho and .sgl.

use crate::analyzer::Analyzer;
use crate::iocorrel::OutVrfFile;
use crate::prepstage::{CrashCb, ErrorCb};
use crate::Kernel;
use mizar_parser::formats::Formats;
use mizar_parser::Position;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};

pub struct Analysis {
    a: Analyzer,
}

impl Analysis {
    /// CurPos as Analyze left it.
    pub fn cur_pos(&self) -> Position {
        self.a.k.cur_pos
    }

    /// The number of errors Analyze found.
    pub fn error_count(&self) -> i32 {
        self.a.k.err.list.len() as i32
    }

    /// The i-th error (from 0, in the order found): line, column, number.
    pub fn error(&self, i: i32) -> (i32, i32, i32) {
        let (pos, e) = self.a.k.err.list[i as usize];
        (pos.line, pos.col, e)
    }

    /// ConstrBase\[c] (correl) as Analyze set it, c in the order of
    /// ConstructorsKind.
    pub fn constr_base(&self, c: i32) -> i32 {
        self.a.d.constr_base[c as usize]
    }

    /// The exporter's steps from SaveFormats to SaveProperties (extunit.pas,
    /// when ErrorNbr = 0): writes MizFileName.dfr, .dno, .dco, .dcl, .def,
    /// .did, .drd, .dpr. gFormatsBase is the number of formats of
    /// EnvFileName.frm and gFormatsColl is loaded from EnvFileName.frx, as the
    /// parser and transfer stages leave them. 0 on success, 1 if .frm or .frx
    /// cannot be read. If EnvFileName.cho (2) or .sgl (3) cannot be read, only
    /// .dfr is written, as SaveFormats does before InConstrNum and
    /// ReadSignatureList examine them: the caller then ends the program with
    /// FileExam.
    pub fn export(&mut self, env_file_name: &str, miz_file_name: &str, article_name: &str) -> i32 {
        let (Ok(frm), Ok(frx)) = (
            std::fs::read(format!("{env_file_name}.frm")),
            std::fs::read(format!("{env_file_name}.frx")),
        ) else {
            return 1;
        };
        let formats_base = Formats::load(&frm).count();
        let formats = Formats::load(&frx);
        let readable = |ext: &str| std::fs::File::open(format!("{env_file_name}.{ext}")).is_ok();
        let an = &mut self.a;
        ANALYZER.store(an, Ordering::SeqCst);
        let missing = [("cho", 2), ("sgl", 3)]
            .into_iter()
            .find(|(ext, _)| !readable(ext));
        if let Some((_, r)) = missing {
            crate::extunit::save_formats(env_file_name, miz_file_name, &formats, formats_base);
            ANALYZER.store(std::ptr::null_mut(), Ordering::SeqCst);
            return r;
        }
        an.export_signature(
            env_file_name,
            miz_file_name,
            article_name,
            &formats,
            formats_base,
        );
        ANALYZER.store(std::ptr::null_mut(), Ordering::SeqCst);
        0
    }

    /// Ends the analysis: the default panic hook is back and the analysis
    /// is dropped.
    pub fn close(self) {
        let _ = std::panic::take_hook();
        drop(self);
    }
}

/// InOutFileBuffSize (the buffer of the report file)
const IN_OUT_FILE_BUFF_SIZE: usize = 0x4000;

/// The analyzer while Rust code runs on it, for the panic hook
static ANALYZER: AtomicPtr<Analyzer> = AtomicPtr::new(std::ptr::null_mut());
/// Whether the hook is in Analyze (then it writes .xml and the errors)
static ANALYZING: AtomicBool = AtomicBool::new(false);
/// CurPos at the start of the next analyze (Pascal's in-memory Analyze
/// starts where the transfer left the global CurPos); (1,1) when unset
static START_POS: std::sync::Mutex<Option<Position>> = std::sync::Mutex::new(None);

/// Sets CurPos for the start of the next analyze
pub fn set_analyze_start_pos(pos: Position) {
    *START_POS.lock().unwrap() = Some(pos);
}

/// The crash callback's (code, number) for a panic. A panic without a
/// Pascal error number becomes RunError(216); its message and location go
/// to stderr, as there is nothing else to find it by.
pub(crate) fn crash_code(info: &std::panic::PanicHookInfo) -> (i32, i32) {
    let msg = info.payload_as_str();
    if let Some(c) = msg.and_then(run_error) {
        return c;
    }
    if msg != Some("StopOnError") {
        eprintln!("\nRust panic: {}", info);
    }
    (GENERAL_PROTECTION_FAULT, 0)
}

/// RunError(216): General Protection fault
const GENERAL_PROTECTION_FAULT: i32 = 216;
/// RunError(101): Disk write error
const DISK_WRITE_ERROR: i32 = 101;

fn report_errors(a: &Analyzer, error_cb: ErrorCb) {
    for (pos, e) in &a.k.err.list {
        error_cb(pos.line, pos.col, *e);
    }
}

/// The exit code and RTErrorCode of a panic "OverflowError N",
/// "MizAssert N" or "RunTimeError N" (the errhan procedures)
fn run_error(msg: &str) -> Option<(i32, i32)> {
    // Pascal's RunError(N) (215, 213...): the message names it anywhere
    if let Some((_, rest)) = msg.split_once("RunError ") {
        let n: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(n) = n.parse() {
            return Some((n, 0));
        }
    }
    let mut w = msg.split([' ', ':']);
    let code = match w.next()? {
        "OverflowError" => 97,
        "MizAssert" => 98,
        "RunTimeError" => 99,
        _ => return None,
    };
    Some((code, w.next()?.parse().ok()?))
}

/// The analyzer's switches: Verifying, mconsole's AxiomsAllowed and
/// StopOnError.
#[derive(Clone, Copy)]
pub struct AnalyzeOptions {
    pub verifying: bool,
    pub axioms_allowed: bool,
    pub stop_on_error: bool,
}

/// Analyze: reads MizFileName.par (and the environment), writes
/// MizFileName.xml. `verifying` and `axioms_allowed` are the analyzer's
/// Verifying and mconsole's AxiomsAllowed, `stop_on_error` mconsole's
/// StopOnError. None if .par cannot be read. If .xml cannot be written, the
/// errors are handed to `error_cb` and the program ends with RunError(101)
/// through `crash_cb`.
pub fn analyze(
    env_file_name: &str,
    miz_file_name: &str,
    article_id: &[u8],
    miz_files: &[u8],
    opts: AnalyzeOptions,
    error_cb: ErrorCb,
    crash_cb: CrashCb,
) -> Option<Box<Analysis>> {
    let Ok(par) = std::fs::read(format!("{miz_file_name}.par")) else {
        return None;
    };
    let rep = OutVrfFile::open_with_xsl(miz_files);
    let mut k = Kernel::new();
    k.stop_on_error = opts.stop_on_error;
    if let Some(pos) = START_POS.lock().unwrap().take() {
        k.cur_pos = pos;
    }
    let a = Box::into_raw(Box::new(Analysis {
        a: Analyzer::new(k, rep, opts.verifying, opts.axioms_allowed),
    }));
    let xml_name = format!("{miz_file_name}.xml");
    let default_hook = std::panic::take_hook();
    let hook_xml_name = xml_name.clone();
    std::panic::set_hook(Box::new(move |info| {
        let p = ANALYZER.swap(std::ptr::null_mut(), Ordering::SeqCst);
        if p.is_null() {
            return default_hook(info);
        }
        let (code, nr) = crash_code(info);
        // SAFETY: the analysis lives on the heap until Analysis::close,
        // and the code that panicked does not run again: crash_cb ends the
        // program. (Formally this reads through a pointer whose &mut the
        // panicking frames still hold.)
        let a = unsafe { &*p };
        if ANALYZING.load(Ordering::SeqCst) {
            let xml = a.rep.o.bytes();
            let _ = std::fs::write(
                &hook_xml_name,
                &xml[..xml.len() / IN_OUT_FILE_BUFF_SIZE * IN_OUT_FILE_BUFF_SIZE],
            );
            report_errors(a, error_cb);
        }
        crash_cb(code, nr, a.k.cur_pos.line, a.k.cur_pos.col);
    }));
    // SAFETY: `a` was just allocated; only the hook reads it meanwhile.
    let an = unsafe { &mut (*a).a };
    ANALYZING.store(true, Ordering::SeqCst);
    ANALYZER.store(an, Ordering::SeqCst);
    an.analyze(env_file_name, article_id, miz_files, par);
    ANALYZER.store(std::ptr::null_mut(), Ordering::SeqCst);
    ANALYZING.store(false, Ordering::SeqCst);
    if std::fs::write(&xml_name, an.rep.o.bytes()).is_err() {
        report_errors(an, error_cb);
        crash_cb(DISK_WRITE_ERROR, 0, an.k.cur_pos.line, an.k.cur_pos.col);
    }
    // SAFETY: the hook no longer reads it (ANALYZER is null and the hook
    // is replaced by close before the pointer is dropped).
    Some(unsafe { Box::from_raw(a) })
}

#[cfg(test)]
mod tests {
    use super::run_error;

    #[test]
    fn run_error_codes() {
        assert_eq!(run_error("MizAssert 7506"), Some((98, 7506)));
        assert_eq!(run_error("RunTimeError 2037: x"), Some((99, 2037)));
        assert_eq!(
            run_error("RunError 215: NatFunc.Add overflow"),
            Some((215, 0))
        );
        assert_eq!(
            run_error("MList.At: index out of range (RunError 213)"),
            Some((213, 0))
        );
        assert_eq!(run_error("index out of bounds"), None);
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! kernel/verfinit.pas (InitVerifier, the passes, VerifierError,
//! VerifierExitProc, MSMVerifyArticle) with the stages the verifier runs:
//! base/rsparser.pas (ParseArticle, MSMArticle, TransferToAnalyzer),
//! kernel/rsanalyzer.pas (AnalyzeArticle) and kernel/rschecker.pas
//! (CheckArticle), the bridges through which the Pascal verifier called
//! the Rust stages. Their order of FileExam, error reports, displays and
//! run-time errors is kept, so the console, the .err and the exit code are
//! those of the Pascal verifier.
//!
//! The program's errors (errhan's ErrorNbr and the .err text) are one
//! global `Errors`; `error` is errhan.Error with PutError = VerifierError
//! (the error, then DisplayLine) until the exit procedure sets PutError :=
//! WriteError. CurPos is the global one of `monitor`.
//!
//! For the exporter (kernel/exporter.dpr), which shares the start
//! (`init_verifier` with its own title), `error`, the passes and the
//! parser stages.

use crate::analysis::{analyze as run_analyze, set_analyze_start_pos, Analysis, AnalyzeOptions};
use crate::e_prep::save_theorems_and_schemes;
use crate::mizprep::PrepHooks;
use crate::prepstage::{check, export_prep, CheckOptions, ClassicalChecker, Display};
use crate::runtime::console::{
    display_line, display_line_in_signal, draw_article_name, draw_errors_msg, draw_message,
    draw_mizar_screen, draw_time, draw_verifier_exit, finish_drawing, flush_out, init_display_line,
    out, quiet, set_finishing_pass, set_fpc_buffering, set_quiet,
};
use crate::runtime::empty_parameter_list;
use crate::runtime::librenv::init_libr_env;
use crate::runtime::mizenv::{file_exam, get_article_name, Article};
use crate::runtime::monitor::{self, cur_pos, raw_out, set_cur_pos, LineBuf};
use crate::runtime::mtime::{elapsed_time, report_time, start_time, time_mark, write_time};
use crate::runtime::options::Options;
use mizar_parser::errhan::Errors;
use mizar_parser::formats::Formats;
use mizar_parser::front;
use mizar_parser::pragmas::PragmaTables;
use mizar_parser::Position;
use std::ffi::OsStr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicPtr, Ordering};
use std::sync::OnceLock;

/// The errors of the program (leaked at the start: they live until the
/// process ends)
static ERR: AtomicPtr<Errors> = AtomicPtr::new(std::ptr::null_mut());
/// ErrorNbr, also for the exit procedure in the signal handler
static ERROR_NBR: AtomicI32 = AtomicI32::new(0);
/// PutError is VerifierError (the error is displayed), not WriteError
static DISPLAY_ERRORS: AtomicBool = AtomicBool::new(false);
/// The front end shows its progress (errhan::progress): trivdemo's
/// in-memory passes, not rsparser's and rsanalyzer's
static FRONT_PROGRESS: AtomicBool = AtomicBool::new(false);
/// PassTime (0 until the first InitPass: ReportTime gives the time of day)
static PASS_TIME: AtomicI32 = AtomicI32::new(0);
/// The names and the options of the start
static START: OnceLock<(Article, Options)> = OnceLock::new();

fn errors() -> &'static mut Errors {
    let p = ERR.load(Ordering::SeqCst);
    assert!(!p.is_null(), "verfinit: errors used before init_verifier");
    // SAFETY: leaked in init_verifier; the program is single-threaded and
    // no other reference to it is held across a call into this module.
    unsafe { &mut *p }
}

/// The article's names
pub fn article() -> &'static Article {
    &START.get().expect("verfinit: no init_verifier").0
}

/// The options (GetOptions)
pub fn options() -> &'static Options {
    &START.get().expect("verfinit: no init_verifier").1
}

/// ErrorNbr
pub fn error_nbr() -> i32 {
    ERROR_NBR.load(Ordering::SeqCst)
}

/// errhan.Error(pos, nr) with PutError = VerifierError: the error goes to
/// the .err, then DisplayLine(CurPos.Line, ErrorNbr); with StopOnError
/// DrawMessage('Stopped on first error') and Halt(1)
pub fn error(pos: Position, nr: i32) {
    let e = errors();
    e.error(pos, nr);
    ERROR_NBR.store(e.error_nbr, Ordering::SeqCst);
    if DISPLAY_ERRORS.load(Ordering::SeqCst) {
        display_line(cur_pos().line, e.error_nbr);
    }
    if options().stop_on_error {
        draw_message("Stopped on first error", "");
        monitor::halt(Some(e), 1);
    }
}

/// Halt(code)
pub fn halt(code: i32) -> ! {
    monitor::halt(Some(errors()), code)
}

/// RunError(code) at CurPos
pub fn run_error(code: i32) -> ! {
    monitor::run_error(code, 0, cur_pos(), Some(errors()))
}

/// FileExam(name)
pub fn exam(name: &str) {
    file_exam(name, Some(errors()))
}

/// errhan's error callback of the bridges (ReportError): Error
pub fn report_error(line: i32, col: i32, nr: i32) {
    error(Position { line, col }, nr);
}

/// The display callback of the checker stage (rschecker Display):
/// CurPos := (line, col), DisplayLine
pub fn display(line: i32, col: i32) {
    set_cur_pos(Position { line, col });
    display_line(line, error_nbr());
}

/// The crash callback of the bridges (Crash): CurPos := (line, col),
/// then OverflowError (97), Mizassert (98), RunTimeError (99) of `nr`, or
/// RunError(code)
pub fn crash(code: i32, nr: i32, line: i32, col: i32) {
    let pos = Position { line, col };
    set_cur_pos(pos);
    let rt = if (97..=99).contains(&code) { nr } else { 0 };
    monitor::run_error(code, rt, pos, Some(errors()))
}

/// What FPC prints for the Access violation of ParamStr(i)[1] on an
/// empty argument (GetMizFileName, GetEnvironName), with exit code 217;
/// `frames` lines of the back trace
fn access_violation(frames: usize, stderr: bool) -> ! {
    let mut s = String::from("An unhandled exception occurred at $0000000000000000:\nEAccessViolation: Access violation\n");
    for _ in 0..frames {
        s.push_str("  $0000000000000000\n");
    }
    s.push('\n');
    if stderr {
        use std::io::Write;
        flush_out();
        let _ = std::io::stderr().write_all(s.as_bytes());
    } else {
        out(&s);
        flush_out();
    }
    std::process::exit(217)
}

/// VerifierExitProc: DisplayLine (unless StopOnError), PutError :=
/// WriteError, DrawVerifierExit(ReportTime(gStartTime)); `in_signal`:
/// from the signal handler, without allocating or waiting for locks
fn verifier_exit_proc(in_signal: bool) {
    DISPLAY_ERRORS.store(false, Ordering::SeqCst);
    let stop = START.get().is_some_and(|s| s.1.stop_on_error);
    let (line, nbr) = (cur_pos().line, error_nbr());
    if !in_signal {
        if !stop {
            display_line(line, nbr);
        }
        draw_verifier_exit(&report_time(start_time()));
        return;
    }
    if !stop {
        display_line_in_signal(line, nbr);
    }
    let mut b = LineBuf { b: [0; 48], n: 0 };
    let _ = std::fmt::Write::write_str(&mut b, "\nTime of mizaring:");
    if let Some(t) = START.get().map(|_| start_time()) {
        let _ = write_time(&mut b, elapsed_time(t));
    }
    let _ = std::fmt::Write::write_str(&mut b, "\n");
    raw_out(&b.b[..b.n]);
}

/// InitVerifier(aProgName) after the unit initializations (gStartTime,
/// InitLibrEnv, InitCtrl): DrawMizarScreen, EmptyParameterList,
/// GetArticleName, GetEnvironName, DrawArticleName, GetOptions,
/// InitExitProc, FileExam of the article, the exit procedure, OpenErrors
pub fn init_verifier(prog_name: &str) {
    init_program(prog_name, Start::Verifier)
}

/// InitParsing (base/wsmparser.dpr) and InitAnalyzing (msmprocessor.dpr),
/// InitProcessing (mstate, esmprocessor.dpr): as InitVerifier, but the
/// article's name is shown and examined with the extension `ext` (None:
/// ArticleExt), and FPC's dump of the access violation of an empty
/// argument goes to stderr (4 frames in GetArticleName, 3 in
/// GetEnvironName)
pub fn init_xml_processor(prog_name: &str, ext: Option<&str>) {
    let _ = WSM_EXT.set(ext.map(str::to_string));
    init_program(prog_name, Start::Wsm)
}

/// The extension of the XML processors' article (init_xml_processor)
static WSM_EXT: OnceLock<Option<String>> = OnceLock::new();

/// The errors of a front end stage that reports through errhan's Error
/// itself (msmprocessor's first identification): each error goes on at
/// once to the program's `error` (the .err, the display with PutError =
/// ParserError, the stop on the first error); ErrorNbr counts from the
/// program's
pub fn forwarding_errors() -> Errors {
    fn forward(e: &Errors) {
        if let Some(&(pos, nr)) = e.list.last() {
            error(pos, nr);
        }
    }
    Errors {
        error_nbr: error_nbr(),
        stop_on_error: Some(forward),
        ..Errors::default()
    }
}

/// Which program starts (InitVerifier, MSMExportArticle, ReviewArticle)
#[derive(Clone, Copy, PartialEq, Eq)]
enum Start {
    Verifier,
    Exporter,
    Review,
    /// wsmparser, msmprocessor, esmprocessor
    Wsm,
}

/// The start of the verifier (InitVerifier), of MSMExportArticle or of
/// ReviewArticle. The last two: DrawMizarScreen, (ReviewArticle only:
/// EmptyParameterList), GetArticleName, GetEnvironName, GetOptions,
/// InitExitProc, FileExam of the article, DrawArticleName, OpenErrors (no
/// exit procedure of its own, and PutError stays WriteError: the errors
/// are not displayed)
fn init_program(prog_name: &str, start: Start) {
    let exporter = !matches!(start, Start::Verifier | Start::Wsm);
    let wsm = start == Start::Wsm;
    set_fpc_buffering();
    start_time();
    let mizfiles = init_libr_env();
    monitor::init_ctrl();
    draw_mizar_screen(prog_name);
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() && start != Start::Exporter {
        empty_parameter_list();
    }
    let frames = if exporter || wsm { 4 } else { 5 };
    // GetMizFileName reads ParamStr(i)[1] up to the first name
    for a in &args {
        if a.is_empty() {
            access_violation(frames, wsm);
        }
        if !a.starts_with('-') {
            break;
        }
    }
    let art = get_article_name(mizfiles, ".miz");
    // GetEnvironName reads all of them
    if args.iter().any(String::is_empty) {
        access_violation(if wsm { 3 } else { frames }, wsm);
    }
    let ext = match WSM_EXT.get() {
        Some(Some(e)) if wsm => e.as_str(),
        _ => art.article_ext.as_str(),
    };
    let miz = format!("{}{}", art.miz_file_name, ext);
    if !exporter {
        draw_article_name(&miz);
    }
    let opt = Options::get(&art.article_ext);
    set_quiet(opt.quiet);
    let err_name = format!("{}.err", art.miz_file_name);
    let _ = START.set((art, opt));
    let e: &'static mut Errors = Box::leak(Box::default());
    ERR.store(e, Ordering::SeqCst);
    monitor::register_errors(errors());
    monitor::set_stop_on_error(opt.stop_on_error);
    monitor::init_exit_proc();
    exam(&miz);
    if exporter {
        draw_article_name(&miz);
    } else {
        monitor::set_exit_proc(verifier_exit_proc);
        DISPLAY_ERRORS.store(true, Ordering::SeqCst);
    }
    monitor::open_errors_or_halt(&err_name);
    monitor::install_panic_hook();
}

/// InitPass
pub fn init_pass(name: &str) {
    set_cur_pos(Position { line: 1, col: 1 });
    init_display_line(name);
    PASS_TIME.store(time_mark(), Ordering::SeqCst);
}

/// FinishPass
pub fn finish_pass() {
    set_finishing_pass(true);
    if quiet() {
        display_line(cur_pos().line, error_nbr());
    }
    set_finishing_pass(false);
    draw_time(&format!(
        "  {}",
        report_time(PASS_TIME.load(Ordering::SeqCst))
    ));
}

/// FollowingPass
pub fn following_pass(name: &str) {
    finish_pass();
    init_pass(name);
}

fn report_all(list: &[(Position, i32)]) {
    for &(pos, nr) in list {
        error(pos, nr);
    }
}

/// ParseArticle(aFrxName, aWsxName) of rsparser
pub fn parse_article(frx: &str, wsx: &str) {
    let (a, o) = (article(), options());
    let env = &a.env_file_name;
    exam(&format!("{env}.dct"));
    exam(&format!("{env}.frm"));
    let miz = format!("{}{}", a.miz_file_name, a.article_ext);
    let id = a.article_id.as_bytes();
    let front = FRONT_PROGRESS.load(Ordering::SeqCst);
    let mut p = match front::parse(
        OsStr::new(&miz),
        id,
        a.article_ext.as_bytes(),
        env,
        o.long_lines,
        o.axioms_allowed,
    ) {
        front::ParseOutcome::Parsed(p) => *p,
        front::ParseOutcome::NoFiles => {
            // The in-memory front end: LoadPrf's (or the .frm's) reset in
            // {$I+} after StartScaner (CurPos 1,0)
            if front {
                file_not_found(Position { line: 1, col: 0 })
            }
            run_error(2)
        }
        front::ParseOutcome::Crashed {
            payload,
            info,
            errors: list,
            pos,
        } => {
            // What the panic hook did: the parser's errors are added to the
            // program's, then RunError at the parser's CurPos.
            let e = errors();
            for (p, nr) in list {
                e.error(p, nr);
            }
            let known = monitor::crash_code(&payload);
            if known.is_none() {
                // The hook's line; a stderr that cannot be written is no
                // panic here (it must not hide the .err)
                let _ = std::io::Write::write_fmt(
                    &mut std::io::stderr(),
                    format_args!("\nRust panic: {info}\n"),
                );
            }
            let (code, rt) = known.unwrap_or((216, 0));
            monitor::run_error(code, rt, pos, Some(e))
        }
    };
    report_all(&p.err.list);
    let idx = format!("{env}.idx");
    if !front::parse_write(
        &mut p,
        OsStr::new(frx),
        OsStr::new(&idx),
        wsx,
        &a.miz_file_name,
        id,
        a.mizfiles.as_bytes(),
    ) {
        // The in-memory front end: InitScannerNames of Write_WSMizArticle
        // resets MizFileName.dct and .idx in {$I+}
        if front {
            file_not_found(p.scan.cur_pos)
        }
        run_error(101)
    }
}

/// An unhandled EInOutError "File not found" of the in-memory front end
/// (a reset in {$I+}): FPC's exception dump, then the exit procedure with
/// ErrorCode 217 at `pos` ("Segmentation fault", 1217 in the .err)
fn file_not_found(pos: Position) -> ! {
    io_crash("File not found", 3, pos)
}

/// An unhandled EInOutError `msg` ({$I+}): FPC's exception dump with
/// `frames` lines of back trace on stderr, then the exit procedure with
/// ErrorCode 217 at `pos` ("Segmentation fault", 1217 in the .err)
pub fn io_crash(msg: &str, frames: usize, pos: Position) -> ! {
    use std::io::Write;
    flush_out();
    let mut s =
        format!("An unhandled exception occurred at $0000000000000000:\nEInOutError: {msg}\n");
    for _ in 0..frames {
        s.push_str("  $0000000000000000\n");
    }
    s.push('\n');
    let mut e = std::io::stderr().lock();
    let _ = e.write_all(s.as_bytes());
    let _ = e.flush();
    drop(e);
    set_cur_pos(pos);
    monitor::run_error(217, 0, pos, Some(errors()))
}

/// MSMArticle of rsparser
pub fn msm_article() {
    let a = article();
    let frm = format!("{}.frm", a.env_file_name);
    // The in-memory MSMAnalyzer with -s stops at its first error (before
    // the .msx is written)
    let stop: Option<fn(&Errors)> =
        if FRONT_PROGRESS.load(Ordering::SeqCst) && options().stop_on_error {
            Some(|e| report_all(&e.list))
        } else {
            None
        };
    let Some(e) = front::msm_with(&a.miz_file_name, OsStr::new(&frm), stop) else {
        run_error(2)
    };
    report_all(&e.list);
}

/// Transfer of rsparser (TransferToAnalyzer, or with `exporter`
/// TransferToExporter): the pragma tables it leaves
pub fn transfer(exporter: bool) -> PragmaTables {
    let a = article();
    exam(&format!("{}.frx", a.env_file_name));
    let Some(t) = front::transfer(&a.env_file_name, &a.miz_file_name, exporter) else {
        run_error(2)
    };
    report_all(&t.err.list);
    if FRONT_PROGRESS.load(Ordering::SeqCst) {
        // The in-memory Analyze starts at the global CurPos the transfer
        // left (e.g. the position of a canceled theorem of the first item)
        set_analyze_start_pos(t.cur_pos);
    }
    t.pragmas
}

/// Analyze(aVerifying) of rsanalyzer, with mconsole's AxiomsAllowed
/// `axioms_allowed`: the open analysis
fn analyze(verifying: bool, axioms_allowed: bool) -> Box<Analysis> {
    let a = article();
    let env = &a.env_file_name;
    exam(&format!("{env}.ere"));
    exam(&format!("{env}.atr"));
    exam(&format!("{env}.ecl"));
    // AReport.OpenFileWithXSL creates .xml before LoadSGN
    let xml = format!("{}.xml", a.miz_file_name);
    if let Err(e) = std::fs::File::create(&xml) {
        run_error(io_error_code(&e));
    }
    exam(&format!("{env}.eno"));
    let o = options();
    let Some(an) = run_analyze(
        env,
        &a.miz_file_name,
        a.article_id.as_bytes(),
        a.mizfiles.as_bytes(),
        AnalyzeOptions {
            verifying,
            axioms_allowed,
            stop_on_error: o.stop_on_error,
        },
        report_error,
        crash,
    ) else {
        run_error(2);
    };
    for i in 0..an.error_count() {
        let (line, col, nr) = an.error(i);
        report_error(line, col, nr);
    }
    let pos = an.cur_pos();
    set_cur_pos(pos);
    // The analyzer showed its progress after each item; the last one
    // stays (shown by the analyzer itself with FRONT_PROGRESS)
    if !FRONT_PROGRESS.load(Ordering::SeqCst) {
        display_line(pos.line, error_nbr());
    }
    an
}

/// AnalyzeArticle of rsanalyzer (Analyze(true) and the close)
pub fn analyze_article() {
    let an = analyze(true, options().axioms_allowed);
    an.close();
    monitor::install_panic_hook();
}

/// AnalyzeExportArticle of rsanalyzer (AxiomsAllowed is set): the
/// analyzer's ConstrBase. When there were no errors, SaveFormats ..
/// SaveProperties write the .dfr .. .dpr files; the .sgl is examined
/// (ReadSignatureList, whose gImpSgnNames export_prep reads).
fn analyze_export_article() -> [i32; 7] {
    let mut an = analyze(false, true);
    let mut constr_base = [0; 7];
    for (c, b) in constr_base.iter_mut().enumerate() {
        *b = an.constr_base(c as i32);
    }
    if error_nbr() == 0 {
        let a = article();
        let env = &a.env_file_name;
        let count =
            |ext: &str| std::fs::read(format!("{env}.{ext}")).map(|b| Formats::load(&b).count());
        // SaveFormats: gFormatsBase < gFormatsColl.Count
        if let (Ok(base), Ok(n)) = (count("frm"), count("frx")) {
            if base < n {
                exam(&format!("{env}.vcl"));
            }
        }
        let r = an.export(env, &a.miz_file_name, &a.article_name);
        match r {
            2 => exam(&format!("{env}.cho")),
            3 => exam(&format!("{env}.sgl")),
            _ => {}
        }
        if r != 0 {
            run_error(2);
        }
        exam(&format!("{env}.sgl"));
    }
    an.close();
    monitor::install_panic_hook();
    constr_base
}

/// MSMExportArticle (extunit.pas): the passes Parsing, MSM (with
/// TransferToExporter), Signature (the analyzer and the .dfr .. .dpr
/// files) and, without errors, Theorems (the .the and .sch files); then
/// the number of errors and Halt(0) (exit code 1 when there were errors)
pub fn msm_export_article() -> ! {
    init_program("Exporter based on MSM Processor", Start::Exporter);
    let a = article();
    let env = &a.env_file_name;
    init_display_line("- Parsing  ");
    exam(&format!("{env}.dct"));
    exam(&format!("{env}.prf"));
    parse_article(&format!("{env}.frx"), &format!("{env}.wsx"));
    init_display_line("- MSM      ");
    msm_article();
    transfer(true);
    init_display_line("- Signature");
    let constr_base = analyze_export_article();
    if error_nbr() == 0 {
        init_display_line("- Theorems ");
        let Some((k, ext)) = export_prep(
            env,
            &a.miz_file_name,
            cur_pos(),
            options().stop_on_error,
            report_error,
            display,
            crash,
        ) else {
            run_error(2)
        };
        monitor::install_panic_hook();
        set_cur_pos(k.cur_pos);
        if let Err(e) =
            save_theorems_and_schemes(&k, &ext, &constr_base, &a.article_name, &a.miz_file_name)
        {
            run_error(io_error_code(&e));
        }
    }
    draw_errors_msg(error_nbr());
    finish_drawing();
    halt(0)
}

/// The RunError code of a failed rewrite (FPC's InOutRes for the errno)
fn io_error_code(e: &std::io::Error) -> i32 {
    match e.kind() {
        std::io::ErrorKind::NotFound => 2,
        std::io::ErrorKind::PermissionDenied => 5,
        _ => e.raw_os_error().unwrap_or(5),
    }
}

/// CheckArticle of rschecker, with the pragma tables of the transfer
/// stage (empty with CheckerOnly)
pub fn check_article(pragmas: &PragmaTables) {
    let mut chk = ClassicalChecker {
        disp: Display {
            error_cb: report_error,
            display_cb: display,
        },
    };
    check_with(pragmas, &mut chk);
}

/// CheckArticle with the program's hooks (the verifier's
/// ClassicalChecker, or a review tool's): FileExam of the environment the
/// checker stage reads, InitPrepData and Prepare; CurPos at the end
fn check_with<H: PrepHooks>(pragmas: &PragmaTables, hooks: &mut H) {
    let a = article();
    let env = &a.env_file_name;
    exam(&format!("{env}.ere"));
    exam(&format!("{env}.atr"));
    exam(&format!("{env}.ecl"));
    let o = options();
    let opt = CheckOptions {
        stop_on_error: o.stop_on_error,
        switch_off_unifier: o.switch_off_unifier,
        verify: pragmas.verify_pragma_intervals.items.clone(),
        scheme: pragmas.scheme_pragma_intervals.items.clone(),
    };
    let Some(pos) = check(
        env,
        &a.miz_file_name,
        cur_pos(),
        &opt,
        hooks,
        report_error,
        crash,
    ) else {
        run_error(2)
    };
    // check left the default hook
    monitor::install_panic_hook();
    set_cur_pos(pos);
}

/// The progress display of the checker stage for the hooks of a review
/// tool (rschecker's Display, through `Display::show`)
pub fn checker_display() -> Display {
    Display {
        error_cb: report_error,
        display_cb: display,
    }
}

/// ReviewArticle(aName, aChkInf, aPBloc) of verfinit.pas, the main program
/// of the review tools (relprem, chkrprem, relinfer, reliters, trivdemo),
/// with the tool's preparator `hooks` (ChkInference and the overridden
/// methods of its block and item objects) and the name of its checker
/// pass (`Checker `; trivdemo's TDemo has `Proofs  `). DrawMizarScreen,
/// EmptyParameterList, GetArticleName, GetEnvironName, GetOptions,
/// InitExitProc, FileExam of the article, DrawArticleName, OpenErrors,
/// then the passes Parser, MSM (with TransferToAnalyzer), Analyser and the
/// checker, each only with InitDisplayLine (no pass times), and
/// DrawErrorsMsg. -p, -a and -c are ignored; there is no verifier exit
/// procedure (PutError stays WriteError: the errors are not displayed),
/// and the checker stage runs after errors of the earlier passes too. The
/// end of the program is Halt(0) (exit code 1 when there were errors).
pub fn review_article<H: PrepHooks>(title: &str, checker_pass: &str, hooks: &mut H) -> ! {
    init_program(title, Start::Review);
    review_passes(checker_pass, hooks)
}

/// DisplayLine(line, ErrorNbr) of the front end's passes, `errors` being
/// the running pass's errors (reported with the pass's end). With
/// StopOnError the program stopped at the pass's first error.
fn front_progress(line: i32, errors: i32) {
    if errors > 0 && options().stop_on_error {
        return;
    }
    display_line(line, error_nbr() + errors);
}

/// trivdemo: ReviewArticle's passes, but with the in-memory front end
/// (Parse, MSMAnalyzer, Transfer2Analyzer, Analyze) showing its progress
/// after each item (FRONT_PROGRESS)
pub fn review_article_in_memory<H: PrepHooks>(title: &str, checker_pass: &str, hooks: &mut H) -> ! {
    init_program(title, Start::Review);
    FRONT_PROGRESS.store(true, Ordering::SeqCst);
    mizar_parser::errhan::set_progress(front_progress);
    review_passes(checker_pass, hooks)
}

fn review_passes<H: PrepHooks>(checker_pass: &str, hooks: &mut H) -> ! {
    let a = article();
    let env = &a.env_file_name;
    init_display_line("Parser  ");
    parse_article(&format!("{env}.frx"), &format!("{env}.wsx"));
    init_display_line("MSM     ");
    msm_article();
    let pragmas = transfer(false);
    init_display_line("Analyser");
    analyze_article();
    display_line(cur_pos().line, error_nbr());
    let mut pos = cur_pos();
    pos.line = 1;
    set_cur_pos(pos);
    init_display_line(checker_pass);
    check_with(&pragmas, hooks);
    display_line(cur_pos().line, error_nbr());
    draw_errors_msg(error_nbr());
    finish_drawing();
    halt(0)
}

/// MSMVerifyArticle: InitVerifier, then the passes (Parser, MSM with the
/// transfer, Analyzer, Checker; -c only the checker, -p only the
/// parser's, -a no checker), FinishPass, and the end: Halt(0) through the
/// exit procedures (exit code 1 when there were errors)
pub fn msm_verify_article(prog_name: &str) -> ! {
    init_verifier(prog_name);
    let o = *options();
    let a = article();
    let mut pragmas = PragmaTables::default();
    if !o.checker_only {
        init_pass("Parser  ");
        let env = &a.env_file_name;
        parse_article(&format!("{env}.frx"), &format!("{env}.wsx"));
        following_pass("MSM     ");
        msm_article();
        pragmas = transfer(false);
    }
    if !o.parser_only {
        if !o.checker_only {
            following_pass("Analyzer");
            analyze_article();
        }
        if !o.analyzer_only {
            if o.checker_only {
                init_pass("Checker ");
            } else {
                following_pass("Checker ");
            }
            check_article(&pragmas);
        }
    }
    finish_pass();
    halt(0)
}

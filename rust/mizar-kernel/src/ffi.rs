//! C interface for the analyzer stage (kernel/analyzer.pas Analyze, and
//! the exporter's steps from SaveFormats to SaveProperties of
//! kernel/extunit.pas), for kernel/rsanalyzer.pas, and for the checker
//! stage (the verifier's InitPrepData and Prepare with ClassicalChecker),
//! for kernel/rschecker.pas. The analysis is an
//! opaque handle: it writes MizFileName.xml and keeps the errors, in the
//! order they were found, for the caller to report. The checker stage is
//! one call, mz_check, which hands its errors to the caller as it goes.
//!
//! The run-time errors of errhan (OverflowError, MizAssert, RunTimeError,
//! panics "OverflowError N" and so on here) end the Pascal program through
//! its exit procedure, which reports the error number at CurPos. Here the
//! panic hook, from mz_analyze to mz_analyze_close, calls `crash_cb` with
//! the exit code (97, 98, 99), the error number and CurPos; during Analyze
//! it first writes what the report's buffer had flushed of .xml and hands
//! the errors found so far to `error_cb`. Any other panic (a nil
//! dereference or an index out of range of the Pascal, which has no
//! numbered error) is passed as exit code 216, the General Protection fault
//! a nil dereference gives in Pascal. `crash_cb` must not return (it ends
//! the program as errhan does). With StopOnError the analysis stops at its
//! first error in the same way: the hook writes .xml and hands the errors
//! to `error_cb`, whose Error halts the program.
//!
//! The files the Pascal checks with FileExam (EnvFileName.ere, .atr, .ecl,
//! .eno for Analyze, .vcl, .cho, .sgl for the exporter) are checked by the
//! caller, so that a missing one ends the program as FileExam does; see
//! mz_analyze_export for .cho and .sgl. The same holds for mz_check (.ere,
//! .atr, .ecl of Load_EnvConstructors), with its own panic hook.

use crate::analyzer::Analyzer;
use crate::iocorrel::OutVrfFile;
use crate::mizprep::Checker;
use crate::prephan::prepare;
use crate::Kernel;
use mizar_parser::Position;
use mizar_parser::formats::Formats;
use std::ffi::{c_char, CStr};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering};

/// Reports one error: line, column, number.
pub type ErrorCb = extern "C" fn(i32, i32, i32);
/// Ends the program: exit code, error number, line, column.
pub type CrashCb = extern "C" fn(i32, i32, i32, i32);
/// Shows the progress: CurPos (line, column).
pub type DisplayCb = extern "C" fn(i32, i32);

pub struct Analysis {
    a: Analyzer,
}

/// InOutFileBuffSize (the buffer of the report file)
const IN_OUT_FILE_BUFF_SIZE: usize = 0x4000;

/// The analyzer while Rust code runs on it, for the panic hook
static ANALYZER: AtomicPtr<Analyzer> = AtomicPtr::new(std::ptr::null_mut());
/// Whether the hook is in Analyze (then it writes .xml and the errors)
static ANALYZING: AtomicBool = AtomicBool::new(false);

/// The crash callback's (code, number) for a panic. A panic without a
/// Pascal error number becomes RunError(216); its message and location go
/// to stderr, as there is nothing else to find it by.
fn crash_code(info: &std::panic::PanicHookInfo) -> (i32, i32) {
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

/// A file name. The Mizar file names are ASCII; one that is not UTF-8
/// becomes "", which cannot be opened.
fn str_arg<'a>(s: *const c_char) -> &'a str {
    bytes_arg(s).to_str().unwrap_or("")
}

fn bytes_arg<'a>(s: *const c_char) -> &'a CStr {
    // SAFETY: the caller passes NUL-terminated strings.
    unsafe { CStr::from_ptr(s) }
}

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

/// Analyze: reads MizFileName.par (and the environment), writes
/// MizFileName.xml. `verifying` and `axioms_allowed` are the analyzer's
/// Verifying and mconsole's AxiomsAllowed, `stop_on_error` mconsole's
/// StopOnError. Null if .par cannot be read. If
/// .xml cannot be written, the errors are handed to `error_cb` and the
/// program ends with RunError(101) through `crash_cb`.
#[no_mangle]
pub extern "C" fn mz_analyze(
    env_file_name: *const c_char,
    miz_file_name: *const c_char,
    article_id: *const c_char,
    miz_files: *const c_char,
    verifying: u8,
    axioms_allowed: u8,
    stop_on_error: u8,
    error_cb: ErrorCb,
    crash_cb: CrashCb,
) -> *mut Analysis {
    let env_file_name = str_arg(env_file_name);
    let miz_file_name = str_arg(miz_file_name).to_string();
    let Ok(par) = std::fs::read(format!("{miz_file_name}.par")) else {
        return std::ptr::null_mut();
    };
    let miz_files = bytes_arg(miz_files).to_bytes();
    let rep = OutVrfFile::open_with_xsl(miz_files);
    let mut k = Kernel::new();
    k.stop_on_error = stop_on_error != 0;
    let a = Box::into_raw(Box::new(Analysis {
        a: Analyzer::new(k, rep, verifying != 0, axioms_allowed != 0),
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
        // SAFETY: the analysis lives on the heap until mz_analyze_close,
        // and the code that panicked does not run again: crash_cb ends the
        // program. (Formally this reads through a pointer whose &mut the
        // panicking frames still hold.)
        let a = unsafe { &*p };
        if ANALYZING.load(Ordering::SeqCst) {
            let xml = a.rep.o.bytes();
            let _ = std::fs::write(&hook_xml_name, &xml[..xml.len() / IN_OUT_FILE_BUFF_SIZE * IN_OUT_FILE_BUFF_SIZE]);
            report_errors(a, error_cb);
        }
        crash_cb(code, nr, a.k.cur_pos.line, a.k.cur_pos.col);
    }));
    // SAFETY: `a` was just allocated; only the hook reads it meanwhile.
    let an = unsafe { &mut (*a).a };
    ANALYZING.store(true, Ordering::SeqCst);
    ANALYZER.store(an, Ordering::SeqCst);
    an.analyze(env_file_name, bytes_arg(article_id).to_bytes(), miz_files, par);
    ANALYZER.store(std::ptr::null_mut(), Ordering::SeqCst);
    ANALYZING.store(false, Ordering::SeqCst);
    if std::fs::write(&xml_name, an.rep.o.bytes()).is_err() {
        report_errors(an, error_cb);
        crash_cb(DISK_WRITE_ERROR, 0, an.k.cur_pos.line, an.k.cur_pos.col);
    }
    a
}

/// CurPos as Analyze left it.
///
/// # Safety
/// `a` is an open analysis.
#[no_mangle]
pub unsafe extern "C" fn mz_analyze_cur_pos(a: *const Analysis, line: *mut i32, col: *mut i32) {
    *line = (*a).a.k.cur_pos.line;
    *col = (*a).a.k.cur_pos.col;
}

/// The number of errors Analyze found.
///
/// # Safety
/// `a` comes from mz_analyze and is not closed.
#[no_mangle]
pub unsafe extern "C" fn mz_analyze_error_count(a: *const Analysis) -> i32 {
    (*a).a.k.err.list.len() as i32
}

/// The i-th error (from 0, in the order found).
///
/// # Safety
/// `a` is an open analysis, 0 <= i < mz_analyze_error_count.
#[no_mangle]
pub unsafe extern "C" fn mz_analyze_error(a: *const Analysis, i: i32, line: *mut i32, col: *mut i32, nr: *mut i32) {
    let (pos, e) = (&(*a).a.k.err.list)[i as usize];
    *line = pos.line;
    *col = pos.col;
    *nr = e;
}

/// ConstrBase[c] (correl) as Analyze set it, c in the order of
/// ConstructorsKind.
///
/// # Safety
/// `a` is an open analysis, 0 <= c < 7.
#[no_mangle]
pub unsafe extern "C" fn mz_analyze_constr_base(a: *const Analysis, c: i32) -> i32 {
    (*a).a.d.constr_base[c as usize]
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
///
/// # Safety
/// `a` is an open analysis; the strings are NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn mz_analyze_export(
    a: *mut Analysis,
    env_file_name: *const c_char,
    miz_file_name: *const c_char,
    article_name: *const c_char,
) -> i32 {
    let env_file_name = str_arg(env_file_name);
    let (Ok(frm), Ok(frx)) = (
        std::fs::read(format!("{env_file_name}.frm")),
        std::fs::read(format!("{env_file_name}.frx")),
    ) else {
        return 1;
    };
    let formats_base = Formats::load(&frm).count();
    let formats = Formats::load(&frx);
    let miz_file_name = str_arg(miz_file_name);
    let readable = |ext: &str| std::fs::File::open(format!("{env_file_name}.{ext}")).is_ok();
    let an = &mut (*a).a;
    ANALYZER.store(an, Ordering::SeqCst);
    let missing = [("cho", 2), ("sgl", 3)].into_iter().find(|(ext, _)| !readable(ext));
    if let Some((_, r)) = missing {
        crate::extunit::save_formats(env_file_name, miz_file_name, &formats, formats_base);
        ANALYZER.store(std::ptr::null_mut(), Ordering::SeqCst);
        return r;
    }
    an.export_signature(env_file_name, miz_file_name, str_arg(article_name), &formats, formats_base);
    ANALYZER.store(std::ptr::null_mut(), Ordering::SeqCst);
    0
}

/// # Safety
/// `a` comes from mz_analyze and is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn mz_analyze_close(a: *mut Analysis) {
    let _ = std::panic::take_hook();
    drop(Box::from_raw(a));
}

/// The kernel of the checker stage while mz_check runs, for its panic hook
static CHECKER: AtomicPtr<Kernel> = AtomicPtr::new(std::ptr::null_mut());
/// How many of its errors were handed to `error_cb`
static CHECKER_REPORTED: AtomicUsize = AtomicUsize::new(0);

/// The errors of `k` not yet handed to `error_cb`, in order
fn report_new_errors(k: &Kernel, error_cb: ErrorCb) {
    let from = CHECKER_REPORTED.load(Ordering::SeqCst);
    for (pos, e) in &k.err.list[from..] {
        error_cb(pos.line, pos.col, *e);
    }
    CHECKER_REPORTED.store(k.err.list.len(), Ordering::SeqCst);
}

/// ClassicalChecker (mizprep.pas): InferenceChecker, then ErrImm of each
/// ChErrNr. Where the preparator shows its progress, the errors found
/// since are handed to `error_cb` and CurPos to `display_cb`.
pub struct ClassicalChecker {
    error_cb: ErrorCb,
    display_cb: DisplayCb,
}

impl Checker for ClassicalChecker {
    fn chk_inference(&mut self, k: &mut Kernel, var_nbr: i32) {
        for e in k.inference_checker(var_nbr, &mut |_, _| {}, false) {
            k.err_imm(e);
        }
    }

    fn display_line(&mut self, k: &mut Kernel) {
        report_new_errors(k, self.error_cb);
        (self.display_cb)(k.cur_pos.line, k.cur_pos.col);
    }
}

/// A pragma table (VerifyPragmaIntervals, SchemePragmaIntervals): `n`
/// pairs (X, Y) at `p`
///
/// # Safety
/// `p` points to 2 * `n` integers (or `n` is 0).
unsafe fn intervals_arg(p: *const i32, n: i32) -> Vec<(i32, i32)> {
    if n <= 0 {
        return Vec::new();
    }
    std::slice::from_raw_parts(p, 2 * n as usize).chunks(2).map(|c| (c[0], c[1])).collect()
}

/// The checker stage of the verifier: what `gPrBlockPtr:=new(MizPBlockPtr,
/// Init(blMain))`, `MizPBlockPtr(gPrBlockPtr)^.InitPrepData` and `Prepare`
/// did with ChkInference = ClassicalChecker. Reads MizFileName.ref, the
/// environment (EnvFileName.*) and MizFileName.xml. `line`/`col` is CurPos
/// at the start, and CurPos at the end on return; `stop_on_error` and
/// `switch_off_unifier` are mconsole's StopOnError and SwitchOffUnifier;
/// the pragma tables are `verify_n` pairs at `verify` and `scheme_n` at
/// `scheme`. The errors are handed to `error_cb` in the order found: at
/// the points where the Pascal showed its progress (then `display_cb` gets
/// CurPos), at the end, and before a crash. 1 if .ref or .xml cannot be
/// read (nothing done), else 0.
///
/// A run-time error ends the program through `crash_cb`, as for
/// mz_analyze (the errors found so far are handed to `error_cb` first);
/// with StopOnError, `error_cb` halts at the first error.
///
/// # Safety
/// The strings are NUL-terminated; `line` and `col` are valid; the pragma
/// tables as in `intervals_arg`.
#[no_mangle]
pub unsafe extern "C" fn mz_check(
    env_file_name: *const c_char,
    miz_file_name: *const c_char,
    line: *mut i32,
    col: *mut i32,
    stop_on_error: u8,
    switch_off_unifier: u8,
    verify: *const i32,
    verify_n: i32,
    scheme: *const i32,
    scheme_n: i32,
    error_cb: ErrorCb,
    display_cb: DisplayCb,
    crash_cb: CrashCb,
) -> i32 {
    let env_file_name = str_arg(env_file_name);
    let miz_file_name = str_arg(miz_file_name);
    let readable = |ext: &str| std::fs::File::open(format!("{miz_file_name}.{ext}")).is_ok();
    let Ok(xml) = std::fs::read(format!("{miz_file_name}.xml")) else {
        return 1;
    };
    if !readable("ref") {
        return 1;
    }
    let mut k = Box::new(Kernel::new());
    k.stop_on_error = stop_on_error != 0;
    k.switch_off_unifier = switch_off_unifier != 0;
    k.cur_pos = Position { line: *line, col: *col };
    k.verify_pragma_intervals = intervals_arg(verify, verify_n);
    k.scheme_pragma_intervals = intervals_arg(scheme, scheme_n);
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let p = CHECKER.swap(std::ptr::null_mut(), Ordering::SeqCst);
        if p.is_null() {
            return default_hook(info);
        }
        let (code, nr) = crash_code(info);
        // SAFETY: as in mz_analyze: the kernel lives until mz_check
        // returns, and crash_cb (or error_cb with StopOnError) ends the
        // program.
        let k = unsafe { &*p };
        report_new_errors(k, error_cb);
        crash_cb(code, nr, k.cur_pos.line, k.cur_pos.col);
    }));
    CHECKER_REPORTED.store(0, Ordering::SeqCst);
    CHECKER.store(&mut *k, Ordering::SeqCst);
    // StdBlockObj.Init of the main block: MarkTermsInTTColl
    k.mark_terms_in_tt_coll();
    k.init_prep_data(env_file_name, miz_file_name);
    let mut chk = ClassicalChecker { error_cb, display_cb };
    prepare(&mut k, &mut chk, xml);
    CHECKER.store(std::ptr::null_mut(), Ordering::SeqCst);
    let _ = std::panic::take_hook();
    report_new_errors(&k, error_cb);
    *line = k.cur_pos.line;
    *col = k.cur_pos.col;
    0
}

/// The exporter's Checker: no inferences are checked; where the
/// preparator shows its progress, the errors found since go to `error_cb`
/// and CurPos to `display_cb`
struct ExportChecker {
    error_cb: ErrorCb,
    display_cb: DisplayCb,
}

impl Checker for ExportChecker {
    fn chk_inference(&mut self, _k: &mut Kernel, _var_nbr: i32) {}
    fn display_line(&mut self, k: &mut Kernel) {
        report_new_errors(k, self.error_cb);
        (self.display_cb)(k.cur_pos.line, k.cur_pos.col);
    }
}

/// The "- Theorems" stage of the exporter: `gPrBlockPtr:=new(ExtPBlockPtr,
/// Init(blMain))`, `InitPrepData`, `Prepare` and ReadSignatureList's
/// gImpSgnNames (EnvFileName.sgl, which the caller examined). Reads the
/// environment and MizFileName.xml (None if it cannot be read). CurPos
/// starts at `pos`; the kernel (with CurPos at the end) and the collected
/// theorems and schemes are returned. Errors and crashes as in mz_check.
pub fn export_prep(
    env_file_name: &str,
    miz_file_name: &str,
    pos: Position,
    stop_on_error: bool,
    error_cb: ErrorCb,
    display_cb: DisplayCb,
    crash_cb: CrashCb,
) -> Option<(Box<Kernel>, crate::e_prep::ExtPrep)> {
    let xml = std::fs::read(format!("{miz_file_name}.xml")).ok()?;
    let mut k = Box::new(Kernel::new());
    k.stop_on_error = stop_on_error;
    k.cur_pos = pos;
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let p = CHECKER.swap(std::ptr::null_mut(), Ordering::SeqCst);
        if p.is_null() {
            return default_hook(info);
        }
        let (code, nr) = crash_code(info);
        // SAFETY: as in mz_check
        let k = unsafe { &*p };
        report_new_errors(k, error_cb);
        crash_cb(code, nr, k.cur_pos.line, k.cur_pos.col);
    }));
    CHECKER_REPORTED.store(0, Ordering::SeqCst);
    CHECKER.store(&mut *k, Ordering::SeqCst);
    k.read_signature_list(env_file_name);
    k.ext_init_prep_data(env_file_name);
    let mut chk = ExportChecker { error_cb, display_cb };
    let ext = crate::e_prep::prepare_ext(&mut k, &mut chk, xml);
    CHECKER.store(std::ptr::null_mut(), Ordering::SeqCst);
    let _ = std::panic::take_hook();
    report_new_errors(&k, error_cb);
    Some((k, ext))
}

#[cfg(test)]
mod tests {
    use super::run_error;

    #[test]
    fn run_error_codes() {
        assert_eq!(run_error("MizAssert 7506"), Some((98, 7506)));
        assert_eq!(run_error("RunTimeError 2037: x"), Some((99, 2037)));
        assert_eq!(run_error("RunError 215: NatFunc.Add overflow"), Some((215, 0)));
        assert_eq!(run_error("MList.At: index out of range (RunError 213)"), Some((213, 0)));
        assert_eq!(run_error("index out of bounds"), None);
    }
}

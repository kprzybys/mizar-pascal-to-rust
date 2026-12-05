//! C interface for the analyzer stage (kernel/analyzer.pas Analyze, and
//! the exporter's steps from SaveFormats to SaveProperties of
//! kernel/extunit.pas), for kernel/rsanalyzer.pas. The analysis is an
//! opaque handle: it writes MizFileName.xml and keeps the errors, in the
//! order they were found, for the caller to report.
//!
//! The run-time errors of errhan (OverflowError, MizAssert, RunTimeError,
//! panics "OverflowError N" and so on here) end the Pascal program through
//! its exit procedure, which reports the error number at CurPos. Here the
//! panic hook writes what the report's buffer had flushed of .xml, hands
//! the errors found so far to `error_cb` and calls `crash_cb` with the exit
//! code (97, 98, 99), the error number and CurPos; `crash_cb` must not
//! return (it ends the program as errhan does).

use crate::analyzer::Analyzer;
use crate::iocorrel::OutVrfFile;
use crate::Kernel;
use mizar_parser::formats::Formats;
use std::ffi::{c_char, CStr};
use std::sync::atomic::{AtomicPtr, Ordering};

/// Reports one error: line, column, number.
pub type ErrorCb = extern "C" fn(i32, i32, i32);
/// Ends the program: exit code, error number, line, column.
pub type CrashCb = extern "C" fn(i32, i32, i32, i32);

pub struct Analysis {
    a: Analyzer,
}

/// InOutFileBuffSize (the buffer of the report file)
const IN_OUT_FILE_BUFF_SIZE: usize = 0x4000;

/// The analyzer and the callbacks, for the panic hook
static ANALYZER: AtomicPtr<Analyzer> = AtomicPtr::new(std::ptr::null_mut());

fn str_arg<'a>(s: *const c_char) -> &'a str {
    // SAFETY: the caller passes NUL-terminated strings.
    unsafe { CStr::from_ptr(s) }.to_str().unwrap_or("")
}

/// The exit code and RTErrorCode of a panic "OverflowError N",
/// "MizAssert N" or "RunTimeError N" (the errhan procedures)
fn run_error(msg: &str) -> Option<(i32, i32)> {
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
/// Verifying and mizenv's AxiomsAllowed. Null if .par cannot be read.
#[no_mangle]
pub extern "C" fn mz_analyze(
    env_file_name: *const c_char,
    miz_file_name: *const c_char,
    article_id: *const c_char,
    miz_files: *const c_char,
    verifying: u8,
    axioms_allowed: u8,
    error_cb: ErrorCb,
    crash_cb: CrashCb,
) -> *mut Analysis {
    let env_file_name = str_arg(env_file_name);
    let miz_file_name = str_arg(miz_file_name).to_string();
    let Ok(par) = std::fs::read(format!("{miz_file_name}.par")) else {
        return std::ptr::null_mut();
    };
    let rep = OutVrfFile::open_with_xsl(str_arg(miz_files).as_bytes());
    let mut a = Box::new(Analysis {
        a: Analyzer::new(Kernel::new(), rep, verifying != 0, axioms_allowed != 0),
    });
    let xml_name = format!("{miz_file_name}.xml");
    ANALYZER.store(&mut a.a, Ordering::SeqCst);
    let default_hook = std::panic::take_hook();
    let hook_xml_name = xml_name.clone();
    std::panic::set_hook(Box::new(move |info| {
        let p = ANALYZER.swap(std::ptr::null_mut(), Ordering::SeqCst);
        if let (Some((code, nr)), false) = (info.payload_as_str().and_then(run_error), p.is_null()) {
            // SAFETY: the analysis lives on the heap until mz_analyze
            // returns; the panicking code does not run again.
            let a = unsafe { &*p };
            let xml = a.rep.o.bytes();
            let _ = std::fs::write(&hook_xml_name, &xml[..xml.len() / IN_OUT_FILE_BUFF_SIZE * IN_OUT_FILE_BUFF_SIZE]);
            for (pos, e) in &a.k.err.list {
                error_cb(pos.line, pos.col, *e);
            }
            crash_cb(code, nr, a.k.cur_pos.line, a.k.cur_pos.col);
        }
        default_hook(info)
    }));
    a.a.analyze(env_file_name, str_arg(article_id).as_bytes(), str_arg(miz_files).as_bytes(), par);
    ANALYZER.store(std::ptr::null_mut(), Ordering::SeqCst);
    let _ = std::panic::take_hook();
    if std::fs::write(&xml_name, a.a.rep.o.bytes()).is_err() {
        return std::ptr::null_mut();
    }
    Box::into_raw(a)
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
/// cannot be read.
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
    (*a).a.export_signature(env_file_name, str_arg(miz_file_name), str_arg(article_name), &formats, formats_base);
    0
}

/// # Safety
/// `a` comes from mz_analyze and is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn mz_analyze_close(a: *mut Analysis) {
    drop(Box::from_raw(a));
}

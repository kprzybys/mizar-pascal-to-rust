//! C interface for the Pascal programs (kernel/verfinit.pas,
//! kernel/extunit.pas, base/wsmparser.dpr through base/rsparser.pas):
//! parse an article, hand the errors to Pascal, which reports them with
//! errhan.Error, then write .frx, .idx and .wsx; then run the MSM stage
//! on the tree read back from .wsx and write .msx (mz_msm).

use crate::errhan::Errors;
use crate::formats::Formats;
use crate::mscanner::MScanner;
use crate::parser::Parser;
use std::ffi::{c_char, CStr, OsStr};
use std::os::unix::ffi::OsStrExt;

fn bytes<'a>(s: *const c_char) -> &'a [u8] {
    // SAFETY: the caller passes NUL-terminated strings.
    unsafe { CStr::from_ptr(s) }.to_bytes()
}

fn path<'a>(s: *const c_char) -> &'a OsStr {
    OsStr::from_bytes(bytes(s))
}

fn read(s: *const c_char) -> Option<Vec<u8>> {
    std::fs::read(path(s)).ok()
}

/// Parses `article` (the .miz file, `article_ext` its extension) with the
/// environment files `env`.dct, .prf and .frm, like
/// InitScanning, InitWSMizarArticle and Parse; null if a file cannot be
/// read.
#[no_mangle]
pub extern "C" fn mz_parse(
    article: *const c_char,
    article_id: *const c_char,
    article_ext: *const c_char,
    env: *const c_char,
    long_lines: u8,
    axioms_allowed: u8,
) -> *mut Parser {
    let env = String::from_utf8_lossy(bytes(env)).into_owned();
    let file = |ext: &str| std::fs::read(format!("{env}{ext}")).ok();
    let (Some(text), Some(dct), Some(prf), Some(frm)) = (read(article), file(".dct"), file(".prf"), file(".frm")) else {
        return std::ptr::null_mut();
    };
    let scan = MScanner::init_scanning(text, dct, &prf, long_lines != 0);
    let mut p = Parser::new(scan, Errors::default(), axioms_allowed != 0);
    p.init_ws_mizar_article(bytes(article_id), bytes(article_ext), &frm);
    p.parse();
    Box::into_raw(Box::new(p))
}

/// The number of errors found.
///
/// # Safety
/// `p` comes from mz_parse.
#[no_mangle]
pub unsafe extern "C" fn mz_parse_error_count(p: *const Parser) -> i32 {
    (*p).err.list.len() as i32
}

/// The i-th error (from 0, in order of report).
///
/// # Safety
/// `p` comes from mz_parse, 0 <= i < mz_parse_error_count, the outputs are
/// writable.
#[no_mangle]
pub unsafe extern "C" fn mz_parse_error(p: *const Parser, i: i32, line: *mut i32, col: *mut i32, nr: *mut i32) {
    let p = &*p;
    let (pos, n) = p.err.list[i as usize];
    *line = pos.line;
    *col = pos.col;
    *nr = n;
}

/// Writes the results as the verifier does after Parse: `frx` (skipped if
/// empty: wsmparser does not store formats), `idx` (FinishScanning, with
/// `mizfiles` and `article_id`), then `wsx` (Write_WSMizArticle, names from
/// `miz_file_name`.dct and .idx). Returns 0, or 1 if a file cannot be
/// written.
///
/// # Safety
/// `p` comes from mz_parse; the strings are NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn mz_parse_write(
    p: *mut Parser,
    frx: *const c_char,
    idx: *const c_char,
    wsx: *const c_char,
    miz_file_name: *const c_char,
    article_id: *const c_char,
    mizfiles: *const c_char,
) -> i32 {
    let p = &mut *p;
    if !bytes(frx).is_empty() && std::fs::write(path(frx), p.add.formats.store()).is_err() {
        return 1;
    }
    if std::fs::write(path(idx), p.scan.finish_scanning(bytes(article_id), bytes(mizfiles))).is_err() {
        return 1;
    }
    let wsx = String::from_utf8_lossy(bytes(wsx)).into_owned();
    let miz = String::from_utf8_lossy(bytes(miz_file_name)).into_owned();
    match crate::write_ws_miz_article(&p.add.ws_text_proper, &wsx, &miz) {
        Ok(_) => 0,
        Err(_) => 1,
    }
}

/// # Safety
/// `p` comes from mz_parse and is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn mz_parse_close(p: *mut Parser) {
    drop(Box::from_raw(p));
}

/// The MSM stage as the verifier runs it after parsing (MSMAnalyzer):
/// reads `miz_file_name`.wsx, identifies, writes `miz_file_name`.msx. The
/// formats start as the parser stage left them (loaded from `frm`, then
/// emptied by Done, priorities kept); the collection the stage leaves is
/// stored to `ufr` like a .frx file, for the Pascal side to load. Null if a
/// file cannot be read or written.
///
/// # Safety
/// The strings are NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn mz_msm(miz_file_name: *const c_char, frm: *const c_char, ufr: *const c_char) -> *mut Errors {
    let Some(frm) = read(frm) else {
        return std::ptr::null_mut();
    };
    let mut formats = Formats::load(&frm);
    formats.done();
    let mut err = Errors::default();
    let miz = String::from_utf8_lossy(bytes(miz_file_name)).into_owned();
    if crate::first_identification::msm_analyzer(&miz, &mut err, &mut formats).is_err()
        || std::fs::write(path(ufr), formats.store()).is_err()
    {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(err))
}

/// The number of errors the MSM stage found.
///
/// # Safety
/// `e` comes from mz_msm.
#[no_mangle]
pub unsafe extern "C" fn mz_msm_error_count(e: *const Errors) -> i32 {
    (*e).list.len() as i32
}

/// The i-th error of the MSM stage (from 0, in order of report).
///
/// # Safety
/// `e` comes from mz_msm, 0 <= i < mz_msm_error_count, the outputs are
/// writable.
#[no_mangle]
pub unsafe extern "C" fn mz_msm_error(e: *const Errors, i: i32, line: *mut i32, col: *mut i32, nr: *mut i32) {
    let e = &*e;
    let (pos, n) = e.list[i as usize];
    *line = pos.line;
    *col = pos.col;
    *nr = n;
}

/// # Safety
/// `e` comes from mz_msm and is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn mz_msm_close(e: *mut Errors) {
    drop(Box::from_raw(e));
}

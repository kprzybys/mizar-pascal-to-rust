//! C interface for the Pascal programs (kernel/verfinit.pas,
//! kernel/extunit.pas, base/wsmparser.dpr through base/rsparser.pas):
//! parse an article, hand the errors to Pascal, which reports them with
//! errhan.Error, then write .frx, .idx and .wsx; then run the MSM stage
//! on the tree read back from .wsx and write .msx (mz_msm); then the
//! transfer stage, from .msx to .par and .ref (mz_transfer).

use mizar_scanner::Position;
use crate::errhan::Errors;
use crate::formats::Formats;
use crate::pragmas::PragmaTables;
use crate::trans2analyzer::{transfer2, TransferFiles};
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

/// Parses `article` (the .miz file, `article_ext` its extension) with the
/// environment files `env`.dct, .prf and .frm, like
/// InitScanning, InitWSMizarArticle and Parse; None if a file cannot be
/// read.
pub fn parse(article: &OsStr, article_id: &[u8], article_ext: &[u8], env: &str, long_lines: bool, axioms_allowed: bool) -> Option<Parser> {
    let file = |ext: &str| std::fs::read(format!("{env}{ext}")).ok();
    let (Some(text), Some(dct), Some(prf), Some(frm)) = (std::fs::read(article).ok(), file(".dct"), file(".prf"), file(".frm")) else {
        return None;
    };
    let scan = MScanner::init_scanning(text, dct, &prf, long_lines);
    let mut p = Parser::new(scan, Errors::default(), axioms_allowed);
    p.init_ws_mizar_article(article_id, article_ext, &frm);
    p.parse();
    Some(p)
}

/// Writes the results as the verifier does after Parse: `frx` (skipped if
/// empty: wsmparser does not store formats), `idx` (FinishScanning, with
/// `mizfiles` and `article_id`), then `wsx` (Write_WSMizArticle, names from
/// `miz_file_name`.dct and .idx). False if a file cannot be written.
pub fn parse_write(p: &mut Parser, frx: &OsStr, idx: &OsStr, wsx: &str, miz_file_name: &str, article_id: &[u8], mizfiles: &[u8]) -> bool {
    if !frx.is_empty() && std::fs::write(frx, p.add.formats.store()).is_err() {
        return false;
    }
    if std::fs::write(idx, p.scan.finish_scanning(article_id, mizfiles)).is_err() {
        return false;
    }
    crate::write_ws_miz_article(&p.add.ws_text_proper, wsx, miz_file_name).is_ok()
}

/// Parses `article` (see `parse`); null if a file cannot be read.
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
    match parse(path(article), bytes(article_id), bytes(article_ext), &env, long_lines != 0, axioms_allowed != 0) {
        Some(p) => Box::into_raw(Box::new(p)),
        None => std::ptr::null_mut(),
    }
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

/// `parse_write`: 0, or 1 if a file cannot be written.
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
    let wsx = String::from_utf8_lossy(bytes(wsx)).into_owned();
    let miz = String::from_utf8_lossy(bytes(miz_file_name)).into_owned();
    if parse_write(&mut *p, path(frx), path(idx), &wsx, &miz, bytes(article_id), bytes(mizfiles)) {
        0
    } else {
        1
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
/// dropped, since the transfer stage loads the formats again. None if a
/// file cannot be read or written, else the errors.
pub fn msm(miz_file_name: &str, frm: &OsStr) -> Option<Errors> {
    msm_with(miz_file_name, frm, None)
}

/// `msm` with errhan's StopOnError `stop` (called at the first error; it
/// does not return)
pub fn msm_with(miz_file_name: &str, frm: &OsStr, stop: Option<fn(&Errors)>) -> Option<Errors> {
    let frm = std::fs::read(frm).ok()?;
    let mut formats = Formats::load(&frm);
    formats.done();
    let mut err = Errors { stop_on_error: stop, ..Errors::default() };
    crate::first_identification::msm_analyzer(miz_file_name, &mut err, &mut formats).ok()?;
    Some(err)
}

/// `msm`; null if a file cannot be read or written.
///
/// # Safety
/// The strings are NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn mz_msm(miz_file_name: *const c_char, frm: *const c_char) -> *mut Errors {
    let miz = String::from_utf8_lossy(bytes(miz_file_name)).into_owned();
    match msm(&miz, path(frm)) {
        Some(e) => Box::into_raw(Box::new(e)),
        None => std::ptr::null_mut(),
    }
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

/// The transfer stage's results the Pascal side takes over.
pub struct Transfer {
    pub err: Errors,
    pub pragmas: PragmaTables,
    /// CurPos as the transfer leaves it
    pub cur_pos: Position,
}

/// The transfer stage (Transfer2Analyzer, or with `exporter`
/// Transfer2Exporter): reads `env_file_name`.msx and .frx, writes
/// `miz_file_name`.par (and .ref). None if a file cannot be read or
/// written.
pub fn transfer(env: &str, miz: &str, exporter: bool) -> Option<Transfer> {
    let mut t = Transfer { err: Errors::default(), pragmas: PragmaTables::default(), cur_pos: Position { line: 1, col: 1 } };
    let mut formats = Formats::default();
    let files = TransferFiles {
        env_file_name: env,
        miz_file_name: miz,
        err: &mut t.err,
        formats: &mut formats,
        pragmas: &mut t.pragmas,
    };
    let pos = transfer2(exporter, files).ok()?;
    t.cur_pos = pos;
    Some(t)
}

/// `transfer`; null if a file cannot be read or written.
///
/// # Safety
/// The strings are NUL-terminated.
#[no_mangle]
pub unsafe extern "C" fn mz_transfer(env_file_name: *const c_char, miz_file_name: *const c_char, exporter: u8) -> *mut Transfer {
    let env = String::from_utf8_lossy(bytes(env_file_name)).into_owned();
    let miz = String::from_utf8_lossy(bytes(miz_file_name)).into_owned();
    match transfer(&env, &miz, exporter != 0) {
        Some(t) => Box::into_raw(Box::new(t)),
        None => std::ptr::null_mut(),
    }
}

/// The number of errors the transfer stage found.
///
/// # Safety
/// `t` comes from mz_transfer.
#[no_mangle]
pub unsafe extern "C" fn mz_transfer_error_count(t: *const Transfer) -> i32 {
    (*t).err.list.len() as i32
}

/// The i-th error of the transfer stage (from 0, in order of report).
///
/// # Safety
/// `t` comes from mz_transfer, 0 <= i < mz_transfer_error_count, the
/// outputs are writable.
#[no_mangle]
pub unsafe extern "C" fn mz_transfer_error(t: *const Transfer, i: i32, line: *mut i32, col: *mut i32, nr: *mut i32) {
    let t = &*t;
    let (pos, n) = t.err.list[i as usize];
    *line = pos.line;
    *col = pos.col;
    *nr = n;
}

/// The items of a pragma table of pragmas.pas, in order, as (X, Y) pairs
/// (Y is 0 for the sets): `table` 0 VerifyPragmaOn, 1 VerifyPragmaOff,
/// 2 VerifyPragmaIntervals, 3 SchemePragmaOn, 4 SchemePragmaOff,
/// 5 SchemePragmaIntervals.
fn pragma_items(t: &Transfer, table: i32) -> Vec<(i32, i32)> {
    let p = &t.pragmas;
    let set = |s: &crate::mobjects::NatSet| s.items.iter().map(|&x| (x, 0)).collect();
    match table {
        0 => set(&p.verify_pragma_on),
        1 => set(&p.verify_pragma_off),
        2 => p.verify_pragma_intervals.items.clone(),
        3 => set(&p.scheme_pragma_on),
        4 => set(&p.scheme_pragma_off),
        5 => p.scheme_pragma_intervals.items.clone(),
        _ => panic!("no pragma table {table}"),
    }
}

/// The number of items of pragma table `table` (see pragma_items).
///
/// # Safety
/// `t` comes from mz_transfer.
#[no_mangle]
pub unsafe extern "C" fn mz_transfer_pragma_count(t: *const Transfer, table: i32) -> i32 {
    pragma_items(&*t, table).len() as i32
}

/// The i-th item of pragma table `table` (see pragma_items).
///
/// # Safety
/// `t` comes from mz_transfer, 0 <= i < mz_transfer_pragma_count, the
/// outputs are writable.
#[no_mangle]
pub unsafe extern "C" fn mz_transfer_pragma(t: *const Transfer, table: i32, i: i32, x: *mut i32, y: *mut i32) {
    let (a, b) = pragma_items(&*t, table)[i as usize];
    *x = a;
    *y = b;
}

/// # Safety
/// `t` comes from mz_transfer and is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn mz_transfer_close(t: *mut Transfer) {
    drop(Box::from_raw(t));
}

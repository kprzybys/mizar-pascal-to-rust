//! C interface for base/scanner.pas (MScannObj). The scanner is an opaque
//! handle; a token's spelling is borrowed and stays valid until the next
//! call on the same handle.

use crate::{Dictionary, Scanner, Token};
use std::ffi::{c_char, CStr};
use std::os::unix::ffi::OsStrExt;

#[repr(C)]
pub struct MzToken {
    pub kind: u8,
    pub nr: i32,
    pub line: i32,
    pub col: i32,
    pub spelling: *const u8,
    pub len: i32,
}

fn fill(t: &Token, out: &mut MzToken) {
    out.kind = t.kind;
    out.nr = t.nr;
    out.line = t.pos.line;
    out.col = t.pos.col;
    out.spelling = t.spelling.as_ptr();
    out.len = t.spelling.len() as i32;
}

fn read(path: *const c_char) -> Option<Vec<u8>> {
    // SAFETY: the caller passes a NUL-terminated path.
    let path = unsafe { CStr::from_ptr(path) };
    std::fs::read(std::ffi::OsStr::from_bytes(path.to_bytes())).ok()
}

/// Opens `source` with the dictionary file `dct` and reads the first token
/// (MScannObj.InitScanning); null if a file cannot be read.
#[no_mangle]
pub extern "C" fn mz_scan_open(source: *const c_char, dct: *const c_char, long_lines: u8) -> *mut Scanner {
    let (Some(text), Some(dct)) = (read(source), read(dct)) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(Scanner::new(text, Dictionary::parse(dct), long_lines != 0)))
}

/// # Safety
/// `s` comes from mz_scan_open and is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn mz_scan_close(s: *mut Scanner) {
    drop(Box::from_raw(s));
}

/// Reads the next token (MTokeniser.GetToken) with `allowed`, the 256 flags
/// of the characters allowed in identifiers.
///
/// # Safety
/// `s` is an open scanner, `allowed` points to 256 bytes.
#[no_mangle]
pub unsafe extern "C" fn mz_scan_next(s: *mut Scanner, allowed: *const u8) {
    let s = &mut *s;
    s.allowed.copy_from_slice(std::slice::from_raw_parts(allowed, 256));
    s.get_token();
}

/// The current token.
///
/// # Safety
/// `s` is an open scanner, `out` is writable.
#[no_mangle]
pub unsafe extern "C" fn mz_scan_token(s: *const Scanner, out: *mut MzToken) {
    fill(&(*s).token, &mut *out);
}

/// The number of identifiers met so far.
///
/// # Safety
/// `s` is an open scanner.
#[no_mangle]
pub unsafe extern "C" fn mz_scan_ident_count(s: *const Scanner) -> i32 {
    (*s).idents.count() as i32
}

/// The i-th identifier (from 0, in order of appearance): kind 'I', its
/// number and spelling; no position.
///
/// # Safety
/// `s` is an open scanner, 0 <= i < mz_scan_ident_count, `out` is writable.
#[no_mangle]
pub unsafe extern "C" fn mz_scan_ident(s: *const Scanner, i: i32, out: *mut MzToken) {
    let s = &*s;
    let (kind, nr, spelling) = &s.idents.items[i as usize];
    let out = &mut *out;
    out.kind = *kind;
    out.nr = *nr;
    out.line = 0;
    out.col = 0;
    out.spelling = spelling.as_ptr();
    out.len = spelling.len() as i32;
}

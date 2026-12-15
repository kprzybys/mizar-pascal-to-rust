// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The file names of the addtools (base/mizenv.pas: GetFileExtName,
//! GetMizFileName, FileExam; FPC's ExtractFileExt, ChangeFileExt and
//! ExtractFileName for Unix: '/' and '\' separate directories, a dot that
//! starts a file name does not start an extension). Names are bytes.

use crate::fpc;
use mizar_kernel::runtime::console::{draw_message, draw_message_bytes, ERR_MSG};
use mizar_kernel::runtime::monitor::halt;
use std::os::unix::ffi::OsStringExt;

/// ParamStr(1..ParamCount)
pub fn args() -> Vec<Vec<u8>> {
    std::env::args_os().skip(1).map(|a| a.into_vec()).collect()
}

fn is_dir_sep(c: u8) -> bool {
    c == b'/' || c == b'\\'
}

/// ExtractFileExt
pub fn extract_file_ext(name: &[u8]) -> Vec<u8> {
    let mut i = name.len();
    while i > 0 && !(is_dir_sep(name[i - 1]) || name[i - 1] == b'.') {
        i -= 1;
    }
    if i > 0 && name[i - 1] == b'.' {
        let sof = i == 1 || is_dir_sep(name[i - 2]);
        if !sof {
            return name[i - 1..].to_vec();
        }
    }
    Vec::new()
}

/// ChangeFileExt
pub fn change_file_ext(name: &[u8], ext: &[u8]) -> Vec<u8> {
    let mut i = name.len();
    while i > 0 && !(is_dir_sep(name[i - 1]) || name[i - 1] == b'.') {
        i -= 1;
    }
    let cut = if i == 0 || name[i - 1] != b'.' || i == 1 || is_dir_sep(name[i - 2]) {
        name.len()
    } else {
        i - 1
    };
    let mut r = name[..cut].to_vec();
    r.extend_from_slice(ext);
    r
}

/// ExtractFileName
pub fn extract_file_name(name: &[u8]) -> Vec<u8> {
    let mut i = name.len();
    while i > 0 && !is_dir_sep(name[i - 1]) {
        i -= 1;
    }
    name[i..].to_vec()
}

/// GetFileExtName(nr, default_ext): (file name, extension) of ParamStr(nr);
/// a name without an extension gets `default_ext`; both empty without the
/// parameter
pub fn get_file_ext_name(nr: usize, default_ext: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let a = args();
    let Some(p) = a.get(nr - 1) else {
        return (Vec::new(), Vec::new());
    };
    let ext = extract_file_ext(p);
    if ext.is_empty() {
        (p.clone(), default_ext.to_vec())
    } else {
        (change_file_ext(p, b""), ext)
    }
}

/// GetFileName(nr, default_ext): ParamStr(nr), with `default_ext` when it
/// has no extension; empty without the parameter
pub fn get_file_name(nr: usize, default_ext: &[u8]) -> Vec<u8> {
    let a = args();
    match a.get(nr - 1) {
        None => Vec::new(),
        Some(p) => {
            if extract_file_ext(p).is_empty() {
                change_file_ext(p, default_ext)
            } else {
                p.clone()
            }
        }
    }
}

/// The article names of GetMizFileName (MizFileName, ArticleExt,
/// ArticleName)
#[derive(Default, Debug, Clone)]
pub struct MizName {
    pub miz_file_name: Vec<u8>,
    pub article_ext: Vec<u8>,
    pub article_name: Vec<u8>,
}

/// IsMMLIdentifier: letters, digits and '_' only
pub fn is_mml_identifier(s: &[u8]) -> bool {
    s.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_')
}

/// GetMizFileName(ext): the first parameter whose first char is not '-'
/// (an empty parameter: ParamStr(i)\[1] of an empty AnsiString, an access
/// violation reported from `av_frames` frames); without one all names are
/// empty. A name that is not an MML identifier: DrawMessage('Only letters,
/// numbers and _ allowed in Mizar file names') and Halt(1).
pub fn get_miz_file_name(default_ext: &[u8], av_frames: usize) -> MizName {
    let a = args();
    for (i, p) in a.iter().enumerate() {
        if p.is_empty() {
            fpc::access_violation(av_frames);
        }
        if p[0] != b'-' {
            let (miz_file_name, article_ext) = get_file_ext_name(i + 1, default_ext);
            let article_name = extract_file_name(&miz_file_name);
            if !is_mml_identifier(&article_name) {
                draw_message(
                    "Only letters, numbers and _ allowed in Mizar file names",
                    "",
                );
                halt(None, 1);
            }
            return MizName {
                miz_file_name,
                article_ext,
                article_name,
            };
        }
    }
    MizName::default()
}

/// GetEnvironName: EnvFileName, the second parameter whose first char is
/// not '-' (the raw parameter, no extension handling), else MizFileName
/// (GetArticleName first when that is empty). ParamStr(i)\[1] of an empty
/// parameter is an access violation reported from `av_frames` frames.
pub fn get_environ_name(miz_file_name: &[u8], av_frames: usize) -> Vec<u8> {
    let miz_file_name = if miz_file_name.is_empty() {
        get_miz_file_name(b".miz", 3).miz_file_name
    } else {
        miz_file_name.to_vec()
    };
    let mut env_file_name = miz_file_name;
    let mut c = 0;
    for p in args() {
        if p.is_empty() {
            fpc::access_violation(av_frames);
        }
        if p[0] != b'-' {
            c += 1;
            if c == 2 {
                env_file_name = p;
            }
        }
    }
    env_file_name
}

/// FileExam: an empty name gives "Can't open ' .miz '", a file that cannot
/// be opened DrawIOResult (the message of its InOutRes 2..6, e.g. "Disk
/// read error" for 5, then "Can't open ' name '"); then Halt(1)
pub fn file_exam(name: &[u8]) {
    if name.is_empty() {
        draw_message("Can't open ' .miz '", "");
        halt(None, 1);
    }
    if let Err(e) = std::fs::File::open(fpc::path(name)) {
        draw_io_result(name, fpc::errno_code(&e));
    }
}

/// DrawIOResult and Halt(1)
pub fn draw_io_result(name: &[u8], code: i32) -> ! {
    let mut cant = b"Can't open ' ".to_vec();
    cant.extend_from_slice(name);
    cant.extend_from_slice(b" '");
    if (2..=6).contains(&code) {
        draw_message_bytes(ERR_MSG[code as usize].as_bytes(), &cant);
    } else {
        draw_message_bytes(&cant, b"");
    }
    halt(None, 1)
}

/// b + c
pub fn cat(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut r = a.to_vec();
    r.extend_from_slice(b);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exts() {
        assert_eq!(extract_file_ext(b"a.miz"), b".miz".to_vec());
        assert_eq!(extract_file_ext(b".miz"), Vec::<u8>::new());
        assert_eq!(extract_file_ext(b"d/.miz"), Vec::<u8>::new());
        assert_eq!(extract_file_ext(b"a.b/c"), Vec::<u8>::new());
        assert_eq!(extract_file_ext(b"a..miz"), b".miz".to_vec());
        assert_eq!(extract_file_ext(b"a."), b".".to_vec());
        assert_eq!(change_file_ext(b"a.miz", b""), b"a".to_vec());
        assert_eq!(change_file_ext(b"a.b.c", b".edt"), b"a.b.edt".to_vec());
        assert_eq!(change_file_ext(b".miz", b".x"), b".miz.x".to_vec());
        assert_eq!(extract_file_name(b"d\\e/f"), b"f".to_vec());
    }
}

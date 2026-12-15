// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The start of base/librenv.pas: InitLibrEnv (MizFiles) and
//! CheckCompatibility of mml.ini, done by the initialization of the unit,
//! before the program draws anything. The library files (LibraryPath,
//! LocFilesCollection, StoreFIL, LoadFIL) are the accommodator's
//! (accom::accdriver, accom::accconstr).

use super::console::draw_message;
use super::mizenv::file_exam;
use super::monitor::halt;
use super::version::{PC_MIZAR_RELEASE_NBR, PC_MIZAR_VERSION_NBR};
use crate::accom::dicthan::lines;

/// InitLibrEnv: MizFiles from $MIZFILES, else the directory of the
/// program, with a final '/'
pub fn mizfiles() -> String {
    let mut m = std::env::var("MIZFILES").unwrap_or_default();
    if m.is_empty() {
        // ParamStr(0) of FPC: the program itself, symbolic links resolved
        m = std::env::current_exe()
            .and_then(|p| p.canonicalize())
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_string_lossy().into_owned()))
            .unwrap_or_default();
    }
    if !m.ends_with('/') {
        m.push('/');
    }
    m
}

/// Val(s, n, code) of FPC for an integer: n, or 0 when s is not a number
fn val(s: &str) -> i32 {
    s.trim_start().parse().unwrap_or(0)
}

/// The release, version and variant numbers of mml.ini (-1 when missing)
pub fn mml_ini_numbers(text: &[u8]) -> (i32, i32, i32) {
    let (mut rel, mut ver, mut var) = (-1, -1, -1);
    for line in lines(text) {
        let mut l = String::from_utf8_lossy(line).into_owned();
        for (key, v) in [
            ("MizarReleaseNbr=", &mut rel),
            ("MizarVersionNbr=", &mut ver),
            ("MizarVariantNbr=", &mut var),
        ] {
            if let Some(p) = l.find(key) {
                l = l[p + key.len()..].to_string();
                *v = val(&l);
            }
        }
    }
    (rel, ver, var)
}

/// CheckCompatibility: FileExam of mml.ini, then a halt (1) when its
/// release and version differ from the program's
pub fn check_compatibility(mizfiles: &str) {
    let ini = format!("{mizfiles}mml.ini");
    file_exam(&ini, None);
    let text = std::fs::read(&ini).unwrap_or_default();
    let (rel, ver, var) = mml_ini_numbers(&text);
    if !(rel == PC_MIZAR_RELEASE_NBR && ver == PC_MIZAR_VERSION_NBR) {
        draw_message(
            &format!("Mizar System ver. 8.2.1 is incompatible with the MML version imported ({rel}.{ver}.{var})"),
            &format!("Please check {mizfiles}mml.ini"),
        );
        halt(None, 1);
    }
}

/// The initialization of librenv: MizFiles, checked by CheckCompatibility
pub fn init_libr_env() -> String {
    let m = mizfiles();
    check_compatibility(&m);
    m
}

#[cfg(test)]
mod tests {
    #[test]
    fn ini() {
        let t = b"[Mizar verifier]\nMizarReleaseNbr=8\nMizarVersionNbr=2\nMizarVariantNbr=1\n";
        assert_eq!(super::mml_ini_numbers(t), (8, 2, 1));
        assert_eq!(super::mml_ini_numbers(b"MizarVersionNbr=x\n"), (-1, 0, -1));
    }
}

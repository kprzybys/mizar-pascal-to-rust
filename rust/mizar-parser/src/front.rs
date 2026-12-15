// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The front-end stages as plain Rust (kernel/verfinit.pas, extunit.pas and
//! base/wsmparser.dpr used to reach them through base/rsparser.pas, the C
//! bridge that F1b deleted): parse an article and write .frx, .idx and
//! .wsx; run the MSM stage on the tree read back from .wsx and write .msx;
//! run the transfer stage, from .msx to .par and .ref.

use crate::errhan::Errors;
use crate::formats::Formats;
use crate::mscanner::MScanner;
use crate::parser::Parser;
use crate::pragmas::PragmaTables;
use crate::trans2analyzer::{transfer2, TransferFiles};
use mizar_scanner::Position;
use std::ffi::OsStr;

/// Parses `article` (the .miz file, `article_ext` its extension) with the
/// environment files `env`.dct, .prf and .frm, like
/// InitScanning, InitWSMizarArticle and Parse; None if a file cannot be
/// read.
pub fn parse(
    article: &OsStr,
    article_id: &[u8],
    article_ext: &[u8],
    env: &str,
    long_lines: bool,
    axioms_allowed: bool,
) -> Option<Parser> {
    let file = |ext: &str| std::fs::read(format!("{env}{ext}")).ok();
    let (Some(text), Some(dct), Some(prf), Some(frm)) = (
        std::fs::read(article).ok(),
        file(".dct"),
        file(".prf"),
        file(".frm"),
    ) else {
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
pub fn parse_write(
    p: &mut Parser,
    frx: &OsStr,
    idx: &OsStr,
    wsx: &str,
    miz_file_name: &str,
    article_id: &[u8],
    mizfiles: &[u8],
) -> bool {
    if !frx.is_empty() && std::fs::write(frx, p.add.formats.store()).is_err() {
        return false;
    }
    if std::fs::write(idx, p.scan.finish_scanning(article_id, mizfiles)).is_err() {
        return false;
    }
    crate::write_ws_miz_article(&p.add.ws_text_proper, wsx, miz_file_name).is_ok()
}

/// The MSM stage as the verifier runs it after parsing (MSMAnalyzer):
/// reads `miz_file_name`.wsx, identifies, writes `miz_file_name`.msx. The
/// formats start as the parser stage left them (loaded from `frm`, then
/// emptied by Done, priorities kept); the collection the stage leaves is
/// dropped, since the transfer stage loads the formats again. None if a
/// file cannot be read or written, else the errors. `stop` is errhan's
/// StopOnError (called at the first error; it does not return).
pub fn msm_with(miz_file_name: &str, frm: &OsStr, stop: Option<fn(&Errors)>) -> Option<Errors> {
    let frm = std::fs::read(frm).ok()?;
    let mut formats = Formats::load(&frm);
    formats.done();
    let mut err = Errors {
        stop_on_error: stop,
        ..Errors::default()
    };
    crate::first_identification::msm_analyzer(miz_file_name, &mut err, &mut formats).ok()?;
    Some(err)
}

/// The transfer stage's results the Pascal side used to take over.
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
    let mut t = Transfer {
        err: Errors::default(),
        pragmas: PragmaTables::default(),
        cur_pos: Position { line: 1, col: 1 },
    };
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

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The XML processors of base/: wsmparser.dpr (parse, .wsx, then
//! Print_WSMizArticle into .wsm), msmprocessor.dpr and esmprocessor.dpr
//! (.wsx, First Identification, .msx, then Print_MSMizArticle into .msm;
//! esmprocessor starts with mstate's InitProcessing on the .msm). The
//! start, the passes, the errors and the exit procedure are verfinit's
//! (InitParsing, InitAnalyzing and InitProcessing differ from InitVerifier
//! only in the article's extension and where FPC dumps an access
//! violation; WSMizarExitProc and MizarExitProc are VerifierExitProc).
//! Interface and goldens: tests/wsm/INTERFACE.md.

use crate::runtime::console::{draw_errors_msg, finish_drawing};
use crate::runtime::monitor::{self, cur_pos, set_cur_pos};
use crate::verfinit::{
    article, error_nbr, exam, finish_pass, forwarding_errors, halt, init_pass, init_xml_processor,
    io_crash, parse_article,
};
use mizar_parser::block_and_item::ProcessingArticle;
use mizar_parser::first_identification::{write_ms_miz_article, FirstIdentArticle};
use mizar_parser::formats::Formats;
use mizar_parser::wsm_printer::print_text;
use mizar_parser::wsx_reader::{init_ws_lookup_tables, InWsMizFile};
use mizar_parser::xml_parser::{ElementState, XmlParser};
use mizar_parser::{Position, ScannerNames};
use std::sync::atomic::{AtomicPtr, Ordering};

/// The CurPos of the running stage (the .wsx reader's, the first
/// identification's), null: the global one
static STAGE_POS: AtomicPtr<Position> = AtomicPtr::new(std::ptr::null_mut());

fn stage_pos() -> Option<Position> {
    let p = STAGE_POS.load(Ordering::SeqCst);
    // SAFETY: points into the running stage's object (cleared before it
    // is dropped); single-threaded, a plain read.
    (!p.is_null()).then(|| unsafe { std::ptr::read_volatile(p) })
}

/// Runs `f` with CurPos being `*pos`; afterwards the global CurPos is the
/// stage's last one
fn with_stage_pos<T>(pos: *mut Position, f: impl FnOnce() -> T) -> T {
    STAGE_POS.store(pos, Ordering::SeqCst);
    let r = f();
    let last = stage_pos();
    STAGE_POS.store(std::ptr::null_mut(), Ordering::SeqCst);
    if let Some(p) = last {
        set_cur_pos(p);
    }
    r
}

/// The end of DrawErrorsMsg/FinishDrawing (ErrorNbr > 0) and of the
/// program
fn ending() -> ! {
    if error_nbr() > 0 {
        draw_errors_msg(error_nbr());
        finish_drawing();
    }
    halt(0)
}

/// wsmparser: InitParsing, the Parser pass (ParseArticle('',
/// MizFileName+'.wsx'): no .frx), the errors message, then
/// Read_WSMizArticle and Print_WSMizArticle into MizFileName.wsm
pub fn wsmparser() -> ! {
    init_xml_processor("Pure Parser for Mizar", None);
    monitor::set_cur_pos_fn(stage_pos);
    let miz = article().miz_file_name.clone();
    init_pass("Parser  ");
    parse_article("", &format!("{miz}.wsx"));
    finish_pass();
    if error_nbr() > 0 {
        draw_errors_msg(error_nbr());
        finish_drawing();
    }
    let tree = read_wsx(&format!("{miz}.wsx"), 4);
    // Print_WSMizArticle: InitScannerNames, then OpenFile fails at once
    // (CurPos the reader's last)
    let names = scanner_names(&miz, 4);
    print_file(&format!("{miz}.wsm"), &tree, &names, false, 4);
    halt(0)
}

/// msmprocessor (`esm` false: InitAnalyzing on the .wsx) and esmprocessor
/// (InitProcessing on the .msm, which is examined but not read)
pub fn msmprocessor(esm: bool) -> ! {
    init_xml_processor(
        "More Strict Mizar Processor",
        Some(if esm { ".msm" } else { ".wsx" }),
    );
    monitor::set_cur_pos_fn(stage_pos);
    let a = article();
    let (miz, env) = (a.miz_file_name.clone(), a.env_file_name.clone());
    let frx = format!("{env}.frx");
    exam(&frx);
    let mut formats = load_formats(&frx);
    let mut tree = read_wsx(&format!("{miz}.wsx"), if esm { 7 } else { 5 });
    init_pass("First Identyfication ");
    mizar_parser::errhan::set_progress(crate::runtime::console::display_line);
    {
        let mut err = forwarding_errors();
        let mut fi = FirstIdentArticle::new(&mut tree, &mut err, &mut formats);
        let pos: *mut Position = &mut fi.pa.cur_pos;
        with_stage_pos(pos, || fi.process_article());
    }
    finish_pass();
    // Write_MSMizArticle: InitScannerNames (reset in {$I+}), then the
    // rewrite of the .msx
    scanner_names(&miz, 4);
    if write_ms_miz_article(&tree, &format!("{miz}.msx"), &miz).is_err() {
        io_crash("File not open", 8, cur_pos());
    }
    init_pass("Printing             ");
    let names = scanner_names(&miz, 4);
    print_file(&format!("{miz}.msm"), &tree, &names, true, 6);
    finish_pass();
    ending()
}

/// Print_WSMizArticle (`ms` false) or Print_MSMizArticle after
/// InitScannerNames: the rewrite of `name` ("File not open", `frames`
/// lines of back trace, at the CurPos before printing), then the text;
/// CurPos is the last item's
fn print_file(
    name: &str,
    tree: &mizar_parser::wsm::WsTextProper,
    names: &ScannerNames,
    ms: bool,
    frames: usize,
) {
    use std::io::Write;
    let Ok(mut file) = std::fs::File::create(name) else {
        io_crash("File not open", frames, cur_pos())
    };
    let (text, last) = print_text(tree, names, ms);
    if let Some(p) = last {
        set_cur_pos(p);
    }
    if file.write_all(&text).is_err() {
        io_crash("File not open", frames, cur_pos());
    }
}

/// InitScannerNames(MizFileName): MizFileName.dct and .idx (reset in
/// {$I+}: "File not found", `frames` lines of back trace)
fn scanner_names(miz: &str, frames: usize) -> ScannerNames {
    ScannerNames::load(miz).unwrap_or_else(|_| io_crash("File not found", frames, cur_pos()))
}

/// Read_WSMizArticle: the reader's CurPos is the program's while it reads
/// (its MizAsserts are at it); a file that cannot be opened fails at the
/// first read ("File not open", `frames` lines of back trace)
fn read_wsx(name: &str, frames: usize) -> mizar_parser::wsm::WsTextProper {
    let Ok(data) = std::fs::read(name) else {
        io_crash("File not open", frames, cur_pos())
    };
    let mut f = Box::new(InWsMizFile::open(data, init_ws_lookup_tables(), cur_pos()));
    let pos: *mut Position = &mut f.cur_pos;
    with_stage_pos(pos, || f.read_text_proper())
}

/// MFormatsList.LoadFormats(fName) of _formats.pas: the structure of the
/// file is checked as the Pascal reader does (XMLASSERT: MizAssert 7503,
/// AcceptEndState: 7500, the tokenizer's 7506, a missing attribute 7502,
/// a priority kind not O, L, K: 3300, a format kind unknown: RunTimeError
/// 2019); the formats are then those of Formats::load
fn load_formats(name: &str) -> Formats {
    let data = std::fs::read(name).unwrap_or_else(|_| io_crash("File not open", 4, cur_pos()));
    let mut p = XmlParser::init_parsing(data.clone());
    let xml_assert = |c: bool| assert!(c, "MizAssert 7503 (errWrongXMLElement)");
    let accept_end = |p: &mut XmlParser| {
        p.next_element_state();
        assert!(
            p.state == ElementState::EEnd,
            "MizAssert 7500 (errElRedundant)"
        );
    };
    let kind = |p: &XmlParser| p.get_attr(b"kind").first().copied().unwrap_or(0);
    p.next_element_state();
    xml_assert(p.el_name == b"Formats");
    p.next_element_state();
    while p.state != ElementState::EEnd && p.el_name == b"Format" {
        let k = kind(&p);
        p.get_int_attr(b"symbolnr");
        p.get_int_attr(b"argnr");
        match k {
            b'O' | b'R' => {
                p.get_int_attr(b"leftargnr");
            }
            b'J' | b'U' | b'V' | b'G' | b'L' | b'M' => {}
            b'K' => {
                p.get_int_attr(b"rightsymbolnr");
            }
            _ => panic!("RunTimeError 2019"),
        }
        accept_end(&mut p);
        p.next_element_state();
    }
    while p.state != ElementState::EEnd {
        xml_assert(p.el_name == b"Priority");
        let k = kind(&p);
        p.get_int_attr(b"symbolnr");
        assert!(matches!(k, b'O' | b'L' | b'K'), "MizAssert 3300");
        p.get_int_attr(b"value");
        accept_end(&mut p);
        p.next_element_state();
    }
    Formats::load(&data)
}

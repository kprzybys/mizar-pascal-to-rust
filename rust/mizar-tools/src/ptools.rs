// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The common start and end of the parser-based tools (absedt, chklab,
//! inacc, refrem, renthlab, dellink, unhereby: step R3 of
//! docs/PORTING_HISTORY.md, tests/parsertools/INTERFACE.md) and the parts of
//! libtools/edt_han.pas they use: PosCollection (a sorted collection whose
//! Compare never gives 0, so an item goes after the equal ones),
//! ErrorsCollection.ReadErrors/GetError, EDTCollection.Insert_*/StoreEDT.

use crate::fpc::{self, TextIn, TextOut};
use crate::names::extract_file_ext;
use mizar_kernel::runtime::console::{
    display_line, draw_mizar_screen, set_fpc_buffering, set_quiet,
};
use mizar_kernel::runtime::librenv::init_libr_env;
use mizar_kernel::runtime::mizenv::{self, Article};
use mizar_kernel::runtime::monitor;
use mizar_kernel::runtime::options::Options;
use mizar_parser::errhan::Errors;
use mizar_parser::hooks::Hooks;
use mizar_parser::mscanner::MScanner;
use mizar_parser::parser::Parser;
use mizar_parser::Position;
use std::sync::atomic::{AtomicPtr, Ordering};

/// The errors of the program (leaked; moved into the parser when it is
/// built, see `parser`)
static ERR: AtomicPtr<Errors> = AtomicPtr::new(std::ptr::null_mut());
/// The scanner's CurPos once the parser exists
static SCAN_POS: AtomicPtr<Position> = AtomicPtr::new(std::ptr::null_mut());

/// The program's errors
pub fn errors() -> &'static mut Errors {
    let p = ERR.load(Ordering::SeqCst);
    assert!(!p.is_null(), "ptools: errors used before start");
    // SAFETY: leaked (or inside the leaked parser); single-threaded.
    unsafe { &mut *p }
}

fn scan_pos() -> Option<Position> {
    let p = SCAN_POS.load(Ordering::SeqCst);
    // SAFETY: points into the leaked parser; a plain read.
    (!p.is_null()).then(|| unsafe { std::ptr::read_volatile(p) })
}

/// CurPos: the scanner's once there is one
pub fn cur_pos() -> Position {
    monitor::cur_pos()
}

/// The units' initialization (librenv: MIZFILES, monitor's signal
/// handler), then the banner (DrawMizarScreen) when given
pub fn init(banner: Option<&str>) -> String {
    set_fpc_buffering();
    let mizfiles = init_libr_env();
    monitor::init_ctrl();
    if let Some(b) = banner {
        draw_mizar_screen(b);
    }
    mizfiles
}

fn ensure_errors() {
    if ERR.load(Ordering::SeqCst).is_null() {
        let e: &'static mut Errors = Box::leak(Box::default());
        ERR.store(e, Ordering::SeqCst);
        monitor::register_errors(errors());
        monitor::set_cur_pos_fn(scan_pos);
        monitor::install_panic_hook();
    }
}

/// InitExitProc with the program's errors registered (the .err not yet
/// opened)
pub fn init_exit_proc() {
    ensure_errors();
    monitor::init_exit_proc();
}

/// GetArticleName, GetEnvironName, GetOptions (QuietMode set; StopOnError
/// for the errors)
pub fn names(mizfiles: String) -> (Article, Options) {
    ensure_errors();
    // GetMizFileName reads ParamStr(i)[1] of every parameter: an empty one
    // is an access violation (3 frames, as in the golden logs)
    if std::env::args().skip(1).any(|p| p.is_empty()) {
        fpc::access_violation(3);
    }
    let art = mizenv::get_article_name(mizfiles, ".miz");
    let opt = Options::get(&art.article_ext);
    set_quiet(opt.quiet);
    if opt.stop_on_error {
        errors().stop_on_error = Some(monitor::stop_on_error);
    }
    (art, opt)
}

/// The article file: MizFileName+ArticleExt
pub fn miz(a: &Article) -> String {
    format!("{}{}", a.miz_file_name, a.article_ext)
}

/// FileExam
pub fn exam(name: &str) {
    mizenv::file_exam(name, Some(errors()))
}

/// OpenErrors(MizFileName)
pub fn open_errors(a: &Article) {
    monitor::open_errors_or_halt(&format!("{}.err", a.miz_file_name));
}

/// DisplayLine(CurPos.Line, ErrorNbr)
pub fn display(line: i32, error_nbr: i32) {
    display_line(line, error_nbr)
}

/// The front end's DisplayLine (the parser's KillItem, KillBlock) is the
/// console's
pub fn set_progress() {
    mizar_parser::errhan::set_progress(display_line);
}

/// InitScanning(MizFileName+ArticleExt, EnvFileName) with the parser on
/// it: the .miz and .dct read (FileExam'd before), LoadPrf's reset in
/// {$I+} (a missing .prf: an unhandled EInOutError, CurPos 1 0, `frames`
/// backtrace lines). The errors move into the parser, which lives until
/// the end.
pub fn parser<H: Hooks>(
    a: &Article,
    o: &Options,
    hooks: H,
    frames: usize,
) -> &'static mut Parser<H> {
    let scan = scanner(a, o, frames);
    let e = std::mem::take(errors());
    let p: &'static mut Parser<H> = Box::leak(Box::new(Parser::with_hooks(
        scan,
        e,
        o.axioms_allowed,
        hooks,
    )));
    ERR.store(&mut p.err, Ordering::SeqCst);
    monitor::register_errors(&mut p.err);
    SCAN_POS.store(&mut p.scan.cur_pos, Ordering::SeqCst);
    p
}

/// InitScanning alone (unhereby)
pub fn scanner(a: &Article, o: &Options, frames: usize) -> MScanner {
    let text = std::fs::read(miz(a)).unwrap_or_default();
    let dct = std::fs::read(format!("{}.dct", a.env_file_name)).unwrap_or_default();
    let Ok(prf) = std::fs::read(format!("{}.prf", a.env_file_name)) else {
        monitor::set_cur_pos(Position { line: 1, col: 0 });
        fpc::crash("EInOutError", "File not found", frames)
    };
    let scan = MScanner::init_scanning(text, dct, &prf, o.long_lines);
    if scan.prf_in_out_res != 0 {
        // the {$I+} check after Read: CurPos is the scanner's 1 0
        monitor::set_cur_pos(Position { line: 1, col: 0 });
        fpc::io_crash(scan.prf_in_out_res, frames)
    }
    scan
}

/// The scanner's CurPos is the program's from now on (unhereby)
pub fn track_scanner(s: &mut MScanner) {
    SCAN_POS.store(&mut s.cur_pos, Ordering::SeqCst);
}

/// FinishScanning: the .idx of EnvFileName
pub fn finish_scanning(a: &Article, s: &MScanner) {
    let _ = std::fs::write(
        format!("{}.idx", a.env_file_name),
        s.finish_scanning(a.article_id.as_bytes(), a.mizfiles.as_bytes()),
    );
}

/// FinishScanning when the .idx cannot be written (SaveXDct's OpenFile
/// rewrites it in {$I+}; the writes are then no-ops and Done's Close of
/// the unopened file raises EInOutError "File not open"): the crash is
/// reported from `frames` frames, at the scanner's CurPos
pub fn finish_scanning_checked(a: &Article, s: &MScanner, frames: usize) {
    if std::fs::write(
        format!("{}.idx", a.env_file_name),
        s.finish_scanning(a.article_id.as_bytes(), a.mizfiles.as_bytes()),
    )
    .is_err()
    {
        fpc::io_crash(103, frames)
    }
}

/// The end of the program: Halt(0) through the exit procedures (exit code
/// 1 with errors)
pub fn finish() -> ! {
    monitor::halt(Some(errors()), 0)
}

/// Pos > Pos as PosCollection.Compare (line, then column)
pub fn gt(a: Position, b: Position) -> bool {
    a.line > b.line || a.line == b.line && a.col > b.col
}

/// MSortedCollection.Insert with PosCollection.Compare: after every item
/// whose position is not greater
pub fn sorted_insert<T>(v: &mut Vec<T>, item: T, pos: impl Fn(&T) -> Position) {
    let p = pos(&item);
    let i = v.partition_point(|it| !gt(pos(it), p));
    v.insert(i, item);
}

/// StrPos
pub fn str_pos(p: Position) -> String {
    format!("{} {}", p.line, p.col)
}

/// EDTCommand
#[derive(Clone, Debug)]
pub struct Cmd {
    pub command: u8,
    pub pos: Position,
    pub next_pos: Position,
    pub params: Option<Vec<u8>>,
}

/// EDTCollection
#[derive(Debug)]
pub struct EdtCollection {
    pub items: Vec<Cmd>,
    pub cur_pos: Position,
}

impl Default for EdtCollection {
    fn default() -> Self {
        EdtCollection {
            items: Vec::new(),
            cur_pos: Position { line: 1, col: 1 },
        }
    }
}

/// a ShortString (NewStr of a string param)
fn short(s: &[u8]) -> Vec<u8> {
    s[..s.len().min(255)].to_vec()
}

impl EdtCollection {
    fn insert(&mut self, c: Cmd) {
        sorted_insert(&mut self.items, c, |c| c.pos);
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// Insert_g
    pub fn insert_g(&mut self, pos: Position) {
        for c in &self.items {
            if gt(pos, c.pos) {
                if (pos.line < c.next_pos.line
                    || pos.line == c.next_pos.line && pos.col <= c.next_pos.col)
                    && matches!(c.command, b's' | b'd')
                {
                    self.cur_pos = c.next_pos;
                    return;
                }
            } else if pos == c.pos {
                self.cur_pos = pos;
                return;
            }
        }
        self.cur_pos = pos;
        self.insert(Cmd {
            command: b'g',
            pos,
            next_pos: pos,
            params: None,
        });
    }

    /// Insert_d
    pub fn insert_d(&mut self, beg: Position, end: Position) {
        self.cur_pos = end;
        self.cur_pos.col = self.cur_pos.col.wrapping_add(1);
        self.insert(Cmd {
            command: b'd',
            pos: beg,
            next_pos: end,
            params: None,
        });
    }

    /// Insert_i
    pub fn insert_i(&mut self, s: &[u8]) {
        let params = if s.is_empty() { None } else { Some(short(s)) };
        let p = self.cur_pos;
        self.insert(Cmd {
            command: b'i',
            pos: p,
            next_pos: p,
            params,
        });
    }

    /// StoreEDT(fName): fName+'.edt' when it has no extension
    pub fn store_edt(&self, name: &str) {
        let mut n = name.as_bytes().to_vec();
        if extract_file_ext(&n).is_empty() {
            n.extend_from_slice(b".edt");
        }
        let mut f = match TextOut::rewrite(&n, 0x1000) {
            Ok(f) => f,
            Err(code) => fpc::io_crash(code, 3),
        };
        for c in &self.items {
            f.write(&[c.command]);
            match c.command {
                b'g' | b's' => f.write(str_pos(c.next_pos).as_bytes()),
                b'd' => f.write(format!("{} {}", str_pos(c.pos), str_pos(c.next_pos)).as_bytes()),
                _ => {}
            }
            if let Some(p) = &c.params {
                f.write(p);
            }
            f.write(b"\n");
        }
        f.close();
    }
}

/// ErrorsCollection (ReadErrors, GetError, EofErrors)
#[derive(Debug, Default)]
pub struct ErrorsCollection {
    pub items: Vec<(Position, i32)>,
    pub err_nr: usize,
    pub cur_error: Option<(Position, i32)>,
}

impl ErrorsCollection {
    /// ReadErrors(fName): fName+'.err' when it has no extension; a file
    /// that cannot be opened gives no errors; a bad number is the
    /// unhandled EInOutError of readln ({$I+}) with `frames` lines
    pub fn read_errors(name: &str, frames: usize) -> ErrorsCollection {
        let mut c = ErrorsCollection::default();
        let mut n = name.as_bytes().to_vec();
        if extract_file_ext(&n).is_empty() {
            n.extend_from_slice(b".err");
        }
        if let Ok(mut f) = TextIn::reset(&n) {
            loop {
                let eof = f.seekeof();
                fpc::iocheck(frames);
                if eof {
                    break;
                }
                let line = f.read_int();
                fpc::iocheck(frames);
                let col = f.read_int();
                fpc::iocheck(frames);
                let code = f.read_int();
                fpc::iocheck(frames);
                f.readln();
                fpc::iocheck(frames);
                sorted_insert(&mut c.items, (Position { line, col }, code), |e| e.0);
            }
        }
        fpc::ioresult();
        c.get_error();
        c
    }

    /// GetError
    pub fn get_error(&mut self) {
        if self.err_nr < self.items.len() {
            self.cur_error = Some(self.items[self.err_nr]);
            self.err_nr += 1;
        } else {
            self.cur_error = None;
        }
    }

    /// EofErrors
    pub fn eof_errors(&self) -> bool {
        self.err_nr >= self.items.len()
    }
}

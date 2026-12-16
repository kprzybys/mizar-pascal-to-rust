// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The end of a program: base/monitor.pas (the exit procedure _Halt_,
//! InitExitProc, the signal handler CatchSignal) with the parts of
//! base/errhan.pas it needs (OpenErrors, CloseErrors, CurPos,
//! RunTimeError and the other RunError callers as panics).
//!
//! A program registers its errors (`register_errors`; ErrorNbr, the .err
//! text and StopOnError live in `mizar_parser::errhan::Errors`), opens the
//! .err (`open_errors`), may give its CurPos (`set_cur_pos_fn`, else the
//! global `set_cur_pos`) and work to do at any halt (`set_at_halt`), and
//! arms the exit procedure (`init_exit_proc`, where the Pascal program
//! calls InitExitProc). Then:
//! - `halt(err, code)` is Halt(code): the .err written (CloseErrors), the
//!   log closed (CloseLogFile), exit `code`; when armed, a code > 1 is
//!   reported as _Halt_ does and a code 0 with errors becomes 1.
//! - `run_error(code, rt, pos, err)` is RunError(code) with RTErrorCode
//!   `rt` (for 97..99) and CurPos `pos`: when armed, _Halt_ reports the
//!   error at `pos` (RTErrorCode for 97..99, 1000 + code mostly else) with
//!   its message (`halt_report`), else FPC's "Runtime error N at $..".
//! - the panic hook (`install_panic_hook`) does `run_error` for the panics
//!   "OverflowError N" (97), "MizAssert N" (98), "RunTimeError N" (99) and
//!   ones naming "RunError N" (N), once errors are registered (the release
//!   profile aborts on panics, so this is done in the hook).
//! - `init_ctrl` (the initialization of monitor, after librenv's) installs
//!   the handler of SIGINT, SIGQUIT and SIGTERM: RunTimeError(1255), i.e.
//!   "User break", the error 1255 at CurPos and exit 99 (with StopOnError
//!   "Stopped on first error" and exit 1; before `init_exit_proc`
//!   "Runtime error 99 at $0000000000000000" and exit 99).

use super::console::{
    close_log, close_log_in_signal, draw_message, flush_out, flush_out_in_signal, out, ERR_MSG,
    NOISE,
};
use mizar_parser::errhan::Errors;
use mizar_parser::Position;
use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicPtr, Ordering};
use std::sync::Mutex;

/// InitExitProc was called: halts go through _Halt_
static ARMED: AtomicBool = AtomicBool::new(false);
/// The name of the opened .err (OpenErrors .. CloseErrors)
static ERR_FILE: Mutex<Option<String>> = Mutex::new(None);
/// The errors of the program, for the panic hook and the signal handler
static ERRORS: AtomicPtr<Errors> = AtomicPtr::new(std::ptr::null_mut());
/// The global CurPos (line << 32 | col)
static CUR_POS: AtomicI64 = AtomicI64::new(0);
/// A program's own CurPos (None: it has none now)
type CurPosFn = fn() -> Option<Position>;
/// The program's CurPos, when it keeps it itself (None: the global one)
static CUR_POS_FN: Mutex<Option<CurPosFn>> = Mutex::new(None);
/// The program's work at a halt (files it has to leave as Pascal would)
static AT_HALT: Mutex<Option<fn()>> = Mutex::new(None);
/// A signal is being handled
static IN_SIGNAL: AtomicBool = AtomicBool::new(false);
/// The program's exit procedure, run once before _Halt_ (`true`: from the
/// signal handler, where it must not allocate or wait for locks)
static EXIT_PROC: Mutex<Option<fn(bool)>> = Mutex::new(None);
/// mconsole's StopOnError for a program whose errors report through its
/// own Error (not `Errors::stop_on_error`)
static STOP_ON_ERROR: AtomicBool = AtomicBool::new(false);

/// InitExitProc
pub fn init_exit_proc() {
    ARMED.store(true, Ordering::SeqCst);
}

/// The errors of the program from now on (they must live until the
/// process ends)
pub fn register_errors(err: &mut Errors) {
    ERRORS.store(err, Ordering::SeqCst);
}

/// OpenErrors: rewrite(path) (CurPos := 1 1). An .err that cannot be
/// created is ignored (Pascal: "Can't open errors file" and Halt(1)).
pub fn open_errors(path: &str) {
    let _ = std::fs::write(path, b"");
    *ERR_FILE.lock().unwrap() = Some(path.to_string());
    set_cur_pos(Position { line: 1, col: 1 });
}

/// OpenErrors as errhan does it: rewrite(path), and when that fails
/// DrawMessage('Can''t open errors file ''path'' for writing') and
/// Halt(1) (the .err is not opened then)
pub fn open_errors_or_halt(path: &str) {
    if std::fs::write(path, b"").is_err() {
        draw_message(&format!("Can't open errors file '{path}' for writing"), "");
        halt(None, 1);
    }
    *ERR_FILE.lock().unwrap() = Some(path.to_string());
    set_cur_pos(Position { line: 1, col: 1 });
}

/// The exit procedure of the program (`ExitProc:=@...` after
/// InitExitProc): run once, before _Halt_, at any halt or run-time error
/// once armed; `true` when called from the signal handler
pub fn set_exit_proc(f: fn(bool)) {
    *EXIT_PROC.lock().unwrap() = Some(f);
}

fn run_exit_proc() {
    if !ARMED.load(Ordering::SeqCst) {
        return;
    }
    let f = EXIT_PROC.lock().unwrap().take();
    if let Some(f) = f {
        f(false)
    }
}

/// StopOnError for the program's own Error (see STOP_ON_ERROR)
pub fn set_stop_on_error(stop: bool) {
    STOP_ON_ERROR.store(stop, Ordering::SeqCst);
}

fn stops(e: &Errors) -> bool {
    e.stop_on_error.is_some() || STOP_ON_ERROR.load(Ordering::SeqCst)
}

/// CurPos := pos
pub fn set_cur_pos(pos: Position) {
    CUR_POS.store(
        ((pos.line as i64) << 32) | (pos.col as u32 as i64),
        Ordering::SeqCst,
    );
}

/// The CurPos of the program is `f` when it gives one
pub fn set_cur_pos_fn(f: CurPosFn) {
    *CUR_POS_FN.lock().unwrap() = Some(f);
}

/// The work of the program at any halt
pub fn set_at_halt(f: fn()) {
    *AT_HALT.lock().unwrap() = Some(f);
}

/// CurPos (without waiting for a lock: also from the signal handler)
pub fn cur_pos() -> Position {
    let f = CUR_POS_FN.try_lock().ok().and_then(|f| *f);
    if let Some(p) = f.and_then(|f| f()) {
        return p;
    }
    let v = CUR_POS.load(Ordering::SeqCst);
    Position {
        line: (v >> 32) as i32,
        col: v as i32,
    }
}

fn at_halt() {
    let f = AT_HALT.try_lock().ok().and_then(|f| *f);
    if let Some(f) = f {
        f()
    }
}

/// The end of every halt: the program's work, CloseErrors (the .err text
/// of `err`), CloseLogFile, exit
fn finish(err: Option<&Errors>, code: i32) -> ! {
    at_halt();
    if let (Some(e), Some(p)) = (err, ERR_FILE.lock().unwrap().as_ref()) {
        let _ = std::fs::write(p, &e.text);
    }
    close_log();
    flush_out();
    std::process::exit(code)
}

/// Halt(code) with the exit procedures
pub fn halt(err: Option<&Errors>, code: i32) -> ! {
    run_exit_proc();
    if ARMED.load(Ordering::SeqCst) {
        if code > 1 {
            let e = ERRORS.swap(std::ptr::null_mut(), Ordering::SeqCst);
            // SAFETY: the registered errors live until the process ends
            // here; the code that called halt does not run again.
            exit_halt(code, 0, cur_pos(), unsafe { e.as_mut() });
        }
        if code == 0 && err.is_some_and(|e| e.error_nbr != 0) {
            finish(err, 1);
        }
    }
    finish(err, code)
}

/// StopOnError of errhan.Error: DrawMessage('Stopped on first error','')
/// and Halt(1) (for `Errors::stop_on_error`)
pub fn stop_on_error(err: &Errors) {
    draw_message("Stopped on first error", "");
    halt(Some(err), 1);
}

/// What _Halt_(code) reports: the error number given to ErrImm and the
/// message (None: none); `rt` is RTErrorCode, `overflow` OverflowErroor
pub fn halt_report(code: i32, rt: i32, overflow: bool) -> (i32, Option<(String, String)>) {
    let m = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
    let internal = m("Internal Error", "");
    let nr = 1000 + code;
    match code {
        2..=4 => (nr, m("I/O error", ERR_MSG[code as usize])),
        5 | 6 | 12 => (nr, internal),
        97..=99 => (
            rt,
            match rt {
                800 | 804 => m("Library Corrupted", ""),
                857 => m("Connection Fault", ""),
                1255 => m("User break", ""),
                _ if overflow => Some((format!("Mizar parameter overflow: {rt}"), String::new())),
                _ => internal,
            },
        ),
        100 | 101 => (nr, m("I/O error", ERR_MSG[(code - 95) as usize])),
        102..=106 | 200 | 201 | 210..=212 | 218..=254 => (nr, internal),
        150..=162 => (nr, m("I/O error", "Critical disk error")),
        202 => (nr, m("Stack overflow error", "")),
        203 | 204 => (nr, m("Heap overflow error", "")),
        208 => (nr, m("Overlay manager not installed", "")),
        209 => (nr, m("Overlay file read error", "")),
        213 => (nr, m("Collection Index out of range", "")),
        214 => (nr, m("Collection overflow error", "")),
        215 => (nr, m("Arithmetic overflow error", "")),
        216 => (nr, m("General Protection fault", "")),
        217 => (nr, m("Segmentation fault", "")),
        255 => (nr, None),
        _ if overflow => (code, m("Mizar parameter overflow error", "")),
        _ => (code, internal),
    }
}

/// _Halt_(code), reporting at `pos`
fn exit_halt(code: i32, rt: i32, pos: Position, err: Option<&mut Errors>) -> ! {
    if code > 1 {
        let (nr, msg) = halt_report(code, rt, code == 97);
        if let Some(e) = err {
            // With StopOnError the ErrImm halts again: the message is
            // 'Stopped on first error', the exit code 1, and the error
            // line, written to the text buffer inside the exit chain,
            // never reaches the .err (left empty by OpenErrors: with -s no
            // earlier error can be there)
            if stops(e) {
                draw_message("Stopped on first error", "");
                finish(None, 1);
            }
            e.error(pos, nr);
            if let Some((a, b)) = msg {
                draw_message(&a, &b);
            }
            finish(Some(e), code);
        }
        if let Some((a, b)) = msg {
            draw_message(&a, &b);
        }
        finish(None, code);
    }
    let code = if code == 0 && err.as_ref().is_some_and(|e| e.error_nbr != 0) {
        1
    } else {
        code
    };
    finish(err.as_deref(), code)
}

/// RunError(code) with RTErrorCode `rt`, CurPos `pos`
pub fn run_error(code: i32, rt: i32, pos: Position, err: Option<&mut Errors>) -> ! {
    if !ARMED.load(Ordering::SeqCst) {
        // FPC's report (with the address and a backtrace in Pascal)
        out(&format!("Runtime error {code} at $0000000000000000\n"));
        flush_out();
        std::process::exit(code);
    }
    run_exit_proc();
    exit_halt(code, rt, pos, err)
}

/// RunTimeError(rt) (RunError(99)) at `pos`
pub fn run_time_error(rt: i32, pos: Position, err: &mut Errors) -> ! {
    run_error(99, rt, pos, Some(err))
}

/// The exit code and RTErrorCode of a panic "OverflowError N",
/// "MizAssert N", "RunTimeError N" (RunError 97, 98, 99 with RTErrorCode
/// N) or one naming "RunError N"
pub fn crash_code(msg: &str) -> Option<(i32, i32)> {
    if let Some((_, rest)) = msg.split_once("RunError ") {
        let n: String = rest.chars().take_while(char::is_ascii_digit).collect();
        return n.parse().ok().map(|n: i32| (n, 0));
    }
    crate::driver::run_error(msg)
}

/// RunError(216): General Protection fault
const GENERAL_PROTECTION_FAULT: i32 = 216;

/// The run-time errors of errhan and mobjects end with RunError and the
/// exit procedure (_Halt_) reports them at CurPos. Any other panic is
/// reported in the same way as RunError(216), so that the .err file is never
/// left empty (mizf looks only at that file); its message and place go to
/// stderr. Before `register_errors` all panics are left to the default hook.
pub fn install_panic_hook() {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let known = info.payload_as_str().and_then(crash_code);
        let e = ERRORS.swap(std::ptr::null_mut(), Ordering::SeqCst);
        if !e.is_null() {
            if known.is_none() {
                // not eprintln!: it panics when stderr cannot be written
                let _ = writeln!(std::io::stderr(), "\nRust panic: {info}");
            }
            let (code, rt) = known.unwrap_or((GENERAL_PROTECTION_FAULT, 0));
            // SAFETY: the errors live in the program's frame until the
            // process ends here; the panicking code does not run again.
            let e = unsafe { &mut *e };
            let mut pos = cur_pos();
            if let Some((list, parser_pos)) = mizar_parser::front::interrupted_parse() {
                for (p, nr) in list {
                    e.error(p, nr);
                }
                pos = parser_pos;
            }
            run_error(code, rt, pos, Some(e));
        }
        flush_out();
        default_hook(info)
    }));
}

// ---------------------------------------------------------------------
// Signals (monitor.pas CatchSignal, InitCtrl)

mod sys {
    use std::os::raw::c_int;
    extern "C" {
        pub fn signal(signum: c_int, handler: usize) -> usize;
        pub fn write(fd: c_int, buf: *const std::ffi::c_void, count: usize) -> isize;
        pub fn _exit(status: c_int) -> !;
    }
    pub const SIGINT: c_int = 2;
    pub const SIGQUIT: c_int = 3;
    pub const SIGTERM: c_int = 15;
}

/// InitCtrl: SIGINT, SIGQUIT and SIGTERM call CatchSignal (also when the
/// program was started with them ignored, as fpSignal does)
pub fn init_ctrl() {
    let h = catch_signal as extern "C" fn(std::os::raw::c_int) as usize;
    for s in [sys::SIGINT, sys::SIGQUIT, sys::SIGTERM] {
        // SAFETY: installs a handler that only ends the process
        unsafe { sys::signal(s, h) };
    }
}

/// write(fd 1) without the buffers of std (the interrupted code may be
/// inside them)
pub(crate) fn raw_out(b: &[u8]) {
    let mut b = b;
    while !b.is_empty() {
        // SAFETY: a plain write(2) of a valid buffer
        let n = unsafe { sys::write(1, b.as_ptr().cast(), b.len()) };
        if n <= 0 {
            return;
        }
        b = &b[n as usize..];
    }
}

/// A line "line col nr\n" in a fixed buffer
pub(crate) struct LineBuf {
    pub b: [u8; 48],
    pub n: usize,
}

impl std::fmt::Write for LineBuf {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let end = self.n + s.len();
        if end > self.b.len() {
            return Err(std::fmt::Error);
        }
        self.b[self.n..end].copy_from_slice(s.as_bytes());
        self.n = end;
        Ok(())
    }
}

/// CatchSignal: CtrlCPressed and RunTimeError(1255), i.e. _Halt_(99)
/// with RTErrorCode 1255, done here without allocating and without
/// waiting for locks (the handler interrupts the program anywhere): what
/// is behind a lock the program holds (the log, a phase file) is not
/// written then.
extern "C" fn catch_signal(_sig: std::os::raw::c_int) {
    if IN_SIGNAL.swap(true, Ordering::SeqCst) {
        return;
    }
    // SAFETY: _exit ends the process at once
    let exit = |code: i32| -> ! { unsafe { sys::_exit(code) } };
    if !ARMED.load(Ordering::SeqCst) {
        flush_out_in_signal();
        raw_out(b"Runtime error 99 at $0000000000000000\n");
        exit(99);
    }
    flush_out_in_signal();
    if let Some(f) = EXIT_PROC.try_lock().ok().and_then(|mut f| f.take()) {
        f(true)
    }
    let pos = cur_pos();
    // SAFETY: the registered errors live until the process ends; the
    // interrupted code does not run again.
    let e = unsafe { ERRORS.load(Ordering::SeqCst).as_ref() };
    if e.is_some_and(stops) {
        at_halt();
        raw_out(NOISE.as_bytes());
        raw_out(b"\n**** Stopped on first error ****\n");
        close_log_in_signal();
        exit(1);
    }
    at_halt();
    if let (Some(e), Ok(p)) = (e, ERR_FILE.try_lock()) {
        if let Some(p) = p.as_ref() {
            if let Ok(mut f) = std::fs::File::create(p) {
                let mut l = LineBuf { b: [0; 48], n: 0 };
                let _ = std::fmt::Write::write_fmt(
                    &mut l,
                    format_args!("{} {} 1255\n", pos.line, pos.col),
                );
                let _ = f.write_all(&e.text);
                let _ = f.write_all(&l.b[..l.n]);
            }
        }
    }
    raw_out(NOISE.as_bytes());
    raw_out(b"\n**** User break ****\n");
    close_log_in_signal();
    exit(99)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports() {
        assert_eq!(
            halt_report(99, 1255, false),
            (1255, Some(("User break".into(), "".into())))
        );
        assert_eq!(
            halt_report(97, 1234, true).1.unwrap().0,
            "Mizar parameter overflow: 1234"
        );
        assert_eq!(halt_report(98, 7503, false).1.unwrap().0, "Internal Error");
        assert_eq!(
            halt_report(2, 0, false),
            (1002, Some(("I/O error".into(), "File not found".into())))
        );
        assert_eq!(halt_report(101, 0, false).1.unwrap().1, "Disk write error");
        assert_eq!(
            halt_report(217, 0, false).1.unwrap().0,
            "Segmentation fault"
        );
        assert_eq!(halt_report(255, 0, false), (1255, None));
        assert_eq!(halt_report(7, 0, false).0, 7);
    }

    #[test]
    fn crash_codes() {
        assert_eq!(crash_code("RunTimeError 804"), Some((99, 804)));
        assert_eq!(crash_code("index: RunError 213 at x"), Some((213, 0)));
        assert_eq!(crash_code("other"), None);
        assert_eq!(crash_code("Mizassert 3300"), Some((98, 3300)));
        assert_eq!(crash_code("Mizassert(2546)"), Some((98, 2546)));
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The console of the Mizar programs (base/mconsole.pas: DrawMizarScreen,
//! InitDisplayLine, DisplayLine, DrawPass, DrawTime, DrawMessage,
//! DrawErrorsMsg, ...) and the log file (inlibr: gLogFile, OpenLogFile,
//! CloseLogFile). Both are global, as in Pascal: the console goes to
//! stdout as it is written (flushed after each write), the log is kept in
//! memory from `open_log` on and written out by `close_log` (also called
//! by `monitor::halt`).

use super::version::{copyright, pc_mizar_version_str, platform_name_str};
use std::io::Write;
use std::sync::Mutex;

struct State {
    /// gComment
    comment: String,
    /// QuietMode
    quiet: bool,
    /// FinishingPass
    finishing_pass: bool,
    /// DisplayLine is DisplayLineInCurPos (after InitDisplayLine), not
    /// NoDisplayLine
    display: bool,
    /// gLogFile (None: not opened)
    log: Option<(String, Vec<u8>)>,
}

static ST: Mutex<State> = Mutex::new(State {
    comment: String::new(),
    quiet: false,
    finishing_pass: false,
    display: false,
    log: None,
});

/// write(s) to stdout
pub fn out(s: &str) {
    out_bytes(s.as_bytes());
}

/// TextRecBufSize of FPC: the buffer of Output
const TEXT_REC_BUF_SIZE: usize = 256;

/// FPC's buffer of Output, when it is used (`set_fpc_buffering`)
struct OutBuf {
    on: bool,
    b: Vec<u8>,
}

static OUT_BUF: Mutex<OutBuf> = Mutex::new(OutBuf {
    on: false,
    b: Vec::new(),
});

extern "C" {
    fn isatty(fd: std::os::raw::c_int) -> std::os::raw::c_int;
}

/// Output as FPC writes it: when stdout is not a terminal, in blocks of
/// TextRecBufSize bytes as the buffer fills, the rest at the end (`flush_out`,
/// called by `monitor` when the program ends); on a terminal after each
/// write. It shows where a message on stderr (a Rust panic) falls in the
/// console.
pub fn set_fpc_buffering() {
    // SAFETY: isatty only queries the descriptor
    if unsafe { isatty(1) } == 0 {
        OUT_BUF.lock().unwrap().on = true;
    }
}

fn write_stdout(s: &[u8]) {
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(s);
    let _ = o.flush();
}

/// write(s) to stdout, for bytes
pub fn out_bytes(s: &[u8]) {
    let mut ob = OUT_BUF.lock().unwrap();
    if !ob.on {
        drop(ob);
        write_stdout(s);
        return;
    }
    ob.b.extend_from_slice(s);
    let full = ob.b.len() / TEXT_REC_BUF_SIZE * TEXT_REC_BUF_SIZE;
    if full > 0 {
        write_stdout(&ob.b[..full]);
        ob.b.drain(..full);
    }
}

/// Flush(Output): what the buffer holds
pub fn flush_out() {
    let mut ob = OUT_BUF.lock().unwrap();
    if !ob.b.is_empty() {
        write_stdout(&ob.b);
        ob.b.clear();
    }
}

/// `flush_out` from a signal handler (nothing when the interrupted code
/// holds the buffer)
pub(crate) fn flush_out_in_signal() {
    if let Ok(mut ob) = OUT_BUF.try_lock() {
        super::monitor::raw_out(&ob.b);
        ob.b.clear();
    }
}

/// QuietMode := q
pub fn set_quiet(q: bool) {
    ST.lock().unwrap().quiet = q;
}

/// QuietMode
pub fn quiet() -> bool {
    ST.lock().unwrap().quiet
}

/// FinishingPass := f
pub fn set_finishing_pass(f: bool) {
    ST.lock().unwrap().finishing_pass = f;
}

/// DrawMizarScreen
pub fn draw_mizar_screen(application: &str) {
    out(&format!(
        "{application}, {} ({})\n{}\n",
        pc_mizar_version_str(),
        platform_name_str(),
        copyright()
    ));
}

/// DrawArticleName
pub fn draw_article_name(name: &str) {
    out(&format!("Processing: {name}\n"));
}

/// DrawStr (also DrawTPass)
pub fn draw_str(s: &str) {
    out(s);
}

/// FinishDrawing
pub fn finish_drawing() {
    out("\n");
}

/// DrawPass
pub fn draw_pass(name: &str) {
    out(&format!("\n{name}"));
}

/// DrawTime
pub fn draw_time(time: &str) {
    out(time);
}

/// DrawVerifierExit
pub fn draw_verifier_exit(time: &str) {
    out(&format!("\nTime of mizaring:{time}\n"));
}

/// InitDisplayLine (DisplayLine becomes DisplayLineInCurPos)
pub fn init_display_line(comment: &str) {
    {
        let mut st = ST.lock().unwrap();
        st.comment = comment.to_string();
        st.display = true;
    }
    out(&format!("\n{comment}"));
}

/// DisplayLine: nothing before the first InitDisplayLine
/// (NoDisplayLine), DisplayLineInCurPos after it. CtrlCPressed is never
/// true here: a signal ends the program at once (monitor).
pub fn display_line(line: impl std::fmt::Display, error_nbr: i32) {
    let st = ST.lock().unwrap();
    if !st.display {
        return;
    }
    let mut s = String::new();
    let item = |s: &mut String| {
        s.push_str(&format!(" [{line:>4}"));
        if error_nbr > 0 {
            s.push_str(&format!(" *{error_nbr}"));
        }
        s.push(']');
    };
    if !st.quiet {
        s.push('\r');
        s.push_str(&st.comment);
        item(&mut s);
    }
    if st.finishing_pass {
        item(&mut s);
    }
    drop(st);
    if !s.is_empty() {
        out(&s);
    }
}

/// DisplayLine from a signal handler: without allocating and without
/// waiting for the lock (nothing when the interrupted code holds it)
pub(crate) fn display_line_in_signal(line: i32, error_nbr: i32) {
    use super::monitor::{raw_out, LineBuf};
    use std::fmt::Write as _;
    flush_out_in_signal();
    let Ok(st) = ST.try_lock() else { return };
    if !st.display {
        return;
    }
    let item = || {
        let mut b = LineBuf { b: [0; 48], n: 0 };
        let _ = write!(b, " [{line:>4}");
        if error_nbr > 0 {
            let _ = write!(b, " *{error_nbr}");
        }
        let _ = b.write_str("]");
        b
    };
    if !st.quiet {
        raw_out(b"\r");
        raw_out(st.comment.as_bytes());
        let b = item();
        raw_out(&b.b[..b.n]);
    }
    if st.finishing_pass {
        let b = item();
        raw_out(&b.b[..b.n]);
    }
}

/// Noise: ^G^G^G
pub const NOISE: &str = "\x07\x07\x07";

/// The text of DrawMessage (with Noise)
pub fn message_text(msg1: &str, msg2: &str) -> String {
    let lh = msg1.len().max(msg2.len());
    let mut s = format!("{NOISE}\n**** {msg1}{} ****\n", " ".repeat(lh - msg1.len()));
    if !msg2.is_empty() {
        s.push_str(&format!(
            "**** {msg2}{} ****\n",
            " ".repeat(lh - msg2.len())
        ));
    }
    s
}

/// DrawMessage
pub fn draw_message(msg1: &str, msg2: &str) {
    out(&message_text(msg1, msg2));
}

/// DrawMessage for byte strings (file names that need not be UTF-8)
pub fn draw_message_bytes(msg1: &[u8], msg2: &[u8]) {
    let lh = msg1.len().max(msg2.len());
    let mut s = format!("{NOISE}\n**** ").into_bytes();
    s.extend_from_slice(msg1);
    s.extend(std::iter::repeat_n(b' ', lh - msg1.len()));
    s.extend_from_slice(b" ****\n");
    if !msg2.is_empty() {
        s.extend_from_slice(b"**** ");
        s.extend_from_slice(msg2);
        s.extend(std::iter::repeat_n(b' ', lh - msg2.len()));
        s.extend_from_slice(b" ****\n");
    }
    out_bytes(&s);
}

/// BugInProcessor
pub fn bug_in_processor() {
    draw_message("Internal Error", "");
}

/// The messages of the I/O errors (ErrMsg)
pub const ERR_MSG: [&str; 7] = [
    "",
    "",
    "File not found",
    "Path not found",
    "Too many open files",
    "Disk read error",
    "Disk write error",
];

/// DrawErrorsMsg
pub fn draw_errors_msg(error_nbr: i32) {
    if error_nbr == 1 {
        out("\n**** 1 error detected\n");
    } else if error_nbr > 0 {
        out(&format!("\n**** {error_nbr} errors detected\n"));
    }
}

/// OpenLogFile: rewrite(path)
pub fn open_log(path: &str) {
    let _ = std::fs::write(path, b"");
    ST.lock().unwrap().log = Some((path.to_string(), Vec::new()));
}

/// Whether the log is opened (LogOpened)
pub fn log_opened() -> bool {
    ST.lock().unwrap().log.is_some()
}

/// write(gLogFile, s)
pub fn log(s: &str) {
    if let Some((_, b)) = &mut ST.lock().unwrap().log {
        b.extend_from_slice(s.as_bytes());
    }
}

/// writeln(gLogFile, s)
pub fn logln(s: &str) {
    if let Some((_, b)) = &mut ST.lock().unwrap().log {
        b.extend_from_slice(s.as_bytes());
        b.push(b'\n');
    }
}

/// writeln(gLogFile, s) for bytes
pub fn logln_bytes(parts: &[&[u8]]) {
    if let Some((_, b)) = &mut ST.lock().unwrap().log {
        for p in parts {
            b.extend_from_slice(p);
        }
        b.push(b'\n');
    }
}

/// CloseLogFile (when opened)
pub fn close_log() {
    if let Some((path, b)) = ST.lock().unwrap().log.take() {
        let _ = std::fs::write(path, b);
    }
}

/// CloseLogFile from a signal handler: no allocation, no waiting for the
/// lock (when the interrupted code holds it, the log is not written)
pub(super) fn close_log_in_signal() {
    if let Ok(st) = ST.try_lock() {
        if let Some((path, b)) = &st.log {
            if let Ok(mut f) = std::fs::File::create(path) {
                let _ = f.write_all(b);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn message() {
        assert_eq!(
            super::message_text("User break", ""),
            "\x07\x07\x07\n**** User break ****\n"
        );
        assert_eq!(
            super::message_text("File not found", "Can't open ' x.miz '"),
            "\x07\x07\x07\n**** File not found       ****\n**** Can't open ' x.miz ' ****\n"
        );
    }
}

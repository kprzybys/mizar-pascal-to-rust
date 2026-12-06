//! The console of the accommodator (base/mconsole.pas: DrawMizarScreen,
//! InitDisplayLine, DisplayLine, DrawMessage, DrawErrorsMsg) and its log
//! file (inlibr: gLogFile, OpenLogFile). Both are global, as in Pascal:
//! the console goes to stdout as it is written, the log is kept in memory
//! from OpenLogFile on and written out by `close_log` (CloseLogFile, also
//! called on a halt).

use std::io::Write;
use std::sync::Mutex;

struct State {
    /// gComment
    comment: String,
    /// QuietMode
    quiet: bool,
    /// gLogFile (None: not opened)
    log: Option<(String, Vec<u8>)>,
}

static ST: Mutex<State> = Mutex::new(State {
    comment: String::new(),
    quiet: false,
    log: None,
});

/// write(s) to stdout
pub fn out(s: &str) {
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(s.as_bytes());
    let _ = o.flush();
}

pub fn set_quiet(q: bool) {
    ST.lock().unwrap().quiet = q;
}

/// DrawMizarScreen
pub fn draw_mizar_screen(application: &str) {
    out(&format!(
        "{application}, Mizar Ver. 8.2.01 (Linux/FPC)\nCopyright (c) 1990-2025 Association of Mizar Users\n"
    ));
}

/// InitDisplayLine
pub fn init_display_line(comment: &str) {
    ST.lock().unwrap().comment = comment.to_string();
    out(&format!("\n{comment}"));
}

/// DisplayLine (DisplayLineInCurPos; FinishingPass is false)
pub fn display_line(line: impl std::fmt::Display, error_nbr: i32) {
    let st = ST.lock().unwrap();
    if st.quiet {
        return;
    }
    let mut s = format!("\r{} [{line:>4}", st.comment);
    if error_nbr > 0 {
        s.push_str(&format!(" *{error_nbr}"));
    }
    s.push(']');
    drop(st);
    out(&s);
}

/// Noise, then DrawMessage
pub fn draw_message(msg1: &str, msg2: &str) {
    let lh = msg1.len().max(msg2.len());
    let mut s = format!("\x07\x07\x07\n**** {msg1}{} ****\n", " ".repeat(lh - msg1.len()));
    if !msg2.is_empty() {
        s.push_str(&format!("**** {msg2}{} ****\n", " ".repeat(lh - msg2.len())));
    }
    out(&s);
}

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

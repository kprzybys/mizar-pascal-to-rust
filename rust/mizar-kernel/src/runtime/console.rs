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

/// write(s) to stdout, for bytes
pub fn out_bytes(s: &[u8]) {
    let mut o = std::io::stdout().lock();
    let _ = o.write_all(s);
    let _ = o.flush();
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

/// Noise: ^G^G^G
pub const NOISE: &str = "\x07\x07\x07";

/// The text of DrawMessage (with Noise)
pub fn message_text(msg1: &str, msg2: &str) -> String {
    let lh = msg1.len().max(msg2.len());
    let mut s = format!("{NOISE}\n**** {msg1}{} ****\n", " ".repeat(lh - msg1.len()));
    if !msg2.is_empty() {
        s.push_str(&format!("**** {msg2}{} ****\n", " ".repeat(lh - msg2.len())));
    }
    s
}

/// DrawMessage
pub fn draw_message(msg1: &str, msg2: &str) {
    out(&message_text(msg1, msg2));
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
        assert_eq!(super::message_text("User break", ""), "\x07\x07\x07\n**** User break ****\n");
        assert_eq!(
            super::message_text("File not found", "Can't open ' x.miz '"),
            "\x07\x07\x07\n**** File not found       ****\n**** Can't open ' x.miz ' ****\n"
        );
    }
}

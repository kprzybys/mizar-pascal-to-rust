// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The error reporting of base/errhan.pas that the parser uses: Error
//! (counting the errors and reporting them with WriteError, i.e. as the
//! line "line col nr" of the .err file). ErrImm, which reports at the
//! global CurPos, is `Parser::err_imm`, since CurPos is kept by the
//! scanner state (`MScanner::cur_pos`). StopOnError is `stop_on_error`:
//! the program's halt, called after reporting the error.

use mizar_scanner::Position;

/// The opened errors file (OpenErrors ... CloseErrors) and ErrorNbr.
#[derive(Default, Debug)]
pub struct Errors {
    /// The contents written so far.
    pub text: Vec<u8>,
    /// ErrorNbr
    pub error_nbr: i32,
    /// The errors in order of report, for callers that report them
    /// themselves (the C interface).
    pub list: Vec<(Position, i32)>,
    /// StopOnError: DrawMessage('Stopped on first error','') and Halt(1)
    /// of the program (it does not return)
    pub stop_on_error: Option<fn(&Errors)>,
}

impl Errors {
    /// Error(Pos, ErrNr) with PutError = WriteError.
    pub fn error(&mut self, pos: Position, nr: i32) {
        self.error_nbr += 1;
        self.list.push((pos, nr));
        self.text
            .extend_from_slice(format!("{} {} {}\n", pos.line, pos.col, nr).as_bytes());
        if let Some(halt) = self.stop_on_error {
            halt(self);
        }
    }
}

/// The progress display of the front end (DisplayLine(CurPos.Line,
/// ErrorNbr) in the parser's item and block disposal, MSM's Process_Item
/// and the analyzer's item loops), with the line and the errors of the
/// running pass. The verifier's passes do not show it (rsparser and
/// rsanalyzer); a program that runs the in-memory passes (trivdemo) sets
/// it once, before them.
static PROGRESS: std::sync::OnceLock<fn(i32, i32)> = std::sync::OnceLock::new();

/// Sets the front end's progress display
pub fn set_progress(f: fn(i32, i32)) {
    let _ = PROGRESS.set(f);
}

/// DisplayLine(line, ErrorNbr) of the front end, `errors` being the
/// running pass's error count; nothing unless set_progress was called
#[inline]
pub fn progress(line: i32, errors: i32) {
    if let Some(f) = PROGRESS.get() {
        f(line, errors);
    }
}

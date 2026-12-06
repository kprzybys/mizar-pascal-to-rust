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

//! The Free Pascal (3.2.2, Linux) text files as the addtools use them, from
//! rtl/inc/text.inc, rtl/inc/sstrings.inc and rtl/linux/sysos.inc:
//! - lines end with LF, CR or CRLF (readln, eoln, the read of a string);
//!   ^Z is plain data (CtrlZMarksEOF is false on Linux), except that
//!   SeekEof skips it like a blank (its case arm is empty);
//! - the read of an integer skips every char <= ' ' (line ends, ^Z and NUL
//!   too), takes the chars up to the next one <= ' ' (at most 255) and
//!   converts them with Val (Int64, then the low 32 bits); a bad number
//!   sets InOutRes 106 (Invalid input), EOF gives 0 without an error;
//! - a write reaches the file only in whole buffers, when more data comes
//!   than the buffer holds; the rest is written by close. A program that
//!   halts or crashes leaves only those whole buffers in the file;
//! - InOutRes is global; an operation done while it is not 0 does nothing
//!   (CheckRead); `ioresult` reads and clears it ({$I-} code), `iocheck`
//!   is the check {$I+} code makes after each operation: a run-time error
//!   reported as an unhandled EInOutError, exit 217.
//!
//! A file opened for reading is read whole at reset; a read error (a
//! directory) shows at the first operation that needs data, as FPC's first
//! buffer fill.

use mizar_kernel::runtime::monitor;
use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::sync::atomic::{AtomicI32, Ordering};

/// InOutRes
static IN_OUT_RES: AtomicI32 = AtomicI32::new(0);

fn res() -> i32 {
    IN_OUT_RES.load(Ordering::SeqCst)
}

fn set_res(code: i32) {
    IN_OUT_RES.store(code, Ordering::SeqCst);
}

/// IOResult: InOutRes, cleared
pub fn ioresult() -> i32 {
    IN_OUT_RES.swap(0, Ordering::SeqCst)
}

/// The {$I+} check after an operation: the run-time error InOutRes, when
/// set, reported from a stack of `frames` frames
pub fn iocheck(frames: usize) {
    let c = ioresult();
    if c != 0 {
        io_crash(c, frames)
    }
}

/// The path of a file name of bytes
pub fn path(name: &[u8]) -> &std::path::Path {
    std::path::Path::new(OsStr::from_bytes(name))
}

/// PosixToRunError (rtl/linux/sysos.inc): the InOutRes of an errno
pub fn errno_code(e: &std::io::Error) -> i32 {
    let n = e.raw_os_error().unwrap_or(5);
    match n {
        23 | 24 => 4,                // ENFILE, EMFILE
        2 => 2,                      // ENOENT
        9 => 6,                      // EBADF
        12 | 14 => 217,              // ENOMEM, EFAULT
        22 => 218,                   // EINVAL
        32 | 4 | 5 | 11 | 28 => 101, // EPIPE, EINTR, EIO, EAGAIN, ENOSPC
        36 => 3,                     // ENAMETOOLONG
        30 | 17 | 39 | 13 => 5,      // EROFS, EEXIST, ENOTEMPTY, EACCES
        16 | 20 | 21 => 5,           // EBUSY, ENOTDIR, EISDIR
        _ => n,
    }
}

/// The message of the EInOutError of a run-time error (sysutils
/// RunErrorToExcept)
pub fn io_message(code: i32) -> String {
    match code {
        2 => "File not found".into(),
        3 => "Invalid filename".into(),
        4 => "Too many open files".into(),
        5 => "Access denied".into(),
        6 => "Invalid file handle".into(),
        15 => "Invalid drive specified".into(),
        100 => "Read past end of file".into(),
        101 => "Disk Full".into(),
        102 => "File not assigned".into(),
        103 => "File not open".into(),
        104 => "File not open for input".into(),
        105 => "File not open for output".into(),
        106 => "Invalid input".into(),
        _ => format!("Unknown Run-Time error : {code:03}"),
    }
}

/// An unhandled exception: FPC's report on stderr ("An unhandled exception
/// occurred at $..." with `frames` lines of the backtrace; the addresses
/// are zeros here), then Halt(217) with the exit procedures (edtfile's
/// _Halt_ reports "Segmentation fault")
pub fn crash(class: &str, msg: &str, frames: usize) -> ! {
    let z = "$0000000000000000";
    let mut s = format!("An unhandled exception occurred at {z}:\n{class}: {msg}\n");
    for _ in 0..frames {
        s.push_str(&format!("  {z}\n"));
    }
    s.push('\n');
    let _ = std::io::stderr().write_all(s.as_bytes());
    monitor::halt(None, 217)
}

/// The run-time error `code` of an I/O operation ({$I+})
pub fn io_crash(code: i32, frames: usize) -> ! {
    crash("EInOutError", &io_message(code), frames)
}

/// FPC's report of the unhandled EInOutError of a write to a file that is
/// not open (the exit chain of a RunError(217) that then fails): the
/// addresses are the same placeholder (the harness masks them), `frames`
/// the backtrace lines
pub fn file_not_open_report(frames: usize) {
    use std::io::Write;
    let z = "$0000000000000000";
    let mut s = format!("An unhandled exception occurred at {z}:\nEInOutError: File not open\n");
    for _ in 0..frames {
        s.push_str(&format!("  {z}\n"));
    }
    s.push('\n');
    let _ = std::io::stderr().write_all(s.as_bytes());
}

/// An access violation (a char of an empty AnsiString: a nil pointer)
pub fn access_violation(frames: usize) -> ! {
    crash("EAccessViolation", "Access violation", frames)
}

/// Val(s, n, code) into a ValSInt (Int64) as fpc_Val_SInt_ShortStr with
/// DestSize 8: (n, code), n = 0 when code <> 0
pub fn val(s: &[u8]) -> (i64, usize) {
    // InitVal (1-based code)
    let len = s.len();
    let at = |i: usize| -> u8 { if i >= 1 && i <= len { s[i - 1] } else { 0 } };
    let mut code = 1usize;
    let mut negative = false;
    let mut base: u64 = 10;
    if len == 0 {
        return (0, 1);
    }
    while code <= len && (at(code) == b' ' || at(code) == 9) {
        code += 1;
    }
    match at(code) {
        b'-' => {
            negative = true;
            code += 1
        }
        b'+' => code += 1,
        _ => {}
    }
    if code <= len {
        match at(code) {
            b'$' | b'X' | b'x' => {
                base = 16;
                code += 1
            }
            b'%' => {
                base = 2;
                code += 1
            }
            b'&' => {
                base = 8;
                code += 1
            }
            b'0' => {
                if code < len && (at(code + 1) == b'x' || at(code + 1) == b'X') {
                    code += 2;
                    base = 16;
                }
            }
            _ => {}
        }
    }
    while code < len && at(code) == b'0' {
        code += 1;
    }
    if code > len {
        return (0, code);
    }
    if at(code) == 0 {
        if code > 1 && at(code - 1) == b'0' {
            return (0, 0);
        }
        return (0, code);
    }
    let max_prev = u64::MAX / base;
    let max_new: u64 = if base == 10 { i64::MAX as u64 + negative as u64 } else { u64::MAX };
    let mut temp: u64 = 0;
    while code <= len {
        let c = at(code);
        let u: u64 = match c {
            b'0'..=b'9' => (c - b'0') as u64,
            b'A'..=b'F' => (c - b'A' + 10) as u64,
            b'a'..=b'f' => (c - b'a' + 10) as u64,
            0 => break,
            _ => 16,
        };
        let prev = temp;
        temp = temp.wrapping_mul(base);
        if u >= base || max_new.wrapping_sub(u) < temp || prev > max_prev {
            return (0, code);
        }
        temp += u;
        code += 1;
    }
    let mut r = temp as i64;
    if negative {
        r = r.wrapping_neg();
    }
    (r, 0)
}

/// Val(s, n, code) into an Integer: the Int64 value truncated to 32 bits
/// (no range check without {$R+})
pub fn val_int(s: &[u8]) -> (i32, usize) {
    let (n, c) = val(s);
    (n as i32, c)
}

/// Str of an integer
pub fn int_str(n: i32) -> Vec<u8> {
    n.to_string().into_bytes()
}

/// A text file opened by reset
pub struct TextIn {
    data: Vec<u8>,
    pos: usize,
    /// the InOutRes of a failed read (0: none)
    err: i32,
}

impl TextIn {
    /// reset: the InOutRes of a failed open as Err
    pub fn reset(name: &[u8]) -> Result<TextIn, i32> {
        let mut f = File::open(path(name)).map_err(|e| errno_code(&e))?;
        let mut data = Vec::new();
        let err = match f.read_to_end(&mut data) {
            Ok(_) => 0,
            Err(e) => {
                data.clear();
                errno_code(&e)
            }
        };
        Ok(TextIn { data, pos: 0, err })
    }

    /// The buffer has a char (else the fill fails: EOF, or the read error)
    fn fill(&mut self) -> bool {
        if self.pos < self.data.len() {
            return true;
        }
        if self.err != 0 {
            set_res(self.err);
        }
        false
    }

    /// CheckRead
    fn check_read(&mut self) -> bool {
        if res() != 0 {
            return false;
        }
        self.fill();
        res() == 0
    }

    fn cur(&self) -> u8 {
        self.data[self.pos]
    }

    fn at_end(&self) -> bool {
        self.pos >= self.data.len()
    }

    /// Eof
    pub fn eof(&mut self) -> bool {
        if res() != 0 {
            return true;
        }
        !self.fill()
    }

    /// SeekEof: skips LF, CR, TAB, ' ' and ^Z (on Unix CtrlZMarksEOF is
    /// false, but #26 has its own empty case arm, so it is skipped too)
    pub fn seekeof(&mut self) -> bool {
        if res() != 0 {
            return true;
        }
        loop {
            if !self.fill() {
                return true;
            }
            match self.cur() {
                10 | 13 | 9 | b' ' | 26 => self.pos += 1,
                _ => return false,
            }
        }
    }

    /// Eoln
    pub fn eoln(&mut self) -> bool {
        if res() != 0 {
            return true;
        }
        if !self.fill() {
            return true;
        }
        matches!(self.cur(), 10 | 13)
    }

    /// read(f, c) of a char: #26 at EOF, #0 when InOutRes is set
    pub fn read_char(&mut self) -> u8 {
        if !self.check_read() {
            return 0;
        }
        if self.at_end() {
            return 26;
        }
        let c = self.cur();
        self.pos += 1;
        c
    }

    /// read(f, n) of an Integer (fpc_Read_Text_SInt)
    pub fn read_int(&mut self) -> i32 {
        if !self.check_read() {
            return 0;
        }
        let mut hs: Vec<u8> = Vec::new();
        // IgnoreSpaces
        if !self.at_end() {
            while self.cur() <= b' ' {
                self.pos += 1;
                if self.at_end() {
                    break;
                }
            }
            if self.at_end() {
                return 0;
            }
            // ReadNumeric
            loop {
                if self.at_end() {
                    break;
                }
                hs.push(self.cur());
                self.pos += 1;
                if hs.len() == 255 || self.at_end() || self.cur() <= b' ' {
                    break;
                }
            }
        }
        if hs.is_empty() {
            return 0;
        }
        let (n, code) = val(&hs);
        if code != 0 {
            set_res(106);
        }
        n as i32
    }

    /// read(f, s) of an AnsiString: up to the line end (LF or CR) or EOF
    pub fn read_str(&mut self) -> Vec<u8> {
        if !self.check_read() {
            return Vec::new();
        }
        let start = self.pos;
        while !self.at_end() && !matches!(self.cur(), 10 | 13) {
            self.pos += 1;
        }
        self.data[start..self.pos].to_vec()
    }

    /// readln(f) after the reads: past the line end (LF, CR or CRLF)
    pub fn readln(&mut self) {
        if !self.check_read() {
            return;
        }
        if self.at_end() {
            return;
        }
        loop {
            let prev = self.cur();
            self.pos += 1;
            if prev == 10 || self.at_end() {
                return;
            }
            if prev == 13 {
                if self.cur() == 10 {
                    self.pos += 1;
                }
                return;
            }
        }
    }
}

/// A text file opened by rewrite or append, with a buffer of `bufsize`
/// bytes (SetTextBuf)
pub struct TextOut {
    f: File,
    bufsize: usize,
    buf: Vec<u8>,
}

impl TextOut {
    fn open(name: &[u8], bufsize: usize, append: bool) -> Result<TextOut, i32> {
        let mut o = OpenOptions::new();
        o.write(true);
        if append {
            o.append(true);
        } else {
            o.create(true).truncate(true);
        }
        let f = o.open(path(name)).map_err(|e| errno_code(&e))?;
        Ok(TextOut { f, bufsize, buf: Vec::new() })
    }

    /// rewrite
    pub fn rewrite(name: &[u8], bufsize: usize) -> Result<TextOut, i32> {
        Self::open(name, bufsize, false)
    }

    /// append
    pub fn append(name: &[u8], bufsize: usize) -> Result<TextOut, i32> {
        Self::open(name, bufsize, true)
    }

    /// write(f, s) (fpc_WriteBuffer: the full buffer goes out when more
    /// data comes)
    pub fn write(&mut self, b: &[u8]) {
        self.buf.extend_from_slice(b);
        if self.buf.len() > self.bufsize {
            let n = (self.buf.len() - 1) / self.bufsize * self.bufsize;
            let _ = self.f.write_all(&self.buf[..n]);
            self.buf.drain(..n);
        }
    }

    /// writeln(f, s)
    pub fn writeln(&mut self, b: &[u8]) {
        self.write(b);
        self.write(b"\n");
    }

    /// write(f, ' ': n) for n >= 1 (fpc_WriteBlanks and the char)
    pub fn blanks(&mut self, n: usize) {
        let chunk = vec![b' '; 65536];
        let mut left = n;
        while left > 0 {
            let k = left.min(chunk.len());
            self.write(&chunk[..k]);
            left -= k;
        }
    }

    /// close
    pub fn close(mut self) {
        let _ = self.f.write_all(&self.buf);
    }
}

/// erase ({$I+}: a failure is the run-time error)
pub fn erase(name: &[u8], frames: usize) {
    if let Err(e) = std::fs::remove_file(path(name)) {
        io_crash(errno_code(&e), frames)
    }
}

/// rename ({$I+})
pub fn rename(from: &[u8], to: &[u8], frames: usize) {
    if let Err(e) = std::fs::rename(path(from), path(to)) {
        io_crash(errno_code(&e), frames)
    }
}

/// Copy(s, index, count) of FPC
pub fn copy(s: &[u8], index: i64, count: i64) -> Vec<u8> {
    let mut index = index - 1;
    if index < 0 {
        index = 0;
    }
    let len = s.len() as i64;
    let mut size = count;
    if size > len || index + size > len {
        size = len - index;
    }
    if size > 0 {
        s[index as usize..(index + size) as usize].to_vec()
    } else {
        Vec::new()
    }
}

/// Pos(sub, s): 1-based, 0 when absent
pub fn pos(sub: &[u8], s: &[u8]) -> usize {
    if sub.is_empty() || sub.len() > s.len() {
        return 0;
    }
    s.windows(sub.len()).position(|w| w == sub).map_or(0, |i| i + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn val_cases() {
        assert_eq!(val(b"12"), (12, 0));
        assert_eq!(val(b"-12"), (-12, 0));
        assert_eq!(val(b"+7"), (7, 0));
        assert_eq!(val(b"$ff"), (255, 0));
        assert_eq!(val(b"0x10"), (16, 0));
        assert_eq!(val(b"%101"), (5, 0));
        assert_eq!(val(b"&17"), (15, 0));
        assert_eq!(val(b"000"), (0, 0));
        assert_eq!(val(b"-"), (0, 2));
        assert_eq!(val(b""), (0, 1));
        assert_eq!(val(b"1a"), (0, 2));
        assert_eq!(val(b"1.5"), (0, 2));
        assert_eq!(val(b"9223372036854775807"), (i64::MAX, 0));
        assert_eq!(val(b"9223372036854775808").1, 19);
        assert_eq!(val(b"-9223372036854775808"), (i64::MIN, 0));
        assert_eq!(val(b"$FFFFFFFFFFFFFFFF"), (-1, 0));
        assert_eq!(val_int(b"4294967297"), (1, 0));
        assert_eq!(val_int(b"2147483648"), (i32::MIN, 0));
    }

    fn tin(b: &[u8]) -> TextIn {
        TextIn { data: b.to_vec(), pos: 0, err: 0 }
    }

    #[test]
    fn lines() {
        let mut f = tin(b"ab\r\ncd\ref\n\ngh");
        let mut got = Vec::new();
        while !f.eof() {
            got.push(f.read_str());
            f.readln();
        }
        assert_eq!(got, vec![b"ab".to_vec(), b"cd".to_vec(), b"ef".to_vec(), vec![], b"gh".to_vec()]);
        let mut f = tin(b"x\x1ay\n");
        assert_eq!(f.read_str(), b"x\x1ay".to_vec());
    }

    #[test]
    fn ints() {
        let mut f = tin(b" 1 2\n3\n\x1a 4\x00x");
        assert_eq!((f.read_int(), f.read_int(), f.read_int(), f.read_int()), (1, 2, 3, 4));
        assert_eq!(ioresult(), 0);
        assert_eq!(f.read_int(), 0);
        assert_eq!(ioresult(), 106);
        let mut f = tin(b"  \n");
        assert_eq!(f.read_int(), 0);
        assert_eq!(ioresult(), 0);
        let mut f = tin(b"5,6");
        f.read_int();
        assert_eq!(ioresult(), 106);
        let mut f = tin(b"\x1a\n");
        assert!(f.seekeof());
        let mut f = tin(b"\x1a\n1");
        assert!(!f.seekeof());
    }

    #[test]
    fn copy_pos() {
        assert_eq!(copy(b"abcdef", 2, 3), b"bcd".to_vec());
        assert_eq!(copy(b"abcdef", 0, 2), b"ab".to_vec());
        assert_eq!(copy(b"abcdef", 5, 100), b"ef".to_vec());
        assert_eq!(copy(b"abc", 5, 1), Vec::<u8>::new());
        assert_eq!(copy(b"abc", 2, -1), Vec::<u8>::new());
        assert_eq!(pos(b"::>", b"::> x"), 1);
        assert_eq!(pos(b"::", b"a :: b"), 3);
        assert_eq!(pos(b"::", b"a"), 0);
    }
}

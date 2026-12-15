// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! libtools/edt_han.pas: EditFile, the editor of edtfile. It copies the
//! source to the target and applies the instructions of the .edt file
//! (SourceFileName with the extension .edt):
//!   g L C   copy up to line L, column C        G n   copy n lines
//!   s L C   skip up to line L, column C        D n   skip n lines
//!   i text  insert text                        l text  insert text, end the line
//!   L n     end the line (and n-1 empty lines on stdout, a Pascal bug)
//!   d L1 C1 L2 C2 \[name]  delete up to L2 C2 inclusive (into buffer name)
//!   b L1 C1 L2 C2 name    copy into buffer name    x name  insert buffer
//! A bad instruction is DrawMessage('Bug Instruction: N') and Halt(1),
//! with the target left as its buffer leaves it (the .ptr file empty).
//! With gForceShortLines (default) a line that would reach MaxLineLength
//! (80) is ended before the text is added. The rest of edt_han
//! (ErrorsCollection, EDTCollection) is used only by tools that are not
//! ported (see docs/PORTING_HISTORY.md).

use crate::fpc::{self, ioresult, TextIn, TextOut};
use crate::names::change_file_ext;
use mizar_kernel::runtime::console::{draw_message, out_bytes};
use mizar_kernel::runtime::monitor::halt;
use mizar_parser::Position;
use std::collections::BTreeMap;

/// scanner.MaxLineLength
pub const MAX_LINE_LENGTH: usize = 80;

/// The buffer of TargetFile (array[0..$3000] of char)
const TARGET_BUF: usize = 0x3001;
/// TextRecBufSize: the buffer of PosTranspFile
const DEFAULT_BUF: usize = 256;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pos {
    line: i32,
    col: i32,
}

/// TrimStringRight: trailing spaces only
pub fn trim_string_right(s: &[u8]) -> &[u8] {
    let mut n = s.len();
    while n > 0 && s[n - 1] == b' ' {
        n -= 1;
    }
    &s[..n]
}

/// EdtPrintPos: Write(fEdt, fPos.Line, ' ', fPos.Col, ' ')
pub fn edt_print_pos(f: &mut TextOut, p: Position) {
    f.write(p.line.to_string().as_bytes());
    f.write(b" ");
    f.write(p.col.to_string().as_bytes());
    f.write(b" ");
}

/// EdtDeleteText: 'd' start end
pub fn edt_delete_text(f: &mut TextOut, start: Position, end: Position) {
    f.write(b"d");
    edt_print_pos(f, start);
    edt_print_pos(f, end);
    f.writeln(b"");
}

/// EdtGotoPos: 'g' pos
pub fn edt_goto_pos(f: &mut TextOut, p: Position) {
    f.write(b"g");
    edt_print_pos(f, p);
    f.writeln(b"");
}

struct Editor {
    force_short_lines: bool,
    /// the frames of a run-time error in EditFile's own procedures
    frames: usize,
    source: TextIn,
    target: Option<TextOut>,
    cur: Pos,
    source_line: Vec<u8>,
    target_line: Vec<u8>,
    instr_nr: i32,
    inserted: Vec<u8>,
    /// BufferCollection: sorted by name (CompareStr); a second buffer of
    /// the same name is not inserted, the first one stays
    buffers: BTreeMap<Vec<u8>, Vec<Vec<u8>>>,
}

impl Editor {
    fn bug(&self) -> ! {
        draw_message(&format!("Bug Instruction: {}", self.instr_nr), "");
        halt(None, 1)
    }

    fn target(&mut self) -> &mut TextOut {
        self.target.as_mut().expect("TargetFile is open")
    }

    fn get_line(&mut self) {
        self.cur.line = self.cur.line.wrapping_add(1);
        self.cur.col = 1;
        let eof = self.source.eof();
        fpc::iocheck(self.frames + 1);
        if eof {
            self.bug();
        }
        self.source_line = self.source.read_str();
        fpc::iocheck(self.frames + 1);
        self.source.readln();
        fpc::iocheck(self.frames + 1);
    }

    fn print_line(&mut self) {
        let l = trim_string_right(&self.target_line).to_vec();
        self.target().writeln(&l);
        self.target_line.clear();
    }

    fn complete_line(&mut self) {
        if (self.cur.col as i64) <= self.source_line.len() as i64 {
            let l = fpc::copy(
                &self.source_line,
                self.cur.col as i64,
                self.source_line.len() as i64,
            );
            if self.force_short_lines
                && self.target_line.len() + trim_string_right(&l).len() >= MAX_LINE_LENGTH
            {
                self.print_line();
            }
            self.target_line.extend_from_slice(&l);
        }
        self.print_line();
    }

    fn width(&self, to: Pos) -> i64 {
        to.col.wrapping_sub(self.cur.col) as i64
    }

    fn process_lines_to(&mut self, to: Pos) {
        if self.cur.line < to.line {
            self.complete_line();
            self.get_line();
            while self.cur.line < to.line {
                self.target_line = self.source_line.clone();
                self.print_line();
                self.get_line();
            }
        }
        if to.col < self.cur.col {
            self.bug();
        }
        if (self.cur.col as i64) <= self.source_line.len() as i64 {
            let l = fpc::copy(&self.source_line, self.cur.col as i64, self.width(to));
            if self.force_short_lines && self.target_line.len() + l.len() >= MAX_LINE_LENGTH {
                self.print_line();
            }
            self.target_line.extend_from_slice(&l);
        }
        self.cur.col = to.col;
    }

    fn skip_lines_to(&mut self, to: Pos) {
        while self.cur.line < to.line {
            self.get_line();
        }
        if to.col < self.cur.col {
            self.bug();
        }
        self.cur.col = to.col;
    }

    fn take_buffer_to(&mut self, name: Vec<u8>, to: Pos, cut: bool) {
        let mut lines: Vec<Vec<u8>> = Vec::new();
        if self.cur.line < to.line {
            lines.push(fpc::copy(
                &self.source_line,
                self.cur.col as i64,
                self.source_line.len() as i64,
            ));
            if !cut {
                self.complete_line();
            }
            self.get_line();
            while self.cur.line < to.line {
                lines.push(self.source_line.clone());
                if !cut {
                    self.target_line = self.source_line.clone();
                    self.print_line();
                }
                self.get_line();
            }
        }
        if to.col < self.cur.col {
            self.bug();
        }
        if (self.cur.col as i64) <= self.source_line.len() as i64 + 1 {
            let l = fpc::copy(&self.source_line, self.cur.col as i64, self.width(to));
            lines.push(l.clone());
            if !cut {
                if self.force_short_lines && self.target_line.len() + l.len() >= MAX_LINE_LENGTH {
                    self.print_line();
                }
                self.target_line.extend_from_slice(&l);
            }
        }
        self.cur.col = to.col;
        self.buffers.entry(name).or_insert(lines);
    }

    fn add_string(&mut self) {
        if self.force_short_lines && self.target_line.len() + self.inserted.len() >= MAX_LINE_LENGTH
        {
            self.print_line();
        }
        let s = self.inserted.clone();
        self.target_line.extend_from_slice(&s);
    }

    fn insert_buffer(&mut self, name: &[u8]) {
        let Some(lines) = self.buffers.get(name).cloned() else {
            return;
        };
        if let Some(first) = lines.first() {
            self.inserted = first.clone();
            self.add_string();
        }
        for l in lines.iter().skip(1) {
            self.print_line();
            self.inserted = l.clone();
            self.add_string();
        }
    }
}

/// EditFile(SourceFileName, TargetFileName, Copying) with
/// gForceShortLines; `frames` is the depth of EditFile's own frame for the
/// run-time errors (2 in edtfile)
pub fn edit_file(
    source_name: &[u8],
    target_name: &[u8],
    copying: bool,
    force_short_lines: bool,
    frames: usize,
) {
    let instr_name = change_file_ext(source_name, b".edt");
    let mut instr = TextIn::reset(&instr_name).unwrap_or_else(|c| fpc::io_crash(c, frames));
    if !copying {
        let e = instr.seekeof();
        fpc::iocheck(frames);
        if e {
            return;
        }
    }
    let source = TextIn::reset(source_name).unwrap_or_else(|c| fpc::io_crash(c, frames));
    let mut ed = Editor {
        force_short_lines,
        frames,
        source,
        target: None,
        cur: Pos { line: 0, col: 0 },
        source_line: Vec::new(),
        target_line: Vec::new(),
        instr_nr: 0,
        inserted: Vec::new(),
        buffers: BTreeMap::new(),
    };
    ed.get_line();
    ed.target = Some(
        TextOut::rewrite(target_name, TARGET_BUF).unwrap_or_else(|c| fpc::io_crash(c, frames)),
    );
    let ptr_name = change_file_ext(target_name, b".ptr");
    let ptr = TextOut::rewrite(&ptr_name, DEFAULT_BUF).unwrap_or_else(|c| fpc::io_crash(c, frames));
    ed.target_line.clear();
    loop {
        let e = instr.seekeof();
        fpc::iocheck(frames);
        if e {
            break;
        }
        let kind = instr.read_char();
        if ioresult() != 0 {
            ed.bug();
        }
        ed.instr_nr = ed.instr_nr.wrapping_add(1);
        // readln of an integer pair / one integer, {$I-}
        let read_pos = |f: &mut TextIn| {
            let line = f.read_int();
            let col = f.read_int();
            Pos { line, col }
        };
        match kind {
            b'g' => {
                let p = read_pos(&mut instr);
                instr.readln();
                if ioresult() != 0 || p.line < ed.cur.line {
                    ed.bug();
                }
                ed.process_lines_to(p);
            }
            b'G' | b'D' => {
                let count = instr.read_int();
                instr.readln();
                if ioresult() != 0 || count <= 0 {
                    ed.bug();
                }
                let p = Pos {
                    line: ed.cur.line.wrapping_add(count),
                    col: 1,
                };
                if kind == b'G' {
                    ed.process_lines_to(p);
                } else {
                    ed.skip_lines_to(p);
                }
            }
            b'i' | b'l' => {
                ed.inserted = instr.read_str();
                instr.readln();
                if ioresult() != 0 {
                    ed.bug();
                }
                ed.add_string();
                if kind == b'l' {
                    ed.print_line();
                }
            }
            b'L' => {
                let count = instr.read_int();
                instr.readln();
                if ioresult() != 0 || count <= 0 {
                    ed.bug();
                }
                ed.print_line();
                for _ in 1..count {
                    // writeln(TargetLine): to the console, TargetLine is ''
                    let mut s = ed.target_line.clone();
                    s.push(b'\n');
                    out_bytes(&s);
                }
            }
            b's' => {
                let p = read_pos(&mut instr);
                instr.readln();
                if ioresult() != 0 || p.line < ed.cur.line {
                    ed.bug();
                }
                ed.skip_lines_to(p);
            }
            b'd' | b'b' => {
                let first = read_pos(&mut instr);
                instr.read_char();
                let mut last = read_pos(&mut instr);
                if kind == b'b' {
                    instr.read_char();
                }
                let mut name = instr.read_str();
                instr.readln();
                last.col = last.col.wrapping_add(1);
                if ioresult() != 0 || first.line < ed.cur.line {
                    ed.bug();
                }
                ed.process_lines_to(first);
                if last.line < ed.cur.line {
                    ed.bug();
                }
                if kind == b'd' {
                    let k = name.iter().take_while(|&&c| c == b' ').count();
                    name.drain(..k);
                    if !name.is_empty() {
                        ed.take_buffer_to(name, last, true);
                    } else {
                        ed.skip_lines_to(last);
                    }
                } else {
                    ed.take_buffer_to(name, last, false);
                }
            }
            b'x' => {
                let name = instr.read_str();
                instr.readln();
                if ioresult() != 0 {
                    ed.bug();
                }
                ed.insert_buffer(&name);
            }
            _ => {
                instr.readln();
                fpc::iocheck(frames);
                ed.bug();
            }
        }
    }
    if ed.cur.line > 0 {
        ed.complete_line();
    }
    loop {
        let e = ed.source.eof();
        fpc::iocheck(frames);
        if e {
            break;
        }
        ed.get_line();
        let l = ed.source_line.clone();
        ed.target().writeln(&l);
    }
    if let Some(t) = ed.target.take() {
        t.close();
    }
    ptr.close();
}

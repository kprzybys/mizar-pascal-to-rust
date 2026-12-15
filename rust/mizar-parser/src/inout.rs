// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The output side of kernel/inout.pas that the transfer stage uses:
//! MizOutStream (the global OutFile), with the operations it calls.
//! OpenFile creates the file; the bytes are kept in memory and written by
//! Done (Pascal writes them in blocks as the buffer fills).

use mizar_scanner::Position;
use std::fs::File;
use std::io::{self, Write};

/// Capital: 1 for 'A'..'Z'; OutWord writes the number only after them.
fn capital(c: u8) -> bool {
    c.is_ascii_uppercase()
}

/// MizOutStream
#[derive(Debug, Default)]
pub struct MizOutStream {
    /// nFile (None before OpenFile and after Done)
    file: Option<File>,
    /// The bytes written since OpenFile.
    pub buf: Vec<u8>,
}

impl MizOutStream {
    /// OpenFile: creates (rewrites) the file.
    pub fn open_file(&mut self, file_name: &str) -> io::Result<()> {
        self.file = Some(File::create(file_name)?);
        self.buf.clear();
        Ok(())
    }

    /// Done: writes the bytes and closes the file.
    pub fn done(&mut self) -> io::Result<()> {
        if let Some(mut f) = self.file.take() {
            f.write_all(&self.buf)?;
        }
        self.buf.clear();
        Ok(())
    }

    /// OutChar
    pub fn out_char(&mut self, c: u8) {
        self.buf.push(c);
    }

    /// OutNewLine
    pub fn out_new_line(&mut self) {
        self.out_char(b'\n');
    }

    /// OutBool: '+' or '-'
    pub fn out_bool(&mut self, b: bool) {
        self.out_char(if b { b'+' } else { b'-' });
    }

    /// OutInt: the number and a space
    pub fn out_int(&mut self, i: i32) {
        self.out_string(i.to_string().as_bytes());
        self.out_char(b' ');
    }

    /// OutWord: the character, and the number if it is a capital letter
    pub fn out_word(&mut self, c: u8, i: i32) {
        self.out_char(c);
        if capital(c) {
            self.out_int(i);
        }
    }

    /// OutPos: line and column
    pub fn out_pos(&mut self, pos: Position) {
        self.out_int(pos.line);
        self.out_int(pos.col);
    }

    /// OutCharAndPos
    pub fn out_char_and_pos(&mut self, c: u8, pos: Position) {
        self.out_char(c);
        self.out_pos(pos);
    }

    /// OutWordAndPos
    pub fn out_word_and_pos(&mut self, c: u8, i: i32, pos: Position) {
        self.out_word(c, i);
        self.out_pos(pos);
    }

    /// OutString
    pub fn out_string(&mut self, s: &[u8]) {
        self.buf.extend_from_slice(s);
    }
}

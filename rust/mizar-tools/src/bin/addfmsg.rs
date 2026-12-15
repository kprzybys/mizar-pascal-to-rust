// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust addfmsg (addtools/addfmsg.dpr): appends to the article the
//! explanations (from msgfile.msg) of the error codes of name.err.
//!   addfmsg ArticleName ErrorsExplanationFileName

use mizar_kernel::runtime::console::{draw_mizar_screen, finish_drawing, out, out_bytes, NOISE};
use mizar_kernel::runtime::monitor::halt;
use mizar_tools::fpc::{self, TextIn, TextOut};
use mizar_tools::names::{args, cat, get_miz_file_name};

const MAX_ERR_NBR: usize = 3000;
const MAX_ERROR: i32 = 9999;
/// SourceBuff: array[0..$4000] of char
const SOURCE_BUF: usize = 0x4001;

struct Msgs {
    f: TextIn,
    buffer: Vec<u8>,
    end_of_message: bool,
    err_code: i32,
}

impl Msgs {
    /// ReadMsg
    fn read_msg(&mut self) {
        let e = self.f.eof();
        fpc::iocheck(2);
        if e {
            self.buffer.clear();
            self.end_of_message = true;
            return;
        }
        self.buffer = self.f.read_str();
        fpc::iocheck(2);
        self.f.readln();
        fpc::iocheck(2);
        self.end_of_message = !self.buffer.is_empty() && self.buffer[0] == b'#';
    }

    /// GetErrCode: the number after '#' and the spaces; when it is not a
    /// number above ErrCode, ErrCode + 1
    fn get_err_code(&mut self) {
        let b = &self.buffer;
        let len = b.len();
        let mut first_dig = len + 1;
        for i in 2..=len {
            if b[i - 1] != b' ' {
                first_dig = i;
                break;
            }
        }
        let mut count = len + 1;
        for i in first_dig..=len {
            if !b[i - 1].is_ascii_digit() {
                count = i;
                break;
            }
        }
        let s = fpc::copy(b, first_dig as i64, count as i64 - first_dig as i64);
        let (nbr, err) = fpc::val_int(&s[..s.len().min(255)]);
        if err == 0 && nbr > self.err_code {
            self.err_code = nbr;
        } else {
            self.err_code = self.err_code.wrapping_add(1);
        }
    }
}

fn line(prefix: &[u8], n: i32, rest: &[u8]) -> Vec<u8> {
    let mut l = prefix.to_vec();
    l.extend_from_slice(&fpc::int_str(n));
    l.extend_from_slice(rest);
    l
}

fn main() {
    let a = args();
    if a.len() != 2 {
        out(NOISE);
        draw_mizar_screen("Appending Errors Explanations");
        out("Syntax:  addfmsg ArticleName ErrorsExplanationFileName\n");
        finish_drawing();
        halt(None, 1);
    }
    let m = get_miz_file_name(b".miz", 2);
    let mut err_nbr = 0usize;
    let mut occurs = vec![false; MAX_ERROR as usize + 1];
    let err_name = cat(&m.miz_file_name, b".err");
    let mut errors = match TextIn::reset(&err_name) {
        Ok(f) => f,
        Err(_) => {
            out_bytes(&cat(b"\x07Can't open ", &cat(&err_name, b"\n")));
            halt(None, 1)
        }
    };
    loop {
        let e = errors.seekeof();
        fpc::iocheck(1);
        if e || err_nbr >= MAX_ERR_NBR {
            break;
        }
        err_nbr += 1;
        for _ in 0..2 {
            errors.read_int();
            fpc::iocheck(1);
        }
        let code = errors.read_int();
        fpc::iocheck(1);
        errors.readln();
        fpc::iocheck(1);
        if code > 0 && code <= MAX_ERROR {
            occurs[code as usize] = true;
        }
    }
    drop(errors);
    if err_nbr == 0 {
        halt(None, 0);
    }
    let src_name = cat(&m.miz_file_name, &m.article_ext);
    let mut source = match TextOut::append(&src_name, SOURCE_BUF) {
        Ok(f) => f,
        Err(_) => {
            out_bytes(&cat(b"\x07Can't open ", &cat(&src_name, b"\n")));
            halt(None, 1)
        }
    };
    let msg_name = cat(&a[1], b".msg");
    let f = match TextIn::reset(&msg_name) {
        Ok(f) => f,
        Err(_) => {
            out_bytes(&cat(b"\x07Can't open ", &cat(&msg_name, b"\n")));
            halt(None, 1)
        }
    };
    let mut ms = Msgs {
        f,
        buffer: Vec::new(),
        end_of_message: false,
        err_code: 0,
    };
    loop {
        ms.read_msg();
        if ms.end_of_message {
            break;
        }
    }
    ms.f.readln();
    fpc::iocheck(1);
    ms.read_msg();
    if !ms.end_of_message {
        ms.read_msg();
    }
    ms.err_code = 0;
    ms.get_err_code();
    ms.buffer = b" ".to_vec();
    source.writeln(b"::>");
    ms.read_msg();
    for i in 1..=MAX_ERROR {
        if !occurs[i as usize] {
            continue;
        }
        while ms.err_code < i {
            while !ms.end_of_message {
                ms.read_msg();
            }
            ms.get_err_code();
            ms.read_msg();
        }
        if i == ms.err_code {
            if ms.end_of_message {
                source.writeln(&line(b"::> ", ms.err_code, b":   ?"));
            } else {
                let mut l = line(b"::> ", ms.err_code, b": ");
                l.extend_from_slice(&ms.buffer);
                source.writeln(&l);
                ms.read_msg();
                while !ms.end_of_message {
                    source.writeln(&cat(b"::> ", &ms.buffer));
                    ms.read_msg();
                }
            }
            ms.get_err_code();
            ms.read_msg();
        } else {
            source.writeln(&line(b"::> ", i, b":   ???"));
        }
    }
    source.close();
    halt(None, 0)
}

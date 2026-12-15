// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust errflag (addtools/errflag.dpr): puts the errors of name.err as
//! "::>" flag lines under the lines of the article.
//!   errflag filename

use mizar_kernel::runtime::console::{draw_mizar_screen, finish_drawing, out, out_bytes, NOISE};
use mizar_kernel::runtime::monitor::halt;
use mizar_tools::fpc::{self, TextIn, TextOut};
use mizar_tools::names::{args, cat, get_file_ext_name};

const MAX_ERR_NBR: usize = 5000;
/// ListingBuff: array[0..$6000] of char
const LISTING_BUF: usize = 0x6001;

#[derive(Clone, Copy, Default)]
struct ErrDes {
    line: i32,
    col: i32,
    code: i32,
}

fn main() {
    if args().is_empty() {
        out(NOISE);
        draw_mizar_screen("Put Error Flags");
        out("Syntax:  errflag  filename\n");
        finish_drawing();
        halt(None, 1);
    }
    let (a_file_name, file_ext) = get_file_ext_name(1, b".miz");
    let src_name = cat(&a_file_name, &file_ext);
    let mut source = match TextIn::reset(&src_name) {
        Ok(f) => f,
        Err(_) => {
            out_bytes(&cat(b"\x07Can't open ", &cat(&src_name, b"\n")));
            halt(None, 2)
        }
    };
    let mut err_nbr = 0usize;
    let mut error_ovfl = false;
    let mut error = vec![ErrDes::default(); MAX_ERR_NBR + 2];
    let Ok(mut errors) = TextIn::reset(&cat(&a_file_name, b".err")) else {
        halt(None, 2)
    };
    loop {
        let e = errors.seekeof();
        fpc::iocheck(1);
        if e {
            break;
        }
        if err_nbr >= MAX_ERR_NBR {
            error_ovfl = true;
            break;
        }
        err_nbr += 1;
        let line = errors.read_int();
        fpc::iocheck(1);
        let col = errors.read_int();
        fpc::iocheck(1);
        let code = errors.read_int();
        fpc::iocheck(1);
        errors.readln();
        fpc::iocheck(1);
        error[err_nbr] = ErrDes { line, col, code };
    }
    for i in 2..=err_nbr {
        let current = error[i];
        let mut j = i - 1;
        loop {
            if current.line > error[j].line {
                break;
            }
            if current.line == error[j].line && current.col >= error[j].col {
                break;
            }
            error[j + 1] = error[j];
            j -= 1;
            if j == 0 {
                break;
            }
        }
        error[j + 1] = current;
    }
    if error_ovfl {
        error[MAX_ERR_NBR].code = 499;
    }
    error[err_nbr + 1].line = -1;
    let mut err_nr = 1usize;
    let tmp_name = cat(&a_file_name, b".$$$");
    let mut listing =
        TextOut::rewrite(&tmp_name, LISTING_BUF).unwrap_or_else(|c| fpc::io_crash(c, 1));
    let mut source_line: i32 = 0;
    let mut rm_flag_nbr = 0;
    loop {
        let e = source.eof();
        fpc::iocheck(1);
        if e {
            break;
        }
        source_line = source_line.wrapping_add(1);
        let buffer = source.read_str();
        fpc::iocheck(1);
        if fpc::pos(b"::>", &buffer) != 1 {
            listing.write(&buffer);
            loop {
                let e = source.eoln();
                fpc::iocheck(1);
                if e {
                    break;
                }
                let ch = source.read_char();
                fpc::iocheck(1);
                listing.write(&[ch]);
            }
            listing.writeln(b"");
            if source_line == error[err_nr].line {
                listing.write(b"::>");
                let mut target_col: i32 = 4;
                while source_line == error[err_nr].line {
                    let e = error[err_nr];
                    if e.col >= target_col {
                        if e.col > target_col {
                            // write(' ': w): w - 1 blanks and the char, one char when w <= 1
                            listing.blanks(e.col.wrapping_sub(target_col).max(1) as usize);
                        }
                        target_col = e.col;
                        listing.write(b"*");
                    } else {
                        listing.write(b",");
                    }
                    target_col = target_col.wrapping_add(if e.code < 10 {
                        2
                    } else if e.code < 100 {
                        3
                    } else {
                        4
                    });
                    listing.write(&fpc::int_str(e.code));
                    err_nr += 1;
                }
                listing.writeln(b"");
                while source_line == error[err_nr].line {
                    err_nr += 1;
                }
            }
        } else {
            rm_flag_nbr += 1;
        }
        source.readln();
        fpc::iocheck(1);
    }
    drop(source);
    listing.close();
    if err_nbr == 0 && rm_flag_nbr == 0 {
        fpc::erase(&tmp_name, 1);
    } else {
        fpc::erase(&src_name, 1);
        fpc::rename(&tmp_name, &src_name, 1);
    }
    halt(None, 0)
}

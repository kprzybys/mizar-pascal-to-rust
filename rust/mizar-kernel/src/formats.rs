// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/formats.pas: Out_Format, the format writer of the
//! kernel's MizXOutStream (the formats themselves are
//! mizar_parser::formats, the port of base/_formats.pas).

use crate::inout::MizXOutStream;
use crate::xmldict::*;
use mizar_parser::formats::Format;

/// Out_Format (aFormNr 0: no nr attribute). STrans is the identity:
/// DoStrans is false in the exporter (analyzer.pas sets it so in Analyze),
/// so the symbol number of 'L' and 'J', which goes through STrans('G',..),
/// is written as it is too.
pub fn out_format(o: &mut MizXOutStream, f: &Format, form_nr: i32) {
    o.el_start(EL_FORMAT);
    o.attr(AT_KIND, &[f.kind()]);
    if form_nr > 0 {
        o.int_attr(AT_NR, form_nr);
    }
    o.int_attr(AT_SYMBOL_NR, f.nr());
    match *f {
        Format::Prefix { right_args, .. } => o.int_attr(AT_ARG_NR, right_args as i32),
        Format::Infix {
            left_args,
            right_args,
            ..
        } => {
            o.int_attr(AT_ARG_NR, left_args as i32 + right_args as i32);
            o.int_attr(AT_LEFT_ARG_NR, left_args as i32);
        }
        Format::Bracket {
            right_symbol, args, ..
        } => {
            o.int_attr(AT_ARG_NR, args as i32);
            o.int_attr(AT_RIGHT_SYMBOL_NR, right_symbol);
        }
    }
    o.el_end0();
}

/// In_Format (at the Format element; the argument counts are bytes in
/// Pascal, larger values wrap)
pub fn in_format(s: &mut crate::inout::MizXInStream) -> Format {
    let (mut kind, mut nr) = (0u8, 0i32);
    s.get_lexem_attrs(AT_KIND, AT_SYMBOL_NR, &mut kind, &mut nr);
    let args = s.get_int_attr(AT_ARG_NR);
    let f = match kind {
        b'O' | b'R' => {
            let left = s.get_int_attr(AT_LEFT_ARG_NR);
            Format::Infix {
                kind,
                nr,
                left_args: left as u8,
                right_args: (args - left) as u8,
            }
        }
        b'J' | b'U' | b'V' | b'G' | b'L' | b'M' => Format::Prefix {
            kind,
            nr,
            right_args: args as u8,
        },
        b'K' => {
            let right_symbol = s.get_int_attr(AT_RIGHT_SYMBOL_NR);
            Format::Bracket {
                nr,
                right_symbol,
                args: args as u8,
                left_args: 0,
                right_args: 0,
            }
        }
        _ => panic!("RunTimeError 2019: In_Format of kind {kind}"),
    };
    s.accept_end_state();
    s.next_element_state();
    f
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! lisppars: the Emacs Lisp printer of formula skeletons
//! (usrtools/lisppars.dpr with lispscan.pas): every sentence is printed as a
//! Lisp list of its tokens to MizFileName.lsp, parentheses and quotations
//! following the SubexpObj virtuals the program overrides.

use mizar_kernel::runtime::console::{draw_errors_msg, finish_drawing, init_display_line};
use mizar_kernel::runtime::monitor;
use mizar_parser::hooks::Hooks;
use mizar_parser::inout::MizOutStream;
use mizar_parser::parser::Parser;
use mizar_parser::syntax::BlockKind;
use mizar_tools::fpc;
use mizar_tools::ptools;

struct Lisp {
    /// gBlockPtr: the kinds of the block stack (the main block first)
    blocks: Vec<BlockKind>,
    /// lispscan's PrintLevel: > 0 while a sentence is printed
    print_level: i32,
    /// lispscan's SkipFirst: skip the printing of the next token
    skip_first: bool,
    /// lispscan's gPrintedStr
    printed: Vec<u8>,
    /// how many quotations are open
    ignored: i32,
    /// parenthesis balance
    pbal: i32,
    /// balance of the current atomic formula
    atbal: i32,
    /// '"' position (1-based, as the Pascal string) of the current atomic
    /// formula
    atpos: i32,
    /// inout's OutFile
    out: MizOutStream,
    miz_file_name: String,
}

type P = Parser<Lisp>;

/// PrintRepr: protect ', \ , " and ?
fn print_repr(h: &mut Lisp, s: &[u8]) {
    for &c in s {
        if matches!(c, b'\'' | b'\\' | b'"' | b'?') {
            h.printed.push(b'\\');
        }
        h.printed.push(c);
    }
}

/// Paren
fn paren(h: &mut Lisp) {
    if h.print_level > 0 && h.ignored == 0 {
        h.printed.push(b'(');
    }
}

/// Unparen
fn unparen(h: &mut Lisp) {
    if h.print_level > 0 && h.ignored == 0 {
        h.printed.extend_from_slice(b") ");
    }
}

/// Quote
fn quote(h: &mut Lisp) {
    if h.print_level > 0 {
        if h.ignored == 0 {
            h.printed.push(b'"');
        }
        h.ignored += 1;
    }
}

/// Unquote
fn unquote(h: &mut Lisp) {
    if h.print_level > 0 {
        if h.ignored == 1 {
            h.printed.extend_from_slice(b"\" ");
        }
        h.ignored -= 1;
    }
}

/// QuoteAtom
fn quote_atom(h: &mut Lisp) {
    if h.print_level > 0 {
        if h.ignored == 0 {
            h.printed.push(b'"');
            h.atbal = h.pbal;
            h.atpos = h.printed.len() as i32;
        }
        h.ignored += 1;
    }
}

/// UnquoteAtom
fn unquote_atom(h: &mut Lisp) {
    if h.print_level > 0 {
        if h.ignored == 1 {
            h.printed.extend_from_slice(b"\" ");
            if h.atbal > h.pbal {
                assert!(h.printed[(h.atpos - 1) as usize] == b'"', "MizAssert 9000");
                h.printed[(h.atpos - 1) as usize] = b'(';
                let mut i = 1;
                while h.atbal > h.pbal {
                    assert!(h.atpos > i, "MizAssert 9000");
                    let c = h.printed[(h.atpos - i - 1) as usize];
                    assert!(c == b'(' || c == b' ', "MizAssert 9000");
                    if c == b'(' {
                        h.atbal -= 1;
                    }
                    i += 1;
                }
                h.printed[(h.atpos - i) as usize] = b'"';
            }
        }
        h.ignored -= 1;
    }
}

impl Hooks for Lisp {
    const ADDITION: bool = false;

    fn block_pop(p: &mut P) {
        p.hooks.blocks.pop();
    }

    fn create_block(p: &mut P, kind: BlockKind) {
        p.hooks.blocks.push(kind);
    }

    /// LispReadToken: print the token just read (PrevWord) as it goes
    fn read_token_proc(p: &mut P) {
        p.plain_read_token();
        if p.hooks.print_level <= 0 {
            return;
        }
        if p.hooks.skip_first {
            p.hooks.skip_first = false;
            return;
        }
        let spelling = p.scan.prev_word.spelling.clone();
        print_repr(&mut p.hooks, &spelling);
        let (pp, cp) = (p.scan.prev_pos, p.scan.cur_pos);
        if pp.line != cp.line {
            p.hooks.printed.push(b' ');
        } else {
            let n = cp.col - (pp.col + p.scan.cur_word.spelling.len() as i32);
            for _ in 1..=n {
                p.hooks.printed.push(b' ');
            }
        }
    }

    fn process_left_parenthesis(p: &mut P) {
        p.hooks.pbal += 1;
    }

    fn process_right_parenthesis(p: &mut P) {
        p.hooks.pbal -= 1;
    }

    fn start_atomic_formula(p: &mut P) {
        quote_atom(&mut p.hooks);
    }

    fn finish_predicative_formula(p: &mut P) {
        unquote_atom(&mut p.hooks);
    }

    fn finish_qualifying_formula(p: &mut P) {
        unquote_atom(&mut p.hooks);
    }

    fn finish_attributive_formula(p: &mut P) {
        unquote_atom(&mut p.hooks);
    }

    fn start_private_formula(p: &mut P) {
        quote(&mut p.hooks);
    }

    fn finish_private_formula(p: &mut P) {
        unquote(&mut p.hooks);
    }

    fn finish_quantified(p: &mut P) {
        unparen(&mut p.hooks);
    }

    fn start_qualified_segment(p: &mut P) {
        paren(&mut p.hooks);
        quote(&mut p.hooks);
    }

    fn finish_qualified_segment(p: &mut P) {
        unquote(&mut p.hooks);
        unparen(&mut p.hooks);
    }

    fn start_universal(p: &mut P) {
        let h = &mut p.hooks;
        if h.print_level > 0 && h.ignored == 0 {
            h.printed.extend_from_slice(b"for (Q ");
            h.skip_first = true;
        }
    }

    fn start_existential(p: &mut P) {
        let h = &mut p.hooks;
        if h.print_level > 0 && h.ignored == 0 {
            h.printed.extend_from_slice(b"ex (Q ");
            h.skip_first = true;
        }
    }

    fn start_sentence(p: &mut P) {
        let pos = p.scan.cur_pos;
        let h = &mut p.hooks;
        h.printed = format!("((pos {} {}) ", pos.line, pos.col).into_bytes();
        h.pbal = 0;
        h.atbal = 0;
        h.print_level = 1;
        h.ignored = 0;
    }

    fn finish_sentence(p: &mut P) {
        let h = &mut p.hooks;
        h.printed.extend_from_slice(b")\n");
        h.out.out_string(&h.printed);
        h.printed.clear();
        h.print_level = 0;
        h.ignored = 1;
    }
}

fn main() {
    let mizfiles = ptools::init(Some("Lisp Parser"));
    ptools::init_exit_proc();
    let (a, o) = ptools::names(mizfiles);
    ptools::exam(&ptools::miz(&a));
    ptools::open_errors(&a);
    let h = Lisp {
        blocks: vec![BlockKind::BlMain],
        print_level: 0,
        skip_first: false,
        printed: Vec::new(),
        ignored: 0,
        pbal: 0,
        atbal: 0,
        atpos: 0,
        out: MizOutStream::default(),
        miz_file_name: a.miz_file_name.clone(),
    };
    init_display_line(&format!("Parsing {}", a.miz_file_name));
    ptools::exam(&format!("{}.dct", a.env_file_name));
    ptools::set_progress();
    let p = ptools::parser(&a, &o, h, 3);
    let lsp_name = format!("{}.lsp", p.hooks.miz_file_name);
    if p.hooks.out.open_file(&lsp_name).is_err() {
        // rewrite of the unopened file raises EInOutError in the exit chain
        // of RunError(217), as in replthls (CurPos is the scanner's 1 0)
        fpc::file_not_open_report(5);
        monitor::run_error(217, 0, monitor::cur_pos(), Some(ptools::errors()));
    }
    p.parse();
    ptools::finish_scanning_checked(&a, &p.scan, 7);
    let _ = p.hooks.out.done();
    draw_errors_msg(p.err.error_nbr);
    finish_drawing();
    ptools::finish()
}

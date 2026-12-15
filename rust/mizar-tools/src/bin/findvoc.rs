// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust findvoc (usrtools/findvoc.dpr): searches the symbols of mml.vct
//! for a string and prints the vocabulary, kind, representation (and the
//! priority of a functor) of each match.
//!   findvoc \[-iswGKLMORUV] searchstring \[vocabularyfile]

use mizar_kernel::accom::dicthan::{Symbol, AVAILABLE_SYMBOLS, STANDARD_PRIORITY};
use mizar_kernel::runtime::console::{draw_mizar_screen, finish_drawing, out, out_bytes};
use mizar_kernel::runtime::librenv::{init_libr_env, mizfiles};
use mizar_kernel::runtime::monitor::{halt, init_ctrl, init_exit_proc};
use mizar_tools::fpc::{self, pos};
use mizar_tools::names::{args, get_file_name};
use mizar_tools::voc::{load_mml_vcb, object_of, upper_case, Vocab};

struct Params {
    upper: bool,
    whole: bool,
    spec: bool,
    /// gSymbolKind: a set of 'A'..'Z'
    kinds: [bool; 26],
    pattern: Vec<u8>,
    vct: Vec<u8>,
}

/// BadParameters: the usage, then Halt(2)
fn bad_parameters(a: &[Vec<u8>]) {
    if !a.is_empty() {
        return;
    }
    out(mizar_kernel::runtime::console::NOISE);
    draw_mizar_screen("Find Vocabulary");
    out("Syntax:  findvoc [-iswGKLMORUV] searchstring\n\n");
    out("Options are one or more option characters preceeded by \"-\"\n");
    out("   -i  Ignore case\n");
    out("   -w  Word search\n");
    out("   -s  Ignore special symbols\n");
    out("   -G  structure symbol\n");
    out("   -K  left bracket symbol\n");
    out("   -L  right bracket symbol\n");
    out("   -M  mode symbol\n");
    out("   -O  functor symbol\n");
    out("   -R  predicate symbol\n");
    out("   -U  selector symbol\n");
    out("   -V  attribute symbol\n");
    out("The following symbols are treated specially:\n");
    out("   \\b  |\n");
    out("   \\l  <\n");
    out("   \\g  >\n");
    out("   \\  quote next character:\n\n");
    halt(None, 2);
}

/// InitParams
fn init_params() -> Params {
    let a = args();
    bad_parameters(&a);
    let mut p = Params {
        upper: false,
        whole: false,
        spec: true,
        kinds: [false; 26],
        pattern: Vec::new(),
        vct: Vec::new(),
    };
    let mut l_pattern = a[0].clone();
    let mut l_nr = 2usize;
    if l_pattern.is_empty() {
        // lPattern[1] of an empty AnsiString
        fpc::access_violation(2);
    }
    if l_pattern[0] == b'-' {
        if pos(b"i", &l_pattern) != 0 {
            p.upper = true;
        }
        if pos(b"w", &l_pattern) != 0 {
            p.whole = true;
        }
        if pos(b"s", &l_pattern) != 0 {
            p.spec = false;
        }
        for c in b'A'..=b'Z' {
            if AVAILABLE_SYMBOLS.contains(&c) && pos(&[c], &l_pattern) != 0 {
                p.kinds[(c - b'A') as usize] = true;
            }
        }
        // ParamCount < 2: BadParameters, which returns (ParamCount > 0)
        bad_parameters(&a);
        // ParamStr(2): empty when there is no second parameter
        l_pattern = a.get(1).cloned().unwrap_or_default();
        l_nr = 3;
    }
    if !p.kinds.iter().any(|&k| k) {
        for c in AVAILABLE_SYMBOLS {
            p.kinds[(c - b'A') as usize] = true;
        }
    }
    if p.spec {
        // \b |, \l <, \g >, else the quoted character
        let mut g = Vec::new();
        let mut i = 0;
        while i < l_pattern.len() {
            if l_pattern[i] == b'\\' {
                i += 1;
                if i < l_pattern.len() {
                    g.push(match l_pattern[i] {
                        b'b' => b'|',
                        b'g' => b'>',
                        b'l' => b'<',
                        c => c,
                    });
                }
            } else {
                g.push(l_pattern[i]);
            }
            i += 1;
        }
        p.pattern = g;
    } else {
        p.pattern = l_pattern;
    }
    if p.upper {
        p.pattern = upper_case(&p.pattern);
    }
    p.vct = if a.len() >= l_nr {
        get_file_name(l_nr, b".vct")
    } else {
        let mut v = mizfiles().into_bytes();
        v.extend_from_slice(b"mml.vct");
        v
    };
    p
}

fn print_token(s: &Symbol, p: &Params, first: &mut bool, vocab_name: &[u8]) {
    if !(s.kind.is_ascii_uppercase() && p.kinds[(s.kind - b'A') as usize]) {
        return;
    }
    let mut repr = s.repr.clone();
    if p.upper {
        repr = upper_case(&repr);
    }
    if p.whole {
        if repr != p.pattern {
            return;
        }
    } else if pos(&p.pattern, &repr) == 0 {
        return;
    }
    if *first {
        *first = false;
        out_bytes(b"vocabulary: ");
        out_bytes(vocab_name);
        out_bytes(b"\n");
    }
    out_bytes(&[s.kind]);
    out_bytes(&s.repr);
    out_bytes(b" ");
    if s.kind == b'O' && s.prior != STANDARD_PRIORITY {
        out_bytes(b" ");
        out_bytes(s.prior.to_string().as_bytes());
    }
    out_bytes(b"\n");
}

/// PrintSymbolsInVoc
fn print_symbols_in_voc(vocs: &[Vocab], name: &[u8], p: &Params) {
    let f_name = upper_case(name);
    let mut first = true;
    if let Some(v) = object_of(vocs, &f_name, 6) {
        for s in &v.reprs {
            print_token(s, p, &mut first, &f_name);
        }
        if !first {
            out("\n");
        }
    }
}

fn main() {
    // the unit initializations: librenv (InitLibrEnv, CheckCompatibility),
    // then monitor (InitCtrl)
    init_libr_env();
    init_ctrl();
    let p = init_params();
    draw_mizar_screen("FindVoc");
    init_exit_proc();
    let vocs = load_mml_vcb(&p.vct);
    for v in &vocs {
        print_symbols_in_voc(&vocs, &v.name, &p);
    }
    finish_drawing();
    halt(None, 0)
}

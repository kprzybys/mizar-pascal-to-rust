// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust checkvoc (libtools/checkvoc.dpr): checks a private vocabulary
//! (dict/\<name>.voc) against the symbols of mml.vct and of mizar.dct, and
//! reports the symbols that are malformed.
//!   checkvoc vocabularyname \[vocabularyfile]

use std::collections::HashMap;

use mizar_kernel::accom::accdict::Tokens;
use mizar_kernel::accom::dicthan::Symbol;
use mizar_kernel::runtime::console::{
    draw_message_bytes, draw_mizar_screen, finish_drawing, out, out_bytes, NOISE,
};
use mizar_kernel::runtime::librenv::{init_libr_env, mizfiles};
use mizar_kernel::runtime::monitor::{halt, init_ctrl};
use mizar_tools::fpc;
use mizar_tools::names::{
    args, cat, change_file_ext, file_exam, get_file_name, get_miz_file_name, MizName,
};
use mizar_tools::voc::{available, file_exists, get_private_voc, load_mml_vcb, symbol_str, Vocab};

/// The private vocabulary with its first symbol per representation
struct PrivateVoc {
    reprs: Vec<Symbol>,
    index: HashMap<Vec<u8>, usize>,
}

impl PrivateVoc {
    fn new(reprs: Vec<Symbol>) -> PrivateVoc {
        let mut index = HashMap::new();
        for (i, s) in reprs.iter().enumerate() {
            index.entry(s.repr.clone()).or_insert(i);
        }
        PrivateVoc { reprs, index }
    }

    /// FindSymbol: the first symbol with this representation
    fn find(&self, repr: &[u8]) -> Option<&Symbol> {
        self.index.get(repr).map(|&i| &self.reprs[i])
    }
}

/// BadParameters: the usage, then Halt(2)
fn bad_parameters(a: &[Vec<u8>]) {
    if !a.is_empty() {
        return;
    }
    out(NOISE);
    out("Syntax:  checkvoc  vocabularyname\n");
    finish_drawing();
    halt(None, 2);
}

/// One "name: symbol" line of CheckSymbolsIn (the name padded to 9)
fn print_pair(name: &[u8], s: &Symbol) {
    out_bytes(name);
    out_bytes(b":");
    out_bytes(&vec![b' '; 9usize.saturating_sub(name.len())]);
    out_bytes(&symbol_str(s));
    out_bytes(b"\n");
}

/// CheckSymbolsIn: the symbols of `other` that the private vocabulary has
/// too; a blank line after the last one when it matched
fn check_symbols_in(name: &[u8], other: &[Symbol], pv: &PrivateVoc, article: &[u8]) {
    let mut print_msg = false;
    for s in other {
        print_msg = false;
        if let Some(l) = pv.find(&s.repr) {
            print_msg = true;
            out_bytes(b"Equal symbols:\n");
            print_pair(name, s);
            print_pair(article, l);
        }
    }
    if print_msg {
        out_bytes(b"\n");
    }
}

/// CheckWithMMLVocs
fn check_with_mml_vocs(vocs: &[Vocab], pv: &PrivateVoc, article: &[u8]) {
    for v in vocs {
        check_symbols_in(&v.name, &v.reprs, pv, article);
    }
}

/// ChkSymbol: the malformed symbols of the private vocabulary
fn chk_symbol(s: &Symbol) {
    let msg = |m: &[u8]| {
        out_bytes(m);
        out_bytes(&symbol_str(s));
        out_bytes(b"\n");
    };
    // Capital[Kind] = 0 for anything but 'A'..'Z'
    if !(s.kind.is_ascii_uppercase() && available(s.kind)) {
        msg(b"wrong symbol kind: ");
    }
    if fpc::pos(b"::", &s.repr) != 0 {
        msg(b"comment \"::\" in symbol: ");
    }
    if fpc::pos(b" ", &s.repr) != 0 {
        msg(b"space in symbol: ");
    }
    if s.repr.len() == 1 && s.repr[0].to_ascii_uppercase().is_ascii_uppercase() {
        msg(b"one letter symbol: ");
    }
    for &c in &s.repr {
        if c <= 31 || c >= 127 {
            msg(b"wrong character in symbol: ");
        }
    }
}

/// CheckSymbols: the equal symbols of mizar.dct, then the private ones
fn check_symbols(pv: &PrivateVoc, miz_files: &[u8], article: &[u8]) {
    let dct_name = cat(miz_files, b"mizar.dct");
    file_exam(&dct_name);
    let text = std::fs::read(fpc::path(&dct_name)).unwrap_or_default();
    let tokens = Tokens::load_dct(&text);
    let dict: Vec<Symbol> = tokens
        .items
        .iter()
        .map(|(_, _, spelling)| Symbol {
            kind: b'A',
            repr: spelling.clone(),
            infinitive: Vec::new(),
            prior: 0,
        })
        .collect();
    check_symbols_in(b"mizar", &dict, pv, article);
    for s in &pv.reprs {
        chk_symbol(s);
    }
}

/// ChangeFileExt(MizFileName,'.voc') in a message
fn cant_open(name: &[u8]) -> Vec<u8> {
    // DrawMessage('Can''t open '' '+name,'') has no closing quote
    let mut m = b"Can't open ' ".to_vec();
    m.extend_from_slice(name);
    m
}

fn main() {
    init_libr_env();
    init_ctrl();
    draw_mizar_screen("Checking Vocabulary");
    let a = args();
    bad_parameters(&a);
    let MizName {
        mut miz_file_name,
        article_name,
        ..
    } = get_miz_file_name(b".voc", 3);
    let miz_files = mizfiles().into_bytes();
    let g_vocs_file_name = if a.len() >= 2 {
        get_file_name(2, b".vct")
    } else {
        cat(&miz_files, b"mml.vct")
    };
    if !file_exists(&miz_file_name) {
        let with_ext = cat(&miz_file_name, b".voc");
        let in_dict = cat(b"dict/", &with_ext);
        let in_dict_noext = cat(b"dict/", &miz_file_name);
        if file_exists(&with_ext) {
            miz_file_name = with_ext;
        } else if file_exists(&in_dict) {
            miz_file_name = in_dict;
        } else if file_exists(&in_dict_noext) {
            miz_file_name = in_dict_noext;
        }
    }
    let Some(reprs) = get_private_voc(&miz_file_name) else {
        draw_message_bytes(&cant_open(&change_file_ext(&miz_file_name, b".voc")), b"");
        return;
    };
    let pv = PrivateVoc::new(reprs);
    let vocs = load_mml_vcb(&g_vocs_file_name);
    check_with_mml_vocs(&vocs, &pv, &article_name);
    check_symbols(&pv, &miz_files, &article_name);
    finish_drawing();
}

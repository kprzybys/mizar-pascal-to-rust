// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust listvoc (usrtools/listvoc.dpr): lists the symbols of the
//! vocabularies named on the command line (or all of mml.vct with -a, or of
//! another vocabulary file with -f).
//!   listvoc vocabularynames ...
//!   listvoc -f\<vocabularyfile> [vocabularynames ...]
//!   listvoc -a

use mizar_kernel::runtime::console::{draw_mizar_screen, finish_drawing, out, out_bytes, NOISE};
use mizar_kernel::runtime::librenv::{init_libr_env, mizfiles};
use mizar_kernel::runtime::monitor::{halt, init_ctrl, init_exit_proc};
use mizar_tools::fpc::{self, TextIn};
use mizar_tools::names::{args, extract_file_ext, extract_file_name, file_exam};
use mizar_tools::voc::{
    add_name, load_mml_vcb, object_of, read_sorted_names, symbol_str, upper_case, Vocab,
};

/// InitAllVocs: the sorted list of the vocabulary names of the file
fn init_all_vocs(vocs: &[Vocab]) -> Vec<Vec<u8>> {
    let mut names = Vec::new();
    for v in vocs {
        add_name(&mut names, v.name.clone());
    }
    names
}

/// PrintSymbolsInVoc
fn print_symbols_in_voc(vocs: &[Vocab], name: &[u8]) {
    let f_name = upper_case(name);
    if let Some(v) = object_of(vocs, &f_name, 6) {
        for s in &v.reprs {
            out_bytes(&symbol_str(s));
            out_bytes(b"\n");
        }
    }
}

/// PrintVocs
fn print_vocs(vocs: &[Vocab], names: &[Vec<u8>]) {
    for n in names {
        if n.is_empty() {
            // writeln('Vocabulary: ', P^) with the nil PString of NewStr('')
            fpc::access_violation(6);
        }
        out_bytes(b"Vocabulary: ");
        out_bytes(n);
        out_bytes(b"\n\n");
        print_symbols_in_voc(vocs, n);
        out_bytes(b"\n");
    }
}

/// CheckParameters: the usage, then Halt(2)
fn check_parameters(a: &[Vec<u8>]) {
    if !a.is_empty() {
        return;
    }
    out(NOISE);
    draw_mizar_screen("List Vocabulary");
    out("Syntax:  listvoc  vocabularynames ...\n");
    finish_drawing();
    halt(None, 2);
}

/// GetSortedNames(f_param): the parameters from f_param on (trimmed lines
/// of a '@file'), in the sorted list
fn get_sorted_names(a: &[Vec<u8>], f_param: usize, names: &mut Vec<Vec<u8>>) {
    if a.len() < f_param {
        return;
    }
    let file_name = &a[f_param - 1];
    if file_name.is_empty() {
        // FileName[1] of an empty AnsiString
        fpc::access_violation(3);
    }
    if file_name[0] == b'@' {
        let path = &file_name[1..];
        file_exam(path);
        let mut f = match TextIn::reset(path) {
            Ok(f) => f,
            Err(code) => mizar_tools::names::draw_io_result(path, code),
        };
        read_sorted_names(&mut f, names);
        return;
    }
    // the names are shortstrings
    for p in &a[f_param - 1..] {
        add_name(names, p[..p.len().min(255)].to_vec());
    }
}

/// InitParams: (PrintAllVocs, the vocabulary file, the name list)
fn init_params(a: &[Vec<u8>]) -> (bool, Vec<u8>, Vec<Vec<u8>>) {
    check_parameters(a);
    let mut print_all = false;
    let mut names = Vec::new();
    let mut miz_file_name = {
        let mut m = mizfiles().into_bytes();
        m.extend_from_slice(b"mml.vct");
        m
    };
    let p = &a[0];
    if p.starts_with(b"-f") {
        let p: Vec<u8> = upper_case(&p[2..]);
        let d = file_dir(&p);
        let file_name = extract_file_name(&p);
        let pos = file_name.iter().position(|&c| c == b'.');
        let n = match pos {
            Some(i) => file_name[..i].to_vec(),
            None => file_name,
        };
        let mut e = extract_file_ext(&p);
        if e.is_empty() {
            e = b".vct".to_vec();
        }
        miz_file_name = d;
        miz_file_name.extend_from_slice(&n);
        miz_file_name.extend_from_slice(&e);
        if a.len() > 1 {
            get_sorted_names(a, 2, &mut names);
        } else {
            print_all = true;
        }
        return (print_all, miz_file_name, names);
    } else if p.starts_with(b"-a") {
        return (true, miz_file_name, names);
    }
    get_sorted_names(a, 1, &mut names);
    (print_all, miz_file_name, names)
}

/// ExtractFilePath: the directory with its separator ('' when none)
fn file_dir(name: &[u8]) -> Vec<u8> {
    match name.iter().rposition(|&c| c == b'/' || c == b'\\') {
        Some(i) => name[..=i].to_vec(),
        None => Vec::new(),
    }
}

fn main() {
    init_libr_env();
    init_ctrl();
    draw_mizar_screen("List of Vocabularies");
    let a = args();
    let (print_all, miz_file_name, mut names) = init_params(&a);
    file_exam(&miz_file_name);
    init_exit_proc();
    let vocs = load_mml_vcb(&miz_file_name);
    if print_all {
        names = init_all_vocs(&vocs);
    }
    print_vocs(&vocs, &names);
    finish_drawing();
    halt(None, 0)
}

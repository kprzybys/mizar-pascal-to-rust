// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The vocabulary tools' shared pieces: mml.vct (base/dicthan.pas:
//! LoadMmlVcb, TVocabulary.LoadVoc, TSymbol.Load, GetPrivateVoc), the sorted
//! string list of mobjects they keep names in, and the FPC text-file
//! semantics of `fpc` for its quirks (a bad count number, a blank
//! vocabulary name, a directory as the vocabulary file).
//!
//! The Pascal behaviour is reproduced, crashes included: see PORTING_NOTES
//! and PASCAL_QUIRKS.

use crate::fpc::{self, TextIn};
use crate::names;
use mizar_kernel::accom::dicthan::{
    is_valid_symbol, lines, trim, Symbol, AVAILABLE_SYMBOLS, STANDARD_PRIORITY,
};
use mizar_kernel::runtime::monitor;

/// UpperCase of FPC for the ASCII letters (the only ones of the MML names
/// and of the patterns)
pub fn upper_case(s: &[u8]) -> Vec<u8> {
    s.iter()
        .map(|&c| if c.is_ascii_lowercase() { c - 32 } else { c })
        .collect()
}

/// c in AvailableSymbols
pub fn available(c: u8) -> bool {
    AVAILABLE_SYMBOLS.contains(&c)
}

/// TSymbol.SymbolStr: the kind and the representation, with the priority
/// of a functor (when not the standard one) or the infinitive of a
/// predicate
pub fn symbol_str(s: &Symbol) -> Vec<u8> {
    let mut r = vec![s.kind];
    r.extend_from_slice(&s.repr);
    match s.kind {
        b'O' => {
            if s.prior != STANDARD_PRIORITY {
                r.push(b' ');
                r.extend_from_slice(s.prior.to_string().as_bytes());
            }
        }
        b'R' if !s.infinitive.is_empty() => {
            r.push(b' ');
            r.extend_from_slice(&s.infinitive);
        }
        _ => {}
    }
    r
}

/// One vocabulary of mml.vct: its name and its symbols in file order
pub struct Vocab {
    pub name: Vec<u8>,
    pub reprs: Vec<Symbol>,
}

/// Find of the sorted MStringList, as an insertion index: when an entry
/// compared with is the nil PString of an empty name, the dereference
/// `fList^[I].fString^` is an access violation reported from `av_frames`
/// frames. (found, index)
fn find(vocs: &[Vocab], target: &[u8], av_frames: usize) -> (bool, usize) {
    let mut l: i64 = 0;
    let mut h: i64 = vocs.len() as i64 - 1;
    let mut found = false;
    while l <= h {
        let i = ((l + h) >> 1) as usize;
        if vocs[i].name.is_empty() {
            fpc::access_violation(av_frames);
        }
        match vocs[i].name.as_slice().cmp(target) {
            std::cmp::Ordering::Less => l = i as i64 + 1,
            std::cmp::Ordering::Equal => {
                found = true;
                h = i as i64 - 1;
            }
            std::cmp::Ordering::Greater => h = i as i64 - 1,
        }
    }
    (found, l as usize)
}

/// ObjectOf of the sorted list of the vocabularies
pub fn object_of<'a>(vocs: &'a [Vocab], name: &[u8], av_frames: usize) -> Option<&'a Vocab> {
    let (found, i) = find(vocs, name, av_frames);
    if found {
        Some(&vocs[i])
    } else {
        None
    }
}

/// AddObject of the sorted list: an already present name is the run-time
/// error RunError(217) (StringListError(coDuplicate), dupError); an empty
/// name is stored as the nil PString NewStr returns
fn add_object(vocs: &mut Vec<Vocab>, v: Vocab, av_frames: usize) {
    let (found, i) = find(vocs, &v.name, av_frames);
    if found {
        monitor::run_error(217, 0, monitor::cur_pos(), None);
    }
    vocs.insert(i, v);
}

/// TSymbol.Load: a line of the vocabulary file
fn load_symbol(f: &mut TextIn) -> Symbol {
    let line = f.read_str();
    f.readln();
    let l = trim(&line);
    if l.is_empty() {
        return Symbol::default();
    }
    if is_valid_symbol(l) {
        Symbol::extract(l)
    } else {
        Symbol::default()
    }
}

/// TVocabulary.LoadVoc: the counts line (a kind, a number and a separator
/// for each available symbol, read but not checked) and then as many symbol
/// lines as the counts add up to. A count that is not a number leaves FPC
/// with an undefined value and crashes inside the loader (an access
/// violation reported from 4 frames).
fn load_voc(f: &mut TextIn) -> Vec<Symbol> {
    let mut n: i64 = 0;
    for _ in AVAILABLE_SYMBOLS {
        let _kind = f.read_char();
        let nr = f.read_int();
        if fpc::ioresult() != 0 {
            fpc::access_violation(4);
        }
        let _dummy = f.read_char();
        n = n.wrapping_add(nr as u16 as i64);
    }
    f.readln();
    let mut reprs = Vec::new();
    for _ in 0..n {
        reprs.push(load_symbol(f));
    }
    reprs
}

/// LoadMmlVcb: FileExam, then a line starting with the '#' of each
/// vocabulary's name and its symbols, into the sorted list of names
/// (AddObject: a duplicate name is RunError(217)).
pub fn load_mml_vcb(file_name: &[u8]) -> Vec<Vocab> {
    names::file_exam(file_name);
    let mut f = match TextIn::reset(file_name) {
        Ok(f) => f,
        Err(code) => names::draw_io_result(file_name, code),
    };
    let mut vocs: Vec<Vocab> = Vec::new();
    loop {
        let e = f.eof();
        fpc::iocheck(2);
        if e {
            break;
        }
        let _dummy = f.read_char();
        let name = f.read_str();
        f.readln();
        let reprs = load_voc(&mut f);
        add_object(&mut vocs, Vocab { name, reprs }, 6);
    }
    vocs
}

/// ReadSortedNames of a '@file': FileExam, then the trimmed lines that
/// SeekEof finds, added to the sorted list
pub fn read_sorted_names(f: &mut TextIn, names: &mut Vec<Vec<u8>>) {
    loop {
        let e = f.seekeof();
        if e {
            break;
        }
        let line = f.read_str();
        f.readln();
        add_name(names, trim(&line).to_vec());
    }
}

/// Insert of a name into the sorted MStringCollection: a name already
/// there is dropped (Duplicates is False), an empty one is the nil PString
/// of NewStr (a comparison with it is an access violation from 6 frames)
pub fn add_name(names: &mut Vec<Vec<u8>>, name: Vec<u8>) {
    // Compare(KeyOf(item), Key) with Key = PString(nil)^: the dereference
    // of the searched name (when a comparison is made)
    if name.is_empty() && !names.is_empty() {
        fpc::access_violation(6);
    }
    let (mut l, mut h) = (0i64, names.len() as i64 - 1);
    while l <= h {
        let i = ((l + h) >> 1) as usize;
        if names[i].is_empty() {
            fpc::access_violation(6);
        }
        match names[i].cmp(&name) {
            std::cmp::Ordering::Less => l = i as i64 + 1,
            std::cmp::Ordering::Equal => return,
            std::cmp::Ordering::Greater => h = i as i64 - 1,
        }
    }
    names.insert(l as usize, name);
}

/// FileExists (MFileExists): a directory is not a file
pub fn file_exists(name: &[u8]) -> bool {
    std::fs::metadata(fpc::path(name))
        .map(|m| m.is_file())
        .unwrap_or(false)
}

/// GetPrivateVoc: the private vocabulary of `name` ('.voc' added when the
/// name has no extension), None when the file does not exist
pub fn get_private_voc(name: &[u8]) -> Option<Vec<Symbol>> {
    let mut l = name.to_vec();
    if names::extract_file_ext(&l).is_empty() {
        l.extend_from_slice(b".voc");
    }
    if !file_exists(&l) {
        return None;
    }
    let text = std::fs::read(fpc::path(&l)).unwrap_or_default();
    Some(mizar_kernel::accom::dicthan::read_private_voc(&text))
}

/// The lines of a text file (for the vocabulary loader tests)
pub fn first_line(text: &[u8]) -> Option<&[u8]> {
    lines(text).next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings() {
        assert_eq!(upper_case(b"aBz_1"), b"ABZ_1".to_vec());
        let s = Symbol {
            kind: b'O',
            repr: b"+".to_vec(),
            infinitive: Vec::new(),
            prior: 32,
        };
        assert_eq!(symbol_str(&s), b"O+ 32".to_vec());
        let s = Symbol {
            kind: b'R',
            repr: b"=".to_vec(),
            infinitive: b"equals".to_vec(),
            prior: 0,
        };
        assert_eq!(symbol_str(&s), b"R= equals".to_vec());
    }

    #[test]
    fn sorted_names() {
        let mut n: Vec<Vec<u8>> = Vec::new();
        for s in [&b"z"[..], b"a", b"m"] {
            add_name(&mut n, s.to_vec());
        }
        assert_eq!(n, [b"a".to_vec(), b"m".to_vec(), b"z".to_vec()]);
        let _ = first_line(b"#A\n");
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/accdict.pas (ProcessVocabularies, PrintVocabulariesList)
//! with the TokensCollection of base/scanner.pas (LoadDct, CollectToken,
//! SaveDct, SaveXDct): the vocabularies of the article give article.dct,
//! article.dcx and article.vcl.

use super::dicthan::*;
use super::envhan::{DirectiveKind, EnvironmentDescr, ImpArticleId};
use mizar_parser::errhan::Errors;
use mizar_parser::xml::{XmlAttrKind as A, XmlElemKind as E, XmlOutStream};
use std::collections::HashSet;

/// TokensCollection: an MSortedStrList of tokens; the items stay in the
/// order of insertion (SaveDct writes them so), the sorted index only
/// finds a spelling.
#[derive(Default)]
pub struct Tokens {
    pub items: Vec<(u8, i32, Vec<u8>)>,
    index: HashSet<Vec<u8>>,
}

impl Tokens {
    /// LoadDct: readln(Dct, Kind, Nr, Dummy, String) while not SeekEof
    pub fn load_dct(text: &[u8]) -> Tokens {
        let mut t = Tokens::default();
        let mut i = 0;
        let n = text.len();
        let ws = |c: u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r');
        loop {
            while i < n && ws(text[i]) {
                i += 1;
            }
            if i >= n {
                break;
            }
            let kind = text[i];
            i += 1;
            while i < n && matches!(text[i], b' ' | b'\t') {
                i += 1;
            }
            let b = i;
            if i < n && matches!(text[i], b'-' | b'+') {
                i += 1;
            }
            while i < n && text[i].is_ascii_digit() {
                i += 1;
            }
            let nr = std::str::from_utf8(&text[b..i])
                .ok()
                .and_then(|s| s.parse().ok())
                .unwrap_or(0);
            if i < n && text[i] != b'\n' && text[i] != b'\r' {
                i += 1; // Dummy
            }
            // the string ends at LF or CR (ReadLn then skips CR LF too)
            let b = i;
            while i < n && text[i] != b'\n' && text[i] != b'\r' {
                i += 1;
            }
            t.insert(kind, nr, text[b..i].to_vec());
        }
        t
    }

    /// Insert of the sorted list: a spelling already there is not added
    fn insert(&mut self, kind: u8, nr: i32, s: Vec<u8>) -> bool {
        if self.index.contains(&s) {
            return false;
        }
        self.index.insert(s.clone());
        self.items.push((kind, nr, s));
        true
    }

    /// CollectToken: false when the spelling is already there
    pub fn collect_token(&mut self, kind: u8, nr: i32, s: &[u8]) -> bool {
        self.insert(kind, nr, s.to_vec())
    }

    /// IndexOfStr(s) <> -1
    pub fn contains(&self, s: &[u8]) -> bool {
        self.index.contains(s)
    }

    /// SaveDct: the contents of \<name>.dct
    pub fn save_dct(&self) -> Vec<u8> {
        let mut o = Vec::new();
        for (k, nr, s) in &self.items {
            o.push(*k);
            o.extend_from_slice(nr.to_string().as_bytes());
            o.push(b' ');
            o.extend_from_slice(s);
            o.push(b'\n');
        }
        o
    }

    /// SaveXDct: the contents of \<name>.dcx
    pub fn save_xdct(&self, article_id: &[u8], mizfiles: &[u8]) -> Vec<u8> {
        let mut o = XmlOutStream::open();
        o.out_x_el_start(E::ElSymbols.name());
        o.out_x_attr(A::AtAid.name(), article_id);
        o.out_x_quoted_attr(A::AtMizfiles.name(), mizfiles);
        o.out_x_attr_end();
        for (k, nr, s) in &self.items {
            o.out_x_el_start(E::ElSymbol.name());
            o.out_x_quoted_attr(A::AtKind.name(), &[*k]);
            o.out_x_int_attr(A::AtNr.name(), *nr);
            o.out_x_quoted_attr(A::AtName.name(), s);
            o.out_x_el_end0();
        }
        o.out_x_el_end(E::ElSymbols.name());
        o.out
    }
}

/// The state ProcessVocabularies leaves for the later phases
#[derive(Default)]
pub struct DictState {
    /// DictBase: ('' and the vocabularies in order, the counters after each)
    pub dict_base: Vec<(Vec<u8>, SymbolCounters)>,
    /// gSymBase: the counters after the vocabularies
    pub sym_base: SymbolCounters,
    /// gPriority.Assign calls in order: (kind, number, priority)
    pub priority: Vec<(u8, i32, i32)>,
    /// LocFilesCollection: the private vocabularies used
    pub loc_files: Vec<Vec<u8>>,
}

/// The input files of ProcessVocabularies
pub struct DictFiles<'a> {
    /// mizar.dct
    pub mizar_dct: &'a [u8],
    /// mml.vct
    pub mml_vct: &'a [u8],
    /// dict/\<name>.voc of the article directory, if it exists
    pub private_voc: &'a dyn Fn(&[u8]) -> Option<Vec<u8>>,
}

/// The output files of ProcessVocabularies and PrintVocabulariesList
pub struct DictOut {
    pub dct: Vec<u8>,
    pub dcx: Vec<u8>,
    pub vcl: Vec<u8>,
}

/// ProcessVocabularies followed by PrintVocabulariesList
pub fn process_vocabularies(
    env: &EnvironmentDescr,
    files: &DictFiles,
    article_id: &[u8],
    mizfiles: &[u8],
    err: &mut Errors,
) -> (DictState, DictOut) {
    let mut tokens = Tokens::load_dct(files.mizar_dct);
    // InitDictBase
    let mut tc: SymbolCounters = [0; 26];
    let mut st = DictState::default();
    st.dict_base.push((Vec::new(), [0; 26]));
    tc[sc(b'M')] = 1; // "set"
    tc[sc(b'R')] = 1; // "="
    tc[sc(b'K')] = 3; // "[" "{" "("
    tc[sc(b'L')] = 3; // "]" "}" ")"
    for id in env.dir(DirectiveKind::Vocabularies) {
        // CurPos:=fPos of the vocabulary
        crate::runtime::monitor::set_cur_pos(id.pos);
        let lower = id.name.to_ascii_lowercase();
        let mut path = b"dict/".to_vec();
        path.extend_from_slice(&lower);
        path.extend_from_slice(b".voc");
        let voc = match (files.private_voc)(&path) {
            Some(text) => {
                st.loc_files.push(path);
                Some(read_private_voc(&text))
            }
            None => get_public_voc(files.mml_vct, &id.name),
        };
        match voc {
            None => err.error(id.pos, 801),
            Some(reprs) => {
                for s in &reprs {
                    add_symbol(s, id, &mut tc, &mut tokens, &mut st.priority, err);
                }
            }
        }
        st.dict_base.push((id.name.clone(), tc));
    }
    st.sym_base = tc;
    for id in env.dir(DirectiveKind::Theorems) {
        add_ident(id, &mut tc, &mut tokens, err);
    }
    for id in env.dir(DirectiveKind::Schemes) {
        if !tokens.contains(&id.name) {
            add_ident(id, &mut tc, &mut tokens, err);
        }
    }
    let out = DictOut {
        dct: tokens.save_dct(),
        dcx: tokens.save_xdct(article_id, mizfiles),
        vcl: print_vocabularies_list(&st.dict_base),
    };
    (st, out)
}

fn add_ident(id: &ImpArticleId, tc: &mut SymbolCounters, tokens: &mut Tokens, err: &mut Errors) {
    tc[sc(b'A')] = tc[sc(b'A')].wrapping_add(1);
    if !tokens.collect_token(b'A', tc[sc(b'A')] as i32, &id.name) {
        err.error(id.pos, 815);
    }
}

fn add_symbol(
    s: &Symbol,
    id: &ImpArticleId,
    tc: &mut SymbolCounters,
    tokens: &mut Tokens,
    priority: &mut Vec<(u8, i32, i32)>,
    err: &mut Errors,
) {
    // an empty or invalid line of mml.vct (none in the MML): the Pascal
    // symbol is left uninitialized
    if !s.kind.is_ascii_uppercase() {
        return;
    }
    let k = sc(s.kind);
    tc[k] = tc[k].wrapping_add(1);
    let nr = tc[k] as i32;
    let prior = if s.prior == 0 {
        STANDARD_PRIORITY
    } else {
        s.prior
    };
    if matches!(s.kind, b'O' | b'K' | b'L') {
        priority.push((s.kind, nr, prior as i32));
    }
    if !tokens.collect_token(s.kind, nr, &s.repr) {
        err.error(id.pos, 815);
    }
    if !s.infinitive.is_empty() && !tokens.collect_token(s.kind, nr, &s.infinitive) {
        err.error(id.pos, 815);
    }
}

/// PrintVocabulariesList: the contents of article.vcl
pub fn print_vocabularies_list(dict_base: &[(Vec<u8>, SymbolCounters)]) -> Vec<u8> {
    let mut o = XmlOutStream::open();
    o.out_x_el_start0(E::ElVocabularies.name());
    for i in 1..dict_base.len() {
        let (name, n) = &dict_base[i];
        let prev = &dict_base[i - 1].1;
        o.out_x_el_start0(E::ElVocabulary.name());
        o.out_x_el_start(E::ElArticleID.name());
        o.out_x_attr(A::AtName.name(), name);
        o.out_x_el_end0();
        for &s in &AVAILABLE_SYMBOLS {
            o.out_x_el_start(E::ElSymbolCount.name());
            o.out_x_attr(A::AtKind.name(), &[s]);
            o.out_x_int_attr(A::AtNr.name(), n[sc(s)].wrapping_sub(prev[sc(s)]) as i32);
            o.out_x_el_end0();
        }
        o.out_x_el_end(E::ElVocabulary.name());
    }
    o.out_x_el_end(E::ElVocabularies.name());
    o.out
}

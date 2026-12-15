// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/envhan.pas: the environment description of an article
//! (EnvironmentDescr: ReadEnvironment, StoreEvl, LoadEvl) and of the
//! comparison of makeenv.dpr (EqEvl) that CheckEvl starts with.

use crate::inout::MizXInStream;
use mizar_parser::errhan::Errors;
use mizar_parser::mscanner::*;
use mizar_parser::xml::{XmlAttrKind, XmlElemKind, XmlOutStream};
use mizar_parser::Position;

/// DirectiveKind (mscanner.pas), in its order
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirectiveKind {
    Vocabularies,
    Notations,
    Definitions,
    Theorems,
    Schemes,
    Registrations,
    Constructors,
    Requirements,
    Equalities,
    Expansions,
}

pub const DIRECTIVE_KINDS: [DirectiveKind; 10] = [
    DirectiveKind::Vocabularies,
    DirectiveKind::Notations,
    DirectiveKind::Definitions,
    DirectiveKind::Theorems,
    DirectiveKind::Schemes,
    DirectiveKind::Registrations,
    DirectiveKind::Constructors,
    DirectiveKind::Requirements,
    DirectiveKind::Equalities,
    DirectiveKind::Expansions,
];

impl DirectiveKind {
    /// DirectiveName
    pub fn name(self) -> &'static [u8] {
        match self {
            DirectiveKind::Vocabularies => b"vocabularies",
            DirectiveKind::Notations => b"notations",
            DirectiveKind::Definitions => b"definitions",
            DirectiveKind::Theorems => b"theorems",
            DirectiveKind::Schemes => b"schemes",
            DirectiveKind::Registrations => b"registrations",
            DirectiveKind::Constructors => b"constructors",
            DirectiveKind::Requirements => b"requirements",
            DirectiveKind::Equalities => b"equalities",
            DirectiveKind::Expansions => b"expansions",
        }
    }
}

/// ImpArticleId: an article name of a directive with its position
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImpArticleId {
    pub name: Vec<u8>,
    pub pos: Position,
}

/// EnvironmentDescr. A directive is an MSortedStrList: its items stay in
/// the order of insertion (the sorted index serves only IndexOfStr).
#[derive(Clone, Debug, Default)]
pub struct EnvironmentDescr {
    pub erroneous: bool,
    pub directive: [Vec<ImpArticleId>; 10],
    /// CurPos at the end of ReadEnvironment (the scanner's position after
    /// its last token), for a run-time error before Accomodate
    pub end_pos: Position,
}

impl EnvironmentDescr {
    pub fn dir(&self, d: DirectiveKind) -> &Vec<ImpArticleId> {
        &self.directive[d as usize]
    }

    /// InitEvl: HIDDEN in vocabularies, and with InsertHiddenFiles also in
    /// notations, constructors and requirements.
    pub fn init_evl(insert_hidden_files: bool) -> EnvironmentDescr {
        let mut e = EnvironmentDescr::default();
        let hidden = || ImpArticleId {
            name: b"HIDDEN".to_vec(),
            pos: Position { line: 1, col: 1 },
        };
        e.directive[DirectiveKind::Vocabularies as usize].push(hidden());
        if insert_hidden_files {
            for d in [
                DirectiveKind::Notations,
                DirectiveKind::Constructors,
                DirectiveKind::Requirements,
            ] {
                e.directive[d as usize].push(hidden());
            }
        }
        e
    }

    /// ReadEnvironment on the article `source` with the scanner of
    /// accom (mizar.dct only, `dct` its contents). The errors go to `err`.
    pub fn read_environment(
        source: Vec<u8>,
        dct: Vec<u8>,
        long_lines: bool,
        insert_hidden_files: bool,
        err: &mut Errors,
    ) -> EnvironmentDescr {
        // AccScannObj: an MScannObj without a .prf (the parser's arrays
        // stay empty); IsIdentifierLetter is the same as MScannObj's
        let scan = MScanner::init_scanning(source, dct, b"0 0 0", long_lines);
        let mut r = EnvReader {
            scan,
            err,
            correct: true,
        };
        r.read_token();
        if r.scan.cur_word.kind == SY_ENVIRON {
            r.read_token();
        } else {
            r.sem_err(212);
        }
        // EnvironmentDescr.InitEvl called statically: Self's lists start anew
        let mut env = EnvironmentDescr::init_evl(insert_hidden_files);
        while r.scan.cur_word.kind != SY_BEGIN {
            r.correct = true;
            match r.scan.cur_word.kind {
                SY_LIBRARY_DIRECTIVE => {
                    let d = DIRECTIVE_KINDS[(r.scan.cur_word.nr - 1) as usize];
                    r.read_directives(&mut env.directive[d as usize]);
                }
                EOT => break,
                SY_ENVIRON => r.unexpected_word(211),
                SY_RESERVE | SY_STRUCT | SY_SCHEME | SY_THEOREM | SY_NOW | SY_HEREBY | SY_PROOF
                | SY_DEFINITION | SY_NOTATION | SY_REGISTRATION => {
                    r.wrong_word(213);
                    break;
                }
                SY_END => r.unexpected_word(216),
                _ => {
                    r.wrong_word(210);
                    r.correct = true;
                    r.accept(SY_SEMICOLON, 217);
                }
            }
        }
        env.end_pos = r.scan.cur_pos;
        env
    }

    /// StoreEvl: the contents of the .evl file
    pub fn store_evl(&self, article_id: &[u8]) -> Vec<u8> {
        let mut o = XmlOutStream::open();
        let name = XmlAttrKind::AtName.name();
        o.out_x_el_start(XmlElemKind::ElEnviron.name());
        o.out_x_attr(XmlAttrKind::AtAid.name(), article_id);
        o.out_x_attr_end();
        for d in DIRECTIVE_KINDS {
            let list = self.dir(d);
            o.out_x_el_start(XmlElemKind::ElDirective.name());
            o.out_x_attr(name, d.name());
            o.out_x_int_attr(XmlAttrKind::AtArgNr.name(), list.len() as i32);
            o.out_x_attr_end();
            for a in list {
                o.out_x_el_start(XmlElemKind::ElIdent.name());
                o.out_x_attr(name, &a.name);
                o.out_x_int_attr(XmlAttrKind::AtLine.name(), a.pos.line);
                o.out_x_int_attr(XmlAttrKind::AtCol.name(), a.pos.col);
                o.out_x_el_end0();
            }
            o.out_x_el_end(XmlElemKind::ElDirective.name());
        }
        o.out_x_el_end(XmlElemKind::ElEnviron.name());
        o.out
    }

    /// LoadEvl from the contents of an .evl file
    pub fn load_evl(source: Vec<u8>) -> EnvironmentDescr {
        let mut e = EnvironmentDescr::default();
        let mut s = MizXInStream::open(source);
        s.next_element_state(); // Environ
        for d in DIRECTIVE_KINDS {
            s.next_element_state(); // Directive
            let cnt = s.get_int_attr(XmlAttrKind::AtArgNr.name());
            for _ in 0..cnt {
                s.next_element_state(); // Ident
                let pos = Position {
                    line: s.get_int_attr(XmlAttrKind::AtLine.name()),
                    col: s.get_int_attr(XmlAttrKind::AtCol.name()),
                };
                let name = s.get_attr(XmlAttrKind::AtName.name());
                e.directive[d as usize].push(ImpArticleId { name, pos });
                s.accept_end_state(); // /Ident
            }
            s.next_element_state(); // /Directive
        }
        e
    }

    /// The directives of CheckEvl's first test: for every kind EqEvl (the
    /// same names in the same order; the positions do not count)
    pub fn eq_evl(&self, other: &EnvironmentDescr) -> bool {
        DIRECTIVE_KINDS.iter().all(|&d| {
            let (a, b) = (self.dir(d), other.dir(d));
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.name == y.name)
        })
    }
}

/// The local procedures of ReadEnvironment
struct EnvReader<'a> {
    scan: MScanner,
    err: &'a mut Errors,
    /// Syntactically_Correct
    correct: bool,
}

impl EnvReader<'_> {
    fn read_token(&mut self) {
        self.scan.read_token(self.err);
    }

    fn kind(&self) -> TokenKind {
        self.scan.cur_word.kind
    }

    /// MainSet
    fn in_main_set(k: TokenKind) -> bool {
        matches!(
            k,
            SY_ENVIRON
                | SY_BEGIN
                | SY_SEMICOLON
                | SY_PROOF
                | SY_NOW
                | EOT
                | SY_DEFINITION
                | SY_THEOREM
                | SY_END
                | SY_LIBRARY_DIRECTIVE
                | SY_RESERVE
                | SY_STRUCT
                | SY_SCHEME
        )
    }

    fn syn_err(&mut self, pos: Position, nr: i32) {
        if self.correct {
            self.correct = false;
            if self.kind() == SY_ERROR {
                self.err.error(self.scan.cur_pos, self.scan.cur_word.nr);
            } else {
                self.err.error(pos, nr);
            }
            while !Self::in_main_set(self.kind()) {
                self.read_token();
            }
        }
    }

    fn wrong_word(&mut self, nr: i32) {
        self.syn_err(self.scan.cur_pos, nr);
    }

    fn sem_err(&mut self, nr: i32) {
        if self.correct {
            self.err.error(self.scan.cur_pos, nr);
        }
    }

    fn occurs(&mut self, k: TokenKind) -> bool {
        if self.kind() == k {
            self.read_token();
            true
        } else {
            false
        }
    }

    fn missing_word(&mut self, nr: i32) {
        let mut pos = self.scan.cur_pos;
        pos.col += 1;
        self.syn_err(pos, nr);
    }

    fn accept(&mut self, k: TokenKind, nr: i32) {
        if !self.occurs(k) {
            self.missing_word(nr);
        }
    }

    fn read_directives(&mut self, import: &mut Vec<ImpArticleId>) {
        self.read_token();
        loop {
            if self.kind() != IDENTIFIER {
                self.wrong_word(300);
            } else {
                let name = self.scan.cur_word.spelling.clone();
                if name.len() > 8 {
                    self.sem_err(892);
                } else if name != name.to_ascii_uppercase() {
                    self.sem_err(891);
                } else {
                    if import.iter().any(|a| a.name == name) {
                        self.sem_err(810);
                    } else {
                        import.push(ImpArticleId {
                            name,
                            pos: self.scan.cur_pos,
                        });
                    }
                    self.read_token();
                }
            }
            if !self.occurs(SY_COMMA) {
                break;
            }
        }
        self.accept(SY_SEMICOLON, 217);
    }

    fn unexpected_word(&mut self, nr: i32) {
        let pos = self.scan.cur_pos;
        self.read_token();
        self.syn_err(pos, nr);
    }
}

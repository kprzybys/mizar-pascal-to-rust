// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of base/pragmas.pas: SetParserPragma (the proof pragma $P+/$P-;
//! ProofPragma is `Parser::proof_pragma`), CanceledPragma, and the
//! verifier pragmas of the transfer stage, InsertPragma and
//! CompletePragmas with their tables (`PragmaTables`).

use crate::mobjects::{NatFunc, NatSet};

/// SetParserPragma: the new value of ProofPragma.
pub fn set_parser_pragma(prg: &[u8], proof_pragma: &mut bool) {
    if prg.starts_with(b"$P+") {
        *proof_pragma = true;
    }
    if prg.starts_with(b"$P-") {
        *proof_pragma = false;
    }
}

/// CanceledPragma: (aKind, aNbr); aKind is b' ' if aPrg is not a $C pragma
/// of kind D, S or T, and aNbr is then left as `nbr` (a var parameter).
pub fn canceled_pragma(prg: &[u8], nbr: i32) -> (u8, i32) {
    let mut kind = b' ';
    let mut nbr = nbr;
    if prg.starts_with(b"$C") && prg.len() >= 3 && matches!(prg[2], b'D' | b'S' | b'T') {
        kind = prg[2];
        let rest = &prg[3..];
        // TrimString: leading and trailing spaces
        let start = rest.iter().position(|&c| c != b' ').unwrap_or(rest.len());
        let end = rest
            .iter()
            .rposition(|&c| c != b' ')
            .map_or(start, |e| e + 1);
        let s = &rest[start..end.max(start)];
        nbr = 1;
        if !s.is_empty() {
            let k = s
                .iter()
                .position(|c| !c.is_ascii_digit())
                .unwrap_or(s.len());
            let digits = &s[..k];
            if !digits.is_empty() {
                // Val: on overflow aNbr is left as it is (lCod <> 0)
                if let Ok(v) = std::str::from_utf8(digits).unwrap().parse::<i32>() {
                    nbr = v;
                }
            }
        }
    }
    (kind, nbr)
}

/// The tables of the verifier pragmas (unit variables of pragmas.pas).
#[derive(Clone, Debug, Default)]
pub struct PragmaTables {
    /// VerifyPragmaOn: the lines of the $V+ pragmas
    pub verify_pragma_on: NatSet,
    /// VerifyPragmaOff: the lines of the $V- pragmas
    pub verify_pragma_off: NatSet,
    /// VerifyPragmaIntervals
    pub verify_pragma_intervals: NatFunc,
    /// SchemePragmaOn: the lines of the $S+ pragmas
    pub scheme_pragma_on: NatSet,
    /// SchemePragmaOff: the lines of the $S- pragmas
    pub scheme_pragma_off: NatSet,
    /// SchemePragmaIntervals
    pub scheme_pragma_intervals: NatFunc,
}

/// CompletePragmas for one kind: every Off line a gets the interval to the
/// first On line b >= a, or to aLine if there is none.
fn complete_intervals(on: &NatSet, off: &NatSet, intervals: &mut NatFunc, line: i32) {
    for &a in &off.items {
        let mut f = false;
        for &b in &on.items {
            if b >= a {
                intervals.assign(a, b);
                f = true;
                break;
            }
        }
        if !f {
            intervals.assign(a, line);
        }
    }
}

impl PragmaTables {
    /// InsertPragma
    pub fn insert_pragma(&mut self, line: i32, prg: &[u8]) {
        if prg.starts_with(b"$V+") {
            self.verify_pragma_on.insert_elem(line);
        }
        if prg.starts_with(b"$V-") {
            self.verify_pragma_off.insert_elem(line);
        }
        if prg.starts_with(b"$S+") {
            self.scheme_pragma_on.insert_elem(line);
        }
        if prg.starts_with(b"$S-") {
            self.scheme_pragma_off.insert_elem(line);
        }
    }

    /// CompletePragmas
    pub fn complete_pragmas(&mut self, line: i32) {
        complete_intervals(
            &self.verify_pragma_on,
            &self.verify_pragma_off,
            &mut self.verify_pragma_intervals,
            line,
        );
        complete_intervals(
            &self.scheme_pragma_on,
            &self.scheme_pragma_off,
            &mut self.scheme_pragma_intervals,
            line,
        );
    }
}

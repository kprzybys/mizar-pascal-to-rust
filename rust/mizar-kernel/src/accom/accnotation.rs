// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The notations and formats of Accomodate (acc_han: InitFormats,
//! InitNotations, AccessiblePattern, CollectFormat, ProcessNotation,
//! SaveFRM, OutNotations; accdict: PrintPRF; impobjs:
//! ImpNotationObj.GetNotation): the .frm, .eno, .nol, .ano and .prf.

use super::accconstr::{get_constr_names, ConstrState, RunTimeError};
use super::accdict::DictState;
use super::dicthan::{sc, SymbolCounters};
use super::envhan::{DirectiveKind, EnvironmentDescr};
use crate::correl::Pattern;
use crate::enums::{
    constructor_kind, ConstructorsKind as K, NotationKind as N, ALL_NOTATION_KINDS,
};
use crate::inout::{xml_assert, MizXInStream};
use crate::iocorrel::{in_vocs, notation_repr, Vocabulary};
use crate::runtime::console::logln;
use crate::xmldict::*;
use crate::Kernel;
use mizar_parser::errhan::Errors;
use mizar_parser::formats::{Format, Formats};

/// StrictSym: the symbol of 'strict' (the attribute format of InitFormats)
const STRICT_SYM: i32 = 1;

/// The files of the notations phase
pub struct NotationFiles {
    pub frm: Vec<u8>,
    pub eno: Vec<u8>,
    pub nol: Vec<u8>,
    pub ano: Vec<u8>,
    pub prf: Vec<u8>,
}

/// ImpNotationObj.GetNotation: the signature, the vocabularies and the
/// patterns with their formats (in the file order); an empty path gives
/// nothing
fn read_dno(path: Option<&str>) -> (Vec<Vec<u8>>, Vec<Vocabulary>, Vec<(Pattern, Format)>) {
    let Some(path) = path else {
        return (Vec::new(), Vec::new(), Vec::new());
    };
    let mut s = MizXInStream::open_mml(crate::driver::read(path));
    s.next_element_state();
    xml_assert(s.el_is(EL_NOTATIONS));
    s.next_element_state();
    let names = get_constr_names(&mut s);
    let vocs = in_vocs(&mut s);
    let mut k = Kernel::new();
    let mut pats = Vec::new();
    while !s.at_end() {
        xml_assert(s.el_is(EL_PATTERN));
        pats.push(k.in_pattern_with_format(&mut s));
    }
    (names, vocs, pats)
}

/// The symbol kinds 'G'..'V' of SymbolNbr and SymbolNr
const SYMBOL_KINDS: std::ops::RangeInclusive<u8> = b'G'..=b'V';

/// IndexLimit[NotatIndex(n)] and the error OverflowError gives (911 +
/// ord of the index)
fn notat_limit(n: N) -> (i32, i32) {
    match n {
        N::Functor => (1000, 927),
        N::Attribute => (400, 931),
        N::Mode => (200, 929),
        N::Predicate => (400, 925),
        N::StructMode | N::Aggregate | N::ForgetFunctor => (40, 933),
        N::Selector => (200, 935),
    }
}

/// The state of InitFormats (gFormatsColl, ModeMaxArgs,
/// StructModeMaxArgs, PredMaxArgs) and the gSymBase it is sized by
struct FormatsState {
    formats: Formats,
    sym_base: SymbolCounters,
    mode_max: Vec<i32>,
    struct_mode_max: Vec<i32>,
    pred_max: Vec<i32>,
}

impl FormatsState {
    /// InitFormats (gPriority is the one ProcessVocabularies filled)
    fn init(dict: &DictState) -> FormatsState {
        let mut formats = Formats::default();
        formats.collect_prefix_form(b'V', STRICT_SYM, 1);
        for &(k, nr, p) in &dict.priority {
            formats.priority.assign(k as i32, nr, p);
        }
        let b = |c: u8| dict.sym_base[sc(c)] as usize + 1;
        FormatsState {
            formats,
            sym_base: dict.sym_base,
            mode_max: vec![0; b(b'M')],
            struct_mode_max: vec![0; b(b'G')],
            pred_max: vec![0; b(b'R')],
        }
    }

    fn base(&self, c: u8) -> i32 {
        self.sym_base[sc(c)] as i32
    }

    /// CollectFormat: the format with the symbol numbers of the .dno
    /// translated by SymbolNr, 0 when a symbol is beyond gSymBase (from a
    /// vocabulary the article does not have)
    fn collect_format(&mut self, f: &Format, symbol_nr: &SymbolNr) -> i32 {
        match *f {
            Format::Infix {
                kind: b'R',
                nr,
                left_args,
                right_args,
            } => {
                let n = symbol_nr.value(b'R', nr);
                if n <= self.base(b'R') {
                    let r = self
                        .formats
                        .collect_pred_form(n, left_args as i32, right_args as i32);
                    let m = &mut self.pred_max[n as usize];
                    *m = (*m).max(right_args as i32);
                    return r;
                }
                0
            }
            Format::Prefix {
                kind: kind @ (b'V' | b'U'),
                nr,
                right_args,
            } => {
                let n = symbol_nr.value(kind, nr);
                if n <= self.base(kind) {
                    return self.formats.collect_prefix_form(kind, n, right_args as i32);
                }
                0
            }
            Format::Prefix {
                kind: kind @ (b'J' | b'G' | b'L'),
                nr,
                right_args,
            } => {
                let n = symbol_nr.value(b'G', nr);
                if n <= self.base(b'G') {
                    let r = self.formats.collect_prefix_form(kind, n, right_args as i32);
                    if kind == b'L' {
                        let m = &mut self.struct_mode_max[n as usize];
                        *m = (*m).max(right_args as i32);
                    }
                    return r;
                }
                0
            }
            Format::Prefix {
                kind: b'M',
                nr,
                right_args,
            } => {
                let n = symbol_nr.value(b'M', nr);
                if n <= self.base(b'M') {
                    let r = self.formats.collect_prefix_form(b'M', n, right_args as i32);
                    let m = &mut self.mode_max[n as usize];
                    *m = (*m).max(right_args as i32);
                    return r;
                }
                0
            }
            Format::Infix {
                kind: b'O',
                nr,
                left_args,
                right_args,
            } => {
                let n = symbol_nr.value(b'O', nr);
                if n <= self.base(b'O') {
                    return self
                        .formats
                        .collect_func_form(n, left_args as i32, right_args as i32);
                }
                0
            }
            Format::Bracket {
                nr,
                right_symbol,
                args,
                left_args,
                right_args,
            } => {
                let n = symbol_nr.value(b'K', nr);
                let r = symbol_nr.value(b'L', right_symbol);
                if n <= self.base(b'K') && r <= self.base(b'L') {
                    return self.formats.collect_bracket_form(
                        n,
                        r,
                        args as i32,
                        left_args as i32,
                        right_args as i32,
                    );
                }
                0
            }
            _ => panic!("RunTimeError 2093: CollectFormat of kind {}", f.kind()),
        }
    }

    /// PrintPRF: the .prf
    fn print_prf(&self) -> Vec<u8> {
        let mut o = format!(
            "{} {} {} \n",
            self.base(b'M'),
            self.base(b'G'),
            self.base(b'R')
        );
        for l in [&self.mode_max, &self.struct_mode_max, &self.pred_max] {
            if l.len() > 1 {
                for x in &l[1..] {
                    o += &format!("{x} ");
                }
                o += "\n";
            }
        }
        o.into_bytes()
    }
}

/// SymbolNr: per symbol kind 'G'..'V', the article's symbol number of
/// each symbol number of the .dno (index 0 is 0)
struct SymbolNr([Vec<i32>; 16]);

impl SymbolNr {
    /// NatFunc.Value (a number beyond the .dno's vocabularies is not in
    /// the library: NatSetError(coDuplicate), RunError(212 + 5))
    fn value(&self, c: u8, nr: i32) -> i32 {
        usize::try_from(nr)
            .ok()
            .and_then(|i| self.0[(c - b'G') as usize].get(i).copied())
            .unwrap_or_else(|| {
                panic!(
                    "NatFunc.Value (RunError 217): SymbolNr[{}].Value({nr})",
                    c as char
                )
            })
    }
}

impl ConstrState {
    /// The vocabulary part of ProcessNotation: the .dno's vocabularies are
    /// looked up in DictBase (one the article has must have the same
    /// counts, else RunTimeError 802; one it lacks is appended to
    /// DictBase, beyond gSymBase), and SymbolNr maps the .dno's symbol
    /// numbers to DictBase's
    fn symbol_nr(
        &self,
        vocs: &[Vocabulary],
        dict: &mut DictState,
    ) -> Result<SymbolNr, RunTimeError> {
        let mut dict_list = vec![0usize];
        for v in vocs {
            let cnt = |c: u8| v.symbol_cnt[sc(c)];
            match dict.dict_base.iter().position(|(n, _)| *n == v.name) {
                Some(i) if i > 0 => {
                    for c in SYMBOL_KINDS {
                        let d = dict.dict_base[i].1[sc(c)] as i32
                            - dict.dict_base[i - 1].1[sc(c)] as i32;
                        if d != cnt(c) as i32 {
                            return Err(self.rte(802));
                        }
                    }
                    dict_list.push(i);
                }
                _ => {
                    let mut base = dict.dict_base.last().unwrap().1;
                    dict_list.push(dict.dict_base.len());
                    for c in SYMBOL_KINDS {
                        base[sc(c)] = base[sc(c)].wrapping_add(cnt(c));
                    }
                    dict.dict_base.push((v.name.clone(), base));
                }
            }
        }
        let mut nr = SymbolNr(std::array::from_fn(|_| vec![0]));
        for &i in &dict_list[1..] {
            for c in SYMBOL_KINDS {
                let (lo, hi) = (
                    dict.dict_base[i - 1].1[sc(c)] as i32,
                    dict.dict_base[i].1[sc(c)] as i32,
                );
                nr.0[(c - b'G') as usize].extend(lo + 1..=hi);
            }
        }
        Ok(nr)
    }

    /// AccessiblePattern
    fn accessible_pattern(&self, p: &Pattern) -> bool {
        if !p.prim_types.iter().all(|t| self.accessible_type(t)) {
            return false;
        }
        let nr = p.rconstr_nr;
        match p.rconstr_kind {
            b'K' => self.is_chosen(K::Functor, nr),
            b'G' | b'J' => self.is_chosen(K::Aggregate, nr),
            b'U' => self.is_chosen(K::Selector, nr),
            b'M' => nr <= 0 || self.is_chosen(K::Mode, nr),
            b'L' => self.is_chosen(K::StructMode, nr),
            b'R' => self.is_chosen(K::Predicate, nr),
            b'V' => self.is_chosen(K::Attribute, nr),
            _ => true,
        }
    }

    /// ProcessNotation, SaveFRM, OutNotations and PrintPRF. Per
    /// notations directive with a non-empty .dno: CurPos, a .nol entry
    /// (gNotat before it), InitDCOBases, SymbolNr, TransMML of the types,
    /// then per pattern CollectFormat (even for a pattern dropped later),
    /// the constructor through gTrans, the number gNotat and the
    /// accessibility; RestoreDCOBases follows every directive (also after
    /// 803).
    pub fn process_notation(
        &mut self,
        env: &EnvironmentDescr,
        dict: &mut DictState,
        article_id: &[u8],
        article_name: &[u8],
        err: &mut Errors,
    ) -> Result<NotationFiles, RunTimeError> {
        logln("Notations");
        let mut fs = FormatsState::init(dict);
        let mut notat: [Vec<Pattern>; 8] = Default::default();
        let mut acc_notat: [Vec<i32>; 8] = Default::default();
        let mut g_notat = [0i32; 8];
        let mut g_notation: Vec<(Vec<u8>, [i32; 8])> = Vec::new();
        for d in env.dir(DirectiveKind::Notations) {
            let path = self.lib(&d.name, ".dno");
            let (names, vocs, mut pats) = read_dno(path.as_deref());
            if pats.is_empty() {
                err.error(d.pos, 803);
            } else {
                self.cur_pos.set(d.pos);
                g_notation.push((d.name.clone(), g_notat));
                let mut acc_nbr = 0;
                self.init_dco_bases(path.as_deref(), &names)?;
                let symbol_nr = self.symbol_nr(&vocs, dict)?;
                for (p, _) in &mut pats {
                    for t in &mut p.prim_types {
                        self.trans_type(t);
                    }
                    if let Some(e) = &mut p.expansion {
                        self.trans_type(e);
                    }
                }
                for (mut p, f) in pats {
                    p.form_nr = fs.collect_format(&f, &symbol_nr);
                    p.rconstr_nr = self.tv(constructor_kind(p.rconstr_kind), p.rconstr_nr);
                    let k = p.kind.index();
                    let (limit, code) = notat_limit(p.kind);
                    assert!(g_notat[k] < limit, "OverflowError {code}");
                    g_notat[k] += 1;
                    if !self.accessible_pattern(&p) {
                        p.form_nr = 0;
                    } else if let Some(e) = &p.expansion {
                        if !self.accessible_type(e) {
                            p.form_nr = 0;
                        }
                    }
                    if p.form_nr != 0 {
                        acc_notat[k].push(g_notat[k]);
                        acc_nbr += 1;
                    }
                    notat[k].push(p);
                }
                if acc_nbr == 0 {
                    logln("**** Empty directive ****");
                    err.error(self.cur_pos.get(), 830);
                }
            }
            self.restore_dco_bases();
        }
        g_notation.push((article_name.to_vec(), g_notat));
        // OutNotations
        let mut f = self.env_file(EL_NOTATIONS, article_id);
        for n in ALL_NOTATION_KINDS {
            let mut j = 0;
            for p in &notat[n.index()] {
                if p.form_nr != 0 {
                    j += 1;
                    f.out_pattern(p, j);
                }
            }
        }
        f.o.el_end(EL_NOTATIONS);
        let mut nol = format!("{} \n", g_notation.len()).into_bytes();
        for (name, base) in &g_notation {
            nol.extend_from_slice(name);
            nol.push(b'\n');
            for x in base {
                nol.extend_from_slice(format!("{x} ").as_bytes());
            }
            nol.push(b'\n');
        }
        nol.push(b'!');
        let mut ano = Vec::new();
        for n in ALL_NOTATION_KINDS {
            let l = &acc_notat[n.index()];
            ano.push(notation_repr(n));
            ano.extend_from_slice(format!("{} ", l.len()).as_bytes());
            for x in l {
                ano.extend_from_slice(format!("{x} ").as_bytes());
            }
            ano.push(b'\n');
        }
        Ok(NotationFiles {
            frm: fs.formats.store(),
            eno: f.o.into_bytes(),
            nol,
            ano,
            prf: fs.print_prf(),
        })
    }

    /// ProcessFormatsFrom and SaveFRM, PrintPRF (accom -f -p -P, without
    /// the notations): per notations directive with a non-empty .dno
    /// (else 803) CurPos, SymbolNr and CollectFormat of every pattern;
    /// no signature is read. Gives the .frm and the .prf.
    pub fn process_formats_from(
        &mut self,
        env: &EnvironmentDescr,
        dict: &mut DictState,
        err: &mut Errors,
    ) -> Result<(Vec<u8>, Vec<u8>), RunTimeError> {
        logln("Formats");
        let mut fs = FormatsState::init(dict);
        for d in env.dir(DirectiveKind::Notations) {
            let path = self.lib(&d.name, ".dno");
            let (_, vocs, pats) = read_dno(path.as_deref());
            if pats.is_empty() {
                err.error(d.pos, 803);
                continue;
            }
            self.cur_pos.set(d.pos);
            let symbol_nr = self.symbol_nr(&vocs, dict)?;
            for (_, f) in &pats {
                fs.collect_format(f, &symbol_nr);
            }
        }
        Ok((fs.formats.store(), fs.print_prf()))
    }
}

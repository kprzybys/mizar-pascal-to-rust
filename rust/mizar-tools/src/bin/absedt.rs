// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! absedt: the editing of an article into its abstract (usrtools/absedt.dpr
//! with absact.pas): the parser with hooks writes the edit commands of
//! the abstract (MizFileName.edt) and the scheme aliases (.ali).

use mizar_kernel::runtime::console::{draw_errors_msg, finish_drawing, init_display_line};
use mizar_parser::hooks::Hooks;
use mizar_parser::mscanner::{IDENTIFIER, SY_COLON, SY_REDEFINE};
use mizar_parser::parser::Parser;
use mizar_parser::pragmas::canceled_pragma;
use mizar_parser::syntax::{BlockKind, ItemKind};
use mizar_parser::Position;
use mizar_tools::fpc::{self, TextOut};
use mizar_tools::ptools;

enum Blk {
    Plain,
    Abs {
        kind: BlockKind,
        just_beg: Position,
        just_end: Position,
    },
    Rem {
        prev_pos: Position,
    },
}

enum Itm {
    Plain(ItemKind),
    Abs {
        kind: ItemKind,
        item_pos: Position,
        just_beg: Position,
        means_pos: Position,
        justified: bool,
        labeled: bool,
    },
}

struct Abs {
    blocks: Vec<Blk>,
    items: Vec<Itm>,
    edt: Option<TextOut>,
    ali: Option<TextOut>,
    something: bool,
    first_rem: Position,
    def_cnt: i32,
    theo_cnt: i32,
    sch_cnt: i32,
    demo: bool,
    id: String,
}

type P = Parser<Abs>;

fn pp(p: Position) -> String {
    format!("{} {} ", p.line, p.col)
}

impl Abs {
    fn edt(&mut self) -> &mut TextOut {
        self.edt.as_mut().expect("absedt: .edt closed")
    }
    fn delete_text(&mut self, s: Position, e: Position) {
        let t = format!("d{}{}\n", pp(s), pp(e));
        self.edt().write(t.as_bytes());
    }
    fn insert_line(&mut self, f: Position) {
        let t = format!("g{}\nl\n", pp(f));
        self.edt().write(t.as_bytes());
    }
    fn insert_text_at(&mut self, f: Position, text: &str) {
        let t = format!("g{}\ni{}\n", pp(f), text);
        self.edt().write(t.as_bytes());
    }
}

fn col(mut p: Position, d: i32) -> Position {
    p.col += d;
    p
}

/// CurPos with Col dec'ed by length(CurWord.Spelling)-1
fn word_beg(p: &P) -> Position {
    col(p.scan.cur_pos, -(p.scan.cur_word.spelling.len() as i32 - 1))
}

fn switch_off(p: &mut P) {
    let (cur, prev) = (p.scan.cur_pos, p.scan.prev_pos);
    let h = &mut p.hooks;
    if h.something {
        h.something = false;
        let fr = h.first_rem;
        if fr.line == cur.line {
            h.insert_line(fr);
        }
        if fr.line + 1 >= cur.line {
            h.insert_line(fr);
        }
        h.delete_text(fr, prev);
    }
}

fn abs_item_init(p: &mut P, kind: ItemKind) {
    let cur = p.scan.cur_pos;
    let next = col(cur, 1);
    switch_off(p);
    match kind {
        ItemKind::ItTheorem | ItemKind::ItAxiom => {
            p.hooks.theo_cnt += 1;
            let t = format!(" :: {}:{}", p.hooks.id, p.hooks.theo_cnt);
            p.hooks.insert_text_at(next, &t);
        }
        ItemKind::ItDefinition => p.hooks.first_rem = col(cur, 1),
        ItemKind::ItSchemeHead => {
            p.hooks.sch_cnt += 1;
            let n = p.hooks.sch_cnt;
            let lprev = col(p.scan.prev_pos, 1);
            let t = format!(" :: {}:sch {}", p.hooks.id, n);
            p.hooks.insert_text_at(lprev, &t);
            if lprev.line == cur.line {
                p.hooks.insert_line(lprev);
            }
            let mut l = p.scan.cur_word.spelling.clone();
            l.extend_from_slice(format!(" => {}:sch {}\n", p.hooks.id, n).as_bytes());
            p.hooks.ali.as_mut().expect("absedt: .ali closed").write(&l);
        }
        _ => {}
    }
    p.hooks.items.push(Itm::Abs {
        kind,
        item_pos: cur,
        just_beg: Position::default(),
        means_pos: Position::default(),
        justified: false,
        labeled: false,
    });
}

fn abs_block_init(p: &mut P, kind: BlockKind) {
    if kind == BlockKind::BlPublicScheme {
        switch_off(p);
    }
    p.hooks.blocks.push(Blk::Abs {
        kind,
        just_beg: Position::default(),
        just_end: Position::default(),
    });
}

fn top_abs_block(p: &mut P) -> Option<(BlockKind, &mut Position, &mut Position)> {
    match p.hooks.blocks.last_mut() {
        Some(Blk::Abs {
            kind,
            just_beg,
            just_end,
        }) => Some((*kind, just_beg, just_end)),
        _ => None,
    }
}

fn is_abs_item(p: &P) -> bool {
    matches!(p.hooks.items.last(), Some(Itm::Abs { .. }))
}

fn means(p: &mut P) {
    if !is_abs_item(p) {
        return;
    }
    let mp = col(p.scan.cur_pos, 1);
    let labeled = p.scan.ahead_word.kind == SY_COLON;
    let h = &mut p.hooks;
    h.def_cnt += 1;
    let t = format!(":: {}:def {}", h.id, h.def_cnt);
    h.insert_line(mp);
    h.insert_text_at(mp, &t);
    if let Some(Itm::Abs {
        means_pos,
        labeled: l,
        ..
    }) = h.items.last_mut()
    {
        *means_pos = mp;
        *l = labeled;
    }
}

fn start_definiens(p: &mut P) {
    if let Some(Itm::Abs { means_pos, .. }) = p.hooks.items.last() {
        if means_pos.line == p.scan.cur_pos.line {
            let b = word_beg(p);
            p.hooks.insert_line(b);
        }
    }
}

impl Hooks for Abs {
    const ADDITION: bool = false;

    fn block_pop(p: &mut P) {
        match p.hooks.blocks.last() {
            Some(Blk::Abs {
                kind,
                just_beg,
                just_end,
            }) => match kind {
                BlockKind::BlMain => {
                    if let Some(f) = p.hooks.edt.take() {
                        f.close();
                    }
                    if let Some(f) = p.hooks.ali.take() {
                        f.close();
                    }
                }
                BlockKind::BlDefinition | BlockKind::BlRegistration => switch_off(p),
                BlockKind::BlPublicScheme => {
                    let (b, e) = (*just_beg, *just_end);
                    p.hooks.delete_text(b, e);
                }
                _ => {}
            },
            Some(Blk::Rem { prev_pos }) => {
                let (b, e) = (*prev_pos, p.scan.cur_pos);
                p.hooks.delete_text(b, e);
            }
            Some(Blk::Plain) => {}
            None => panic!("RunTimeError(2141)"),
        }
        p.hooks.blocks.pop();
    }

    fn item_pop(p: &mut P) {
        if is_abs_item(p) {
            p.hooks.first_rem = col(p.scan.cur_pos, 1);
        }
        mizar_parser::errhan::progress(p.scan.cur_pos.line, p.err.error_nbr);
        p.hooks.items.pop().expect("RunTimeError(2142)");
    }

    fn create_item(p: &mut P, kind: ItemKind) {
        use ItemKind::*;
        if !matches!(p.hooks.blocks.last(), Some(Blk::Abs { .. })) {
            p.hooks.items.push(Itm::Plain(kind));
            return;
        }
        match kind {
            ItRegularStatement | ItCorrCond | ItCorrectness | ItConstantDefinition
            | ItPrivFuncDefinition | ItPrivPredDefinition | ItChoice | ItReconsider => {
                p.hooks.items.push(Itm::Plain(kind));
                p.hooks.something = true;
            }
            _ if p.hooks.demo => p.hooks.items.push(Itm::Plain(kind)),
            _ => abs_item_init(p, kind),
        }
    }

    fn create_block(p: &mut P, kind: BlockKind) {
        if !matches!(p.hooks.blocks.last(), Some(Blk::Abs { .. })) {
            p.hooks.blocks.push(Blk::Plain);
            return;
        }
        match kind {
            BlockKind::BlDefinition | BlockKind::BlRegistration | BlockKind::BlPublicScheme => {
                abs_block_init(p, kind)
            }
            BlockKind::BlProof => {
                let ik = match p.hooks.items.last() {
                    Some(Itm::Plain(k)) | Some(Itm::Abs { kind: k, .. }) => *k,
                    None => fpc::access_violation(3),
                };
                if matches!(
                    ik,
                    ItemKind::ItTheorem | ItemKind::ItProperty | ItemKind::ItPropertyRegistration
                ) {
                    let prev_pos = col(p.scan.prev_pos, 1);
                    p.hooks.blocks.push(Blk::Rem { prev_pos });
                } else {
                    p.hooks.blocks.push(Blk::Plain);
                }
            }
            _ => p.hooks.blocks.push(Blk::Plain),
        }
    }

    fn process_redefine(p: &mut P) {
        if top_abs_block(p).is_some() && p.scan.cur_word.kind == SY_REDEFINE {
            switch_off(p);
            p.hooks.first_rem = col(p.scan.cur_pos, 1);
        }
    }

    fn process_begin(p: &mut P) {
        if top_abs_block(p).is_some() {
            switch_off(p);
            p.hooks.first_rem = col(p.scan.cur_pos, 1);
        }
    }

    fn process_pragma(p: &mut P) {
        let Some((bk, _, _)) = top_abs_block(p) else {
            return;
        };
        switch_off(p);
        p.hooks.first_rem = Position {
            line: p.scan.cur_pos.line + 1,
            col: 1,
        };
        let (k, n) = canceled_pragma(&p.scan.cur_word.spelling, 0);
        let h = &mut p.hooks;
        match k {
            b'T' if bk == BlockKind::BlMain => h.theo_cnt += n,
            b'D' if matches!(bk, BlockKind::BlDefinition | BlockKind::BlMain) => h.def_cnt += n,
            b'S' if bk == BlockKind::BlMain => h.sch_cnt += n,
            _ => {}
        }
    }

    fn start_scheme_demonstration(p: &mut P) {
        if top_abs_block(p).is_some() {
            p.hooks.demo = true;
        }
    }

    fn finish_scheme_demonstration(p: &mut P) {
        let prev = p.scan.prev_pos;
        if let Some(Blk::Abs { just_end, .. }) = p.hooks.blocks.last_mut() {
            p.hooks.demo = false;
            *just_end = prev;
        }
    }

    fn process_label(p: &mut P) {
        if !is_abs_item(p) {
            return;
        }
        let s = &p.scan;
        let ib = word_beg(p);
        if s.cur_word.kind == IDENTIFIER && s.ahead_word.kind == SY_COLON {
            let (c, a) = (s.cur_pos, s.ahead_pos);
            if c.line != a.line {
                p.hooks.delete_text(ib, c);
                p.hooks.delete_text(a, a);
            } else {
                p.hooks.delete_text(ib, a);
            }
        }
    }

    fn start_theorem_body(p: &mut P) {
        if let Some(Itm::Abs { item_pos, .. }) = p.hooks.items.last() {
            if item_pos.line == p.scan.cur_pos.line {
                let b = word_beg(p);
                p.hooks.insert_line(b);
            }
        }
    }

    fn start_simple_justification(p: &mut P) {
        let prev = p.scan.prev_pos;
        if let Some(Itm::Abs {
            justified,
            just_beg,
            ..
        }) = p.hooks.items.last_mut()
        {
            *justified = true;
            *just_beg = prev;
        }
    }

    fn finish_simple_justification(p: &mut P) {
        let prev = p.scan.prev_pos;
        let mut del = None;
        if let Some(Itm::Abs {
            justified,
            just_beg,
            ..
        }) = p.hooks.items.last_mut()
        {
            if *justified && *just_beg != prev {
                just_beg.col += 1;
                del = Some(*just_beg);
            }
        }
        if let Some(b) = del {
            p.hooks.delete_text(b, prev);
        }
    }

    fn finish_scheme_declaration(p: &mut P) {
        if !is_abs_item(p) {
            return;
        }
        let jb = col(p.scan.prev_pos, 1);
        // AbsBlockPtr(gBlockPtr)^: the scheme's block
        if let Some((_, just_beg, _)) = top_abs_block(p) {
            *just_beg = jb;
        }
    }

    fn process_means(p: &mut P) {
        means(p)
    }

    fn process_equals(p: &mut P) {
        means(p)
    }

    fn process_definiens_label(p: &mut P) {
        let Some(Itm::Abs { labeled: true, .. }) = p.hooks.items.last() else {
            return;
        };
        let fc = p.scan.prev_pos;
        let (c, a) = (p.scan.cur_pos, p.scan.ahead_pos);
        if fc.line == a.line {
            p.hooks.delete_text(fc, a);
        } else if fc.line == c.line {
            p.hooks.delete_text(fc, c);
            p.hooks.delete_text(a, a);
        } else {
            let lb = word_beg(p);
            p.hooks.delete_text(fc, fc);
            p.hooks.delete_text(lb, a);
        }
    }

    fn start_definiens(p: &mut P) {
        start_definiens(p)
    }

    fn start_equals(p: &mut P) {
        start_definiens(p)
    }
}

fn main() {
    let mizfiles = ptools::init(Some("Editing Abstract"));
    ptools::init_exit_proc();
    let (a, o) = ptools::names(mizfiles);
    ptools::exam(&ptools::miz(&a));
    ptools::open_errors(&a);
    // InitArticle
    let edt = TextOut::rewrite(format!("{}.edt", a.miz_file_name).as_bytes(), 32768)
        .unwrap_or_else(|c| fpc::io_crash(c, 3));
    let ali = TextOut::rewrite(format!("{}.ali", a.miz_file_name).as_bytes(), 256)
        .unwrap_or_else(|c| fpc::io_crash(c, 3));
    let hooks = Abs {
        blocks: vec![Blk::Abs {
            kind: BlockKind::BlMain,
            just_beg: Position::default(),
            just_end: Position::default(),
        }],
        items: Vec::new(),
        edt: Some(edt),
        ali: Some(ali),
        something: false,
        first_rem: Position::default(),
        def_cnt: 0,
        theo_cnt: 0,
        sch_cnt: 0,
        demo: false,
        id: a.article_name.to_ascii_uppercase(),
    };
    init_display_line(&format!("Parsing {}", a.miz_file_name));
    ptools::exam(&format!("{}.dct", a.env_file_name));
    ptools::exam(&format!("{}.prf", a.env_file_name));
    ptools::set_progress();
    let p = ptools::parser(&a, &o, hooks, 3);
    p.parse();
    ptools::finish_scanning(&a, &p.scan);
    draw_errors_msg(p.err.error_nbr);
    finish_drawing();
    ptools::finish()
}

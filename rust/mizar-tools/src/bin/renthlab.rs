// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! renthlab: the theorems label editor (libtools/renthlab.dpr with
//! labelact.pas): the labels of theorems, definitions, lemmas and local
//! statements are renamed (Th\<n>, Def\<n>, Lm\<n>, A\<n>) with their
//! references, as edit commands in MizFileName.edt.

use mizar_kernel::runtime::console::{
    display_line, draw_errors_msg, finish_drawing, init_display_line,
};
use mizar_kernel::runtime::monitor;
use mizar_parser::hooks::Hooks;
use mizar_parser::mscanner::{IDENTIFIER, SY_COLON};
use mizar_parser::parser::Parser;
use mizar_parser::syntax::{BlockKind, ItemKind};
use mizar_parser::Position;
use mizar_tools::ptools::{self, EdtCollection};

/// ThLabelObj (LabelDescrObj's RefNbr is never read)
struct Label {
    ident: Vec<u8>,
    lab_rep: Vec<u8>,
}

struct Blk {
    kind: BlockKind,
    /// nLabMark: the height of gLab
    mark: usize,
}

#[derive(Default)]
struct ThLab {
    blocks: Vec<Blk>,
    items: Vec<ItemKind>,
    lab: Vec<Label>,
    def_lab: Vec<Label>,
    df: i32,
    th: i32,
    lm: i32,
    loc: i32,
    edt: EdtCollection,
    miz_file_name: String,
}

type P = Parser<ThLab>;

fn block_init(h: &mut ThLab, kind: BlockKind, line: i32, errs: i32) {
    display_line(line, errs);
    let prev_main = h.blocks.last().is_some_and(|b| b.kind == BlockKind::BlMain);
    // gLab.Mark before gLab.Init (blMain): the stack is empty then
    h.blocks.push(Blk {
        kind,
        mark: h.lab.len(),
    });
    match kind {
        BlockKind::BlDefinition => h.def_lab.clear(),
        BlockKind::BlMain => h.lab.clear(),
        _ => {}
    }
    if kind == BlockKind::BlMain {
        h.edt = EdtCollection::default();
        h.th = 0;
        h.lm = 0;
        h.df = 0;
        h.loc = 0;
    } else if prev_main {
        h.loc = 0;
    }
}

/// ThLabelObj.Init
fn new_label(p: &mut P, kind: ItemKind) -> Label {
    use ItemKind::*;
    let s = &p.scan;
    let ident = s.cur_word.spelling.clone();
    let cur = s.cur_pos;
    let lpos = Position {
        line: cur.line,
        col: cur.col - s.cur_word.spelling.len() as i32 + 1,
    };
    let h = &mut p.hooks;
    let main = h.blocks.last().is_some_and(|b| b.kind == BlockKind::BlMain);
    let rep = match kind {
        ItDefPred | ItDefFunc | ItDefMode | ItDefAttr => format!("Def{}", h.df),
        ItTheorem => format!("Th{}", h.th),
        ItRegularStatement | ItChoice if main => {
            h.lm += 1;
            format!("Lm{}", h.lm)
        }
        ItRegularStatement
        | ItChoice
        | ItDefinition
        | ItSchemeBlock
        | ItSchemeHead
        | ItGeneralization
        | ItLociDeclaration
        | ItExistentialAssumption
        | ItConclusion
        | ItCaseHead
        | ItSupposeHead
        | ItAssumption => {
            h.loc += 1;
            format!("A{}", h.loc)
        }
        _ => String::new(),
    };
    if !rep.is_empty() {
        h.edt.insert_d(lpos, cur);
        h.edt.insert_i(rep.as_bytes());
    }
    Label {
        ident,
        lab_rep: rep.into_bytes(),
    }
}

fn labelled(p: &P) -> bool {
    !p.hooks.items.is_empty()
        && p.scan.cur_word.kind == IDENTIFIER
        && p.scan.ahead_word.kind == SY_COLON
}

impl Hooks for ThLab {
    const ADDITION: bool = false;

    fn block_pop(p: &mut P) {
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
        let h = &mut p.hooks;
        let b = h.blocks.pop().expect("RunTimeError(2141)");
        if b.kind == BlockKind::BlMain && h.edt.count() > 0 {
            h.edt.store_edt(&h.miz_file_name);
        }
        h.lab.truncate(b.mark);
        match b.kind {
            BlockKind::BlDefinition => h.lab.append(&mut h.def_lab),
            BlockKind::BlMain => h.lab.clear(),
            _ => {}
        }
    }

    fn item_pop(p: &mut P) {
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
        p.hooks.items.pop().expect("RunTimeError(2142)");
    }

    fn create_item(p: &mut P, kind: ItemKind) {
        p.hooks.items.push(kind);
        if kind == ItemKind::ItCanceled {
            let n = p.scan.ahead_word.nr;
            let n = if n == 0 { 1 } else { n };
            let h = &mut p.hooks;
            if h.blocks.last().is_some_and(|b| b.kind == BlockKind::BlMain) {
                h.th += n;
            } else {
                h.df += n;
            }
        } else if kind == ItemKind::ItTheorem {
            p.hooks.th += 1;
        }
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
    }

    fn create_block(p: &mut P, kind: BlockKind) {
        let (l, e) = (p.scan.cur_pos.line, p.err.error_nbr);
        block_init(&mut p.hooks, kind, l, e);
    }

    fn process_means(p: &mut P) {
        if !p.hooks.items.is_empty() {
            p.hooks.df += 1;
        }
    }

    fn process_equals(p: &mut P) {
        if !p.hooks.items.is_empty() {
            p.hooks.df += 1;
        }
    }

    fn process_label(p: &mut P) {
        if labelled(p) {
            let k = *p.hooks.items.last().unwrap();
            let l = new_label(p, k);
            p.hooks.lab.push(l);
        }
    }

    fn process_definiens_label(p: &mut P) {
        if labelled(p) {
            let k = *p.hooks.items.last().unwrap();
            let l = new_label(p, k);
            p.hooks.def_lab.push(l);
        }
    }

    fn process_private_reference(p: &mut P) {
        if p.hooks.items.is_empty() {
            return;
        }
        let s = &p.scan;
        let h = &mut p.hooks;
        match h.lab.iter().rev().find(|l| l.ident == s.cur_word.spelling) {
            Some(l) => {
                if !l.lab_rep.is_empty() {
                    let cur = s.cur_pos;
                    let lpos = Position {
                        line: cur.line,
                        col: cur.col - s.cur_word.spelling.len() as i32 + 1,
                    };
                    let rep = l.lab_rep.clone();
                    h.edt.insert_d(lpos, cur);
                    h.edt.insert_i(&rep);
                }
            }
            None => {
                let c = s.cur_pos;
                p.err.error(c, 144);
            }
        }
    }
}

fn main() {
    let mizfiles = ptools::init(Some("Theorems Label Editor"));
    ptools::init_exit_proc();
    let (a, o) = ptools::names(mizfiles);
    ptools::exam(&ptools::miz(&a));
    ptools::open_errors(&a);
    init_display_line("Parsing");
    // InitArticle
    let mut hooks = ThLab {
        miz_file_name: a.miz_file_name.clone(),
        ..ThLab::default()
    };
    block_init(&mut hooks, BlockKind::BlMain, monitor::cur_pos().line, 0);
    ptools::exam(&format!("{}.dct", a.env_file_name));
    ptools::set_progress();
    let p = ptools::parser(&a, &o, hooks, 3);
    p.parse();
    ptools::finish_scanning(&a, &p.scan);
    display_line(p.scan.cur_pos.line, p.err.error_nbr);
    draw_errors_msg(p.err.error_nbr);
    finish_drawing();
    ptools::finish()
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! chklab: the irrelevant label detector (usrtools/chklab.dpr with
//! irlabact.pas): a label that is never referred to is error 601 and its
//! deletion goes to MizFileName.edt.

use mizar_kernel::runtime::console::{
    display_line, draw_errors_msg, finish_drawing, init_display_line, out,
};
use mizar_kernel::runtime::monitor;
use mizar_parser::hooks::Hooks;
use mizar_parser::mscanner::{IDENTIFIER, SY_COLON};
use mizar_parser::parser::Parser;
use mizar_parser::syntax::{BlockKind, ItemKind};
use mizar_parser::Position;
use mizar_tools::ptools::{self, EdtCollection};

/// MaxLabNbr (kernel/limits.pas)
const MAX_LAB_NBR: usize = 3000;

#[derive(Clone)]
struct Label {
    name: Vec<u8>,
    lab_pos: Position,
    beg: Position,
    end: Position,
    /// RefNbr: a Word
    refs: u16,
}

struct Blk {
    kind: BlockKind,
    lab_nbr: usize,
}

struct IrrLab {
    blocks: Vec<Blk>,
    items: Vec<ItemKind>,
    labs: Vec<Label>,
    def_labs: Vec<Label>,
    irr: i32,
    edt: EdtCollection,
    miz_file_name: String,
}

type P = Parser<IrrLab>;

/// IncIndex(n, LabIndex)
fn inc_index(n: usize) {
    if n >= MAX_LAB_NBR {
        panic!("OverflowError 913");
    }
}

fn short(s: &[u8]) -> Vec<u8> {
    s[..s.len().min(255)].to_vec()
}

fn block_init(h: &mut IrrLab, kind: BlockKind, line: i32, errs: i32) {
    display_line(line, errs);
    let lab_nbr = h.labs.len();
    match kind {
        BlockKind::BlDefinition => h.def_labs.clear(),
        BlockKind::BlMain => {
            h.irr = 0;
            h.labs.clear();
            h.edt = EdtCollection::default();
        }
        _ => {}
    }
    h.blocks.push(Blk {
        kind,
        lab_nbr: if kind == BlockKind::BlMain {
            0
        } else {
            lab_nbr
        },
    });
}

fn label(p: &P, beg: Position) -> Label {
    Label {
        name: short(&p.scan.cur_word.spelling),
        lab_pos: p.scan.cur_pos,
        beg,
        end: p.scan.ahead_pos,
        refs: 0,
    }
}

impl Hooks for IrrLab {
    const ADDITION: bool = false;

    fn block_pop(p: &mut P) {
        let b = p.hooks.blocks.pop().expect("RunTimeError(2141)");
        for i in b.lab_nbr..p.hooks.labs.len() {
            if p.hooks.labs[i].refs == 0 {
                let (lp, bp, ep) = (
                    p.hooks.labs[i].lab_pos,
                    p.hooks.labs[i].beg,
                    p.hooks.labs[i].end,
                );
                p.err.error(lp, 601);
                p.hooks.irr += 1;
                p.hooks.edt.insert_d(bp, ep);
            }
        }
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
        let h = &mut p.hooks;
        h.labs.truncate(b.lab_nbr);
        match b.kind {
            BlockKind::BlDefinition => {
                for i in 0..h.def_labs.len() {
                    inc_index(h.labs.len());
                    let l = h.def_labs[i].clone();
                    h.labs.push(l);
                }
            }
            BlockKind::BlMain if h.irr > 0 => {
                h.edt.store_edt(&h.miz_file_name);
            }
            _ => {}
        }
    }

    fn item_pop(p: &mut P) {
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
        p.hooks.items.pop().expect("RunTimeError(2142)");
    }

    fn create_item(p: &mut P, kind: ItemKind) {
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
        p.hooks.items.push(kind);
    }

    fn create_block(p: &mut P, kind: BlockKind) {
        let (l, e) = (p.scan.cur_pos.line, p.err.error_nbr);
        block_init(&mut p.hooks, kind, l, e);
    }

    fn process_label(p: &mut P) {
        if p.hooks.items.is_empty() {
            return;
        }
        if p.scan.cur_word.kind == IDENTIFIER && p.scan.ahead_word.kind == SY_COLON {
            inc_index(p.hooks.labs.len());
            let name_len = short(&p.scan.cur_word.spelling).len() as i32;
            let beg = Position {
                line: p.scan.cur_pos.line,
                col: p.scan.cur_pos.col - name_len + 1,
            };
            let l = label(p, beg);
            p.hooks.labs.push(l);
        }
    }

    fn process_definiens_label(p: &mut P) {
        if p.hooks.items.is_empty() {
            return;
        }
        if p.scan.cur_word.kind == IDENTIFIER && p.scan.ahead_word.kind == SY_COLON {
            inc_index(p.hooks.def_labs.len());
            let l = label(p, p.scan.prev_pos);
            p.hooks.def_labs.push(l);
        }
    }

    fn process_private_reference(p: &mut P) {
        if p.hooks.items.is_empty() {
            return;
        }
        let s = short(&p.scan.cur_word.spelling);
        if let Some(l) = p.hooks.labs.iter_mut().rev().find(|l| l.name == s) {
            l.refs = l.refs.wrapping_add(1);
            return;
        }
        let c = p.scan.cur_pos;
        p.err.error(c, 144);
    }
}

fn main() {
    let mizfiles = ptools::init(Some("Irrelevant Label Detector"));
    ptools::init_exit_proc();
    let (a, o) = ptools::names(mizfiles);
    ptools::exam(&ptools::miz(&a));
    ptools::open_errors(&a);
    // InitArticle (DisplayLine before InitDisplayLine: nothing)
    let mut hooks = IrrLab {
        blocks: Vec::new(),
        items: Vec::new(),
        labs: Vec::new(),
        def_labs: Vec::new(),
        irr: 0,
        edt: EdtCollection::default(),
        miz_file_name: a.miz_file_name.clone(),
    };
    block_init(&mut hooks, BlockKind::BlMain, monitor::cur_pos().line, 0);
    init_display_line("Parsing");
    ptools::exam(&format!("{}.dct", a.env_file_name));
    ptools::set_progress();
    let p = ptools::parser(&a, &o, hooks, 3);
    p.parse();
    ptools::finish_scanning(&a, &p.scan);
    let irr = p.hooks.irr;
    p.err.error_nbr -= irr;
    if irr == 1 {
        out("**** One Irrelevant Label Found ****\n");
    } else if irr > 1 {
        out(&format!("**** {irr} Irrelevant Labels Found ****\n"));
    }
    draw_errors_msg(p.err.error_nbr);
    finish_drawing();
    ptools::finish()
}

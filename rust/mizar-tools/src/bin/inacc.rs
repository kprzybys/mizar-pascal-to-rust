// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! inacc: the inaccessible items detector (usrtools/inacc.dpr with
//! inaccact.pas): statements not used later (errors 610/611, 612/613 for
//! a choice, 603 for its linkage) and their deletion in MizFileName.edt.

use mizar_kernel::runtime::console::{
    display_line, draw_errors_msg, finish_drawing, init_display_line, out,
};
use mizar_kernel::runtime::monitor;
use mizar_parser::hooks::Hooks;
use mizar_parser::mscanner::{IDENTIFIER, SY_COLON, SY_HENCE, SY_SUCH, SY_THEN};
use mizar_parser::parser::Parser;
use mizar_parser::syntax::{BlockKind, ItemKind};
use mizar_parser::Position;
use mizar_tools::ptools::{self, sorted_insert, EdtCollection};

#[derive(Default)]
struct Blk {
    main: bool,
    linked: bool,
    pending: bool,
    removing: bool,
    pragma_occ: bool,
    start: Position,
    last: Position,
    finish: Position,
    pragma_pos: Position,
}

struct Itm {
    kind: ItemKind,
    item_pos: Position,
    labelled: bool,
}

#[derive(Default)]
struct Inacc {
    blocks: Vec<Blk>,
    items: Vec<Itm>,
    inacc: Vec<(Position, i32)>,
    def_removing: bool,
    def_pos: Position,
    such_pos: Position,
    link_prev: Position,
    beg_link: Position,
    end_link: Position,
    such_occ: bool,
    lab_nbr: i32,
    items_nbr: i32,
    link_nbr: i32,
    miz_file_name: String,
}

type P = Parser<Inacc>;

fn ins(h: &mut Inacc, pos: Position, code: i32) {
    sorted_insert(&mut h.inacc, (pos, code), |e| e.0);
}

fn top(p: &mut P) -> &mut Blk {
    p.hooks.blocks.last_mut().expect("inacc: no block")
}

/// InaccBlockObj.RemoveItems of the current block
fn remove_items(p: &mut P) {
    if !top(p).removing {
        return;
    }
    p.hooks.items_nbr += 1;
    let b = top(p);
    b.start.col += 1;
    let (s, f) = (b.start, b.finish);
    p.err.error(s, 610);
    p.err.error(f, 611);
    ins(&mut p.hooks, s, 0);
    ins(&mut p.hooks, f, 1);
    let b = top(p);
    b.removing = false;
    b.pending = false;
}

/// nFinishPos:=nLastPos; nPendingRemoving:=false; RemoveItems, or
/// nItemsRemoving:=false
fn finish_pending(p: &mut P) {
    let b = top(p);
    if b.pending {
        b.finish = b.last;
        b.pending = false;
        remove_items(p);
    } else {
        b.removing = false;
    }
}

fn block_init(h: &mut Inacc, kind: BlockKind, line: i32, errs: i32) {
    let main = kind == BlockKind::BlMain;
    h.blocks.push(Blk {
        main,
        ..Blk::default()
    });
    if main {
        h.items_nbr = 0;
        h.link_nbr = 0;
        h.inacc.clear();
    }
    display_line(line, errs);
}

fn save_edt_file(h: &mut Inacc) {
    let mut depth = 0;
    let mut kept = Vec::new();
    for &(pos, code) in &h.inacc {
        if code == 0 {
            if depth <= 0 {
                kept.push((pos, code));
            }
            depth += 1;
        } else {
            depth -= 1;
            if depth <= 0 {
                kept.push((pos, code));
            }
        }
    }
    let mut edt = EdtCollection::default();
    let mut lpos = Position::default();
    for (pos, code) in kept {
        if code == 0 {
            lpos = pos;
        } else {
            edt.insert_d(lpos, pos);
        }
    }
    if edt.count() > 0 {
        edt.store_edt(&h.miz_file_name);
    }
    h.inacc.clear();
}

impl Hooks for Inacc {
    const ADDITION: bool = false;

    fn block_pop(p: &mut P) {
        remove_items(p);
        let b = p.hooks.blocks.pop().expect("RunTimeError(2141)");
        if b.main && !p.hooks.inacc.is_empty() {
            save_edt_file(&mut p.hooks);
        }
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
    }

    fn item_pop(p: &mut P) {
        let it = p.hooks.items.pop().expect("RunTimeError(2142)");
        let cur = p.scan.cur_pos;
        match it.kind {
            ItemKind::ItRegularStatement => {
                let lp = p.hooks.link_prev;
                let b = top(p);
                if b.linked {
                    if it.labelled {
                        finish_pending(p);
                    } else if b.removing {
                        b.finish = cur;
                    } else {
                        b.start = lp;
                        if b.pragma_occ {
                            b.start = Position {
                                line: b.pragma_pos.line + 1,
                                col: 0,
                            };
                        }
                        b.finish = cur;
                        b.removing = true;
                        b.pending = false;
                    }
                } else if it.labelled {
                    remove_items(p);
                } else {
                    if b.removing {
                        b.pending = true;
                        b.last = b.finish;
                    } else {
                        b.start = it.item_pos;
                        if b.pragma_occ {
                            b.start = Position {
                                line: b.pragma_pos.line + 1,
                                col: 0,
                            };
                        }
                        b.removing = true;
                    }
                    b.finish = cur;
                }
            }
            ItemKind::ItDefinition => {
                if p.hooks.def_removing {
                    let dp = p.hooks.def_pos;
                    let b = top(p);
                    if b.removing {
                        b.pending = true;
                        b.last = b.finish;
                    } else {
                        b.start = dp;
                        b.removing = true;
                    }
                    b.finish = cur;
                } else {
                    remove_items(p);
                }
            }
            ItemKind::ItChoice => {
                if p.hooks.such_occ && p.hooks.lab_nbr == 0 {
                    remove_items(p);
                    if top(p).linked {
                        let (bl, el) = (p.hooks.beg_link, p.hooks.end_link);
                        p.err.error(bl, 603);
                        p.hooks.link_nbr += 1;
                        ins(&mut p.hooks, bl, 0);
                        ins(&mut p.hooks, el, 1);
                    }
                    p.hooks.items_nbr += 1;
                    let sp = p.hooks.such_pos;
                    p.err.error(sp, 612);
                    let lpos = Position {
                        line: cur.line,
                        col: cur.col - 1,
                    };
                    p.err.error(lpos, 613);
                    ins(&mut p.hooks, sp, 0);
                    ins(&mut p.hooks, lpos, 1);
                } else if top(p).linked {
                    finish_pending(p);
                } else {
                    remove_items(p);
                }
            }
            _ => {}
        }
        let b = top(p);
        b.linked = false;
        b.pragma_occ = false;
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
    }

    fn create_item(p: &mut P, kind: ItemKind) {
        use ItemKind::*;
        let prev = p.scan.prev_pos;
        p.hooks.items.push(Itm {
            kind,
            item_pos: prev,
            labelled: false,
        });
        p.hooks.lab_nbr = 0;
        p.hooks.such_occ = false;
        match kind {
            ItRegularStatement | ItChoice => {}
            _ if top(p).linked => finish_pending(p),
            ItDefinition => {
                p.hooks.def_removing = true;
                p.hooks.def_pos = prev;
            }
            ItDefPred
            | ItDefFunc
            | ItDefMode
            | ItDefAttr
            | ItDefStruct
            | ItCluster
            | ItIdentify
            | ItReduction
            | ItPropertyRegistration
            | ItAttrAntonym
            | ItAttrSynonym
            | ItFuncNotation
            | ItModeNotation
            | ItPredSynonym
            | ItPredAntonym => {
                p.hooks.def_removing = false;
                remove_items(p);
            }
            _ => remove_items(p),
        }
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
    }

    fn create_block(p: &mut P, kind: BlockKind) {
        let (l, e) = (p.scan.cur_pos.line, p.err.error_nbr);
        block_init(&mut p.hooks, kind, l, e);
    }

    fn finish_fixed_variables(p: &mut P) {
        if p.hooks.items.is_empty() {
            return;
        }
        p.hooks.such_pos = Position {
            line: p.scan.prev_pos.line,
            col: p.scan.prev_pos.col + 1,
        };
        p.hooks.such_occ = p.scan.cur_word.kind == SY_SUCH;
    }

    fn process_label(p: &mut P) {
        let l = p.scan.cur_word.kind == IDENTIFIER && p.scan.ahead_word.kind == SY_COLON;
        if let Some(it) = p.hooks.items.last_mut() {
            it.labelled = l;
            if l {
                p.hooks.lab_nbr += 1;
            }
        }
    }

    fn process_pragma(p: &mut P) {
        let c = p.scan.cur_pos;
        let b = top(p);
        b.pragma_occ = true;
        b.pragma_pos = c;
        p.hooks.def_removing = false;
        remove_items(p);
    }

    fn process_link(p: &mut P) {
        let s = &p.scan;
        let linked = s.cur_word.kind == SY_HENCE || s.cur_word.kind == SY_THEN;
        let h = &mut p.hooks;
        h.link_prev = s.prev_pos;
        h.beg_link = Position {
            line: s.cur_pos.line,
            col: s.cur_pos.col - s.cur_word.spelling.len() as i32 + 1,
        };
        h.end_link = Position {
            line: s.ahead_pos.line,
            col: s.ahead_pos.col - s.ahead_word.spelling.len() as i32,
        };
        h.blocks.last_mut().expect("inacc: no block").linked = linked;
    }
}

fn main() {
    let mizfiles = ptools::init(Some("Inaccessible Items Detector"));
    ptools::init_exit_proc();
    let (a, o) = ptools::names(mizfiles);
    ptools::exam(&ptools::miz(&a));
    ptools::open_errors(&a);
    init_display_line("Parsing");
    // InitArticle
    let mut hooks = Inacc {
        miz_file_name: a.miz_file_name.clone(),
        ..Inacc::default()
    };
    block_init(&mut hooks, BlockKind::BlMain, monitor::cur_pos().line, 0);
    ptools::exam(&format!("{}.dct", a.env_file_name));
    ptools::set_progress();
    let p = ptools::parser(&a, &o, hooks, 3);
    p.parse();
    ptools::finish_scanning(&a, &p.scan);
    out("\n");
    let (items, links) = (p.hooks.items_nbr, p.hooks.link_nbr);
    p.err.error_nbr -= items * 2 + links;
    if items == 1 {
        out("**** One Inaccessible Item Found ****\n");
    } else if items > 1 {
        out(&format!("**** {items} Inaccessible Items Found ****\n"));
    }
    if links == 1 {
        out("**** One Inaccessible Linkage Found ****\n");
    } else if links > 1 {
        out(&format!("**** {links} Inaccessible Linkages Found ****\n"));
    }
    draw_errors_msg(p.err.error_nbr);
    finish_drawing();
    ptools::finish()
}

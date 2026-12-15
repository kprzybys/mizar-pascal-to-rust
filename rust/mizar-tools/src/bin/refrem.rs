// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! refrem: the irrelevant references editor (libtools/refrem.dpr with
//! rpremact.pas): the errors 602 (irrelevant premise) and 603 (irrelevant
//! linkage) of MizFileName.$er become the deletions of MizFileName.edt.

use mizar_kernel::runtime::console::{
    display_line, draw_article_name, draw_errors_msg, draw_message, finish_drawing,
    init_display_line,
};
use mizar_kernel::runtime::monitor;
use mizar_parser::hooks::Hooks;
use mizar_parser::mscanner::{
    Token, REFERENCE_SORT, SY_BY, SY_DEF_REF, SY_HENCE, SY_SEMICOLON, SY_THEN,
};
use mizar_parser::parser::Parser;
use mizar_parser::syntax::{BlockKind, ItemKind};
use mizar_parser::Position;
use mizar_tools::fpc;
use mizar_tools::ptools::{self, EdtCollection, ErrorsCollection};

/// RefDes
struct RefDes {
    prev: Position,
    curr: Position,
    irr: bool,
    word: Token,
}

#[derive(Default)]
struct LinkPos {
    prev: Position,
    curr: Position,
    ahead: Position,
}

struct RPrem {
    items: Vec<ItemKind>,
    blocks: usize,
    errs: ErrorsCollection,
    edt: EdtCollection,
    /// LibrRef: (generation of JustDes, index)
    libr_ref: Option<(u64, usize)>,
    libr_ref_nbr: i32,
    libr_irr_ref_nbr: i32,
    prem_nbr: i32,
    irr_prem_nbr: i32,
    linked: bool,
    link: LinkPos,
    just: Vec<RefDes>,
    just_gen: u64,
    miz_file_name: String,
}

type P = Parser<RPrem>;

impl RPrem {
    fn clear_just(&mut self) {
        self.just.clear();
        self.just_gen += 1;
    }
}

fn ref_des(p: &P) -> RefDes {
    RefDes {
        prev: p.scan.prev_pos,
        curr: p.scan.cur_pos,
        irr: false,
        word: p.scan.cur_word.clone(),
    }
}

/// CurError at CurPos: checked to be `code` (else the message and Halt(1))
fn at_cur_error(p: &mut P, pos: Position, msg1: &str, msg2: &str) -> bool {
    match p.hooks.errs.cur_error {
        Some((ep, code)) if ep == pos => {
            if code != 602 {
                draw_message(msg1, msg2);
                monitor::halt(Some(&p.err), 1);
            }
            true
        }
        _ => false,
    }
}

fn just(p: &P, i: i64) -> &RefDes {
    match usize::try_from(i).ok().and_then(|i| p.hooks.just.get(i)) {
        Some(r) => r,
        None => fpc::access_violation(2),
    }
}

impl Hooks for RPrem {
    const ADDITION: bool = false;

    fn block_pop(p: &mut P) {
        if p.hooks.blocks == 0 {
            panic!("RunTimeError(2141)");
        }
        p.hooks.blocks -= 1;
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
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

    fn create_block(p: &mut P, _kind: BlockKind) {
        display_line(p.scan.cur_pos.line, p.err.error_nbr);
        p.hooks.blocks += 1;
        p.hooks.linked = false;
    }

    fn process_link(p: &mut P) {
        let s = &p.scan;
        let h = &mut p.hooks;
        h.linked = s.cur_word.kind == SY_THEN || s.cur_word.kind == SY_HENCE;
        h.link = LinkPos {
            prev: s.prev_pos,
            curr: s.cur_pos,
            ahead: Position {
                line: s.ahead_pos.line,
                col: s.ahead_pos.col - s.ahead_word.spelling.len() as i32,
            },
        };
    }

    fn process_def(p: &mut P) {
        if p.hooks.items.is_empty() {
            return;
        }
        if p.scan.cur_word.kind == REFERENCE_SORT && p.scan.cur_word.nr == SY_DEF_REF {
            let r = ref_des(p);
            p.hooks.just.push(r);
        }
    }

    fn process_theorem_number(p: &mut P) {
        if p.hooks.items.is_empty() {
            return;
        }
        p.hooks.prem_nbr += 1;
        p.hooks.libr_ref_nbr += 1;
        let mut r = ref_des(p);
        let c = p.scan.cur_pos;
        if at_cur_error(p, c, "Wrong error number,", "Error #602 expected") {
            r.irr = true;
            let n = p.hooks.just.len() as i64;
            let last = just(p, n - 1);
            if last.word.kind == REFERENCE_SORT && last.word.nr == SY_DEF_REF {
                p.hooks.just[(n - 1) as usize].irr = true;
            }
            p.hooks.irr_prem_nbr += 1;
            p.hooks.libr_irr_ref_nbr += 1;
            p.hooks.errs.get_error();
        }
        p.hooks.just.push(r);
    }

    fn start_library_references(p: &mut P) {
        if p.hooks.items.is_empty() {
            return;
        }
        let r = ref_des(p);
        let h = &mut p.hooks;
        h.just.push(r);
        h.libr_ref = Some((h.just_gen, h.just.len() - 1));
        h.libr_ref_nbr = 0;
        h.libr_irr_ref_nbr = 0;
    }

    fn finish_the_library_references(p: &mut P) {
        if p.hooks.items.is_empty() {
            return;
        }
        let h = &mut p.hooks;
        if h.libr_ref_nbr == h.libr_irr_ref_nbr {
            match h.libr_ref {
                Some((g, i)) if g == h.just_gen => h.just[i].irr = true,
                // a freed RefDes (JustDes done since)
                Some(_) => {}
                None => fpc::access_violation(2),
            }
        }
    }

    fn process_private_reference(p: &mut P) {
        if p.hooks.items.is_empty() {
            return;
        }
        let mut r = ref_des(p);
        p.hooks.prem_nbr += 1;
        let c = p.scan.cur_pos;
        if at_cur_error(p, c, "Wrong error number", "Error #602 expected") {
            r.irr = true;
            p.hooks.irr_prem_nbr += 1;
            p.hooks.errs.get_error();
        }
        p.hooks.just.push(r);
    }

    fn start_simple_justification(p: &mut P) {
        let Some(&kind) = p.hooks.items.last() else {
            return;
        };
        p.hooks.prem_nbr = 0;
        p.hooks.irr_prem_nbr = 0;
        p.hooks.clear_just();
        let by = p.scan.cur_word.kind == SY_BY;
        let jp = if by { p.scan.cur_pos } else { p.scan.prev_pos };
        if let Some((ep, code)) = p.hooks.errs.cur_error {
            if ep == jp {
                if code != 603 || !p.hooks.linked {
                    draw_message("Wrong error numer", "Linkage expected");
                    p.hooks.edt.store_edt(&p.hooks.miz_file_name);
                    monitor::halt(Some(&p.err), 1);
                }
                let h = &mut p.hooks;
                let l = &h.link;
                if kind == ItemKind::ItConclusion {
                    let lp = Position {
                        line: l.curr.line,
                        col: l.curr.col - 4,
                    };
                    let c = l.curr;
                    h.edt.insert_d(lp, c);
                    h.edt.insert_i(b"thus");
                } else if l.curr.line < l.ahead.line {
                    let lp = Position {
                        line: l.prev.line,
                        col: l.prev.col + 1,
                    };
                    let c = l.curr;
                    h.edt.insert_d(lp, c);
                } else {
                    let lp = Position {
                        line: l.curr.line,
                        col: l.curr.col - 3,
                    };
                    let a = l.ahead;
                    h.edt.insert_d(lp, a);
                }
                h.errs.get_error();
            }
        }
        if by {
            let r = ref_des(p);
            p.hooks.just.push(r);
        }
    }

    fn finish_simple_justification(p: &mut P) {
        if p.hooks.items.is_empty() {
            return;
        }
        let r = ref_des(p);
        p.hooks.just.push(r);
        if p.hooks.irr_prem_nbr > 0 {
            let mut irr: i64 = p.hooks.just.iter().filter(|r| r.irr).count() as i64;
            let count = p.hooks.just.len() as i64;
            let semi = p.scan.cur_word.kind == SY_SEMICOLON;
            let end_of_just = if semi {
                Position {
                    line: p.scan.cur_pos.line,
                    col: p.scan.cur_pos.col - 1,
                }
            } else {
                p.scan.prev_pos
            };
            if p.hooks.prem_nbr == p.hooks.irr_prem_nbr {
                let pr = just(p, 0).prev;
                let b = Position {
                    line: pr.line,
                    col: pr.col + 1,
                };
                p.hooks.edt.insert_d(b, end_of_just);
            } else {
                let mut beg: i64 = 1;
                loop {
                    while beg < count - 1 && !just(p, beg).irr {
                        beg += 1;
                    }
                    let mut rn = beg + 1;
                    irr -= 1;
                    while rn < count && just(p, rn).irr {
                        rn += 1;
                        irr -= 1;
                    }
                    let (b, e);
                    if beg == 1 {
                        let r1 = just(p, 1);
                        b = Position {
                            line: r1.curr.line,
                            col: r1.curr.col - r1.word.spelling.len() as i32 + 1,
                        };
                        e = just(p, rn).prev;
                    } else if rn >= count - 1 {
                        b = just(p, beg).prev;
                        e = end_of_just;
                    } else {
                        let pr = just(p, beg).prev;
                        b = Position {
                            line: pr.line,
                            col: pr.col + 1,
                        };
                        e = just(p, rn).prev;
                    }
                    p.hooks.edt.insert_d(b, e);
                    beg = rn;
                    if irr == 0 {
                        break;
                    }
                }
            }
        }
        p.hooks.clear_just();
    }
}

fn main() {
    let mizfiles = ptools::init(Some("Irrelevant References Editor"));
    let (a, o) = ptools::names(mizfiles);
    ptools::init_exit_proc();
    ptools::exam(&ptools::miz(&a));
    draw_article_name(&ptools::miz(&a));
    ptools::open_errors(&a);
    let errs = ErrorsCollection::read_errors(&format!("{}.$er", a.miz_file_name), 2);
    if errs.items.is_empty() {
        monitor::halt(Some(ptools::errors()), 0);
    }
    let hooks = RPrem {
        items: Vec::new(),
        blocks: 1,
        errs,
        edt: EdtCollection::default(),
        libr_ref: None,
        libr_ref_nbr: 0,
        libr_irr_ref_nbr: 0,
        prem_nbr: 0,
        irr_prem_nbr: 0,
        linked: false,
        link: LinkPos::default(),
        just: Vec::new(),
        just_gen: 0,
        miz_file_name: a.miz_file_name.clone(),
    };
    init_display_line("Parser  ");
    ptools::exam(&format!("{}.dct", a.env_file_name));
    ptools::set_progress();
    let p = ptools::parser(&a, &o, hooks, 3);
    p.parse();
    ptools::finish_scanning(&a, &p.scan);
    if !p.hooks.errs.eof_errors() {
        draw_message("Internal error", "There are some unused errors");
    }
    p.hooks.edt.store_edt(&a.miz_file_name);
    finish_drawing();
    draw_errors_msg(p.err.error_nbr);
    finish_drawing();
    ptools::finish()
}

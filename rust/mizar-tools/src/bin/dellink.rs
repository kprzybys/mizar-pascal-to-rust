// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! dellink: the delinker (libtools/dellink.dpr): every statement gets a
//! label R\<n>, the linkages (then, hence) become references to them; the
//! edit commands go to MizFileName.edt.

use mizar_kernel::runtime::console::{finish_drawing, init_display_line};
use mizar_kernel::runtime::empty_parameter_list;
use mizar_parser::hooks::Hooks;
use mizar_parser::mscanner::{
    SY_BY, SY_COLON, SY_DOT_EQUALS, SY_HENCE, SY_HEREBY, SY_SEMICOLON, SY_THEN,
};
use mizar_parser::parser::Parser;
use mizar_parser::syntax::{BlockKind, ItemKind};
use mizar_tools::fpc::{self, TextOut};
use mizar_tools::ptools;

/// arrLab: Array[1..10000] of LabLevel (no range checks)
const MAX_LAB: usize = 10000;

/// arrLab\[indexLab].Lab:=... past the array: the AnsiString assignment
/// releases the garbage that follows arrLab (quirk: an access violation,
/// the unflushed part of the .edt is lost)
fn check_lab(idx: usize) {
    if idx > MAX_LAB {
        fpc::access_violation(14);
    }
}

/// LabLevel
struct LabLevel {
    lab: Vec<u8>,
    lev: i32,
    is_def: bool,
}

struct DelLink {
    blocks: Vec<BlockKind>,
    items: usize,
    edt: Option<TextOut>,
    /// arrLab[1..indexLab]
    labs: Vec<LabLevel>,
    index_then: i32,
    cur_level: i32,
    del_link: bool,
    del_link_hence: bool,
    miz_file_name: String,
}

type P = Parser<DelLink>;

impl DelLink {
    fn w(&mut self, s: &[u8]) {
        self.edt.as_mut().expect("dellink: .edt closed").write(s);
    }
    fn wl(&mut self, s: String) {
        self.w(s.as_bytes());
    }
    fn block_init(&mut self, kind: BlockKind) {
        self.blocks.push(kind);
        if kind == BlockKind::BlMain {
            let n = format!("{}.edt", self.miz_file_name);
            self.edt =
                Some(TextOut::rewrite(n.as_bytes(), 256).unwrap_or_else(|c| fpc::io_crash(c, 3)));
        }
        self.cur_level += 1;
    }
    /// for i:=indexLab downto 1 do if curLevel>=arrLab\[i].Lev then indexThen:=i
    fn find_then(&mut self) {
        if let Some(i) = self.labs.iter().rposition(|l| self.cur_level >= l.lev) {
            self.index_then = i as i32 + 1;
        }
    }
}

/// CurPos.Col-length(CurWord.Spelling)+1
fn beg_col(p: &P) -> i32 {
    p.scan.cur_pos.col - p.scan.cur_word.spelling.len() as i32 + 1
}

impl Hooks for DelLink {
    const ADDITION: bool = false;

    fn block_pop(p: &mut P) {
        let h = &mut p.hooks;
        let k = *h.blocks.last().expect("RunTimeError(2141)");
        h.cur_level -= 1;
        if k == BlockKind::BlCase || k == BlockKind::BlSuppose {
            if let Some(l) = h.labs.last_mut() {
                l.lev -= 1;
            }
        }
        if k == BlockKind::BlMain {
            if let Some(f) = h.edt.take() {
                f.close();
            }
        }
        h.blocks.pop();
    }

    fn item_pop(p: &mut P) {
        mizar_parser::errhan::progress(p.scan.cur_pos.line, p.err.error_nbr);
        p.hooks.items = p.hooks.items.checked_sub(1).expect("RunTimeError(2142)");
    }

    fn create_item(p: &mut P, _kind: ItemKind) {
        p.hooks.items += 1;
    }

    fn create_block(p: &mut P, kind: BlockKind) {
        p.hooks.block_init(kind);
    }

    fn process_label(p: &mut P) {
        if p.hooks.items == 0 {
            return;
        }
        let s = &p.scan;
        let (c, a, pr) = (s.cur_pos, s.ahead_pos, s.prev_pos);
        let bc = beg_col(p);
        let h = &mut p.hooks;
        let idx = h.labs.len() + 1;
        check_lab(idx);
        let lev = h.cur_level;
        if s.ahead_word.kind == SY_COLON {
            h.labs.push(LabLevel {
                lab: s.cur_word.spelling.clone(),
                lev,
                is_def: false,
            });
            h.wl(format!("d{} {} {} {}\n", c.line, bc, a.line, a.col));
            h.wl(format!("iR{idx}:\n"));
        } else if s.cur_word.kind == SY_HEREBY {
            h.labs.push(LabLevel {
                lab: b"0".to_vec(),
                lev,
                is_def: false,
            });
            h.wl(format!("d{} {} {} {}\n", c.line, bc, c.line, c.col));
            h.wl(format!("ithus R{idx}: now\n"));
        } else {
            h.labs.push(LabLevel {
                lab: b"0".to_vec(),
                lev,
                is_def: false,
            });
            h.wl(format!("g{} {}\n", c.line, bc));
            if c.line == pr.line && bc - 1 == pr.col && !(h.del_link && !h.del_link_hence) {
                h.wl(format!("i R{idx}: \n"));
            } else {
                h.wl(format!("iR{idx}: \n"));
            }
        }
    }

    fn process_definiens_label(p: &mut P) {
        if p.hooks.items == 0 {
            return;
        }
        let s = &p.scan;
        let (c, a) = (s.cur_pos, s.ahead_pos);
        let bc = beg_col(p);
        let h = &mut p.hooks;
        let idx = h.labs.len() + 1;
        check_lab(idx);
        let lev = h.cur_level - 1;
        if s.ahead_word.kind == SY_COLON {
            h.labs.push(LabLevel {
                lab: s.cur_word.spelling.clone(),
                lev,
                is_def: true,
            });
            h.wl(format!("d{} {} {} {}\n", c.line, bc, a.line, a.col));
            h.wl(format!("iR{idx}:\n"));
        } else {
            h.labs.push(LabLevel {
                lab: b"0".to_vec(),
                lev,
                is_def: true,
            });
            h.wl(format!("g{} {}\n", c.line, bc));
            h.wl(format!("i:R{idx}: \n"));
        }
    }

    fn process_private_reference(p: &mut P) {
        if p.hooks.items == 0 {
            return;
        }
        let s = &p.scan;
        let c = s.cur_pos;
        let bc = beg_col(p);
        let h = &mut p.hooks;
        let mut min = h.cur_level;
        for i in (0..h.labs.len()).rev() {
            let l = &h.labs[i];
            if l.lev < min && !l.is_def {
                min = l.lev;
            }
            if l.lev + 1 < min && l.is_def {
                min = l.lev + 1;
            }
            if s.cur_word.spelling == l.lab && min >= l.lev {
                h.wl(format!("d{} {} {} {}\n", c.line, bc, c.line, c.col));
                h.wl(format!("iR{}\n", i + 1));
                break;
            }
        }
    }

    fn start_simple_justification(p: &mut P) {
        if p.hooks.items == 0 {
            return;
        }
        let s = &p.scan;
        let h = &mut p.hooks;
        if h.del_link {
            let k = s.cur_word.kind;
            if k == SY_BY {
                let a = s.ahead_pos;
                h.wl(format!(
                    "g{} {}\n",
                    a.line,
                    a.col - s.ahead_word.spelling.len() as i32 + 1
                ));
                h.wl(format!("iR{},\n", h.index_then));
            }
            if k == SY_SEMICOLON {
                h.wl(format!("g{} {}\n", s.cur_pos.line, s.cur_pos.col));
                h.wl(format!("i by R{}\n", h.index_then));
            }
            if k == SY_DOT_EQUALS {
                h.wl(format!("g{} {}\n", s.prev_pos.line, s.prev_pos.col + 1));
                h.wl(format!("i by R{}\n", h.index_then));
            }
        }
        h.del_link = false;
        h.del_link_hence = false;
    }

    fn process_link(p: &mut P) {
        let s = &p.scan;
        let (c, pr, a) = (s.cur_pos, s.prev_pos, s.ahead_pos);
        let bc = beg_col(p);
        let h = &mut p.hooks;
        if s.cur_word.kind == SY_THEN {
            if c.line != pr.line {
                h.wl(format!(
                    "d{} {} {} {}\n",
                    c.line,
                    bc,
                    a.line,
                    a.col - s.ahead_word.spelling.len() as i32
                ));
            } else {
                h.wl(format!(
                    "d{} {} {} {}\n",
                    pr.line,
                    pr.col + 1,
                    c.line,
                    c.col
                ));
            }
            h.del_link = true;
            h.find_then();
        }
        if s.cur_word.kind == SY_HENCE {
            h.wl(format!("d{} {} {} {}\n", c.line, bc, c.line, c.col));
            h.wl("ithus\n".to_string());
            h.del_link = true;
            h.del_link_hence = true;
            h.find_then();
        }
    }
}

fn main() {
    let mizfiles = ptools::init(Some("Delinker"));
    if std::env::args().len() < 2 {
        empty_parameter_list();
    }
    ptools::init_exit_proc();
    let (a, o) = ptools::names(mizfiles);
    ptools::exam(&ptools::miz(&a));
    ptools::open_errors(&a);
    // InitArticle
    let mut hooks = DelLink {
        blocks: Vec::new(),
        items: 0,
        edt: None,
        labs: Vec::new(),
        index_then: 0,
        cur_level: 0,
        del_link: false,
        del_link_hence: false,
        miz_file_name: a.miz_file_name.clone(),
    };
    hooks.block_init(BlockKind::BlMain);
    init_display_line("Parsing");
    ptools::exam(&format!("{}.dct", a.env_file_name));
    ptools::set_progress();
    let p = ptools::parser(&a, &o, hooks, 3);
    p.parse();
    ptools::finish_scanning(&a, &p.scan);
    finish_drawing();
    ptools::finish()
}

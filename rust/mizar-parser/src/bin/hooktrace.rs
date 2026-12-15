// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust counterpart of tests/parser/hooktrace.dpr: parses with
//! `ADDITION = false` and logs every hook (hooks.rs) with the scanner
//! state, in the format of the Pascal driver.
//!   hooktrace [-options] article   (with article.dct, .prf)
//! Writes article.htr and article.err.

use mizar_parser::errhan::Errors;
use mizar_parser::hooks::Hooks;
use mizar_parser::mscanner::MScanner;
use mizar_parser::parser::Parser;
use mizar_parser::syntax::{BlockKind, ItemKind};
use std::io::Write;
use std::process::ExitCode;

#[derive(Default)]
struct Trace {
    out: Vec<u8>,
    blocks: Vec<BlockKind>,
    items: Vec<ItemKind>,
}

fn log(p: &mut Parser<Trace>, name: &str) {
    let s = &p.scan;
    let o = &mut p.hooks.out;
    let (c, w, pp, a, aw) = (
        s.cur_pos,
        &s.cur_word,
        s.prev_pos,
        s.ahead_pos,
        &s.ahead_word,
    );
    let _ = write!(o, "{name} | C {} {} {} {} ", c.line, c.col, w.kind, w.nr);
    o.extend_from_slice(&w.spelling);
    let _ = write!(
        o,
        " | P {} {} | A {} {} {} {} ",
        pp.line, pp.col, a.line, a.col, aw.kind, aw.nr
    );
    o.extend_from_slice(&aw.spelling);
    o.push(b'\n');
}

macro_rules! hook {
    ($f:ident, $n:literal) => {
        fn $f(p: &mut Parser<Self>) {
            log(p, $n)
        }
    };
}

impl Hooks for Trace {
    const ADDITION: bool = false;

    fn block_pop(p: &mut Parser<Self>) {
        let k = *p.hooks.blocks.last().expect("RunTimeError(2141)");
        log(p, &format!("Block.Pop {}", k as i32));
        p.hooks.blocks.pop();
    }
    fn item_pop(p: &mut Parser<Self>) {
        let k = *p.hooks.items.last().expect("RunTimeError(2142)");
        log(p, &format!("Item.Pop {}", k as i32));
        mizar_parser::errhan::progress(p.scan.cur_pos.line, p.err.error_nbr);
        p.hooks.items.pop();
    }
    fn create_item(p: &mut Parser<Self>, kind: ItemKind) {
        log(p, &format!("CreateItem {}", kind as i32));
        p.hooks.items.push(kind);
    }
    fn create_block(p: &mut Parser<Self>, kind: BlockKind) {
        log(p, &format!("CreateBlock {}", kind as i32));
        p.hooks.blocks.push(kind);
    }
    hook!(process_redefine, "ProcessRedefine");
    hook!(process_begin, "ProcessBegin");
    hook!(process_pragma, "ProcessPragma");
    hook!(process_link, "ProcessLink");
    hook!(start_scheme_demonstration, "StartSchemeDemonstration");
    hook!(finish_scheme_demonstration, "FinishSchemeDemonstration");
    hook!(process_label, "ProcessLabel");
    hook!(start_theorem_body, "StartTheoremBody");
    hook!(start_simple_justification, "StartSimpleJustification");
    hook!(finish_simple_justification, "FinishSimpleJustification");
    hook!(finish_scheme_declaration, "FinishSchemeDeclaration");
    hook!(process_means, "ProcessMeans");
    hook!(process_equals, "ProcessEquals");
    hook!(process_definiens_label, "ProcessDefiniensLabel");
    hook!(start_definiens, "StartDefiniens");
    hook!(start_equals, "StartEquals");
    hook!(finish_fixed_variables, "FinishFixedVariables");
    hook!(process_private_reference, "ProcessPrivateReference");
    hook!(start_references, "StartReferences");
    hook!(start_library_references, "StartLibraryReferences");
    hook!(process_def, "ProcessDef");
    hook!(process_theorem_number, "ProcessTheoremNumber");
    hook!(finish_the_library_references, "FinishTheLibraryReferences");
    hook!(finish_references, "FinishReferences");
}

fn read(name: &str) -> Vec<u8> {
    std::fs::read(name).unwrap_or_else(|e| {
        eprintln!("Can't open {name}: {e}");
        std::process::exit(1)
    })
}

fn main() -> ExitCode {
    let mut long_lines = false;
    let mut axioms_allowed = false;
    let mut names = Vec::new();
    for a in std::env::args().skip(1) {
        if let Some(opts) = a.strip_prefix('-') {
            for c in opts.chars() {
                match c {
                    'l' => long_lines = true,
                    'x' => axioms_allowed = true,
                    'q' | 'p' | 'a' | 'c' | 's' | 'u' => {}
                    _ => break,
                }
            }
        } else {
            names.push(a);
        }
    }
    let Some(arg) = names.first() else {
        eprintln!("usage: hooktrace [-options] article");
        return ExitCode::from(2);
    };
    let (miz_file_name, article_ext) = match arg.rfind('.') {
        Some(i) if !arg[i..].contains('/') => (arg[..i].to_string(), arg[i..].to_string()),
        _ => (arg.clone(), ".miz".to_string()),
    };
    if article_ext == ".axm" {
        axioms_allowed = true;
    }
    let env_file_name = names
        .get(1)
        .cloned()
        .unwrap_or_else(|| miz_file_name.clone());
    let scan = MScanner::init_scanning(
        read(&format!("{miz_file_name}{article_ext}")),
        read(&format!("{env_file_name}.dct")),
        &read(&format!("{env_file_name}.prf")),
        long_lines,
    );
    let hooks = Trace {
        blocks: vec![BlockKind::BlMain],
        ..Trace::default()
    };
    let mut p = Parser::with_hooks(scan, Errors::default(), axioms_allowed, hooks);
    p.parse();
    let write = |name: String, data: &[u8]| {
        std::fs::write(&name, data).unwrap_or_else(|e| {
            eprintln!("Can't write {name}: {e}");
            std::process::exit(1)
        })
    };
    write(format!("{miz_file_name}.htr"), &p.hooks.out);
    write(format!("{miz_file_name}.err"), &p.err.text);
    ExitCode::SUCCESS
}

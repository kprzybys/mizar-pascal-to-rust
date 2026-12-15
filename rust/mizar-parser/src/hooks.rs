// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The virtual methods of syntax.pas's BlockObj and ItemObj that a ported
//! program overrides (step R3.1 of docs/PORTING_HISTORY.md), as a trait with
//! static dispatch: `Parser<H: Hooks>`.
//!
//! The verifier (`VerifierHooks`, the default type of `Parser`) runs the
//! descendants of parseraddition.pas (`ADDITION = true`, the methods of
//! parseraddition.rs) and has no hooks; it is monomorphised, with no
//! dynamic dispatch. A tool built on plain BlockObj/ItemObj (absedt, chklab,
//! inacc, refrem, renthlab, dellink) sets `ADDITION = false`: the
//! parseraddition methods do nothing, and the parser calls the hooks below
//! where parser.pas calls the virtuals. The tool keeps its own block and
//! item stacks in `Parser::hooks` (Pascal's gBlockPtr, gItemPtr):
//! `create_item`/`create_block` are BlockObj.CreateItem/CreateBlock of the
//! current block (push), `item_pop`/`block_pop` are Pop of the top object,
//! which the hook also removes from its stack (the Done of KillItem,
//! KillBlock; their DisplayLine calls are made by the parser).
//!
//! Virtuals that no ported program overrides are not hooks. The order of
//! the calls is checked against Pascal by tests/parser/hooktrace.dpr and
//! src/bin/hooktrace.rs (traces equal on all of work/parse_inputs).

use crate::parser::Parser;
use crate::syntax::{BlockKind, ItemKind};

pub trait Hooks: Sized {
    /// Whether the parseraddition (verifier) descendants run.
    const ADDITION: bool;

    /// BlockObj.Pop + Done (default: empty, as BlockObj.Pop)
    fn block_pop(_p: &mut Parser<Self>) {}
    /// ItemObj.Pop + Done (default: ItemObj.Pop, DisplayLine)
    fn item_pop(p: &mut Parser<Self>) {
        crate::errhan::progress(p.scan.cur_pos.line, p.err.error_nbr);
    }
    /// BlockObj.CreateItem
    fn create_item(_p: &mut Parser<Self>, _kind: ItemKind) {}
    /// BlockObj.CreateBlock
    fn create_block(_p: &mut Parser<Self>, _kind: BlockKind) {}
    fn process_redefine(_p: &mut Parser<Self>) {}
    fn process_begin(_p: &mut Parser<Self>) {}
    fn process_pragma(_p: &mut Parser<Self>) {}
    fn process_link(_p: &mut Parser<Self>) {}
    fn start_scheme_demonstration(_p: &mut Parser<Self>) {}
    fn finish_scheme_demonstration(_p: &mut Parser<Self>) {}

    fn process_label(_p: &mut Parser<Self>) {}
    fn start_theorem_body(_p: &mut Parser<Self>) {}
    fn start_simple_justification(_p: &mut Parser<Self>) {}
    fn finish_simple_justification(_p: &mut Parser<Self>) {}
    fn finish_scheme_declaration(_p: &mut Parser<Self>) {}
    fn process_means(_p: &mut Parser<Self>) {}
    fn process_equals(_p: &mut Parser<Self>) {}
    fn process_definiens_label(_p: &mut Parser<Self>) {}
    fn start_definiens(_p: &mut Parser<Self>) {}
    fn start_equals(_p: &mut Parser<Self>) {}
    fn finish_fixed_variables(_p: &mut Parser<Self>) {}
    fn process_private_reference(_p: &mut Parser<Self>) {}
    fn start_references(_p: &mut Parser<Self>) {}
    fn start_library_references(_p: &mut Parser<Self>) {}
    fn process_def(_p: &mut Parser<Self>) {}
    fn process_theorem_number(_p: &mut Parser<Self>) {}
    fn finish_the_library_references(_p: &mut Parser<Self>) {}
    fn finish_references(_p: &mut Parser<Self>) {}

    /// ReadTokenProc (lisppars reads the tokens through its own procedure)
    fn read_token_proc(p: &mut Parser<Self>) {
        p.plain_read_token();
    }

    // The SubexpObj virtuals that a ported tool overrides
    fn process_left_parenthesis(_p: &mut Parser<Self>) {}
    fn process_right_parenthesis(_p: &mut Parser<Self>) {}
    fn start_sentence(_p: &mut Parser<Self>) {}
    fn finish_sentence(_p: &mut Parser<Self>) {}
    fn start_existential(_p: &mut Parser<Self>) {}
    fn start_universal(_p: &mut Parser<Self>) {}
    fn finish_quantified(_p: &mut Parser<Self>) {}
    fn start_qualified_segment(_p: &mut Parser<Self>) {}
    fn finish_qualified_segment(_p: &mut Parser<Self>) {}
    fn start_atomic_formula(_p: &mut Parser<Self>) {}
    fn finish_predicative_formula(_p: &mut Parser<Self>) {}
    fn finish_qualifying_formula(_p: &mut Parser<Self>) {}
    fn finish_attributive_formula(_p: &mut Parser<Self>) {}
    fn start_private_formula(_p: &mut Parser<Self>) {}
    fn finish_private_formula(_p: &mut Parser<Self>) {}
}

/// The verifier: parseraddition.pas, no hooks.
#[derive(Default)]
pub struct VerifierHooks;

impl Hooks for VerifierHooks {
    const ADDITION: bool = true;
}

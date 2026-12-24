// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of base/parser.pas: the recursive-descent parser of Mizar
//! articles. The Pascal procedures are methods of `Parser` (snake case of
//! the Pascal names) and the calls of the virtual methods of gBlockPtr,
//! gItemPtr, gExpPtr and gSubexpPtr are calls of the methods of
//! parseraddition.rs (`blk_*`, `itm_*`, `sub_*`, `create_*`); calls of
//! methods that are empty in syntax.pas and not overridden there are left
//! out. ReadTokenProc is always ReadToken.
//!
//! `Parser` also holds the global state of the units the parser uses: the
//! scanner (mscanner.pas), the error file (errhan.pas), ProofPragma
//! (pragmas.pas), AxiomsAllowed (mconsole.pas) and the state of
//! parseraddition.pas.

use crate::errhan::Errors;
use crate::hooks::{Hooks, VerifierHooks};
use crate::mscanner::*;
use crate::parseraddition::Addition;
use crate::pragmas::set_parser_pragma;
use crate::syntax::{BlockKind, ExpKind, ItemKind, MAX_VIS_ARG_NBR};
use crate::wsm::HowToDefine;
use mizar_scanner::Position;

const PA_UNEXP_OF: i32 = 183;
const PA_UNEXP_OVER: i32 = 184;
const PA_UNEXP_EQUALS: i32 = 186;
const PA_UNPAIRED_SYMBOL: i32 = 214;
const PA_END_EXP: i32 = 215;
const PA_ADJ_CLUSTER_EXP: i32 = 223;
const PA_PER_EXP: i32 = 231;
const PA_SUPPOSE_OR_CASE_EXP: i32 = 232;
const PA_OF_EXP: i32 = 256;
const PA_UNEXP_REDEF: i32 = 273;
const PA_ALL_EXP: i32 = 275;
const PA_IDENT_EXP: i32 = 300;
const PA_WRONG_PRED_PATTERN: i32 = 301;
const PA_FUNCT_EXP: i32 = 302;
const PA_WRONG_MODE_PATTERN_BEG: i32 = 303;
const PA_STRUCT_EXP1: i32 = 304;
const PA_SELECT_EXP1: i32 = 305;
const PA_ATTR_EXP: i32 = 306;
const PA_NUM_EXP: i32 = 307;
const PA_WRONG_REFERENCE_BEG: i32 = 308;
const PA_TYPE_OR_ATTR_EXP: i32 = 309;
const PA_RIGHT_BRA_EXP: i32 = 310;
const PA_DEF_EXP: i32 = 312;
const PA_SCH_EXP: i32 = 313;
const PA_WRONG_PATT_BEG: i32 = 314;
const PA_WRONG_MODE_PATTERN_SET: i32 = 315;
const PA_WRONG_AFTER_THE: i32 = 320;
const PA_WRONG_PRED_SYMBOL: i32 = 321;
const PA_SEMICOLON_EXP: i32 = 330;
const PA_UNEXP_CONNECTIVE: i32 = 336;
const PA_WRONG_SCOPE_BEG: i32 = 340;
const PA_THAT_EXP: i32 = 350;
const PA_CASES_EXP: i32 = 351;
const PA_LEFT_PARENTH_EXP: i32 = 360;
const PA_LEFT_SQUARE_EXP: i32 = 361;
const PA_LEFT_CURLED_EXP: i32 = 362;
const PA_LEFT_DOUBLE_EXP: i32 = 363;
const PA_WRONG_SCHEME_VAR_QUAL: i32 = 364;
const PA_RIGHT_PARENTH_EXP: i32 = 370;
const PA_RIGHT_SQUARE_EXP: i32 = 371;
const PA_RIGHT_CURLED_EXP: i32 = 372;
const PA_RIGHT_DOUBLE_EXP: i32 = 373;
const PA_EQUALITY_EXP: i32 = 380;
const PA_IF_EXP: i32 = 381;
const PA_FOR_EXP: i32 = 382;
const PA_IS_EXP: i32 = 383;
const PA_COLON_EXP: i32 = 384;
const PA_ARROW_EXP: i32 = 385;
const PA_MEANS_EXP: i32 = 386;
const PA_ST_EXP: i32 = 387;
const PA_AS_EXP: i32 = 388;
const PA_PROOF_EXP: i32 = 389;
const PA_WITH_EXP: i32 = 390;
const PA_WRONG_ITEM_BEG: i32 = 391;
const PA_UNEXP_ITEM_BEG: i32 = 392;
const PA_WRONG_JUSTIFICATION_BEG: i32 = 395;
const PA_WRONG_FORMULA_BEG: i32 = 396;
const PA_WRONG_TERM_BEG: i32 = 397;
const PA_WRONG_RAD_TYPE_BEG: i32 = 398;
const PA_WRONG_FUNCTOR_PATTERN_BEG: i32 = 399;
const PA_STILL_NOT_IMPLEMENTED: i32 = 400;
const PA_NOT_EXPECTED: i32 = 401;
const PA_INFINITIVE_EXP: i32 = 402;
const PA_SUCH_EXP: i32 = 403;
const PA_TO_EXP: i32 = 404;
const PA_FOR_OR_ARROW_EXPECTED: i32 = 406;

/// gMainSet
fn in_main_set(k: TokenKind) -> bool {
    matches!(
        k,
        SY_BEGIN
            | SY_SEMICOLON
            | SY_PROOF
            | SY_NOW
            | SY_HEREBY
            | SY_DEFINITION
            | SY_END
            | SY_THEOREM
            | SY_RESERVE
            | SY_NOTATION
            | SY_REGISTRATION
            | SY_SCHEME
            | EOT
            | SY_DEFFUNC
            | SY_DEFPRED
            | SY_RECONSIDER
            | SY_CONSIDER
            | SY_THEN
            | SY_PER
            | SY_CASE
            | SY_SUPPOSE
    )
}

/// TermBegSys
fn in_term_beg_sys(k: TokenKind) -> bool {
    matches!(
        k,
        IDENTIFIER
            | INFIX_OPERATOR_SYMBOL
            | NUMERAL
            | LEFT_CIRCUMFIX_SYMBOL
            | SY_LEFT_PARANTHESIS
            | SY_IT
            | SY_LEFT_CURLY_BRACKET
            | SY_LEFT_SQUARE_BRACKET
            | SY_THE
            | SY_DOLAR
            | STRUCTURE_SYMBOL
    )
}

/// The start of a closed subterm (without InfixOperatorSymbol).
fn closed_term_beg(k: TokenKind) -> bool {
    matches!(
        k,
        IDENTIFIER
            | NUMERAL
            | LEFT_CIRCUMFIX_SYMBOL
            | SY_IT
            | SY_LEFT_CURLY_BRACKET
            | SY_LEFT_SQUARE_BRACKET
            | SY_THE
            | SY_DOLAR
            | STRUCTURE_SYMBOL
    )
}

/// Pascal `fList^[i]` of an IntSequence: no bounds check (parser.pas
/// reads the array directly), so an index past the .prf values reads
/// whatever follows the allocation. That is uninitialized memory whose
/// contents depend on the process's heap layout; the port reads 0 there
/// (and drops the writes), deterministically.
fn max_args(list: &[i32], i: i32) -> i32 {
    usize::try_from(i)
        .ok()
        .and_then(|i| list.get(i))
        .copied()
        .unwrap_or(0)
}

fn set_max_args(list: &mut [i32], i: i32, v: i32) {
    if let Some(x) = usize::try_from(i).ok().and_then(|i| list.get_mut(i)) {
        *x = v;
    }
}

/// `H`: the overridden virtuals of BlockObj and ItemObj, see hooks.rs.
pub struct Parser<H: Hooks = VerifierHooks> {
    pub scan: MScanner,
    pub err: Errors,
    /// StillCorrect
    pub still_correct: bool,
    /// pragmas.ProofPragma
    pub proof_pragma: bool,
    /// mconsole.AxiomsAllowed
    pub axioms_allowed: bool,
    /// The state of parseraddition.pas.
    pub add: Addition,
    /// gVisibleNbr
    visible_nbr: i32,
    /// The state of the program's BlockObj/ItemObj descendants.
    pub hooks: H,
}

impl Parser {
    pub fn new(scan: MScanner, err: Errors, axioms_allowed: bool) -> Parser {
        Parser::with_hooks(scan, err, axioms_allowed, VerifierHooks)
    }
}

impl<H: Hooks> Parser<H> {
    pub fn with_hooks(scan: MScanner, err: Errors, axioms_allowed: bool, hooks: H) -> Parser<H> {
        Parser {
            scan,
            err,
            still_correct: true,
            proof_pragma: true,
            axioms_allowed,
            add: Addition::default(),
            visible_nbr: 0,
            hooks,
        }
    }

    // The virtuals no parseraddition descendant overrides: hooks only.

    /// ItemObj.StartTheoremBody
    fn itm_start_theorem_body(&mut self) {
        H::start_theorem_body(self);
    }

    /// ItemObj.FinishSchemeDeclaration
    fn itm_finish_scheme_declaration(&mut self) {
        H::finish_scheme_declaration(self);
    }

    /// ItemObj.StartEquals
    fn itm_start_equals(&mut self) {
        H::start_equals(self);
    }

    /// ItemObj.StartReferences
    fn itm_start_references(&mut self) {
        H::start_references(self);
    }

    /// ItemObj.FinishTheLibraryReferences
    fn itm_finish_the_library_references(&mut self) {
        H::finish_the_library_references(self);
    }

    /// ItemObj.FinishReferences
    fn itm_finish_references(&mut self) {
        H::finish_references(self);
    }

    fn kind(&self) -> TokenKind {
        self.scan.cur_word.kind
    }

    fn ahead(&self) -> TokenKind {
        self.scan.ahead_word.kind
    }

    /// errhan.Error
    pub fn error(&mut self, pos: Position, nr: i32) {
        self.err.error(pos, nr);
    }

    /// errhan.ErrImm
    pub fn err_imm(&mut self, nr: i32) {
        let p = self.scan.cur_pos;
        self.err.error(p, nr);
    }

    /// ReadTokenProc
    fn read_token_proc(&mut self) {
        H::read_token_proc(self);
    }

    /// ReadToken (the scanner's), the default ReadTokenProc
    pub fn plain_read_token(&mut self) {
        self.scan.read_token(&mut self.err);
    }

    /// SynErr
    fn syn_err(&mut self, pos: Position, nr: i32) {
        if self.still_correct {
            self.still_correct = false;
            if self.kind() == SY_ERROR {
                if self.scan.cur_word.nr != SC_TOO_LONG_LINE_ERROR_NR {
                    self.err_imm(self.scan.cur_word.nr);
                } else {
                    self.error(pos, nr);
                }
            } else {
                self.error(pos, nr);
            }
            while !in_main_set(self.kind()) {
                self.read_token_proc();
            }
        }
    }

    /// MissingWord
    fn missing_word(&mut self, nr: i32) {
        let mut p = self.scan.prev_pos;
        p.col += 1;
        self.syn_err(p, nr);
    }

    /// WrongWord
    fn wrong_word(&mut self, nr: i32) {
        self.syn_err(self.scan.cur_pos, nr);
    }

    /// Semicolon
    fn semicolon(&mut self) {
        self.kill_item();
        if self.kind() != SY_SEMICOLON {
            self.missing_word(PA_SEMICOLON_EXP);
        }
        if self.kind() == SY_SEMICOLON {
            self.read_token_proc();
        }
    }

    /// AcceptEnd
    fn accept_end(&mut self, pos: Position) {
        if self.kind() == SY_END {
            self.read_token_proc();
        } else {
            self.error(pos, PA_END_EXP);
            self.missing_word(PA_UNPAIRED_SYMBOL);
        }
    }

    /// ReadWord
    fn read_word(&mut self) {
        assert!(self.still_correct, "Mizassert(2546)");
        self.read_token_proc();
    }

    /// Occurs
    fn occurs(&mut self, w: TokenKind) -> bool {
        if self.kind() == w {
            self.read_word();
            true
        } else {
            false
        }
    }

    /// Accept
    fn accept(&mut self, w: TokenKind, nr: i32) {
        if !self.occurs(w) {
            self.missing_word(nr);
        }
    }

    /// SemErr
    pub fn sem_err(&mut self, nr: i32) {
        if self.still_correct {
            self.err_imm(nr);
        }
    }

    // E x p r e s s i o n s

    /// OpenParenth
    fn open_parenth(&mut self) -> i32 {
        let mut cnt = 0;
        while self.kind() == SY_LEFT_PARANTHESIS {
            H::process_left_parenthesis(self);
            self.read_word();
            cnt += 1;
        }
        cnt
    }

    /// CloseParenth
    fn close_parenth(&mut self, cnt: &mut i32) {
        while self.kind() == SY_RIGHT_PARANTHESIS && *cnt > 0 {
            *cnt -= 1;
            H::process_right_parenthesis(self);
            self.read_word();
        }
    }

    /// AppendQua
    fn append_qua(&mut self) {
        while self.kind() == SY_QUA {
            self.sub_process_qua();
            self.read_word();
            self.type_subexpression();
            self.sub_finish_qualified_term();
        }
        if self.kind() == SY_EXACTLY {
            self.sub_process_exactly();
            self.read_word();
        }
    }

    /// BracketedTerm
    fn bracketed_term(&mut self) {
        self.sub_start_bracketed_term();
        self.read_word();
        self.get_arguments(MAX_VIS_ARG_NBR);
        self.sub_finish_bracketed_term();
    }

    /// ProcessPostqualification
    fn process_postqualification(&mut self) {
        self.sub_start_postqualification();
        while self.kind() == SY_WHERE {
            loop {
                self.sub_start_postqualifying_segment();
                self.read_word();
                loop {
                    self.sub_process_variable();
                    self.accept(IDENTIFIER, PA_IDENT_EXP);
                    if !self.occurs(SY_COMMA) {
                        break;
                    }
                }
                self.sub_start_postqualification_specyfication();
                if matches!(self.kind(), SY_IS | SY_ARE) {
                    self.read_word();
                    self.type_subexpression();
                }
                self.sub_finish_postqualifying_segment();
                if self.kind() != SY_COMMA {
                    break;
                }
            }
        }
    }

    /// The right bracket after a bracketed term.
    fn right_bracket(&mut self) {
        match self.kind() {
            SY_RIGHT_SQUARE_BRACKET | SY_RIGHT_CURLY_BRACKET | SY_RIGHT_PARANTHESIS => {
                self.read_word()
            }
            _ => self.accept(RIGHT_CIRCUMFIX_SYMBOL, PA_RIGHT_BRA_EXP),
        }
    }

    /// The choice term `the Type`.
    fn choice_term(&mut self) {
        self.sub_start_choice_term();
        self.type_subexpression();
        self.sub_finish_choice_term();
    }

    /// GetClosedSubterm
    fn get_closed_subterm(&mut self) {
        match self.kind() {
            IDENTIFIER => {
                if self.ahead() == SY_LEFT_PARANTHESIS {
                    self.sub_start_private_term();
                    self.read_word();
                    self.read_word();
                    if self.kind() != SY_RIGHT_PARANTHESIS {
                        self.get_arguments(MAX_VIS_ARG_NBR);
                    }
                    self.sub_finish_private_term();
                    self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
                } else {
                    self.sub_process_simple_term();
                    self.read_word();
                }
            }
            STRUCTURE_SYMBOL => {
                self.sub_start_bracketed_term(); // StartAggregateTerm
                self.read_word();
                self.accept(SY_STRUCT_LEFT_BRACKET, PA_LEFT_DOUBLE_EXP);
                self.get_arguments(MAX_VIS_ARG_NBR);
                self.sub_finish_aggregate_term();
                self.accept(SY_STRUCT_RIGHT_BRACKET, PA_RIGHT_DOUBLE_EXP);
            }
            NUMERAL => {
                self.sub_process_numeral_term();
                self.read_word();
            }
            LEFT_CIRCUMFIX_SYMBOL | SY_LEFT_SQUARE_BRACKET => {
                self.bracketed_term();
                self.right_bracket();
            }
            SY_IT => {
                self.sub_process_it_term();
                self.read_word();
            }
            SY_DOLAR => {
                self.sub_process_locus_term();
                self.read_word();
            }
            SY_LEFT_CURLY_BRACKET => {
                self.sub_start_bracketed_term();
                self.read_word();
                self.term_subexpression();
                if self.kind() == SY_COLON || self.kind() == SY_WHERE {
                    self.sub_start_fraenkel_term();
                    self.process_postqualification();
                    self.accept(SY_COLON, PA_COLON_EXP);
                    self.formula_subexpression();
                    self.sub_finish_fraenkel_term();
                    self.accept(SY_RIGHT_CURLY_BRACKET, PA_RIGHT_CURLED_EXP);
                } else {
                    self.sub_finish_argument();
                    self.arguments_tail(MAX_VIS_ARG_NBR - 1);
                    self.sub_finish_bracketed_term();
                    self.right_bracket();
                }
            }
            SY_THE => {
                self.read_word();
                match self.kind() {
                    SELECTOR_SYMBOL => {
                        self.sub_start_selector_term();
                        self.read_word();
                        if self.occurs(SY_OF) {
                            self.term_subexpression();
                        }
                        self.sub_finish_selector_term();
                    }
                    STRUCTURE_SYMBOL => {
                        if self.ahead() == SY_OF {
                            self.sub_start_selector_term(); // StartForgetfulTerm
                            self.read_word();
                            self.accept(SY_OF, PA_OF_EXP);
                            self.term_subexpression();
                            self.sub_finish_forgetful_term();
                        } else {
                            self.choice_term();
                        }
                    }
                    SY_SET => {
                        if self.ahead() == SY_OF {
                            self.read_word(); // set
                            self.read_word(); // of
                            self.sub_start_simple_fraenkel_term();
                            self.accept(SY_ALL, PA_ALL_EXP);
                            self.term_subexpression();
                            self.sub_start_fraenkel_term();
                            self.process_postqualification();
                            self.sub_finish_simple_fraenkel_term();
                        } else {
                            self.choice_term();
                        }
                    }
                    MODE_SYMBOL
                    | ATTRIBUTE_SYMBOL
                    | SY_NON
                    | SY_LEFT_PARANTHESIS
                    | IDENTIFIER
                    | INFIX_OPERATOR_SYMBOL
                    | NUMERAL
                    | LEFT_CIRCUMFIX_SYMBOL
                    | SY_IT
                    | SY_LEFT_CURLY_BRACKET
                    | SY_LEFT_SQUARE_BRACKET
                    | SY_THE
                    | SY_DOLAR => self.choice_term(),
                    _ => {
                        self.sub_insert_incorr_term();
                        self.wrong_word(PA_WRONG_AFTER_THE);
                    }
                }
            }
            _ => panic!("RunTimeError(2133)"),
        }
    }

    /// CompleteArgument
    fn complete_argument(&mut self, cnt: &mut i32) {
        self.sub_finish_argument();
        loop {
            self.append_qua();
            self.close_parenth(cnt);
            if self.kind() != SY_QUA {
                break;
            }
        }
    }

    /// AppendFunc
    fn append_func(&mut self, cnt: &mut i32) {
        while self.kind() == INFIX_OPERATOR_SYMBOL {
            self.sub_start_long_term();
            loop {
                self.sub_process_functor_symbol();
                self.read_word();
                match self.kind() {
                    SY_LEFT_PARANTHESIS => {
                        H::process_left_parenthesis(self);
                        self.read_word();
                        self.get_arguments(MAX_VIS_ARG_NBR);
                        H::process_right_parenthesis(self);
                        self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
                    }
                    k if closed_term_beg(k) => {
                        self.create_subexpression();
                        self.get_closed_subterm();
                        self.sub_finish_argument();
                        self.kill_subexpression();
                    }
                    _ => {}
                }
                self.sub_finish_arg_list();
                if self.kind() != INFIX_OPERATOR_SYMBOL {
                    break;
                }
            }
            self.sub_finish_long_term();
            self.complete_argument(cnt);
        }
    }

    /// ProcessArguments
    fn process_arguments(&mut self) {
        let mut cnt = self.open_parenth();
        match self.kind() {
            k if closed_term_beg(k) => {
                self.get_closed_subterm();
                self.complete_argument(&mut cnt);
            }
            INFIX_OPERATOR_SYMBOL => {}
            _ => {
                self.sub_insert_incorr_term();
                self.sub_finish_argument();
                self.wrong_word(PA_WRONG_TERM_BEG);
            }
        }
        loop {
            self.append_func(&mut cnt);
            if self.kind() == SY_COMMA {
                self.arguments_tail(MAX_VIS_ARG_NBR - 1);
                if cnt > 0 && self.kind() == SY_RIGHT_PARANTHESIS {
                    cnt -= 1;
                    H::process_right_parenthesis(self);
                    self.read_word();
                }
            }
            if self.kind() != INFIX_OPERATOR_SYMBOL {
                break;
            }
        }
        while cnt > 0 {
            H::process_right_parenthesis(self);
            self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
            cnt -= 1;
        }
    }

    /// The condition of the loop of ProcessAttributes (and ATTSubexpression).
    fn attribute_beg(&self) -> bool {
        matches!(self.kind(), ATTRIBUTE_SYMBOL | SY_NON) || self.attribute_args_beg()
    }

    /// The condition for the arguments of an adjective in ProcessAttributes.
    fn attribute_args_beg(&self) -> bool {
        let (k, a) = (self.kind(), self.ahead());
        (in_term_beg_sys(k) && k != SY_LEFT_PARANTHESIS && k != STRUCTURE_SYMBOL)
            || (k == SY_LEFT_PARANTHESIS && !matches!(a, SY_SET | MODE_SYMBOL | STRUCTURE_SYMBOL))
            || (k == STRUCTURE_SYMBOL && a == SY_STRUCT_LEFT_BRACKET)
    }

    /// ProcessAttributes
    fn process_attributes(&mut self) {
        while self.attribute_beg() {
            self.sub_process_non();
            if self.kind() == SY_NON {
                self.read_word();
            }
            if self.attribute_args_beg() {
                self.sub_start_attribute_arguments();
                self.process_arguments();
                self.sub_complete_attribute_arguments();
            }
            if self.kind() == ATTRIBUTE_SYMBOL {
                self.sub_process_attribute();
                self.read_word();
            } else {
                self.syn_err(self.scan.cur_pos, PA_ATTR_EXP);
            }
        }
    }

    /// GetAdjectiveCluster
    fn get_adjective_cluster(&mut self) {
        self.process_attributes();
    }

    /// RadixTypeSubexpression
    fn radix_type_subexpression(&mut self) {
        let mut cnt = 0;
        if self.kind() == SY_LEFT_PARANTHESIS {
            H::process_left_parenthesis(self);
            self.read_word();
            cnt += 1;
        }
        self.sub_process_mode_symbol();
        match self.kind() {
            SY_SET => self.read_word(),
            MODE_SYMBOL => {
                let symbol = self.scan.cur_word.nr;
                self.read_word();
                if self.kind() == SY_OF {
                    let m = max_args(&self.scan.mode_max_args, symbol);
                    if m == 0 {
                        self.wrong_word(PA_UNEXP_OF);
                    } else {
                        self.read_word();
                        self.get_arguments(m);
                    }
                }
            }
            STRUCTURE_SYMBOL => {
                let symbol = self.scan.cur_word.nr;
                self.read_word();
                if self.kind() == SY_OVER {
                    let m = max_args(&self.scan.struct_mode_max_args, symbol);
                    if m == 0 {
                        self.wrong_word(PA_UNEXP_OVER);
                    } else {
                        self.read_word();
                        self.get_arguments(m);
                    }
                }
            }
            _ => {
                self.missing_word(PA_WRONG_RAD_TYPE_BEG);
                self.sub_insert_incorr_type();
            }
        }
        if cnt > 0 {
            H::process_right_parenthesis(self);
            self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
        }
        self.sub_finish_type();
    }

    /// TypeSubexpression
    fn type_subexpression(&mut self) {
        self.create_subexpression();
        self.sub_start_type();
        self.sub_start_attributes();
        self.get_adjective_cluster();
        self.radix_type_subexpression();
        self.sub_complete_type();
        self.kill_subexpression();
    }

    /// TermSubexpression
    fn term_subexpression(&mut self) {
        self.create_subexpression();
        let mut cnt = self.open_parenth();
        match self.kind() {
            k if closed_term_beg(k) => {
                self.get_closed_subterm();
                self.complete_argument(&mut cnt);
            }
            INFIX_OPERATOR_SYMBOL => {}
            _ => {
                self.sub_insert_incorr_term();
                self.sub_finish_argument();
                self.wrong_word(PA_WRONG_TERM_BEG);
            }
        }
        self.append_func(&mut cnt);
        while cnt > 0 {
            self.arguments_tail(MAX_VIS_ARG_NBR - 1);
            cnt -= 1;
            H::process_right_parenthesis(self);
            self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
            if self.kind() != INFIX_OPERATOR_SYMBOL {
                self.missing_word(PA_FUNCT_EXP);
            }
            self.append_func(&mut cnt);
        }
        self.sub_finish_term();
        self.kill_subexpression();
    }

    /// ArgumentsTail
    fn arguments_tail(&mut self, mut n: i32) {
        while n > 0 && self.occurs(SY_COMMA) {
            self.term_subexpression();
            self.sub_finish_argument();
            n -= 1;
        }
    }

    /// GetArguments
    fn get_arguments(&mut self, n: i32) {
        if n > 0 {
            self.term_subexpression();
            self.sub_finish_argument();
            self.arguments_tail(n - 1);
        }
    }

    /// QuantifiedVariables
    fn quantified_variables(&mut self) {
        loop {
            self.sub_start_qualified_segment();
            self.read_word();
            loop {
                self.sub_process_variable();
                self.accept(IDENTIFIER, PA_IDENT_EXP);
                if !self.occurs(SY_COMMA) {
                    break;
                }
            }
            self.sub_start_qualifying_type();
            if self.occurs(SY_BE) || self.occurs(SY_BEING) {
                self.type_subexpression();
            }
            self.sub_finish_qualified_segment();
            if self.kind() != SY_COMMA {
                break;
            }
        }
    }

    /// ExistentialFormula
    fn existential_formula(&mut self) {
        self.sub_start_quantified();
        self.quantified_variables();
        H::finish_quantified(self);
        self.accept(SY_ST, PA_ST_EXP);
        self.formula_subexpression();
        self.sub_finish_existential();
    }

    /// UniversalFormula
    fn universal_formula(&mut self) {
        self.sub_start_quantified();
        self.quantified_variables();
        H::finish_quantified(self);
        if self.kind() == SY_ST {
            self.sub_start_restriction();
            self.read_word();
            self.formula_subexpression();
            self.sub_finish_restriction();
        }
        match self.kind() {
            SY_HOLDS => self.read_word(),
            SY_FOR | SY_EX => {}
            _ => {
                self.sub_insert_incorr_formula();
                self.missing_word(PA_WRONG_SCOPE_BEG);
            }
        }
        self.formula_subexpression();
        self.sub_finish_universal();
    }

    /// CompleteRightSideOfThePredicativeFormula
    fn complete_right_side_of_the_predicative_formula(&mut self, pred_symbol: i32) {
        self.sub_process_right_side_of_predicate_symbol();
        self.read_word();
        if in_term_beg_sys(self.kind()) {
            let m = max_args(&self.scan.pred_max_args, pred_symbol);
            self.get_arguments(m);
        }
        self.sub_finish_right_side_of_predicative_formula();
    }

    /// CompleteMultiPredicativeFormula
    fn complete_multi_predicative_formula(&mut self) {
        self.sub_start_multi_predicative_formula();
        loop {
            match self.kind() {
                SY_EQUAL | PREDICATE_SYMBOL => {
                    self.complete_right_side_of_the_predicative_formula(self.scan.cur_word.nr);
                }
                SY_DOES | SY_DO => {
                    self.read_word();
                    self.accept(SY_NOT, PA_NOT_EXPECTED);
                    if matches!(self.kind(), PREDICATE_SYMBOL | SY_EQUAL) {
                        self.complete_right_side_of_the_predicative_formula(self.scan.cur_word.nr);
                        self.sub_process_negative_scrap();
                    } else {
                        self.sub_insert_incorr_formula();
                        self.syn_err(self.scan.cur_pos, PA_INFINITIVE_EXP);
                    }
                }
                _ => {}
            }
            if !matches!(self.kind(), SY_EQUAL | PREDICATE_SYMBOL | SY_DOES | SY_DO) {
                break;
            }
        }
        self.sub_finish_multi_predicative_formula();
    }

    /// CompletePredicativeFormula
    fn complete_predicative_formula(&mut self, pred_symbol: i32) {
        self.sub_process_predicate_symbol();
        self.read_word();
        if in_term_beg_sys(self.kind()) {
            let m = max_args(&self.scan.pred_max_args, pred_symbol);
            self.get_arguments(m);
        }
        self.sub_finish_predicative_formula();
    }

    /// CompleteAtomicFormula
    fn complete_atomic_formula(&mut self, cnt: &mut i32) {
        loop {
            self.append_func(cnt);
            if self.kind() == SY_COMMA {
                self.arguments_tail(MAX_VIS_ARG_NBR - 1);
                if *cnt > 0 && self.kind() == SY_RIGHT_PARANTHESIS {
                    *cnt -= 1;
                    H::process_right_parenthesis(self);
                    self.read_word();
                    if self.kind() != INFIX_OPERATOR_SYMBOL {
                        self.missing_word(PA_FUNCT_EXP);
                    }
                }
            }
            if self.kind() != INFIX_OPERATOR_SYMBOL {
                break;
            }
        }
        match self.kind() {
            SY_EQUAL | PREDICATE_SYMBOL => {
                self.complete_predicative_formula(self.scan.cur_word.nr);
                if matches!(self.kind(), SY_EQUAL | PREDICATE_SYMBOL | SY_DOES | SY_DO) {
                    self.complete_multi_predicative_formula();
                }
            }
            SY_DOES | SY_DO => {
                self.read_word();
                self.accept(SY_NOT, PA_NOT_EXPECTED);
                if matches!(self.kind(), PREDICATE_SYMBOL | SY_EQUAL) {
                    self.complete_predicative_formula(self.scan.cur_word.nr);
                    self.sub_process_negative();
                    if matches!(self.kind(), SY_EQUAL | PREDICATE_SYMBOL | SY_DOES | SY_DO) {
                        self.complete_multi_predicative_formula();
                    }
                } else {
                    self.sub_insert_incorr_formula();
                    self.syn_err(self.scan.cur_pos, PA_INFINITIVE_EXP);
                }
            }
            SY_IS => {
                self.sub_process_atomic_formula();
                self.read_word();
                let type_beg = |k: TokenKind| {
                    in_term_beg_sys(k)
                        || matches!(
                            k,
                            MODE_SYMBOL | STRUCTURE_SYMBOL | SY_SET | ATTRIBUTE_SYMBOL | SY_NON
                        )
                };
                if (self.kind() == SY_NOT && type_beg(self.ahead())) || type_beg(self.kind()) {
                    self.sub_start_type();
                    self.sub_start_attributes();
                    if self.kind() == SY_NOT {
                        self.sub_process_negation();
                        self.read_word();
                    }
                    self.get_adjective_cluster();
                    match self.kind() {
                        SY_LEFT_PARANTHESIS | MODE_SYMBOL | STRUCTURE_SYMBOL | SY_SET => {
                            self.radix_type_subexpression();
                            self.sub_complete_type();
                            self.sub_finish_qualifying_formula();
                        }
                        _ => self.sub_finish_attributive_formula(),
                    }
                } else {
                    self.sub_insert_incorr_formula();
                    self.wrong_word(PA_TYPE_OR_ATTR_EXP);
                }
            }
            _ => {
                self.sub_process_atomic_formula();
                self.missing_word(PA_WRONG_PRED_SYMBOL);
                self.sub_insert_incorr_basic();
            }
        }
    }

    /// ViableFormula
    fn viable_formula(&mut self) {
        self.create_subexpression();
        let mut cnt = self.open_parenth();
        match self.kind() {
            SY_FOR => self.universal_formula(),
            SY_EX => self.existential_formula(),
            SY_CONTRADICTION => {
                self.sub_process_contradiction();
                self.read_word();
            }
            SY_THESIS => {
                self.sub_process_thesis();
                self.read_word();
            }
            SY_NOT => {
                self.read_word();
                self.viable_formula();
                self.kill_subexpression();
                self.sub_process_negative();
            }
            IDENTIFIER if self.ahead() == SY_LEFT_SQUARE_BRACKET => {
                self.sub_start_private_formula();
                self.read_word();
                self.read_word();
                if self.kind() != SY_RIGHT_SQUARE_BRACKET {
                    self.get_arguments(MAX_VIS_ARG_NBR);
                }
                self.accept(SY_RIGHT_SQUARE_BRACKET, PA_RIGHT_SQUARE_EXP);
                self.sub_finish_private_formula();
            }
            // NotPrivate:
            k if closed_term_beg(k) => {
                H::start_atomic_formula(self);
                self.get_closed_subterm();
                self.complete_argument(&mut cnt);
                self.complete_atomic_formula(&mut cnt);
            }
            INFIX_OPERATOR_SYMBOL | PREDICATE_SYMBOL | SY_DOES | SY_DO | SY_EQUAL => {
                H::start_atomic_formula(self);
                self.complete_atomic_formula(&mut cnt);
            }
            _ => {
                self.sub_insert_incorr_formula();
                self.wrong_word(PA_WRONG_FORMULA_BEG);
            }
        }
        while cnt > 0 {
            self.conditional_tail();
            H::process_right_parenthesis(self);
            self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
            cnt -= 1;
            self.close_parenth(&mut cnt);
        }
    }

    /// ConjunctiveTail
    fn conjunctive_tail(&mut self) {
        while self.kind() == SY_AMPERSAND && self.ahead() != SY_ELLIPSIS {
            self.sub_process_binary_connective();
            self.read_word();
            self.viable_formula();
            self.kill_subexpression();
            self.sub_finish_binary_formula();
        }
    }

    /// FlexConjunctiveTail
    fn flex_conjunctive_tail(&mut self) {
        self.conjunctive_tail();
        if self.kind() == SY_AMPERSAND {
            self.read_word();
            self.read_word();
            self.accept(SY_AMPERSAND, 402);
            self.sub_process_flex_disjunction(); // ProcessFlexConjunction
            self.viable_formula();
            self.conjunctive_tail();
            self.kill_subexpression();
            self.sub_finish_flex_conjunction();
        }
    }

    /// DisjunctiveTail
    fn disjunctive_tail(&mut self) {
        self.flex_conjunctive_tail();
        while self.kind() == SY_OR && self.ahead() != SY_ELLIPSIS {
            self.sub_process_binary_connective();
            self.read_word();
            self.viable_formula();
            self.flex_conjunctive_tail();
            self.kill_subexpression();
            self.sub_finish_binary_formula();
        }
    }

    /// FlexDisjunctiveTail
    fn flex_disjunctive_tail(&mut self) {
        self.disjunctive_tail();
        if self.kind() == SY_OR {
            self.read_word();
            self.read_word();
            self.accept(SY_OR, 401);
            self.sub_process_flex_disjunction();
            self.viable_formula();
            self.disjunctive_tail();
            self.kill_subexpression();
            self.sub_finish_flex_disjunction();
        }
    }

    /// ConditionalTail
    fn conditional_tail(&mut self) {
        self.flex_disjunctive_tail();
        if matches!(self.kind(), SY_IMPLIES | SY_IFF) {
            self.sub_process_binary_connective();
            self.read_word();
            self.viable_formula();
            self.flex_disjunctive_tail();
            self.kill_subexpression();
            self.sub_finish_binary_formula();
            if matches!(self.kind(), SY_IMPLIES | SY_IFF) {
                self.wrong_word(PA_UNEXP_CONNECTIVE);
            }
        }
    }

    /// FormulaSubexpression
    fn formula_subexpression(&mut self) {
        self.viable_formula();
        self.conditional_tail();
        self.kill_subexpression();
    }

    // C o m m u n i c a t i o n   w i t h   I t e m s

    /// TermExpression
    fn term_expression(&mut self) {
        self.create_expression(ExpKind::ExTerm);
        self.term_subexpression();
        self.kill_expression();
    }

    /// TypeExpression
    fn type_expression(&mut self) {
        self.create_expression(ExpKind::ExType);
        self.type_subexpression();
        self.kill_expression();
    }

    /// FormulaExpression
    fn formula_expression(&mut self) {
        self.create_expression(ExpKind::ExFormula);
        self.formula_subexpression();
        self.kill_expression();
    }

    // M i s c e l l a n e o u s

    /// ProcessLab
    fn process_lab(&mut self) {
        self.itm_process_label();
        if self.kind() == IDENTIFIER && self.ahead() == SY_COLON {
            self.read_word();
            self.read_word();
        }
    }

    /// ProcessSentence
    fn process_sentence(&mut self) {
        self.itm_start_sentence();
        self.formula_expression();
        H::finish_sentence(self);
    }

    /// InCorrSentence
    fn in_corr_sentence(&mut self) {
        self.itm_start_sentence();
        self.create_expression(ExpKind::ExFormula);
        self.create_subexpression();
        self.sub_insert_incorr_formula();
        self.kill_subexpression();
        self.kill_expression();
        H::finish_sentence(self);
    }

    /// InCorrStatement
    fn in_corr_statement(&mut self) {
        self.itm_process_label();
        self.itm_start_regular_statement();
        self.in_corr_sentence();
    }

    /// ProcessHypotheses
    fn process_hypotheses(&mut self) {
        loop {
            self.process_lab();
            self.process_sentence();
            self.itm_finish_hypothesis();
            if !self.occurs(SY_AND) {
                break;
            }
        }
    }

    /// Assumption
    fn assumption(&mut self) {
        if self.kind() == SY_THAT {
            self.itm_start_assumption(); // StartCollectiveAssumption
            self.read_word();
            self.process_hypotheses();
        } else {
            self.process_lab();
            self.process_sentence();
            self.itm_finish_hypothesis();
        }
        self.itm_finish_assumption();
    }

    /// FixedVariables
    fn fixed_variables(&mut self) {
        self.itm_start_fixed_variables();
        loop {
            self.itm_start_fixed_segment();
            loop {
                self.itm_process_fixed_variable();
                self.accept(IDENTIFIER, PA_IDENT_EXP);
                if !self.occurs(SY_COMMA) {
                    break;
                }
            }
            self.itm_process_being();
            if self.occurs(SY_BE) || self.occurs(SY_BEING) {
                self.type_expression();
            }
            self.itm_finish_fixed_segment();
            if !self.occurs(SY_COMMA) {
                break;
            }
        }
        self.itm_finish_fixed_variables();
    }

    /// ProcessChoice
    fn process_choice(&mut self) {
        self.fixed_variables();
        self.accept(SY_SUCH, PA_SUCH_EXP);
        self.accept(SY_THAT, PA_THAT_EXP);
        loop {
            self.process_lab();
            self.process_sentence();
            self.itm_finish_condition();
            if !self.occurs(SY_AND) {
                break;
            }
        }
    }

    /// Generalization
    fn generalization(&mut self) {
        self.read_word();
        self.fixed_variables();
        if self.occurs(SY_SUCH) {
            self.itm_start_assumption();
            self.accept(SY_THAT, PA_THAT_EXP);
            self.process_hypotheses();
            self.itm_finish_assumption();
        }
    }

    /// ExistentialAssumption
    fn existential_assumption(&mut self) {
        self.create_item(ItemKind::ItExistentialAssumption);
        self.read_word();
        self.process_choice();
    }

    /// Canceled
    fn canceled(&mut self) {
        self.create_item(ItemKind::ItCanceled);
        self.read_word();
        if self.kind() == NUMERAL {
            self.read_word();
        }
    }

    // S i m p l e   J u s t i f i c a t i o n s

    /// GetReferences
    fn get_references(&mut self) {
        self.itm_start_references();
        loop {
            self.read_word();
            match self.kind() {
                MML_IDENTIFIER => {
                    self.itm_start_library_references();
                    self.read_word();
                    if self.kind() == SY_COLON {
                        loop {
                            self.read_word();
                            self.itm_process_def();
                            if self.kind() == REFERENCE_SORT {
                                if self.scan.cur_word.nr != SY_DEF_REF {
                                    self.err_imm(PA_DEF_EXP);
                                }
                                self.read_word();
                            }
                            self.itm_process_theorem_number();
                            self.accept(NUMERAL, PA_NUM_EXP);
                            if self.kind() != SY_COMMA
                                || self.ahead() == IDENTIFIER
                                || self.ahead() == MML_IDENTIFIER
                            {
                                break;
                            }
                        }
                    } else {
                        self.missing_word(PA_COLON_EXP);
                    }
                    self.itm_finish_the_library_references();
                }
                IDENTIFIER => {
                    self.itm_process_private_reference();
                    self.read_word();
                }
                _ => self.wrong_word(PA_WRONG_REFERENCE_BEG),
            }
            if self.kind() != SY_COMMA {
                break;
            }
        }
        self.itm_finish_references();
    }

    /// GetSchemeReference
    fn get_scheme_reference(&mut self) {
        self.read_word();
        match self.kind() {
            MML_IDENTIFIER => {
                if H::ADDITION {
                    self.itm_start_library_references(); // StartSchemeLibraryReference
                }
                self.read_word();
                if self.kind() == SY_COLON {
                    self.read_word();
                    if self.kind() == REFERENCE_SORT {
                        if self.scan.cur_word.nr != SY_SCH_REF {
                            self.err_imm(PA_SCH_EXP);
                        }
                        self.read_word();
                    } else {
                        self.err_imm(PA_SCH_EXP);
                    }
                    self.itm_process_scheme_number();
                    self.accept(NUMERAL, PA_NUM_EXP);
                } else {
                    self.missing_word(PA_COLON_EXP);
                }
            }
            IDENTIFIER => {
                self.itm_process_scheme_reference();
                self.read_word();
            }
            _ => self.wrong_word(PA_WRONG_REFERENCE_BEG),
        }
        if self.kind() == SY_LEFT_PARANTHESIS {
            self.get_references();
            self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
        }
    }

    /// SimpleJustification
    fn simple_justification(&mut self) {
        self.itm_start_simple_justification();
        match self.kind() {
            SY_BY => self.get_references(),
            SY_SEMICOLON | SY_DOT_EQUALS => {}
            SY_FROM => self.get_scheme_reference(),
            _ => self.wrong_word(PA_WRONG_JUSTIFICATION_BEG),
        }
        self.itm_finish_simple_justification();
    }

    // S t a t e m e n t s   &   R e a s o n i n g s

    /// IgnoreProof
    fn ignore_proof(&mut self) {
        let reas_pos = self.scan.cur_pos;
        self.read_token_proc();
        let mut counter = 1;
        loop {
            match self.kind() {
                SY_PROOF | SY_NOW | SY_HEREBY | SY_CASE | SY_SUPPOSE => counter += 1,
                SY_END => counter -= 1,
                SY_RESERVE | SY_SCHEME | SY_THEOREM | SY_DEFINITION | SY_BEGIN | SY_NOTATION
                | SY_REGISTRATION | EOT => {
                    self.accept_end(reas_pos);
                    return;
                }
                _ => {}
            }
            self.read_token_proc();
            if counter == 0 {
                break;
            }
        }
    }

    /// Justification
    fn justification(&mut self) {
        self.itm_start_justification();
        if self.kind() == SY_PROOF {
            if self.proof_pragma {
                self.reasoning();
            } else {
                self.ignore_proof();
            }
        } else {
            self.simple_justification();
        }
    }

    /// ReadTypeList
    fn read_type_list(&mut self) {
        match self.kind() {
            SY_RIGHT_SQUARE_BRACKET | SY_RIGHT_PARANTHESIS => {}
            _ => loop {
                self.type_expression();
                self.itm_finish_locus_type();
                if !self.occurs(SY_COMMA) {
                    break;
                }
            },
        }
    }

    /// PrivateItem
    fn private_item(&mut self) {
        self.blk_process_link();
        if self.kind() == SY_THEN {
            self.read_word();
        }
        match self.kind() {
            SY_DEFFUNC => {
                self.create_item(ItemKind::ItPrivFuncDefinition);
                self.read_word();
                self.itm_start_private_definiendum();
                self.accept(IDENTIFIER, PA_IDENT_EXP);
                self.accept(SY_LEFT_PARANTHESIS, PA_LEFT_PARENTH_EXP);
                self.read_type_list();
                self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
                self.itm_start_private_definiens();
                self.accept(SY_EQUAL, PA_EQUALITY_EXP);
                self.term_expression();
                self.itm_finish_private_func_definienition();
            }
            SY_DEFPRED => {
                self.create_item(ItemKind::ItPrivPredDefinition);
                self.read_word();
                self.itm_start_private_definiendum();
                self.accept(IDENTIFIER, PA_IDENT_EXP);
                self.accept(SY_LEFT_SQUARE_BRACKET, PA_LEFT_SQUARE_EXP);
                self.read_type_list();
                self.accept(SY_RIGHT_SQUARE_BRACKET, PA_RIGHT_SQUARE_EXP);
                self.itm_start_private_definiens();
                self.accept(SY_MEANS, PA_MEANS_EXP);
                self.formula_expression();
                self.itm_finish_private_pred_definienition();
            }
            SY_SET => {
                self.create_item(ItemKind::ItConstantDefinition);
                self.read_word();
                loop {
                    self.itm_start_private_constant();
                    self.accept(IDENTIFIER, PA_IDENT_EXP);
                    self.accept(SY_EQUAL, PA_EQUALITY_EXP);
                    self.term_expression();
                    self.itm_finish_private_constant();
                    if !self.occurs(SY_COMMA) {
                        break;
                    }
                }
            }
            SY_RECONSIDER => {
                self.create_item(ItemKind::ItReconsider);
                self.read_word();
                loop {
                    self.itm_start_private_constant(); // ProcessReconsideredVariable
                    self.accept(IDENTIFIER, PA_IDENT_EXP);
                    if self.kind() == SY_EQUAL {
                        self.read_word();
                        self.term_expression();
                        self.itm_finish_reconsidered_term();
                    } else {
                        self.itm_finish_default_term();
                    }
                    if !self.occurs(SY_COMMA) {
                        break;
                    }
                }
                self.accept(SY_AS, PA_AS_EXP);
                self.type_expression();
                self.simple_justification();
            }
            SY_CONSIDER => {
                self.create_item(ItemKind::ItChoice);
                self.read_word();
                self.process_choice();
                self.simple_justification();
            }
            IDENTIFIER
            | SY_NOW
            | SY_FOR
            | SY_EX
            | SY_NOT
            | SY_THESIS
            | SY_LEFT_SQUARE_BRACKET
            | SY_CONTRADICTION
            | PREDICATE_SYMBOL
            | SY_DOES
            | SY_DO
            | SY_EQUAL
            | INFIX_OPERATOR_SYMBOL
            | NUMERAL
            | LEFT_CIRCUMFIX_SYMBOL
            | SY_LEFT_PARANTHESIS
            | SY_IT
            | SY_DOLAR
            | STRUCTURE_SYMBOL
            | SY_THE
            | SY_LEFT_CURLY_BRACKET
            | SY_PROOF => {
                self.create_item(ItemKind::ItRegularStatement);
                self.regular_statement();
            }
            _ => {
                self.create_item(ItemKind::ItIncorrItem);
                self.wrong_word(PA_WRONG_ITEM_BEG);
            }
        }
    }

    /// ProcessPragmas
    fn process_pragmas(&mut self) {
        while self.kind() == PRAGMA {
            set_parser_pragma(&self.scan.cur_word.spelling, &mut self.proof_pragma);
            self.blk_process_pragma();
            self.read_token_proc();
        }
    }

    /// LinearReasoning
    fn linear_reasoning(&mut self) {
        while self.kind() != SY_END {
            self.still_correct = true;
            self.process_pragmas();
            match self.kind() {
                SY_LET => {
                    self.create_item(ItemKind::ItGeneralization);
                    self.generalization();
                }
                SY_GIVEN => self.existential_assumption(),
                SY_ASSUME => {
                    self.create_item(ItemKind::ItAssumption);
                    self.read_word();
                    self.assumption();
                }
                SY_TAKE => {
                    self.create_item(ItemKind::ItExemplification);
                    self.read_word();
                    loop {
                        if self.kind() == IDENTIFIER && self.ahead() == SY_EQUAL {
                            self.itm_start_private_constant(); // ProcessExemplifyingVariable
                            self.read_word();
                            self.read_word();
                            self.term_expression();
                            self.itm_finish_exemplifying_variable();
                        } else {
                            self.itm_start_exemplifying_term();
                            self.term_expression();
                            self.itm_finish_exemplifying_term();
                        }
                        if !self.occurs(SY_COMMA) {
                            break;
                        }
                    }
                }
                SY_HEREBY => {
                    self.create_item(ItemKind::ItConclusion);
                    self.reasoning();
                }
                SY_HENCE => {
                    self.blk_process_link();
                    self.read_word();
                    self.create_item(ItemKind::ItConclusion);
                    self.regular_statement();
                }
                SY_THUS => {
                    self.read_word();
                    self.blk_process_link();
                    if self.kind() == SY_THEN {
                        self.read_word();
                    }
                    self.create_item(ItemKind::ItConclusion);
                    self.regular_statement();
                }
                SY_PER | SY_CASE | SY_SUPPOSE => return,
                SY_RESERVE | SY_SCHEME | SY_THEOREM | SY_DEFINITION | SY_BEGIN | SY_NOTATION
                | SY_REGISTRATION | EOT => return,
                SY_THEN => {
                    if self.ahead() == SY_PER {
                        self.blk_process_link();
                        self.read_word();
                        return;
                    } else {
                        self.private_item();
                    }
                }
                _ => self.private_item(),
            }
            self.semicolon();
        }
    }

    /// NonBlockReasoning.ProcessCase
    fn process_case(&mut self, case_pos: Position) {
        self.assumption();
        self.semicolon();
        self.linear_reasoning();
        if self.kind() == SY_PER {
            self.non_block_reasoning();
        }
        self.kill_block();
        self.accept_end(case_pos);
        self.semicolon();
    }

    /// The case or suppose block of NonBlockReasoning.
    fn create_case(&mut self, case_kind: TokenKind) {
        self.create_item(ItemKind::ItCaseBlock);
        if case_kind == SY_CASE {
            self.blk_create_block(BlockKind::BlCase);
        } else {
            self.blk_create_block(BlockKind::BlSuppose);
        }
    }

    /// NonBlockReasoning
    fn non_block_reasoning(&mut self) {
        if !matches!(self.kind(), SY_PER | SY_CASE | SY_SUPPOSE) {
            return;
        }
        self.create_item(ItemKind::ItPerCases);
        self.accept(SY_PER, PA_PER_EXP);
        self.accept(SY_CASES, PA_CASES_EXP);
        self.simple_justification();
        self.semicolon();
        let mut case_kind = self.kind();
        if self.kind() != SY_CASE && self.kind() != SY_SUPPOSE {
            self.missing_word(PA_SUPPOSE_OR_CASE_EXP);
            case_kind = SY_SUPPOSE;
            self.create_item(ItemKind::ItCaseBlock);
            self.blk_create_block(BlockKind::BlSuppose);
            self.create_item(ItemKind::ItSupposeHead);
            self.still_correct = true;
            let case_pos = self.scan.cur_pos;
            self.process_case(case_pos);
        }
        loop {
            while self.kind() == SY_CASE || self.kind() == SY_SUPPOSE {
                self.create_case(case_kind);
                let case_pos = self.scan.cur_pos;
                self.still_correct = true;
                if case_kind == SY_CASE {
                    self.create_item(ItemKind::ItCaseHead);
                } else {
                    self.create_item(ItemKind::ItSupposeHead);
                }
                if self.kind() != case_kind {
                    self.err_imm(58);
                }
                self.read_word();
                self.process_case(case_pos);
            }
            match self.kind() {
                SY_RESERVE | SY_SCHEME | SY_THEOREM | SY_DEFINITION | SY_BEGIN | SY_NOTATION
                | SY_REGISTRATION | EOT => return,
                SY_END => {}
                _ => {
                    self.missing_word(PA_SUPPOSE_OR_CASE_EXP);
                    self.create_case(case_kind);
                    if case_kind == SY_CASE {
                        self.create_item(ItemKind::ItCaseHead);
                    } else {
                        self.create_item(ItemKind::ItSupposeHead);
                    }
                    self.still_correct = true;
                    let case_pos = self.scan.cur_pos;
                    self.process_case(case_pos);
                }
            }
            if self.kind() == SY_END {
                break;
            }
        }
    }

    /// extBlockObj.CreateBlock
    fn blk_create_block(&mut self, kind: BlockKind) {
        if !H::ADDITION {
            H::create_block(self, kind);
            return;
        }
        self.blk_init(kind);
    }

    /// Reasoning
    fn reasoning(&mut self) {
        let reas_pos = self.scan.cur_pos;
        match self.kind() {
            SY_PROOF => {
                self.blk_create_block(BlockKind::BlProof);
                self.read_token_proc();
            }
            SY_HEREBY => {
                self.blk_create_block(BlockKind::BlHereby);
                self.read_token_proc();
            }
            SY_NOW => {
                self.blk_create_block(BlockKind::BlDiffuse);
                self.read_token_proc();
            }
            _ => {
                self.blk_create_block(BlockKind::BlProof);
                self.wrong_word(PA_PROOF_EXP);
            }
        }
        self.linear_reasoning();
        self.non_block_reasoning();
        self.kill_block();
        self.accept_end(reas_pos);
    }

    /// RegularStatement
    fn regular_statement(&mut self) {
        self.process_lab();
        self.itm_start_regular_statement();
        if self.kind() == SY_NOW {
            self.reasoning();
        } else {
            self.process_sentence();
            if self.kind() == SY_PROOF {
                self.itm_start_justification();
                if self.proof_pragma {
                    self.reasoning();
                } else {
                    self.ignore_proof();
                }
            } else {
                self.itm_start_justification();
                self.simple_justification();
                self.itm_finish_compact_statement();
                while self.kind() == SY_DOT_EQUALS {
                    self.itm_start_iterative_step();
                    self.read_word();
                    self.term_expression();
                    self.itm_start_justification();
                    self.simple_justification();
                    self.itm_finish_iterative_step();
                }
            }
        }
    }

    // P a t t e r n s

    /// GetVisible
    fn get_visible(&mut self) {
        self.itm_process_visible();
        self.visible_nbr += 1;
        self.accept(IDENTIFIER, PA_IDENT_EXP);
    }

    /// ReadVisible
    fn read_visible(&mut self) {
        self.itm_start_visible();
        self.visible_nbr = 0;
        loop {
            self.get_visible();
            if !self.occurs(SY_COMMA) {
                break;
            }
        }
    }

    /// GetModePattern
    fn get_mode_pattern(&mut self) {
        self.itm_start_mode_pattern();
        match self.kind() {
            SY_SET => {
                if self.ahead() == SY_OF {
                    self.wrong_word(PA_WRONG_MODE_PATTERN_SET);
                } else {
                    self.read_word();
                }
            }
            MODE_SYMBOL => {
                let symbol = self.scan.cur_word.nr;
                self.visible_nbr = 0;
                self.read_word();
                if self.occurs(SY_OF) {
                    self.read_visible();
                }
                let m = max_args(&self.scan.mode_max_args, symbol);
                if m < self.visible_nbr || m == 0xFF {
                    set_max_args(&mut self.scan.mode_max_args, symbol, self.visible_nbr);
                }
            }
            _ => self.wrong_word(PA_WRONG_MODE_PATTERN_BEG),
        }
        self.itm_finish_mode_pattern();
    }

    /// ReadParams
    fn read_params(&mut self) {
        if self.occurs(SY_LEFT_PARANTHESIS) {
            self.read_visible();
            self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
        } else if self.kind() == IDENTIFIER {
            self.itm_start_visible();
            self.get_visible();
        }
    }

    /// GetAttrPattern
    fn get_attr_pattern(&mut self) {
        self.itm_start_attribute_pattern();
        self.visible_nbr = 0;
        self.get_visible();
        self.accept(SY_IS, PA_IS_EXP);
        if self.occurs(SY_LEFT_PARANTHESIS) {
            self.read_visible();
            self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
        } else if self.kind() == IDENTIFIER {
            self.read_visible();
        }
        self.itm_finish_attribute_pattern();
        self.accept(ATTRIBUTE_SYMBOL, PA_ATTR_EXP);
    }

    /// GetFuncPattern
    fn get_func_pattern(&mut self) {
        self.itm_start_functor_pattern();
        match self.kind() {
            IDENTIFIER | INFIX_OPERATOR_SYMBOL | SY_LEFT_PARANTHESIS => {
                self.read_params();
                self.itm_process_functor_symbol();
                self.accept(INFIX_OPERATOR_SYMBOL, PA_FUNCT_EXP);
                self.read_params();
                self.itm_finish_functor_pattern();
            }
            LEFT_CIRCUMFIX_SYMBOL | SY_LEFT_SQUARE_BRACKET | SY_LEFT_CURLY_BRACKET => {
                self.read_word();
                self.read_visible();
                self.itm_finish_functor_pattern();
                match self.kind() {
                    SY_RIGHT_SQUARE_BRACKET | SY_RIGHT_CURLY_BRACKET | SY_RIGHT_PARANTHESIS => {
                        self.read_word()
                    }
                    _ => self.accept(RIGHT_CIRCUMFIX_SYMBOL, PA_RIGHT_BRA_EXP),
                }
            }
            _ => {
                self.wrong_word(PA_WRONG_FUNCTOR_PATTERN_BEG);
                self.itm_finish_functor_pattern();
            }
        }
    }

    /// GetPredPattern
    fn get_pred_pattern(&mut self) {
        self.itm_start_predicate_pattern();
        if self.kind() == IDENTIFIER {
            self.read_visible();
        }
        self.itm_process_predicate_symbol();
        match self.kind() {
            SY_EQUAL | PREDICATE_SYMBOL => {
                let mut symbol = self.scan.cur_word.nr;
                if self.kind() == SY_EQUAL {
                    symbol = EQUALITY_SYM;
                }
                self.visible_nbr = 0;
                self.read_word();
                if self.kind() == IDENTIFIER {
                    self.read_visible();
                }
                let m = max_args(&self.scan.pred_max_args, symbol);
                if m < self.visible_nbr || m == 0xFF {
                    set_max_args(&mut self.scan.pred_max_args, symbol, self.visible_nbr);
                }
            }
            _ => self.wrong_word(PA_WRONG_PRED_PATTERN),
        }
        self.itm_finish_predicate_pattern();
    }

    /// Specification
    fn specification(&mut self) {
        self.accept(SY_ARROW, PA_ARROW_EXP);
        self.type_expression();
        self.itm_finish_specification();
    }

    /// GetStructPatterns
    fn get_struct_patterns(&mut self) {
        self.create_item(ItemKind::ItDefStruct);
        self.read_word();
        if self.kind() == SY_LEFT_PARANTHESIS {
            loop {
                self.read_word();
                self.type_expression();
                self.itm_finish_prefix();
                if self.kind() != SY_COMMA {
                    break;
                }
            }
            self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
        }
        self.itm_process_structure_symbol();
        let mut structure_symbol = 0xFF;
        if self.kind() == STRUCTURE_SYMBOL {
            structure_symbol = self.scan.cur_word.nr;
        }
        self.accept(STRUCTURE_SYMBOL, PA_STRUCT_EXP1);
        if self.occurs(SY_OVER) {
            self.read_visible();
        }
        self.itm_start_fields();
        if structure_symbol != 0xFF {
            let m = max_args(&self.scan.struct_mode_max_args, structure_symbol);
            if m < self.visible_nbr || m == 0xFF {
                set_max_args(
                    &mut self.scan.struct_mode_max_args,
                    structure_symbol,
                    self.visible_nbr,
                );
            }
        }
        self.accept(SY_STRUCT_LEFT_BRACKET, PA_LEFT_DOUBLE_EXP);
        loop {
            self.itm_start_aggr_patt_segment();
            loop {
                self.itm_process_field();
                self.accept(SELECTOR_SYMBOL, PA_SELECT_EXP1);
                if !self.occurs(SY_COMMA) {
                    break;
                }
            }
            self.specification();
            self.itm_finish_aggr_patt_segment();
            if !self.occurs(SY_COMMA) {
                break;
            }
        }
        self.itm_finish_fields();
        self.accept(SY_STRUCT_RIGHT_BRACKET, PA_RIGHT_DOUBLE_EXP);
    }

    // D e f i n i t i o n s

    /// ConstructionType
    fn construction_type(&mut self) {
        self.itm_start_construction_type();
        if self.kind() == SY_ARROW {
            self.read_word();
            self.type_expression();
        }
        self.itm_finish_specification(); // FinishConstructionType
    }

    /// Correctness
    fn correctness(&mut self) {
        while self.kind() == SY_CORRECTNESS_CONDITION {
            self.still_correct = true;
            self.create_item(ItemKind::ItCorrCond);
            self.read_word();
            self.justification();
            self.semicolon();
        }
        self.itm_process_correctness();
        if self.kind() == SY_CORRECTNESS {
            self.still_correct = true;
            self.create_item(ItemKind::ItCorrectness);
            self.read_word();
            self.justification();
            self.semicolon();
        }
    }

    /// The definiens of Definition (after `means` or `equals`); `term`
    /// for `equals`.
    fn definiens(&mut self, term: bool) {
        self.itm_process_means(if term {
            HowToDefine::DfEquals
        } else {
            HowToDefine::DfMeans
        });
        self.read_word();
        if self.occurs(SY_COLON) {
            self.itm_process_definiens_label();
            self.accept(IDENTIFIER, PA_IDENT_EXP);
            self.accept(SY_COLON, PA_COLON_EXP);
        } else {
            self.itm_process_definiens_label();
        }
        let expression = |p: &mut Parser<H>| {
            if term {
                p.term_expression()
            } else {
                p.formula_expression()
            }
        };
        if !term {
            self.itm_start_definiens();
        } else {
            self.itm_start_equals();
        }
        expression(self);
        if self.kind() == SY_IF {
            self.itm_start_guard();
            self.read_word();
            self.formula_expression();
            self.itm_finish_guard();
            while self.occurs(SY_COMMA) {
                expression(self);
                self.itm_start_guard();
                self.accept(SY_IF, PA_IF_EXP);
                self.formula_expression();
                self.itm_finish_guard();
            }
            if self.kind() == SY_OTHERWISE {
                self.read_word();
                expression(self);
                self.itm_finish_otherwise();
            }
        } else {
            self.itm_finish_otherwise();
        }
        self.itm_finish_definiens();
    }

    /// Definition
    fn definition(&mut self) {
        let def_kind = self.kind();
        let mut definiens_expected = true;
        match self.kind() {
            SY_MODE => {
                self.create_item(ItemKind::ItDefMode);
                self.read_word();
                self.get_mode_pattern();
                if self.kind() == SY_IS {
                    self.itm_start_expansion();
                    self.read_word();
                    self.type_expression();
                    definiens_expected = false;
                } else {
                    self.construction_type();
                }
            }
            SY_ATTR => {
                self.create_item(ItemKind::ItDefAttr);
                self.read_word();
                self.get_attr_pattern();
            }
            SY_STRUCT => {
                self.get_struct_patterns();
                definiens_expected = false;
            }
            SY_FUNC => {
                self.create_item(ItemKind::ItDefFunc);
                self.read_word();
                self.get_func_pattern();
                self.construction_type();
            }
            SY_PRED => {
                self.create_item(ItemKind::ItDefPred);
                self.read_word();
                self.get_pred_pattern();
            }
            _ => {}
        }
        if definiens_expected {
            match self.kind() {
                SY_MEANS => self.definiens(false),
                SY_EQUALS => {
                    if def_kind != SY_FUNC {
                        self.wrong_word(PA_UNEXP_EQUALS);
                    } else {
                        self.definiens(true);
                    }
                }
                _ => {}
            }
        }
        self.semicolon();
        self.correctness();
        while self.kind() == SY_PROPERTY {
            self.create_item(ItemKind::ItProperty);
            self.still_correct = true;
            self.read_word();
            self.justification();
            self.semicolon();
        }
    }

    /// CurrPatternKind
    fn curr_pattern_kind(&self) -> TokenKind {
        let (k, a) = (self.kind(), self.ahead());
        if k == MODE_SYMBOL {
            MODE_SYMBOL
        } else if k == STRUCTURE_SYMBOL {
            STRUCTURE_SYMBOL
        } else if k == IDENTIFIER && a == SY_IS {
            ATTRIBUTE_SYMBOL
        } else if matches!(
            k,
            LEFT_CIRCUMFIX_SYMBOL
                | SY_LEFT_CURLY_BRACKET
                | SY_LEFT_SQUARE_BRACKET
                | SY_LEFT_PARANTHESIS
                | INFIX_OPERATOR_SYMBOL
        ) || (k == IDENTIFIER && a == INFIX_OPERATOR_SYMBOL)
        {
            INFIX_OPERATOR_SYMBOL
        } else if k == PREDICATE_SYMBOL
            || k == SY_EQUAL
            || (k == IDENTIFIER && matches!(a, SY_COMMA | PREDICATE_SYMBOL | SY_EQUAL))
        {
            PREDICATE_SYMBOL
        } else if k == SY_THE && a == SELECTOR_SYMBOL {
            SELECTOR_SYMBOL
        } else if k == SY_THE && a == STRUCTURE_SYMBOL {
            FORGETFUL_FUNCTOR
        } else {
            SY_ERROR
        }
    }

    /// Synonym
    fn synonym(&mut self) {
        self.read_word();
        match self.curr_pattern_kind() {
            MODE_SYMBOL => {
                self.create_item(ItemKind::ItModeNotation);
                self.get_mode_pattern();
                self.itm_process_synonym();
                self.accept(SY_FOR, PA_FOR_EXP);
                self.get_mode_pattern();
            }
            ATTRIBUTE_SYMBOL => {
                self.create_item(ItemKind::ItAttrSynonym);
                self.get_attr_pattern();
                self.itm_process_synonym();
                self.accept(SY_FOR, PA_FOR_EXP);
                self.get_attr_pattern();
            }
            INFIX_OPERATOR_SYMBOL => {
                self.create_item(ItemKind::ItFuncNotation);
                self.get_func_pattern();
                self.itm_process_synonym();
                self.accept(SY_FOR, PA_FOR_EXP);
                self.get_func_pattern();
            }
            PREDICATE_SYMBOL => {
                self.create_item(ItemKind::ItPredSynonym);
                self.get_pred_pattern();
                self.itm_process_synonym();
                self.accept(SY_FOR, PA_FOR_EXP);
                self.get_pred_pattern();
            }
            _ => {
                self.create_item(ItemKind::ItIncorrItem);
                self.err_imm(PA_WRONG_PATT_BEG);
            }
        }
    }

    /// Antonym
    fn antonym(&mut self) {
        self.read_word();
        match self.curr_pattern_kind() {
            ATTRIBUTE_SYMBOL => {
                self.create_item(ItemKind::ItAttrAntonym);
                self.get_attr_pattern();
                self.itm_process_synonym();
                self.accept(SY_FOR, PA_FOR_EXP);
                self.get_attr_pattern();
            }
            PREDICATE_SYMBOL => {
                self.create_item(ItemKind::ItPredAntonym);
                self.get_pred_pattern();
                self.itm_process_synonym();
                self.accept(SY_FOR, PA_FOR_EXP);
                self.get_pred_pattern();
            }
            _ => {
                self.create_item(ItemKind::ItIncorrItem);
                self.err_imm(PA_WRONG_PATT_BEG);
            }
        }
    }

    /// UnexpectedItem
    fn unexpected_item(&mut self) {
        match self.kind() {
            SY_CASE | SY_SUPPOSE | SY_HEREBY => {
                self.err_imm(PA_WRONG_ITEM_BEG);
                self.read_word();
                if self.kind() == SY_THAT {
                    self.read_word();
                }
                self.private_item();
            }
            SY_PER => {
                self.create_item(ItemKind::ItIncorrItem);
                self.err_imm(PA_WRONG_ITEM_BEG);
                self.read_word();
                if self.kind() == SY_CASES {
                    self.read_word();
                    self.in_corr_statement();
                    self.simple_justification();
                }
            }
            _ => {
                self.err_imm(PA_UNEXP_ITEM_BEG);
                self.still_correct = true;
                self.private_item();
            }
        }
    }

    /// The tokens that end a definitional, notation or registration block.
    fn block_break(k: TokenKind) -> bool {
        matches!(
            k,
            SY_BEGIN
                | EOT
                | SY_RESERVE
                | SY_SCHEME
                | SY_THEOREM
                | SY_DEFINITION
                | SY_REGISTRATION
                | SY_NOTATION
        )
    }

    /// DefinitionalBlock
    fn definitional_block(&mut self) {
        self.create_item(ItemKind::ItDefinition);
        self.blk_create_block(BlockKind::BlDefinition);
        let def_pos = self.scan.cur_pos;
        self.read_word();
        while self.kind() != SY_END {
            self.still_correct = true;
            self.blk_process_redefine();
            if self.occurs(SY_REDEFINE)
                && !matches!(self.kind(), SY_MODE | SY_ATTR | SY_FUNC | SY_PRED)
            {
                self.error(self.scan.prev_pos, PA_UNEXP_REDEF);
            }
            match self.kind() {
                SY_MODE | SY_ATTR | SY_STRUCT | SY_FUNC | SY_PRED => self.definition(),
                k if Self::block_break(k) => break,
                PRAGMA => self.process_pragmas(),
                _ => {
                    match self.kind() {
                        SY_LET => {
                            self.create_item(ItemKind::ItLociDeclaration);
                            self.generalization();
                        }
                        SY_GIVEN => self.existential_assumption(),
                        SY_ASSUME => {
                            self.create_item(ItemKind::ItAssumption);
                            self.read_word();
                            self.assumption();
                        }
                        SY_CANCELED => self.canceled(),
                        SY_CASE | SY_SUPPOSE | SY_PER | SY_HEREBY => self.unexpected_item(),
                        _ => self.private_item(),
                    }
                    self.semicolon();
                }
            }
        }
        self.kill_block();
        self.accept_end(def_pos);
    }

    /// NotationBlock
    fn notation_block(&mut self) {
        self.create_item(ItemKind::ItDefinition);
        self.blk_create_block(BlockKind::BlNotation);
        let def_pos = self.scan.cur_pos;
        self.read_word();
        while self.kind() != SY_END {
            self.still_correct = true;
            match self.kind() {
                k if Self::block_break(k) => break,
                PRAGMA => self.process_pragmas(),
                _ => {
                    match self.kind() {
                        SY_SYNONYM => self.synonym(),
                        SY_ANTONYM => self.antonym(),
                        SY_LET => {
                            self.create_item(ItemKind::ItLociDeclaration);
                            self.read_word();
                            self.fixed_variables();
                        }
                        _ => self.unexpected_item(),
                    }
                    self.semicolon();
                }
            }
        }
        self.kill_block();
        self.accept_end(def_pos);
    }

    /// ATTSubexpression
    fn att_subexpression(&mut self) -> ExpKind {
        let mut exp_kind = ExpKind::ExNull;
        self.sub_start_attributes();
        while self.attribute_beg() {
            self.sub_process_non();
            let attr_exp = self.kind() == SY_NON;
            if self.kind() == SY_NON {
                self.read_word();
            }
            let (k, a) = (self.kind(), self.ahead());
            if (in_term_beg_sys(k) && k != STRUCTURE_SYMBOL)
                || (k == STRUCTURE_SYMBOL && a == SY_STRUCT_LEFT_BRACKET)
            {
                if exp_kind == ExpKind::ExNull {
                    exp_kind = ExpKind::ExTerm;
                }
                self.sub_start_attribute_arguments();
                self.process_arguments();
                self.sub_complete_attribute_arguments(); // FinishAttributeArguments
            }
            if self.kind() == ATTRIBUTE_SYMBOL {
                exp_kind = ExpKind::ExAdjectiveCluster;
                self.sub_process_attribute();
                self.read_word();
            } else {
                if attr_exp || exp_kind == ExpKind::ExAdjectiveCluster {
                    self.sub_process_attribute();
                    self.syn_err(self.scan.cur_pos, PA_ATTR_EXP);
                }
                break;
            }
        }
        exp_kind
    }

    /// The type of a cluster registration (after `for`).
    fn cluster_type(&mut self) {
        self.create_expression(ExpKind::ExType);
        self.create_subexpression();
        self.sub_start_type();
        self.sub_start_attributes();
        self.get_adjective_cluster();
        self.radix_type_subexpression();
        self.sub_complete_type();
        self.kill_subexpression();
        self.kill_expression();
    }

    /// The consequent of a cluster registration.
    fn cluster_consequent(&mut self) {
        self.create_expression(ExpKind::ExAdjectiveCluster);
        self.create_subexpression();
        self.sub_start_attributes();
        if self.att_subexpression() != ExpKind::ExAdjectiveCluster {
            self.err_imm(PA_ADJ_CLUSTER_EXP);
        }
        self.sub_complete_adjective_cluster();
        self.kill_subexpression();
        self.kill_expression();
        self.itm_finish_consequent();
    }

    /// RegisterCluster
    fn register_cluster(&mut self) {
        self.create_item(ItemKind::ItCluster);
        self.read_word();
        if self.kind() == IDENTIFIER && self.ahead() == SY_ARROW {
            self.err_imm(PA_FUNCT_EXP);
        }
        self.itm_start_attributes();
        self.create_expression(ExpKind::ExAdjectiveCluster);
        self.create_subexpression();
        let exp_kind = self.att_subexpression();
        match exp_kind {
            ExpKind::ExTerm => self.sub_complete_cluster_term(),
            ExpKind::ExNull | ExpKind::ExAdjectiveCluster => self.sub_complete_adjective_cluster(),
            _ => {}
        }
        self.kill_subexpression();
        self.kill_expression();
        match exp_kind {
            ExpKind::ExTerm => {
                self.itm_finish_cluster_term();
                self.accept(SY_ARROW, PA_ARROW_EXP);
                self.cluster_consequent();
                if self.kind() == SY_FOR {
                    self.read_word();
                    self.cluster_type();
                }
            }
            ExpKind::ExNull | ExpKind::ExAdjectiveCluster => match self.kind() {
                SY_ARROW => {
                    self.itm_finish_antecedent();
                    self.read_word();
                    self.cluster_consequent();
                    self.accept(SY_FOR, PA_FOR_EXP);
                    self.cluster_type();
                }
                SY_FOR => {
                    self.itm_finish_consequent();
                    self.read_word();
                    self.cluster_type();
                }
                _ => {
                    self.syn_err(self.scan.cur_pos, PA_FOR_OR_ARROW_EXPECTED);
                    self.itm_finish_consequent();
                    self.create_expression(ExpKind::ExType);
                    self.create_subexpression();
                    self.sub_start_type();
                    self.sub_insert_incorr_type();
                    self.sub_complete_type();
                    self.kill_subexpression();
                    self.kill_expression();
                }
            },
            _ => {}
        }
        self.semicolon();
        self.correctness();
    }

    /// Reduction
    fn reduction(&mut self) {
        self.create_item(ItemKind::ItReduction);
        self.read_word();
        if self.kind() == IDENTIFIER && self.ahead() == SY_ARROW {
            self.err_imm(PA_FUNCT_EXP);
        }
        self.term_expression();
        self.itm_process_func_reduction();
        self.accept(SY_TO, PA_TO_EXP);
        self.term_expression();
        self.semicolon();
        self.correctness();
    }

    /// Identification
    fn identification(&mut self) {
        self.create_item(ItemKind::ItIdentify);
        self.read_word();
        self.get_func_pattern();
        self.itm_process_synonym(); // ProcessFuncIdentify
        self.accept(SY_WITH, PA_WITH_EXP);
        self.get_func_pattern();
        self.itm_complete_func_identify();
        if self.kind() == SY_WHEN {
            self.read_word();
            loop {
                self.itm_process_left_locus();
                self.accept(IDENTIFIER, PA_IDENT_EXP);
                self.accept(SY_EQUAL, PA_EQUALITY_EXP);
                self.itm_process_right_locus();
                self.accept(IDENTIFIER, PA_IDENT_EXP);
                if !self.occurs(SY_COMMA) {
                    break;
                }
            }
        }
        self.semicolon();
        self.correctness();
    }

    /// RegisterProperty
    fn register_property(&mut self) {
        self.create_item(ItemKind::ItPropertyRegistration);
        if PropertyKind::from_ordinal(self.scan.cur_word.nr) == PropertyKind::SySethood {
            self.read_word();
            self.accept(SY_OF, PA_OF_EXP);
            self.type_expression();
            self.itm_finish_sethood_properties();
            self.justification();
        } else {
            self.syn_err(self.scan.cur_pos, PA_STILL_NOT_IMPLEMENTED);
        }
        self.semicolon();
    }

    /// RegistrationBlock
    fn registration_block(&mut self) {
        self.create_item(ItemKind::ItDefinition);
        self.blk_create_block(BlockKind::BlRegistration);
        let def_pos = self.scan.cur_pos;
        self.read_word();
        while self.kind() != SY_END {
            self.still_correct = true;
            match self.kind() {
                SY_CLUSTER => self.register_cluster(),
                SY_REDUCE => self.reduction(),
                SY_IDENTIFY => self.identification(),
                SY_PROPERTY => self.register_property(),
                k if Self::block_break(k) => break,
                PRAGMA => self.process_pragmas(),
                _ => {
                    match self.kind() {
                        SY_LET => {
                            self.create_item(ItemKind::ItLociDeclaration);
                            self.read_word();
                            self.fixed_variables();
                        }
                        SY_CANCELED => self.canceled(),
                        SY_CASE | SY_SUPPOSE | SY_PER | SY_HEREBY => self.unexpected_item(),
                        _ => self.private_item(),
                    }
                    self.semicolon();
                }
            }
        }
        self.kill_block();
        self.accept_end(def_pos);
    }

    /// Reservation
    fn reservation(&mut self) {
        self.create_item(ItemKind::ItReservation);
        self.read_word();
        loop {
            self.itm_start_reservation_segment();
            loop {
                self.itm_process_reserved_identifier();
                self.accept(IDENTIFIER, PA_IDENT_EXP);
                if !self.occurs(SY_COMMA) {
                    break;
                }
            }
            self.accept(SY_FOR, PA_FOR_EXP);
            self.create_expression(ExpKind::ExResType);
            self.type_subexpression();
            self.kill_expression();
            self.itm_finish_reservation_segment();
            if !self.occurs(SY_COMMA) {
                break;
            }
        }
    }

    /// Theorem
    fn theorem(&mut self) {
        self.create_item(ItemKind::ItTheorem);
        self.read_word();
        self.process_lab();
        self.itm_start_theorem_body();
        self.process_sentence();
        self.justification();
    }

    /// Axiom
    fn axiom(&mut self) {
        self.create_item(ItemKind::ItAxiom);
        self.read_word();
        self.process_lab();
        self.itm_start_theorem_body();
        self.process_sentence();
    }

    // M a i n   ( w i t h   S c h e m e s )

    /// The demonstration of a scheme (the tail of SchemeBlock).
    fn scheme_demonstration(&mut self, scheme_pos: Position, proof_read: bool) {
        if !self.proof_pragma {
            self.blk_start_scheme_demonstration();
            self.ignore_proof();
            self.blk_finish_scheme_demonstration();
        } else {
            self.still_correct = true;
            if proof_read {
                self.accept(SY_PROOF, PA_PROOF_EXP);
            } else if self.kind() == SY_PROOF {
                self.wrong_word(PA_PROOF_EXP);
                self.still_correct = true;
                self.read_word();
            }
            self.blk_start_scheme_demonstration();
            self.linear_reasoning();
            if self.kind() == SY_PER {
                self.non_block_reasoning();
            }
            self.accept_end(scheme_pos);
            self.blk_finish_scheme_demonstration();
        }
    }

    /// SchemeBlock
    fn scheme_block(&mut self) {
        self.create_item(ItemKind::ItSchemeBlock);
        self.blk_create_block(BlockKind::BlPublicScheme);
        self.read_word();
        self.create_item(ItemKind::ItSchemeHead);
        self.itm_process_scheme_name();
        let scheme_pos = self.scan.prev_pos;
        if self.kind() == IDENTIFIER {
            self.read_word();
        }
        self.accept(SY_LEFT_CURLY_BRACKET, PA_LEFT_CURLED_EXP);
        loop {
            self.itm_start_scheme_segment();
            loop {
                self.itm_process_scheme_variable();
                self.accept(IDENTIFIER, PA_IDENT_EXP);
                if !self.occurs(SY_COMMA) {
                    break;
                }
            }
            self.itm_start_scheme_qualification();
            match self.kind() {
                SY_LEFT_SQUARE_BRACKET => {
                    self.read_word();
                    self.read_type_list();
                    self.itm_finish_scheme_qualification();
                    self.accept(SY_RIGHT_SQUARE_BRACKET, PA_RIGHT_SQUARE_EXP);
                }
                SY_LEFT_PARANTHESIS => {
                    self.read_word();
                    self.read_type_list();
                    self.itm_finish_scheme_qualification();
                    self.accept(SY_RIGHT_PARANTHESIS, PA_RIGHT_PARENTH_EXP);
                    self.specification();
                }
                _ => {
                    self.err_imm(PA_WRONG_SCHEME_VAR_QUAL);
                    self.itm_finish_scheme_qualification();
                    self.specification();
                }
            }
            self.itm_finish_scheme_segment();
            if !self.occurs(SY_COMMA) {
                break;
            }
        }
        self.accept(SY_RIGHT_CURLY_BRACKET, PA_RIGHT_CURLED_EXP);
        self.accept(SY_COLON, PA_COLON_EXP);
        self.formula_expression();
        self.itm_finish_scheme_thesis();
        if self.kind() == SY_PROVIDED {
            loop {
                self.read_word();
                self.process_lab();
                self.process_sentence();
                self.itm_finish_scheme_premise();
                if self.kind() != SY_AND {
                    break;
                }
            }
        }
        self.itm_finish_scheme_declaration();
        if self.kind() == SY_PROOF {
            self.kill_item(); // the only KillItem outside of Semicolon
            self.scheme_demonstration(scheme_pos, true);
        } else {
            self.semicolon();
            self.scheme_demonstration(scheme_pos, false);
        }
        self.kill_block();
    }

    /// Parse
    pub fn parse(&mut self) {
        self.read_token_proc();
        while self.kind() != SY_BEGIN && self.kind() != EOT {
            self.read_token_proc();
        }
        if self.kind() == EOT {
            self.err_imm(213);
        } else {
            self.blk_start_proper_text();
            self.blk_process_begin();
            self.accept(SY_BEGIN, 213);
            while self.kind() != EOT {
                while matches!(self.kind(), SY_BEGIN | PRAGMA) {
                    self.process_pragmas();
                    if self.kind() == SY_BEGIN {
                        self.blk_process_begin();
                        self.read_token_proc();
                    }
                }
                self.still_correct = true;
                if self.kind() == SY_END {
                    loop {
                        self.err_imm(216);
                        self.read_token_proc();
                        if self.kind() == SY_SEMICOLON {
                            self.read_token_proc();
                        }
                        if self.kind() != SY_END {
                            break;
                        }
                    }
                    if self.kind() == SY_BEGIN {
                        continue;
                    }
                }
                if self.kind() == EOT {
                    break;
                }
                match self.kind() {
                    SY_SCHEME => self.scheme_block(),
                    SY_DEFINITION => self.definitional_block(),
                    SY_NOTATION => self.notation_block(),
                    SY_REGISTRATION => self.registration_block(),
                    SY_RESERVE => self.reservation(),
                    SY_THEOREM => self.theorem(),
                    SY_AXIOM => self.axiom(),
                    SY_CANCELED => self.canceled(),
                    SY_CASE | SY_SUPPOSE | SY_PER | SY_HEREBY => self.unexpected_item(),
                    _ => self.private_item(),
                }
                self.semicolon();
            }
        }
        self.kill_block();
    }
}

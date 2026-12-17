// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of ProcessingArticleObj of base/block_and_item.pas: the walker over
//! the article tree (Process_Article and its Process_* methods) that the
//! MSM stage (FirstIdentArticleObj, see `first_identification`)
//! specialises.
//!
//! The virtual methods are the methods of the trait `ProcessingArticle`;
//! their default bodies are the free functions of this module (same names),
//! which an overriding method calls for `inherited`. Pascal `var`
//! parameters, through which a method replaces an object of the tree, and
//! the objects changed in place are `&mut` references; block and item
//! pointers are BlockId and ItemId.
//!
//! The walker keeps a stack of the objects the factories CreateBlock,
//! CreateItem and CreateExpressionsVariableLevel make (biBlockObj,
//! biItemObj, biSubexpObj or the descendants of an implementer, the type
//! `Stacked`): one for every block, item, quantified formula and Fraenkel
//! term being walked; nBlockPtr is the stack index of the current block.
//! The global CurPos of errhan, which the walker sets, is kept with the
//! stack (`ProcessingArticleObj::cur_pos`).
//!
//! While an item is walked its content is taken out of the tree (and put
//! back afterwards), so that the methods get it as `&mut` while the
//! walker reaches the blocks through the tree.
//!
//! BlockAndItemObj, the simpler walker of the unit (blocks, items and
//! justifications) that the transfer stage specialises, is the trait
//! `BlockAndItem` in the same style; its default bodies are the free
//! functions `bi_...`.
//!
//! Not ported: CreateExpression (never called), the display on screen
//! (nDisplayInformationOnScreen) and the destructors.

use crate::abstract_syntax::{Adjective, Formula, QualifiedSegment, Term, Type, Variable};
use crate::syntax::{BlockKind, ItemKind};
use crate::within_expr::{binary_args, fraenkel_parts, quantified_parts};
use crate::wsm::*;
use mizar_scanner::Position;
use std::cell::Cell;
use std::rc::Rc;

/// The state of ProcessingArticleObj (nStackArr, nStackCnt, nBlockPtr)
/// and the global CurPos.
#[derive(Debug)]
pub struct ProcessingArticleObj<S> {
    /// nStackArr[0..nStackCnt]
    pub stack: Vec<S>,
    /// nBlockPtr: the index in `stack` of the current block
    pub block_ptr: usize,
    /// CurPos (errhan), shared with the panic hook of the stage
    pub cur_pos: Rc<Cell<Position>>,
}

impl<S> ProcessingArticleObj<S> {
    /// ProcessingArticleObj.Init (CurPos is the one given)
    pub fn new(cur_pos: Position) -> ProcessingArticleObj<S> {
        ProcessingArticleObj {
            stack: Vec::new(),
            block_ptr: 0,
            cur_pos: Rc::new(Cell::new(cur_pos)),
        }
    }

    /// nStackCnt
    pub fn stack_cnt(&self) -> usize {
        self.stack.len() - 1
    }

    /// nStackArr\[nStackCnt]
    pub fn top(&mut self) -> &mut S {
        self.stack.last_mut().expect("empty stack")
    }
}

/// CompactStatementPtr(aRStm)^ for a CompactStatementObj or
/// IterativeEqualityObj (a DiffuseStatementObj panics).
pub fn compact_mut(r: &mut RegularStatement) -> &mut CompactStatement {
    match r {
        RegularStatement::Compact(c) => c,
        RegularStatement::IterativeEquality(i) => &mut i.compact,
        RegularStatement::Diffuse { .. } => {
            panic!("a DiffuseStatementObj used as a CompactStatementObj")
        }
    }
}

fn item_content_mismatch(kind: ItemKind, content: &Option<ItemContent>) -> ! {
    panic!("item kind {kind:?} with content {content:?}")
}

/// ProcessingArticleObj
pub trait ProcessingArticle {
    /// The objects of the stack.
    type Stacked;

    /// nStackArr, nBlockPtr, CurPos
    fn pa(&mut self) -> &mut ProcessingArticleObj<Self::Stacked>;
    /// nTextProper
    fn text_proper(&mut self) -> &mut WsTextProper;

    /// CreateBlock
    fn create_block(&mut self, block_kind: BlockKind) -> Self::Stacked;
    /// CreateItem
    fn create_item(&mut self, item_kind: ItemKind) -> Self::Stacked;
    /// CreateExpressionsVariableLevel
    fn create_expressions_variable_level(&mut self) -> Self::Stacked;

    fn process_article(&mut self) {
        process_article(self)
    }

    fn process_start_block(&mut self, _ws_block: BlockId) {}
    fn process_finish_block(&mut self, _ws_block: BlockId) {}
    fn process_block(&mut self, ws_block: Option<BlockId>) {
        process_block(self, ws_block)
    }
    fn process_definition(&mut self, ws_block: Option<BlockId>) {
        self.process_block(ws_block)
    }
    fn process_case_block(&mut self, ws_block: Option<BlockId>) {
        self.process_block(ws_block)
    }
    fn process_scheme(&mut self, ws_block: Option<BlockId>) {
        self.process_block(ws_block)
    }
    fn process_scheme_premises(&mut self, schema: &mut Scheme) {
        process_scheme_premises(self, schema)
    }

    fn process_implicitly_redefined_variable(&mut self, _res: &mut TypeChange) {}
    fn process_redefined_variable(&mut self, res: &mut TypeChange) {
        process_redefined_variable(self, res)
    }
    fn process_exemplifying_variable(&mut self, exampl: &mut Example) {
        process_exemplifying_variable(self, exampl)
    }
    fn process_implicit_examplification(&mut self, exampl: &mut Example) {
        process_implicit_examplification(self, exampl)
    }
    fn process_field_in_structure_definition(&mut self, _field: &mut FieldSymbol) {}
    fn process_fields_in_structure_definition(&mut self, strukt: &mut StructureDefinition) {
        process_fields_in_structure_definition(self, strukt)
    }
    fn process_constant_definition(&mut self, def: &mut ConstantDefinition) {
        process_constant_definition(self, def)
    }

    fn process_section(&mut self) {}
    fn process_pragma(&mut self, _pragma: &mut Pragma) {}

    fn process_theorem(&mut self, c_stm: &mut CompactStatement, block: Option<BlockId>) {
        self.process_compact_statement(c_stm, block)
    }
    fn process_start_item(&mut self, _ws_item: ItemId) {}
    fn process_finish_item(&mut self, _ws_item: ItemId) {}
    /// DisplayLine(CurPos.Line, ErrorNbr) of Process_Item when
    /// nDisplayInformationOnScreen (FirstIdentArticleObj)
    fn display_item_line(&mut self, _line: i32) {}
    fn process_item(&mut self, ws_item: ItemId) {
        process_item(self, ws_item)
    }

    fn process_adjective(&mut self, attr: &mut Adjective) {
        process_adjective(self, attr)
    }
    fn process_adjective_list(&mut self, cluster: &mut [Adjective]) {
        process_adjective_list(self, cluster)
    }
    fn process_variable(&mut self, _var: &mut Variable) {}
    fn process_implicitly_qualified_variable(&mut self, segm: &mut QualifiedSegment) {
        process_implicitly_qualified_variable(self, segm)
    }
    fn process_variables_segment(&mut self, segm: &mut QualifiedSegment) {
        process_variables_segment(self, segm)
    }
    fn process_fixed_variable(&mut self, _var: &mut Variable) {}
    fn process_implicitly_qualified_fixed_variable(&mut self, segm: &mut QualifiedSegment) {
        process_implicitly_qualified_fixed_variable(self, segm)
    }
    fn process_fixed_variables_segment(&mut self, segm: &mut QualifiedSegment) {
        process_fixed_variables_segment(self, segm)
    }
    fn process_choice_variable(&mut self, _var: &mut Variable) {}
    fn process_implicitly_qualified_choice_variable(&mut self, segm: &mut QualifiedSegment) {
        process_implicitly_qualified_choice_variable(self, segm)
    }
    fn process_choice_variables_segment(&mut self, segm: &mut QualifiedSegment) {
        process_choice_variables_segment(self, segm)
    }
    fn process_start_variable_segment(&mut self) {}
    fn process_finish_variable_segment(&mut self) {}
    fn process_finish_one_variable_segment(&mut self) {}
    fn process_start_reconsidering_variable_segment(&mut self) {}
    fn process_finish_reconsidering_variable_segment(&mut self) {}

    fn process_start_reserved_variables(&mut self, _res_vars: &mut ReservationSegment) {}
    fn process_finish_reserved_variables(&mut self, _res_vars: &mut ReservationSegment) {}
    fn process_reserved_variable(&mut self, _var: &mut Variable) {}
    fn process_start_private_functor(&mut self) {}
    fn process_finish_private_functor(&mut self) {}
    fn process_local_functor_variable(&mut self, _var: &mut Variable, _arg_nbr: i32) {}
    fn process_start_private_predicate(&mut self) {}
    fn process_finish_private_predicate(&mut self) {}
    fn process_local_predicate_variable(&mut self, _var: &mut Variable, _arg_nbr: i32) {}

    fn process_start_scheme_segment(&mut self, _sgm: &mut SchemeSegment) {}
    fn process_finish_scheme_segment(&mut self, _sgm: &mut SchemeSegment) {}
    fn process_scheme_predicate_variable(&mut self, _var: &mut Variable, _arg_nbr: i32) {}
    fn process_scheme_functor_variable(&mut self, _var: &mut Variable, _arg_nbr: i32) {}
    fn process_scheme_conclusion(&mut self, frm: &mut Formula) {
        self.process_formula_with_fv_scope(frm)
    }

    fn process_type(&mut self, typ: &mut Type) {
        process_type(self, typ)
    }
    fn process_binary_formula(&mut self, frm: &mut Formula) {
        process_binary_formula(self, frm)
    }
    fn process_private_predicate_formula(&mut self, frm: &mut Formula) {
        process_private_predicate_formula(self, frm)
    }
    fn process_start_quantified_formula(&mut self, _frm: &mut Formula) {}
    fn process_finish_quantified_formula(&mut self, _frm: &mut Formula) {}
    fn process_formula(&mut self, frm: &mut Formula) {
        process_formula(self, frm)
    }
    fn process_term_list(&mut self, trm_list: &mut [Term]) {
        process_term_list(self, trm_list)
    }
    fn process_simple_term(&mut self, _trm: &mut Term) {}
    fn process_private_functor_term(&mut self, trm: &mut Term) {
        process_private_functor_term(self, trm)
    }
    fn process_internal_selector_term(&mut self, _trm: &mut Term) {}
    fn process_start_fraenkel_term(&mut self, _trm: &mut Term) {}
    fn process_finish_fraenkel_term(&mut self, _trm: &mut Term) {}
    fn process_fraenkel_terms_scope(&mut self, frm: &mut Formula) {
        self.process_formula(frm)
    }
    fn process_term(&mut self, trm: &mut Term) {
        process_term(self, trm)
    }

    fn process_type_with_fv_scope(&mut self, typ: &mut Type) {
        self.process_type(typ)
    }
    fn process_term_with_fv_scope(&mut self, trm: &mut Term) {
        self.process_term(trm)
    }
    fn process_formula_with_fv_scope(&mut self, frm: &mut Formula) {
        self.process_formula(frm)
    }
    fn process_type_list(&mut self, type_list: &mut [Type]) {
        process_type_list(self, type_list)
    }

    fn process_label(&mut self, _lab: &mut Option<Label>) {}
    fn process_definiens_label(&mut self, _lab: &mut Option<Label>) {}

    fn process_private_reference(&mut self, _ref: &mut Reference) {}
    fn process_library_reference(&mut self, _ref: &mut Reference) {}
    fn process_references(&mut self, refs: &mut [Reference]) {
        process_references(self, refs)
    }
    fn process_straightforward_justification(&mut self, inf: &mut Justification) {
        process_straightforward_justification(self, inf)
    }
    fn process_scheme_justification(&mut self, inf: &mut Justification) {
        process_scheme_justification(self, inf)
    }
    fn process_justification(&mut self, inf: &mut Justification, block: Option<BlockId>) {
        process_justification(self, inf, block)
    }
    fn process_scheme_head(&mut self, sch: &mut Scheme) {
        process_scheme_head(self, sch)
    }
    fn process_choice_statement(&mut self, choice: &mut ChoiceStatement) {
        process_choice_statement(self, choice)
    }
    fn process_regular_statement(&mut self, r_stm: &mut RegularStatement, block: Option<BlockId>) {
        process_regular_statement(self, r_stm, block)
    }
    fn process_compact_statement(&mut self, c_stm: &mut CompactStatement, block: Option<BlockId>) {
        process_compact_statement(self, c_stm, block)
    }
    fn process_proposition(&mut self, prop: &mut Proposition) {
        process_proposition(self, prop)
    }
    fn process_reservation_segment(&mut self, res: &mut ReservationSegment) {
        process_reservation_segment(self, res)
    }

    fn process_conditions(&mut self, cond: &mut [Proposition]) {
        process_conditions(self, cond)
    }
    fn process_assumption_conditions(&mut self, cond: &mut Assumption) {
        process_assumption_conditions(self, cond)
    }

    fn process_pattern(&mut self, pattern: &mut Pattern) {
        process_pattern(self, pattern)
    }
    fn process_locus(&mut self, _locus: &mut Locus) {}
    fn process_loci(&mut self, loci: &mut [Locus]) {
        process_loci(self, loci)
    }
    fn process_loci_equalities(&mut self, eq_loci_list: &mut [LociEquality]) {
        process_loci_equalities(self, eq_loci_list)
    }
    fn process_definiens(&mut self, def: &mut Option<Definiens>) {
        process_definiens(self, def)
    }
    fn process_definiens_formula(&mut self, frm: &mut Formula) {
        self.process_formula_with_fv_scope(frm)
    }
}

/// ProcessingArticleObj.Process_Adjective
pub fn process_adjective<P: ProcessingArticle + ?Sized>(p: &mut P, attr: &mut Adjective) {
    match attr {
        Adjective::Positive { args, .. } => p.process_term_list(args),
        Adjective::Negated { arg, .. } => p.process_adjective(arg),
    }
}

/// ProcessingArticleObj.Process_AdjectiveList
pub fn process_adjective_list<P: ProcessingArticle + ?Sized>(p: &mut P, cluster: &mut [Adjective]) {
    for a in cluster {
        p.process_adjective(a);
    }
}

/// ImplicitlyQualifiedSegmentPtr(aSegm)^.nIdentifier
pub fn implicit_identifier(segm: &mut QualifiedSegment) -> &mut Variable {
    match segm {
        QualifiedSegment::Implicit { identifier, .. } => identifier,
        QualifiedSegment::Explicit { .. } => {
            panic!("ImplicitlyQualifiedSegmentPtr of an explicitly qualified segment")
        }
    }
}

/// ProcessingArticleObj.Process_ImplicitlyQualifiedVariable
pub fn process_implicitly_qualified_variable<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    segm: &mut QualifiedSegment,
) {
    p.process_variable(implicit_identifier(segm));
}

/// ProcessingArticleObj.Process_ImplicitlyQualifiedFixedVariable
pub fn process_implicitly_qualified_fixed_variable<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    segm: &mut QualifiedSegment,
) {
    p.process_fixed_variable(implicit_identifier(segm));
}

/// ProcessingArticleObj.Process_ImplicitlyQualifiedChoiceVariable
pub fn process_implicitly_qualified_choice_variable<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    segm: &mut QualifiedSegment,
) {
    p.process_choice_variable(implicit_identifier(segm));
}

/// ProcessingArticleObj.Process_VariablesSegment
pub fn process_variables_segment<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    segm: &mut QualifiedSegment,
) {
    p.process_start_variable_segment();
    match segm {
        QualifiedSegment::Implicit { .. } => p.process_implicitly_qualified_variable(segm),
        QualifiedSegment::Explicit {
            identifiers, ty, ..
        } => {
            for v in identifiers.iter_mut() {
                p.process_variable(v);
            }
            p.process_type(ty);
        }
    }
    p.process_finish_variable_segment();
}

/// ProcessingArticleObj.Process_FixedVariablesSegment
pub fn process_fixed_variables_segment<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    segm: &mut QualifiedSegment,
) {
    p.process_start_variable_segment();
    match segm {
        QualifiedSegment::Implicit { .. } => p.process_implicitly_qualified_fixed_variable(segm),
        QualifiedSegment::Explicit {
            identifiers, ty, ..
        } => {
            for v in identifiers.iter_mut() {
                p.process_fixed_variable(v);
            }
            p.process_type_with_fv_scope(ty);
        }
    }
    p.process_finish_variable_segment();
}

/// ProcessingArticleObj.Process_ChoiceVariablesSegment
pub fn process_choice_variables_segment<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    segm: &mut QualifiedSegment,
) {
    p.process_start_variable_segment();
    match segm {
        QualifiedSegment::Implicit { .. } => p.process_implicitly_qualified_choice_variable(segm),
        QualifiedSegment::Explicit {
            identifiers, ty, ..
        } => {
            for v in identifiers.iter_mut() {
                p.process_choice_variable(v);
            }
            p.process_type_with_fv_scope(ty);
        }
    }
    p.process_finish_variable_segment();
}

/// ProcessingArticleObj.Process_TermList
pub fn process_term_list<P: ProcessingArticle + ?Sized>(p: &mut P, trm_list: &mut [Term]) {
    for t in trm_list {
        p.process_term(t);
    }
}

/// ProcessingArticleObj.Process_Type
pub fn process_type<P: ProcessingArticle + ?Sized>(p: &mut P, typ: &mut Type) {
    match typ {
        Type::Standard { args, .. } | Type::Struct { args, .. } => p.process_term_list(args),
        Type::Clustered {
            adjective_cluster,
            ty,
            ..
        } => {
            p.process_adjective_list(adjective_cluster);
            p.process_type(ty);
        }
        Type::Incorrect { .. } => {}
    }
}

/// ProcessingArticleObj.Process_BinaryFormula
pub fn process_binary_formula<P: ProcessingArticle + ?Sized>(p: &mut P, frm: &mut Formula) {
    let (left_arg, right_arg) = binary_args(frm);
    p.process_formula(left_arg);
    p.process_formula(right_arg);
}

/// ProcessingArticleObj.Process_PrivatePredicateFormula
pub fn process_private_predicate_formula<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    frm: &mut Formula,
) {
    let Formula::PrivatePredicative { args, .. } = frm else {
        panic!("PrivatePredicativeFormulaPtr of another formula")
    };
    p.process_term_list(args);
}

/// ProcessingArticleObj.Process_Formula
pub fn process_formula<P: ProcessingArticle + ?Sized>(p: &mut P, frm: &mut Formula) {
    match frm {
        Formula::Negative { arg, .. } => p.process_formula(arg),
        Formula::Conjunctive { .. }
        | Formula::Disjunctive { .. }
        | Formula::Conditional { .. }
        | Formula::Biconditional { .. }
        | Formula::FlexaryConjunctive { .. }
        | Formula::FlexaryDisjunctive { .. } => p.process_binary_formula(frm),
        Formula::Predicative {
            left_args,
            right_args,
            ..
        } => {
            p.process_term_list(left_args);
            p.process_term_list(right_args);
        }
        Formula::RightSideOfPredicative { right_args, .. } => p.process_term_list(right_args),
        Formula::MultiPredicative { scraps, .. } => {
            for f in scraps.iter_mut() {
                p.process_formula(f);
            }
        }
        Formula::PrivatePredicative { .. } => p.process_private_predicate_formula(frm),
        Formula::Attributive {
            subject,
            adjectives,
            ..
        } => {
            p.process_term(subject);
            p.process_adjective_list(adjectives);
        }
        Formula::Qualifying { subject, ty, .. } => {
            p.process_term(subject);
            p.process_type(ty);
        }
        Formula::Existential { .. } | Formula::Universal { .. } => {
            let level = p.create_expressions_variable_level();
            p.pa().stack.push(level);
            p.process_start_quantified_formula(frm);
            let (segment, scope) = quantified_parts(frm);
            p.process_variables_segment(segment);
            p.process_formula(scope);
            p.process_finish_quantified_formula(frm);
            p.pa().stack.pop();
        }
        Formula::Contradiction { .. } | Formula::Thesis { .. } | Formula::Incorrect { .. } => {}
    }
}

/// ProcessingArticleObj.Process_PrivateFunctorTerm
pub fn process_private_functor_term<P: ProcessingArticle + ?Sized>(p: &mut P, trm: &mut Term) {
    let Term::PrivateFunctor { args, .. } = trm else {
        panic!("PrivateFunctorTermPtr of another term")
    };
    p.process_term_list(args);
}

/// ProcessingArticleObj.Process_Term
pub fn process_term<P: ProcessingArticle + ?Sized>(p: &mut P, trm: &mut Term) {
    match trm {
        Term::Placeholder { .. } | Term::Numeral { .. } => {}
        Term::Simple { .. } => p.process_simple_term(trm),
        Term::Infix {
            left_args,
            right_args,
            ..
        } => {
            p.process_term_list(left_args);
            p.process_term_list(right_args);
        }
        Term::Circumfix { args, .. } | Term::Aggregate { args, .. } => p.process_term_list(args),
        Term::PrivateFunctor { .. } => p.process_private_functor_term(trm),
        Term::Selector { arg, .. } | Term::ForgetfulFunctor { arg, .. } => p.process_term(arg),
        Term::InternalSelector { .. } => p.process_internal_selector_term(trm),
        Term::InternalForgetfulFunctor { .. } => {}
        Term::Fraenkel { .. } | Term::SimpleFraenkel { .. } => {
            let level = p.create_expressions_variable_level();
            p.pa().stack.push(level);
            p.process_start_fraenkel_term(trm);
            let (postqualification, sample) = fraenkel_parts(trm);
            for s in postqualification.iter_mut() {
                p.process_variables_segment(s);
            }
            p.process_term(sample);
            if let Term::Fraenkel { formula, .. } = trm {
                p.process_fraenkel_terms_scope(formula);
            }
            p.process_finish_fraenkel_term(trm);
            p.pa().stack.pop();
        }
        Term::Qualified {
            subject,
            qualification,
            ..
        } => {
            p.process_term(subject);
            p.process_type(qualification);
        }
        Term::Exactly { subject, .. } => p.process_term(subject),
        Term::Choice { choice_type, .. } => p.process_type(choice_type),
        Term::It { .. } | Term::Incorrect { .. } => {}
    }
}

/// ProcessingArticleObj.Process_TypeList
pub fn process_type_list<P: ProcessingArticle + ?Sized>(p: &mut P, type_list: &mut [Type]) {
    for t in type_list {
        p.process_type_with_fv_scope(t);
    }
}

/// ProcessingArticleObj.Process_Proposition
pub fn process_proposition<P: ProcessingArticle + ?Sized>(p: &mut P, prop: &mut Proposition) {
    p.process_label(&mut prop.lab);
    p.process_formula_with_fv_scope(&mut prop.sentence);
}

/// ProcessingArticleObj.Process_CompactStatement
pub fn process_compact_statement<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    c_stm: &mut CompactStatement,
    block: Option<BlockId>,
) {
    p.process_label(&mut c_stm.prop.lab);
    p.process_formula_with_fv_scope(&mut c_stm.prop.sentence);
    p.process_justification(&mut c_stm.justification, block);
}

/// ProcessingArticleObj.Process_ReservationSegment
pub fn process_reservation_segment<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    res: &mut ReservationSegment,
) {
    p.process_start_reserved_variables(res);
    for v in res.identifiers.iter_mut() {
        p.process_reserved_variable(v);
    }
    p.process_type_with_fv_scope(&mut res.res_type);
    p.process_finish_reserved_variables(res);
}

/// ProcessingArticleObj.Process_ChoiceStatement
pub fn process_choice_statement<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    choice: &mut ChoiceStatement,
) {
    for s in choice.qual_vars.iter_mut() {
        p.process_choice_variables_segment(s);
    }
    p.process_conditions(&mut choice.conditions);
    p.process_justification(&mut choice.justification, None);
}

/// ProcessingArticleObj.Process_RegularStatement
pub fn process_regular_statement<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    r_stm: &mut RegularStatement,
    block: Option<BlockId>,
) {
    match r_stm.statement_sort() {
        RegularStatementKind::StDiffuseStatement => {
            let RegularStatement::Diffuse { lab, .. } = r_stm else {
                panic!("a stDiffuseStatement that is not a DiffuseStatementObj")
            };
            p.process_label(lab);
            p.process_block(block);
        }
        RegularStatementKind::StCompactStatement => {
            p.process_compact_statement(compact_mut(r_stm), block)
        }
        RegularStatementKind::StIterativeEquality => {
            p.process_compact_statement(compact_mut(r_stm), None);
            let RegularStatement::IterativeEquality(it) = r_stm else {
                panic!("a stIterativeEquality that is not an IterativeEqualityObj")
            };
            for step in it.iter_steps.iter_mut() {
                p.process_term_with_fv_scope(&mut step.term);
                p.process_justification(&mut step.justification, None);
            }
        }
    }
}

/// ProcessingArticleObj.Process_References
pub fn process_references<P: ProcessingArticle + ?Sized>(p: &mut P, refs: &mut [Reference]) {
    for r in refs {
        match r {
            Reference::Local { .. } => p.process_private_reference(r),
            Reference::Theorem { .. } | Reference::Definition { .. } => {
                p.process_library_reference(r)
            }
        }
    }
}

/// ProcessingArticleObj.Process_StraightforwardJustification
pub fn process_straightforward_justification<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    inf: &mut Justification,
) {
    p.process_references(inf.references_mut());
}

/// ProcessingArticleObj.Process_SchemeJustification
pub fn process_scheme_justification<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    inf: &mut Justification,
) {
    p.process_references(inf.references_mut());
}

/// ProcessingArticleObj.Process_Justification
pub fn process_justification<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    inf: &mut Justification,
    block: Option<BlockId>,
) {
    match inf.inf_sort {
        InferenceKind::InfStraightforwardJustification => {
            p.process_straightforward_justification(inf)
        }
        InferenceKind::InfSchemeJustification => p.process_scheme_justification(inf),
        InferenceKind::InfProof => p.process_block(block),
        InferenceKind::InfError | InferenceKind::InfSkippedProof => {}
    }
}

/// ProcessingArticleObj.Process_SchemeHead
pub fn process_scheme_head<P: ProcessingArticle + ?Sized>(p: &mut P, sch: &mut Scheme) {
    for segm in sch.scheme_params.iter_mut() {
        p.process_start_scheme_segment(segm);
        let arg_nbr = segm.type_exp_list.len() as i32;
        match segm.segm_sort {
            SchemeSegmentKind::PredicateSegment => {
                for v in segm.vars.iter_mut() {
                    p.process_scheme_predicate_variable(v, arg_nbr);
                }
                p.process_type_list(&mut segm.type_exp_list);
            }
            SchemeSegmentKind::FunctorSegment => {
                for v in segm.vars.iter_mut() {
                    p.process_scheme_functor_variable(v, arg_nbr);
                }
                p.process_type_list(&mut segm.type_exp_list);
                p.process_type_with_fv_scope(
                    segm.specification
                        .as_mut()
                        .expect("a FunctorSegment without specification"),
                );
            }
        }
        p.process_finish_scheme_segment(segm);
    }
}

/// ProcessingArticleObj.Process_Conditions
pub fn process_conditions<P: ProcessingArticle + ?Sized>(p: &mut P, cond: &mut [Proposition]) {
    for prop in cond {
        p.process_proposition(prop);
    }
}

/// ProcessingArticleObj.Process_AssumptionConditions
pub fn process_assumption_conditions<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    cond: &mut Assumption,
) {
    match cond.assumption_sort {
        AssumptionKind::SingleAssumption => {
            let AssumptionBody::Single { prop } = &mut cond.body else {
                panic!("SingleAssumptionPtr of another assumption")
            };
            p.process_proposition(prop);
        }
        AssumptionKind::CollectiveAssumption => {
            // CollectiveAssumptionPtr: also an ExistentialAssumptionObj
            let (AssumptionBody::Collective { conditions }
            | AssumptionBody::Existential { conditions, .. }) = &mut cond.body
            else {
                panic!("CollectiveAssumptionPtr of a single assumption")
            };
            p.process_conditions(conditions);
        }
        AssumptionKind::ExistentialAssumption => {}
    }
}

/// ProcessingArticleObj.Process_Loci (nothing for nil or empty)
pub fn process_loci<P: ProcessingArticle + ?Sized>(p: &mut P, loci: &mut [Locus]) {
    for l in loci {
        p.process_locus(l);
    }
}

/// ProcessingArticleObj.Process_Pattern
pub fn process_pattern<P: ProcessingArticle + ?Sized>(p: &mut P, pattern: &mut Pattern) {
    match pattern.pattern_sort {
        ItemKind::ItDefPred => {
            let PatternBody::Predicate {
                left_args,
                right_args,
                ..
            } = &mut pattern.body
            else {
                panic!("PredicatePatternPtr of another pattern")
            };
            p.process_loci(left_args);
            p.process_loci(right_args);
        }
        ItemKind::ItDefFunc => match &mut pattern.body {
            PatternBody::InfixFunctor {
                left_args,
                right_args,
                ..
            } => {
                p.process_loci(left_args);
                p.process_loci(right_args);
            }
            PatternBody::CircumfixFunctor { args, .. } => p.process_loci(args),
            _ => panic!("FunctorPatternPtr of another pattern"),
        },
        ItemKind::ItDefMode | ItemKind::ItDefStruct => {
            let PatternBody::Mode { args, .. } = &mut pattern.body else {
                panic!("ModePatternPtr of another pattern")
            };
            p.process_loci(args);
        }
        ItemKind::ItDefAttr => {
            let PatternBody::Attribute { arg, args, .. } = &mut pattern.body else {
                panic!("AttributePatternPtr of another pattern")
            };
            p.process_locus(arg);
            p.process_loci(args);
        }
        _ => {}
    }
}

/// ProcessingArticleObj.Process_LociEqualities
pub fn process_loci_equalities<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    eq_loci_list: &mut [LociEquality],
) {
    for eq in eq_loci_list {
        p.process_locus(&mut eq.left_locus);
        p.process_locus(&mut eq.right_locus);
    }
}

/// The `case nExprKind of exTerm: ...; exFormula: ... end` of
/// Process_Definiens (other kinds: nothing).
fn process_def_expression<P: ProcessingArticle + ?Sized>(p: &mut P, e: &mut DefExpression) {
    match (e.expr_kind, &mut e.expr) {
        (crate::syntax::ExpKind::ExTerm, DefExpr::Term(t)) => p.process_term_with_fv_scope(t),
        (crate::syntax::ExpKind::ExFormula, DefExpr::Formula(f)) => p.process_definiens_formula(f),
        (crate::syntax::ExpKind::ExTerm | crate::syntax::ExpKind::ExFormula, _) => {
            panic!("a definiens expression of another kind than its nExprKind")
        }
        _ => {}
    }
}

/// ProcessingArticleObj.Process_Definiens (nothing for nil)
pub fn process_definiens<P: ProcessingArticle + ?Sized>(p: &mut P, def: &mut Option<Definiens>) {
    let Some(def) = def else { return };
    match &mut def.body {
        DefiniensBody::Simple { expression } => {
            p.process_definiens_label(&mut def.def_label);
            process_def_expression(p, expression);
        }
        DefiniensBody::Conditional {
            conditional_definiens_list,
            otherwise,
        } => {
            p.process_definiens_label(&mut def.def_label);
            for part in conditional_definiens_list.iter_mut() {
                process_def_expression(p, &mut part.part_definiens);
                p.process_definiens_formula(&mut part.guard);
            }
            if let Some(o) = otherwise {
                process_def_expression(p, o);
            }
        }
    }
}

/// ProcessingArticleObj.Process_Block. A nil block is dereferenced in
/// Pascal; here it panics.
pub fn process_block<P: ProcessingArticle + ?Sized>(p: &mut P, ws_block: Option<BlockId>) {
    let ws_block = ws_block.expect("Process_Block of a nil block");
    let l_block_ptr = p.pa().block_ptr;
    let block_kind = p.text_proper().block(ws_block).block_kind;
    let s = p.create_block(block_kind);
    p.pa().stack.push(s);
    let pos = p.text_proper().block(ws_block).block_pos;
    p.pa().cur_pos.set(pos);
    p.process_start_block(ws_block);
    let top = p.pa().stack_cnt();
    p.pa().block_ptr = top;
    let n = p.text_proper().block(ws_block).items.len();
    for i in 0..n {
        let item = p.text_proper().block(ws_block).items[i];
        p.process_item(item);
    }
    let pos = p.text_proper().block(ws_block).block_end_pos;
    p.pa().cur_pos.set(pos);
    p.process_finish_block(ws_block);
    p.pa().block_ptr = l_block_ptr;
    p.pa().stack.pop();
}

/// ProcessingArticleObj.Process_Article
pub fn process_article<P: ProcessingArticle + ?Sized>(p: &mut P) {
    p.pa().stack.clear();
    let s = p.create_block(BlockKind::BlMain);
    p.pa().stack.push(s);
    p.pa().block_ptr = 0;
    let n = p.text_proper().block(WsTextProper::MAIN).items.len();
    for i in 0..n {
        let item = p.text_proper().block(WsTextProper::MAIN).items[i];
        p.process_item(item);
    }
    assert!(p.pa().stack_cnt() == 0, "MizAssert 2841");
    p.pa().stack.pop();
}

/// ProcessingArticleObj.Process_SchemePremises
pub fn process_scheme_premises<P: ProcessingArticle + ?Sized>(p: &mut P, schema: &mut Scheme) {
    p.process_conditions(&mut schema.scheme_premises);
}

/// ProcessingArticleObj.Process_RedefinedVariable
pub fn process_redefined_variable<P: ProcessingArticle + ?Sized>(p: &mut P, res: &mut TypeChange) {
    p.process_term_with_fv_scope(
        res.term_expr
            .as_mut()
            .expect("an Equating type change without a term"),
    );
}

/// ProcessingArticleObj.Process_ExemplifyingVariable
pub fn process_exemplifying_variable<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    exampl: &mut Example,
) {
    if let Some(t) = exampl.term_expr.as_mut() {
        p.process_term_with_fv_scope(t);
    }
}

/// ProcessingArticleObj.Process_ImplicitExamplification
pub fn process_implicit_examplification<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    exampl: &mut Example,
) {
    p.process_term_with_fv_scope(
        exampl
            .term_expr
            .as_mut()
            .expect("an exemplification without a term"),
    );
}

/// ProcessingArticleObj.Process_FieldsInStructureDefinition
pub fn process_fields_in_structure_definition<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    strukt: &mut StructureDefinition,
) {
    for segm in strukt.sgm_fields.iter_mut() {
        for f in segm.fields.iter_mut() {
            p.process_field_in_structure_definition(f);
        }
        p.process_type_with_fv_scope(&mut segm.specification);
    }
}

/// ProcessingArticleObj.Process_ConstantDefinition
pub fn process_constant_definition<P: ProcessingArticle + ?Sized>(
    p: &mut P,
    def: &mut ConstantDefinition,
) {
    p.process_term_with_fv_scope(&mut def.term_expr);
}

/// ProcessingArticleObj.Process_Item
pub fn process_item<P: ProcessingArticle + ?Sized>(p: &mut P, ws_item: ItemId) {
    let (item_kind, item_pos, block) = {
        let it = p.text_proper().item(ws_item);
        (it.item_kind, it.item_pos, it.block)
    };
    p.pa().cur_pos.set(item_pos);
    p.display_item_line(item_pos.line);
    let s = p.create_item(item_kind);
    p.pa().stack.push(s);
    p.process_start_item(ws_item);
    let mut content = p.text_proper().item_mut(ws_item).content.take();
    use ItemContent as C;
    use ItemKind as K;
    match (item_kind, content.as_mut()) {
        (K::ItDefinition, _) => p.process_definition(block),
        (K::ItSchemeBlock, _) => p.process_scheme(block),
        (K::ItSchemeHead, Some(C::Scheme(sch))) => {
            p.process_scheme_head(sch);
            p.process_scheme_conclusion(&mut sch.scheme_conclusion);
            p.process_scheme_premises(sch);
        }
        (K::ItTheorem, Some(C::RegularStatement(r))) => p.process_theorem(compact_mut(r), block),
        (K::ItAxiom, _) => {}
        (K::ItReservation, Some(C::ReservationSegment(r))) => p.process_reservation_segment(r),
        (K::ItRegularStatement | K::ItConclusion, Some(C::RegularStatement(r))) => {
            p.process_regular_statement(r, block)
        }
        (K::ItChoice, Some(C::ChoiceStatement(c))) => p.process_choice_statement(c),
        (K::ItReconsider, Some(C::TypeChangingStatement(t))) => {
            p.process_start_reconsidering_variable_segment();
            for tc in t.type_change_list.iter_mut() {
                match tc.type_change_kind {
                    TypeChangeSort::Equating => p.process_redefined_variable(tc),
                    TypeChangeSort::VariableIdentifier => {
                        p.process_implicitly_redefined_variable(tc)
                    }
                }
            }
            p.process_type_with_fv_scope(&mut t.type_expr);
            p.process_justification(&mut t.justification, None);
            p.process_finish_reconsidering_variable_segment();
        }
        (K::ItPrivFuncDefinition, Some(C::PrivateFunctorDefinition(d))) => {
            p.process_start_private_functor();
            let arg_nbr = d.type_exp_list.len() as i32;
            p.process_local_functor_variable(&mut d.func_id, arg_nbr);
            p.process_type_list(&mut d.type_exp_list);
            p.process_term_with_fv_scope(&mut d.term_expr);
            p.process_finish_private_functor();
        }
        (K::ItPrivPredDefinition, Some(C::PrivatePredicateDefinition(d))) => {
            p.process_start_private_predicate();
            let arg_nbr = d.type_exp_list.len() as i32;
            p.process_local_predicate_variable(&mut d.pred_id, arg_nbr);
            p.process_type_list(&mut d.type_exp_list);
            p.process_formula_with_fv_scope(&mut d.sentence);
            p.process_finish_private_predicate();
        }
        (K::ItConstantDefinition, Some(C::ConstantDefinition(d))) => {
            p.process_start_variable_segment();
            p.process_constant_definition(d);
            p.process_finish_one_variable_segment();
        }
        (K::ItLociDeclaration | K::ItGeneralization, Some(C::QualifiedSegment(s))) => {
            p.process_fixed_variables_segment(s)
        }
        (K::ItAssumption | K::ItCaseHead | K::ItSupposeHead, Some(C::Assumption(a))) => {
            p.process_assumption_conditions(a)
        }
        (K::ItExistentialAssumption, Some(C::Assumption(a))) => {
            let AssumptionBody::Existential { q_vars, conditions } = &mut a.body else {
                panic!("ExistentialAssumptionPtr of another assumption")
            };
            for s in q_vars.iter_mut() {
                p.process_choice_variables_segment(s);
            }
            p.process_conditions(conditions);
        }
        (K::ItExemplification, Some(C::Example(e))) => {
            if e.var_id.is_some() {
                p.process_start_variable_segment();
                p.process_exemplifying_variable(e);
                p.process_finish_one_variable_segment();
            } else {
                p.process_implicit_examplification(e);
            }
        }
        (K::ItPerCases, Some(C::Justification(j))) => p.process_justification(j, None),
        (K::ItCaseBlock, _) => p.process_case_block(block),
        (K::ItCorrCond, Some(C::CorrectnessCondition(c))) => {
            p.process_justification(&mut c.justification, block)
        }
        (K::ItCorrectness, Some(C::CorrectnessConditions(c))) => {
            p.process_justification(&mut c.justification, block)
        }
        (K::ItProperty, Some(C::Property(pr))) => {
            p.process_justification(&mut pr.justification, block)
        }
        (K::ItDefMode, Some(C::ModeDefinition(m))) => {
            p.process_pattern(&mut m.def_mode_pattern);
            match &mut m.body {
                ModeDefinitionBody::Expandable { expansion } => {
                    p.process_type_with_fv_scope(expansion)
                }
                ModeDefinitionBody::Standard {
                    specification,
                    definiens,
                } => {
                    if let Some(spec) = specification {
                        p.process_type_with_fv_scope(spec);
                    }
                    if definiens.is_some() {
                        p.process_definiens(definiens);
                    }
                }
            }
        }
        (K::ItDefAttr, Some(C::AttributeDefinition(d))) => {
            p.process_pattern(&mut d.def_attr_pattern);
            p.process_definiens(&mut d.definiens);
        }
        (K::ItDefPred, Some(C::PredicateDefinition(d))) => {
            p.process_pattern(&mut d.def_pred_pattern);
            if d.definiens.is_some() {
                p.process_definiens(&mut d.definiens);
            }
        }
        (K::ItDefFunc, Some(C::FunctorDefinition(d))) => {
            p.process_pattern(&mut d.def_func_pattern);
            if let Some(spec) = d.specification.as_mut() {
                p.process_type_with_fv_scope(spec);
            }
            p.process_definiens(&mut d.definiens);
        }
        (K::ItDefStruct, Some(C::StructureDefinition(d))) => {
            for t in d.ancestors.iter_mut() {
                p.process_type_with_fv_scope(t);
            }
            p.process_pattern(&mut d.def_struct_pattern);
            p.process_fields_in_structure_definition(d);
        }
        (
            K::ItPredSynonym
            | K::ItFuncNotation
            | K::ItModeNotation
            | K::ItAttrSynonym
            | K::ItPredAntonym
            | K::ItAttrAntonym,
            Some(C::NotationDeclaration(n)),
        ) => {
            p.process_pattern(&mut n.new_pattern);
            p.process_pattern(&mut n.origin_pattern);
        }
        (K::ItCluster, Some(C::Cluster(c))) => match &mut c.body {
            ClusterBody::Existential => {
                p.process_adjective_list(&mut c.consequent);
                p.process_type_with_fv_scope(
                    c.cluster_type
                        .as_mut()
                        .expect("an EClusterObj without a type"),
                );
            }
            ClusterBody::Conditional { antecedent } => {
                p.process_adjective_list(antecedent);
                p.process_adjective_list(&mut c.consequent);
                p.process_type_with_fv_scope(
                    c.cluster_type
                        .as_mut()
                        .expect("a CClusterObj without a type"),
                );
            }
            ClusterBody::Functorial { cluster_term } => {
                p.process_term_with_fv_scope(cluster_term);
                p.process_adjective_list(&mut c.consequent);
                if let Some(t) = c.cluster_type.as_mut() {
                    p.process_type_with_fv_scope(t);
                }
            }
        },
        (K::ItIdentify, Some(C::IdentifyRegistration(r))) => {
            p.process_pattern(&mut r.new_pattern);
            p.process_pattern(&mut r.origin_pattern);
            // `if nEqLociList <> nil`: nil is an empty list here
            p.process_loci_equalities(&mut r.eq_loci_list);
        }
        (K::ItReduction, Some(C::ReduceRegistration(r))) => {
            p.process_term_with_fv_scope(&mut r.new_term);
            p.process_term_with_fv_scope(&mut r.origin_term);
        }
        (K::ItPropertyRegistration, Some(C::PropertyRegistration(r))) => {
            if r.property_sort == crate::mscanner::PropertyKind::SySethood {
                p.process_type_with_fv_scope(
                    r.sethood_type
                        .as_mut()
                        .expect("a sethood registration without a type"),
                );
                p.process_justification(
                    r.justification
                        .as_mut()
                        .expect("a sethood registration without a justification"),
                    block,
                );
            }
        }
        (K::ItSection, _) => p.process_section(),
        (K::ItPragma, Some(C::Pragma(pr))) => p.process_pragma(pr),
        (K::ItIncorrItem | K::ItCanceled, _) => {}
        _ => item_content_mismatch(item_kind, &content),
    }
    p.text_proper().item_mut(ws_item).content = content;
    let pos = p.text_proper().item(ws_item).item_end_pos;
    p.pa().cur_pos.set(pos);
    p.process_finish_item(ws_item);
    p.pa().stack.pop();
}

// ---------------------------------------------------------------------
// BlockAndItemObj

/// The state of BlockAndItemObj (nStackArr, nStackCnt, nBlockPtr,
/// nItemPtr) and the global CurPos.
#[derive(Debug)]
pub struct BlockAndItemObj<S> {
    /// nStackArr[0..nStackCnt]
    pub stack: Vec<S>,
    /// nBlockPtr: the block being walked (nil at the top level)
    pub block_ptr: Option<BlockId>,
    /// nItemPtr: the item being walked
    pub item_ptr: Option<ItemId>,
    /// CurPos (errhan)
    pub cur_pos: Position,
}

impl<S> BlockAndItemObj<S> {
    /// BlockAndItemObj.Init (CurPos is the one given)
    pub fn new(cur_pos: Position) -> BlockAndItemObj<S> {
        BlockAndItemObj {
            stack: Vec::new(),
            block_ptr: None,
            item_ptr: None,
            cur_pos,
        }
    }

    /// nStackCnt
    pub fn stack_cnt(&self) -> usize {
        self.stack.len() - 1
    }

    /// nStackArr\[nStackCnt]
    pub fn top(&mut self) -> &mut S {
        self.stack.last_mut().expect("empty stack")
    }
}

/// BlockAndItemObj: the simpler walker of the unit, over blocks, items and
/// justifications only (no expressions); the transfer stage
/// (kernel/trans2analyzer.pas) specialises it. Its stack holds the objects
/// of CreateBlock only (CreateItem is never called, so it is not ported).
/// Process_ItemsContent gets the content of the item while it is taken out
/// of the tree, as in `ProcessingArticle`.
pub trait BlockAndItem {
    /// The objects of the stack.
    type Stacked;

    /// nStackArr, nBlockPtr, nItemPtr, CurPos
    fn bi(&mut self) -> &mut BlockAndItemObj<Self::Stacked>;
    /// nTextProper
    fn text_proper(&mut self) -> &mut WsTextProper;

    /// CreateBlock
    fn create_block(&mut self, block_kind: BlockKind) -> Self::Stacked;

    fn process_article(&mut self) {
        bi_process_article(self)
    }
    fn process_start_block(&mut self, _ws_block: BlockId) {}
    fn process_finish_block(&mut self, _ws_block: BlockId) {}
    fn process_block(&mut self, ws_block: Option<BlockId>) {
        bi_process_block(self, ws_block)
    }
    fn process_definition(&mut self, ws_block: Option<BlockId>) {
        self.process_block(ws_block)
    }
    fn process_case_block(&mut self, ws_block: Option<BlockId>) {
        self.process_block(ws_block)
    }
    fn process_scheme(&mut self, ws_block: Option<BlockId>) {
        self.process_block(ws_block)
    }
    fn process_start_item(&mut self, _ws_item: ItemId) {}
    fn process_finish_item(&mut self, _ws_item: ItemId) {}
    fn process_item(&mut self, ws_item: ItemId) {
        bi_process_item(self, ws_item)
    }
    /// Process_ItemsContent (aContent nil is None)
    fn process_items_content(
        &mut self,
        _item_kind: ItemKind,
        _item_pos: Position,
        _content: Option<&mut ItemContent>,
    ) {
    }
    fn process_private_reference(&mut self, _ref: &mut Reference) {}
    fn process_library_reference(&mut self, _ref: &mut Reference) {}
    fn process_references(&mut self, refs: &mut [Reference]) {
        bi_process_references(self, refs)
    }
    fn process_straightforward_justification(&mut self, inf: &mut Justification) {
        bi_process_straightforward_justification(self, inf)
    }
    fn process_scheme_justification(&mut self, inf: &mut Justification) {
        bi_process_scheme_justification(self, inf)
    }
    fn process_justification(&mut self, inf: &mut Justification, block: Option<BlockId>) {
        bi_process_justification(self, inf, block)
    }
    fn process_regular_statement(&mut self, r_stm: &mut RegularStatement, block: Option<BlockId>) {
        bi_process_regular_statement(self, r_stm, block)
    }
    fn process_iterartive_equality(&mut self, r_stm: &mut IterativeEquality) {
        bi_process_iterartive_equality(self, r_stm)
    }
}

/// BlockAndItemObj.Process_Article
pub fn bi_process_article<P: BlockAndItem + ?Sized>(p: &mut P) {
    p.bi().stack.clear();
    let s = p.create_block(BlockKind::BlMain);
    p.bi().stack.push(s);
    p.bi().block_ptr = None;
    p.bi().item_ptr = None;
    let n = p.text_proper().block(WsTextProper::MAIN).items.len();
    for i in 0..n {
        let item = p.text_proper().block(WsTextProper::MAIN).items[i];
        p.process_item(item);
    }
    assert!(p.bi().stack_cnt() == 0, "MizAssert 2841");
    p.bi().stack.pop();
}

/// BlockAndItemObj.Process_Block (nothing for nil)
pub fn bi_process_block<P: BlockAndItem + ?Sized>(p: &mut P, ws_block: Option<BlockId>) {
    let Some(ws_block) = ws_block else { return };
    p.bi().cur_pos = p.text_proper().block(ws_block).block_pos;
    let l_item_ptr = p.bi().item_ptr;
    let l_block_ptr = p.bi().block_ptr;
    p.bi().block_ptr = Some(ws_block);
    let block_kind = p.text_proper().block(ws_block).block_kind;
    let s = p.create_block(block_kind);
    p.bi().stack.push(s);
    p.process_start_block(ws_block);
    let n = p.text_proper().block(ws_block).items.len();
    for i in 0..n {
        let item = p.text_proper().block(ws_block).items[i];
        p.process_item(item);
    }
    p.process_finish_block(ws_block);
    p.bi().stack.pop();
    p.bi().item_ptr = l_item_ptr;
    p.bi().block_ptr = l_block_ptr;
}

/// BlockAndItemObj.Process_References
pub fn bi_process_references<P: BlockAndItem + ?Sized>(p: &mut P, refs: &mut [Reference]) {
    for r in refs {
        match r.sort() {
            ReferenceKind::LocalReference => p.process_private_reference(r),
            ReferenceKind::TheoremReference | ReferenceKind::DefinitionReference => {
                p.process_library_reference(r)
            }
        }
    }
}

/// BlockAndItemObj.Process_StraightforwardJustification
pub fn bi_process_straightforward_justification<P: BlockAndItem + ?Sized>(
    p: &mut P,
    inf: &mut Justification,
) {
    p.process_references(inf.references_mut());
}

/// BlockAndItemObj.Process_SchemeJustification
pub fn bi_process_scheme_justification<P: BlockAndItem + ?Sized>(
    p: &mut P,
    inf: &mut Justification,
) {
    p.process_references(inf.references_mut());
}

/// BlockAndItemObj.Process_Justification (infError and infSkippedProof:
/// nothing)
pub fn bi_process_justification<P: BlockAndItem + ?Sized>(
    p: &mut P,
    inf: &mut Justification,
    block: Option<BlockId>,
) {
    match inf.inf_sort {
        InferenceKind::InfStraightforwardJustification => {
            p.process_straightforward_justification(inf)
        }
        InferenceKind::InfSchemeJustification => p.process_scheme_justification(inf),
        InferenceKind::InfProof => p.process_block(block),
        InferenceKind::InfError | InferenceKind::InfSkippedProof => {}
    }
}

/// BlockAndItemObj.Process_IterartiveEquality
pub fn bi_process_iterartive_equality<P: BlockAndItem + ?Sized>(
    p: &mut P,
    r_stm: &mut IterativeEquality,
) {
    for step in r_stm.iter_steps.iter_mut() {
        p.process_justification(&mut step.justification, None);
    }
}

/// BlockAndItemObj.Process_RegularStatement
pub fn bi_process_regular_statement<P: BlockAndItem + ?Sized>(
    p: &mut P,
    r_stm: &mut RegularStatement,
    block: Option<BlockId>,
) {
    match r_stm {
        RegularStatement::Diffuse { .. } => p.process_block(block),
        RegularStatement::Compact(c) => p.process_justification(&mut c.justification, block),
        RegularStatement::IterativeEquality(i) => {
            p.process_justification(&mut i.compact.justification, block);
            p.process_iterartive_equality(i);
        }
    }
}

/// BlockAndItemObj.Process_Item. Content that does not match the item
/// kind (a nil dereference or an invalid cast in Pascal) panics.
pub fn bi_process_item<P: BlockAndItem + ?Sized>(p: &mut P, ws_item: ItemId) {
    let (item_kind, item_pos, block) = {
        let it = p.text_proper().item(ws_item);
        (it.item_kind, it.item_pos, it.block)
    };
    p.bi().cur_pos = item_pos;
    let l_item_ptr = p.bi().item_ptr;
    let l_block_ptr = p.bi().block_ptr;
    p.bi().item_ptr = Some(ws_item);
    p.process_start_item(ws_item);
    let mut content = p.text_proper().item_mut(ws_item).content.take();
    p.process_items_content(item_kind, item_pos, content.as_mut());
    use ItemContent as C;
    use ItemKind as K;
    match (item_kind, content.as_mut()) {
        (K::ItDefinition, _) => p.process_definition(block),
        (K::ItSchemeBlock, _) => p.process_scheme(block),
        (K::ItTheorem, Some(C::RegularStatement(r))) => {
            p.process_justification(&mut compact_mut(r).justification, block)
        }
        (K::ItRegularStatement | K::ItConclusion, Some(C::RegularStatement(r))) => {
            p.process_regular_statement(r, block)
        }
        (K::ItChoice, Some(C::ChoiceStatement(c))) => {
            p.process_justification(&mut c.justification, None)
        }
        (K::ItReconsider, Some(C::TypeChangingStatement(t))) => {
            p.process_justification(&mut t.justification, None)
        }
        (K::ItPerCases, Some(C::Justification(j))) => p.process_justification(j, None),
        (K::ItCaseBlock, _) => p.process_case_block(block),
        (K::ItCorrCond, Some(C::CorrectnessCondition(c))) => {
            p.process_justification(&mut c.justification, block)
        }
        (K::ItCorrectness, Some(C::CorrectnessConditions(c))) => {
            p.process_justification(&mut c.justification, block)
        }
        (K::ItProperty, Some(C::Property(pr))) => {
            p.process_justification(&mut pr.justification, block)
        }
        (K::ItPropertyRegistration, Some(C::PropertyRegistration(r))) => {
            if r.property_sort == crate::mscanner::PropertyKind::SySethood {
                p.process_justification(
                    r.justification
                        .as_mut()
                        .expect("a sethood registration without a justification"),
                    block,
                );
            }
        }
        (
            K::ItTheorem
            | K::ItRegularStatement
            | K::ItConclusion
            | K::ItChoice
            | K::ItReconsider
            | K::ItPerCases
            | K::ItCorrCond
            | K::ItCorrectness
            | K::ItProperty
            | K::ItPropertyRegistration,
            _,
        ) => item_content_mismatch(item_kind, &content),
        _ => {}
    }
    p.text_proper().item_mut(ws_item).content = content;
    p.bi().cur_pos = p.text_proper().item(ws_item).item_end_pos;
    p.process_finish_item(ws_item);
    p.bi().item_ptr = l_item_ptr;
    p.bi().block_ptr = l_block_ptr;
}

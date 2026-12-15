// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of WithinExprObj of base/abstract_syntax.pas: the walker over one
//! expression (type, term or formula) whose virtual methods its
//! descendants override (the free-variable passes of the MSM stage, see
//! `first_identification`).
//!
//! The virtual methods are the methods of the trait `WithinExpr`; their
//! default bodies are the free functions of this module, which an
//! overriding method calls for `inherited`. Pascal `var` parameters and
//! the objects the walker changes in place are `&mut` references.
//!
//! The stack of the walker (nStackArr, nStackCnt) only holds the objects
//! of CreateExpressionsVariableLevel, created when a quantified formula or
//! a Fraenkel term is entered and disposed when it is left; the hooks
//! `create_expressions_variable_level` (new ... Init) and
//! `dispose_expressions_variable_level` (dispose ... Done) stand for them.
//! The default object (biStackedObj) does nothing. nExpKind, set by Init,
//! is not used and not kept. Not reproduced: the
//! Pascal stack grows only when nStackCnt > length, so a nesting depth of
//! 50 writes past the array.

use crate::abstract_syntax::{Adjective, Formula, QualifiedSegment, Term, Type, Variable};

/// WithinExprObj
pub trait WithinExpr {
    /// new(CreateExpressionsVariableLevel) pushed on the stack
    fn create_expressions_variable_level(&mut self) {}
    /// dispose(nStackArr\[nStackCnt],Done)
    fn dispose_expressions_variable_level(&mut self) {}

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
    fn process_start_variable_segment(&mut self) {}
    fn process_finish_variable_segment(&mut self) {}
    fn process_type(&mut self, typ: &mut Type) {
        process_type(self, typ)
    }
    fn process_binary_formula(&mut self, frm: &mut Formula) {
        process_binary_formula(self, frm)
    }
    fn process_start_quantified_formula(&mut self, _frm: &mut Formula) {}
    fn process_quantified_formula(&mut self, frm: &mut Formula) {
        process_quantified_formula(self, frm)
    }
    fn process_finish_quantified_formula(&mut self, _frm: &mut Formula) {}
    fn process_formula(&mut self, frm: &mut Formula) {
        process_formula(self, frm)
    }
    fn process_term_list(&mut self, trm_list: &mut [Term]) {
        process_term_list(self, trm_list)
    }
    fn process_simple_term(&mut self, _trm: &mut Term) {}
    fn process_start_fraenkel_term(&mut self, _trm: &mut Term) {}
    fn process_finish_fraenkel_term(&mut self, _trm: &mut Term) {}
    fn process_fraenkel_terms_scope(&mut self, frm: &mut Formula) {
        process_fraenkel_terms_scope(self, frm)
    }
    fn process_simple_fraenkel_term(&mut self, trm: &mut Term) {
        process_simple_fraenkel_term(self, trm)
    }
    fn process_term(&mut self, trm: &mut Term) {
        process_term(self, trm)
    }
}

/// WithinExprObj.Process_Adjective
pub fn process_adjective<W: WithinExpr + ?Sized>(w: &mut W, attr: &mut Adjective) {
    match attr {
        Adjective::Positive { args, .. } => w.process_term_list(args),
        Adjective::Negated { arg, .. } => w.process_adjective(arg),
    }
}

/// WithinExprObj.Process_AdjectiveList
pub fn process_adjective_list<W: WithinExpr + ?Sized>(w: &mut W, cluster: &mut [Adjective]) {
    for a in cluster {
        w.process_adjective(a);
    }
}

/// WithinExprObj.Process_ImplicitlyQualifiedVariable
pub fn process_implicitly_qualified_variable<W: WithinExpr + ?Sized>(
    w: &mut W,
    segm: &mut QualifiedSegment,
) {
    let QualifiedSegment::Implicit { identifier, .. } = segm else {
        panic!("ImplicitlyQualifiedSegmentPtr of an explicitly qualified segment")
    };
    w.process_variable(identifier);
}

/// WithinExprObj.Process_VariablesSegment
pub fn process_variables_segment<W: WithinExpr + ?Sized>(w: &mut W, segm: &mut QualifiedSegment) {
    w.process_start_variable_segment();
    match segm {
        QualifiedSegment::Implicit { .. } => w.process_implicitly_qualified_variable(segm),
        QualifiedSegment::Explicit {
            identifiers, ty, ..
        } => {
            for v in identifiers.iter_mut() {
                w.process_variable(v);
            }
            w.process_type(ty);
        }
    }
    w.process_finish_variable_segment();
}

/// WithinExprObj.Process_TermList
pub fn process_term_list<W: WithinExpr + ?Sized>(w: &mut W, trm_list: &mut [Term]) {
    for t in trm_list {
        w.process_term(t);
    }
}

/// WithinExprObj.Process_Type
pub fn process_type<W: WithinExpr + ?Sized>(w: &mut W, typ: &mut Type) {
    match typ {
        Type::Standard { args, .. } | Type::Struct { args, .. } => w.process_term_list(args),
        Type::Clustered {
            adjective_cluster,
            ty,
            ..
        } => {
            w.process_adjective_list(adjective_cluster);
            w.process_type(ty);
        }
        Type::Incorrect { .. } => {}
    }
}

/// WithinExprObj.Process_BinaryFormula
pub fn process_binary_formula<W: WithinExpr + ?Sized>(w: &mut W, frm: &mut Formula) {
    let (left_arg, right_arg) = binary_args(frm);
    w.process_formula(left_arg);
    w.process_formula(right_arg);
}

/// BinaryFormulaPtr(aFrm)^.nLeftArg, nRightArg
pub fn binary_args(frm: &mut Formula) -> (&mut Formula, &mut Formula) {
    match frm {
        Formula::Conjunctive {
            left_arg,
            right_arg,
            ..
        }
        | Formula::Disjunctive {
            left_arg,
            right_arg,
            ..
        }
        | Formula::Conditional {
            left_arg,
            right_arg,
            ..
        }
        | Formula::Biconditional {
            left_arg,
            right_arg,
            ..
        }
        | Formula::FlexaryConjunctive {
            left_arg,
            right_arg,
            ..
        }
        | Formula::FlexaryDisjunctive {
            left_arg,
            right_arg,
            ..
        } => (left_arg, right_arg),
        _ => panic!("BinaryFormulaPtr of another formula"),
    }
}

/// QuantifiedFormulaPtr(aFrm)^.nSegment, nScope
pub fn quantified_parts(frm: &mut Formula) -> (&mut QualifiedSegment, &mut Formula) {
    match frm {
        Formula::Universal { segment, scope, .. } | Formula::Existential { segment, scope, .. } => {
            (segment, scope)
        }
        _ => panic!("QuantifiedFormulaPtr of another formula"),
    }
}

/// WithinExprObj.Process_QuantifiedFormula
pub fn process_quantified_formula<W: WithinExpr + ?Sized>(w: &mut W, frm: &mut Formula) {
    let (segment, scope) = quantified_parts(frm);
    w.process_variables_segment(segment);
    w.process_formula(scope);
}

/// WithinExprObj.Process_Formula
pub fn process_formula<W: WithinExpr + ?Sized>(w: &mut W, frm: &mut Formula) {
    match frm {
        Formula::Negative { arg, .. } => w.process_formula(arg),
        Formula::Conjunctive { .. }
        | Formula::Disjunctive { .. }
        | Formula::Conditional { .. }
        | Formula::Biconditional { .. }
        | Formula::FlexaryConjunctive { .. }
        | Formula::FlexaryDisjunctive { .. } => w.process_binary_formula(frm),
        Formula::RightSideOfPredicative { right_args, .. } => w.process_term_list(right_args),
        Formula::Predicative {
            left_args,
            right_args,
            ..
        } => {
            w.process_term_list(left_args);
            w.process_term_list(right_args);
        }
        Formula::MultiPredicative { scraps, .. } => {
            for f in scraps.iter_mut() {
                w.process_formula(f);
            }
        }
        Formula::PrivatePredicative { args, .. } => w.process_term_list(args),
        Formula::Attributive {
            subject,
            adjectives,
            ..
        } => {
            w.process_term(subject);
            w.process_adjective_list(adjectives);
        }
        Formula::Qualifying { subject, ty, .. } => {
            w.process_term(subject);
            w.process_type(ty);
        }
        Formula::Existential { .. } | Formula::Universal { .. } => {
            w.create_expressions_variable_level();
            w.process_start_quantified_formula(frm);
            w.process_quantified_formula(frm);
            w.process_finish_quantified_formula(frm);
            w.dispose_expressions_variable_level();
        }
        Formula::Contradiction { .. } | Formula::Thesis { .. } | Formula::Incorrect { .. } => {}
    }
}

/// WithinExprObj.Process_FraenkelTermsScope
pub fn process_fraenkel_terms_scope<W: WithinExpr + ?Sized>(w: &mut W, frm: &mut Formula) {
    w.process_formula(frm);
}

/// The postqualification and the sample of a (simple) Fraenkel term
/// (SimpleFraenkelTermPtr(aTrm)^, also for a FraenkelTermObj).
pub fn fraenkel_parts(trm: &mut Term) -> (&mut Vec<QualifiedSegment>, &mut Term) {
    match trm {
        Term::SimpleFraenkel {
            postqualification,
            sample,
            ..
        }
        | Term::Fraenkel {
            postqualification,
            sample,
            ..
        } => (postqualification, sample),
        _ => panic!("SimpleFraenkelTermPtr of another term"),
    }
}

/// WithinExprObj.Process_SimpleFraenkelTerm
pub fn process_simple_fraenkel_term<W: WithinExpr + ?Sized>(w: &mut W, trm: &mut Term) {
    let (postqualification, sample) = fraenkel_parts(trm);
    for s in postqualification.iter_mut() {
        w.process_variables_segment(s);
    }
    w.process_term(sample);
}

/// WithinExprObj.Process_Term
pub fn process_term<W: WithinExpr + ?Sized>(w: &mut W, trm: &mut Term) {
    match trm {
        Term::Placeholder { .. } | Term::Numeral { .. } => {}
        Term::Simple { .. } => w.process_simple_term(trm),
        Term::Infix {
            left_args,
            right_args,
            ..
        } => {
            w.process_term_list(left_args);
            w.process_term_list(right_args);
        }
        Term::Circumfix { args, .. }
        | Term::PrivateFunctor { args, .. }
        | Term::Aggregate { args, .. } => w.process_term_list(args),
        Term::Selector { arg, .. } | Term::ForgetfulFunctor { arg, .. } => w.process_term(arg),
        Term::InternalSelector { .. } | Term::InternalForgetfulFunctor { .. } => {}
        Term::SimpleFraenkel { .. } | Term::Fraenkel { .. } => {
            w.create_expressions_variable_level();
            w.process_start_fraenkel_term(trm);
            w.process_simple_fraenkel_term(trm);
            if let Term::Fraenkel { formula, .. } = trm {
                w.process_fraenkel_terms_scope(formula);
            }
            w.process_finish_fraenkel_term(trm);
            w.dispose_expressions_variable_level();
        }
        Term::Qualified {
            subject,
            qualification,
            ..
        } => {
            w.process_term(subject);
            w.process_type(qualification);
        }
        Term::Exactly { subject, .. } => w.process_term(subject),
        Term::Choice { choice_type, .. } => w.process_type(choice_type),
        Term::It { .. } | Term::Incorrect { .. } => {}
    }
}

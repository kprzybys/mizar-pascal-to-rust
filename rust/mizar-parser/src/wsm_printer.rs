// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of WSMizarPrinterObj and Print_WSMizArticle (base/wsmarticle.pas),
//! the .wsm printer of wsmparser, and of MSMizarPrinterObj and
//! Print_MSMizArticle (base/first_identification.pas), the .msm printer of
//! msmprocessor/esmprocessor: the printer with `ms` set, whose overridden
//! methods (Print_Label, Print_Reference, Print_Variable, Print_SimpleTermTerm,
//! Print_Locus, Print_PrivateFunctorTerm, Print_PrivatePredicativeFormula,
//! Print_Linkage) test `ms` first. The output is the Pascal output byte for
//! byte; the routines are in the Pascal order and carry the Pascal names.
//!
//! Every Print_String goes through XMLToStr (which decodes `&#xHH;` and
//! trims blanks) and is followed by a space; Print_Number writes the number
//! and a space. The spellings of the symbols are the ScannerNames tables of
//! the .wsx writer; the keywords (TokenName) are spelled here.
//!
//! Side effect kept: Print_Item sets the global CurPos to the item's
//! position; the printer returns the last value (None if no item was
//! printed). The display on screen (nDisplayInformationOnScreen) is always
//! off and is not ported. Where Pascal dereferences a nil pointer or reads
//! Items^\[0] of an empty list, the Rust printer panics.

use crate::abstract_syntax::{
    Adjective, Formula, QualifiedSegment, Term, Type, Variable, VariableKind,
};
use crate::mscanner::PropertyKind;
use crate::syntax::{BlockKind, ExpKind, ItemKind};
use crate::wsm::*;
use crate::wsx::{name_at, ScannerNames};
use crate::xml_parser::xml_to_str;
use mizar_scanner::Position;
use std::io;

/// VarFirstLetter of first_identification.pas, by VariableKind.
fn var_first_letter(k: VariableKind) -> u8 {
    b"XRBCDFHPS"[k as usize]
}

/// WSMizarPrinterObj (MSMizarPrinterObj with `ms`).
pub struct WsMizarPrinter<'a> {
    pub out: Vec<u8>,
    names: &'a ScannerNames,
    tree: &'a WsTextProper,
    indent: usize,
    /// The object is an MSMizarPrinterObj.
    pub ms: bool,
    /// The last value the printer assigned to the global CurPos.
    pub cur_pos: Option<Position>,
}

impl<'a> WsMizarPrinter<'a> {
    pub fn new(tree: &'a WsTextProper, names: &'a ScannerNames, ms: bool) -> Self {
        WsMizarPrinter {
            out: Vec::new(),
            names,
            tree,
            indent: 0,
            ms,
            cur_pos: None,
        }
    }

    fn print_char(&mut self, c: u8) {
        self.out.push(c);
    }

    fn print_new_line(&mut self) {
        self.out.push(b'\n');
    }

    fn print_number(&mut self, n: i32) {
        self.out.extend_from_slice(n.to_string().as_bytes());
        self.out.push(b' ');
    }

    fn print_string(&mut self, s: &[u8]) {
        let s = xml_to_str(s);
        self.out.extend_from_slice(&s);
        self.out.push(b' ');
    }

    fn ps(&mut self, s: &str) {
        self.print_string(s.as_bytes());
    }

    fn print_indent(&mut self) {
        for _ in 0..self.indent {
            self.out.push(b' ');
        }
    }

    fn ident(&mut self, id: i32) {
        let names = self.names;
        self.print_string(names.ident_repr(id));
    }

    fn name(&mut self, table: fn(&ScannerNames) -> &Vec<Vec<u8>>, i: i32) {
        let names = self.names;
        self.print_string(name_at(table(names), i));
    }

    fn print_adjective(&mut self, attr: &Adjective) {
        match attr {
            Adjective::Positive {
                adjective_symbol,
                args,
                ..
            } => {
                if !args.is_empty() {
                    self.print_term_list(args);
                }
                self.name(|n| &n.attribute_name, *adjective_symbol);
            }
            Adjective::Negated { arg, .. } => {
                self.ps("non");
                self.print_adjective(arg);
            }
        }
    }

    fn print_adjective_list(&mut self, cluster: &[Adjective]) {
        for a in cluster {
            self.print_adjective(a);
        }
    }

    fn print_variable(&mut self, var: &Variable) {
        if self.ms {
            let ms = *var.ms();
            self.print_char(var_first_letter(ms.origin));
            self.print_number(ms.serial_nr);
        } else {
            self.ident(var.ident);
        }
    }

    fn print_variables(&mut self, vars: &[Variable]) {
        self.print_variable(&vars[0]);
        for v in &vars[1..] {
            self.ps(",");
            self.print_variable(v);
        }
    }

    fn print_variable_segment(&mut self, segm: &QualifiedSegment) {
        match segm {
            QualifiedSegment::Implicit { identifier, .. } => self.print_variable(identifier),
            QualifiedSegment::Explicit {
                identifiers, ty, ..
            } => {
                self.print_variables(identifiers);
                self.ps("be");
                self.print_type(ty);
            }
        }
    }

    fn print_open_term_list(&mut self, trm_list: &[Term]) {
        for (i, t) in trm_list.iter().enumerate() {
            if i > 0 {
                self.ps(",");
            }
            self.print_term(t);
        }
    }

    fn print_term_list(&mut self, trm_list: &[Term]) {
        if !trm_list.is_empty() {
            self.ps("(");
            self.print_open_term_list(trm_list);
            self.ps(")");
        }
    }

    fn print_type(&mut self, typ: &Type) {
        match typ {
            Type::Standard {
                mode_symbol, args, ..
            } => {
                if args.is_empty() {
                    self.name(|n| &n.mode_name, *mode_symbol);
                } else {
                    self.ps("(");
                    self.name(|n| &n.mode_name, *mode_symbol);
                    self.ps("of");
                    self.print_open_term_list(args);
                    self.ps(")");
                }
            }
            Type::Struct {
                struct_symbol,
                args,
                ..
            } => {
                if args.is_empty() {
                    self.name(|n| &n.structure_name, *struct_symbol);
                } else {
                    self.ps("(");
                    self.name(|n| &n.structure_name, *struct_symbol);
                    self.ps("over");
                    self.print_open_term_list(args);
                    self.ps(")");
                }
            }
            Type::Clustered {
                adjective_cluster,
                ty,
                ..
            } => {
                self.print_adjective_list(adjective_cluster);
                self.print_type(ty);
            }
            Type::Incorrect { .. } => {}
            #[allow(unreachable_patterns)]
            _ => {}
        }
    }

    fn print_binary_formula(&mut self, frm: &Formula, l: &Formula, r: &Formula) {
        self.ps("(");
        self.print_formula(l);
        match frm {
            Formula::Conjunctive { .. } => self.ps("&"),
            Formula::Disjunctive { .. } => self.ps("or"),
            Formula::Conditional { .. } => self.ps("implies"),
            Formula::Biconditional { .. } => self.ps("iff"),
            Formula::FlexaryConjunctive { .. } => {
                self.ps("&");
                self.ps("...");
                self.ps("&");
            }
            Formula::FlexaryDisjunctive { .. } => {
                self.ps("or");
                self.ps("...");
                self.ps("or");
            }
            _ => {}
        }
        self.print_formula(r);
        self.ps(")");
    }

    fn print_private_predicative_formula(
        &mut self,
        pred_id_nr: i32,
        args: &[Term],
        ms: Option<&MsLocalDefRef>,
    ) {
        if self.ms {
            let ms = ms.expect("MSPrivatePredicativeFormulaPtr of a PrivatePredicativeFormulaObj");
            self.print_char(var_first_letter(ms.kind));
            self.print_number(ms.serial_nr);
        } else {
            self.ident(pred_id_nr);
        }
        self.ps("[");
        self.print_open_term_list(args);
        self.ps("]");
    }

    /// The scraps of a MultiPredicativeFormula: (negated) predicative
    /// formulas; Pascal casts without a test.
    fn scrap(f: &Formula) -> (bool, &Formula) {
        match f {
            Formula::Negative { arg, .. } => (true, arg),
            _ => (false, f),
        }
    }

    fn print_formula(&mut self, frm: &Formula) {
        match frm {
            Formula::Negative { arg, .. } => {
                self.ps("not");
                self.print_formula(arg);
            }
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
            } => self.print_binary_formula(frm, left_arg, right_arg),
            Formula::Predicative {
                pred_nr,
                left_args,
                right_args,
                ..
            } => {
                self.ps("(");
                if !left_args.is_empty() {
                    self.print_open_term_list(left_args);
                }
                self.name(|n| &n.predicate_name, *pred_nr);
                if !right_args.is_empty() {
                    self.print_open_term_list(right_args);
                }
                self.ps(")");
            }
            Formula::MultiPredicative { scraps, .. } => {
                self.ps("(");
                let (neg, f) = Self::scrap(&scraps[0]);
                let Formula::Predicative {
                    pred_nr,
                    left_args,
                    right_args,
                    ..
                } = f
                else {
                    panic!("the first scrap of a MultiPredicativeFormula is not predicative")
                };
                if !left_args.is_empty() {
                    self.print_open_term_list(left_args);
                }
                if neg {
                    self.ps("does");
                    self.ps("not");
                }
                self.name(|n| &n.predicate_name, *pred_nr);
                if !right_args.is_empty() {
                    self.print_open_term_list(right_args);
                }
                for s in &scraps[1..] {
                    let (neg, f) = Self::scrap(s);
                    let (pred_nr, right_args) = match f {
                        Formula::RightSideOfPredicative {
                            pred_nr,
                            right_args,
                            ..
                        } => (pred_nr, right_args),
                        Formula::Predicative {
                            pred_nr,
                            right_args,
                            ..
                        } => (pred_nr, right_args),
                        _ => panic!("a scrap of a MultiPredicativeFormula is not predicative"),
                    };
                    if neg {
                        self.ps("does");
                        self.ps("not");
                    }
                    self.name(|n| &n.predicate_name, *pred_nr);
                    if !right_args.is_empty() {
                        self.print_open_term_list(right_args);
                    }
                }
                self.ps(")");
            }
            Formula::PrivatePredicative {
                pred_id_nr,
                args,
                ms,
                ..
            } => self.print_private_predicative_formula(*pred_id_nr, args, ms.as_ref()),
            Formula::Attributive {
                subject,
                adjectives,
                ..
            } => {
                self.ps("(");
                self.print_term(subject);
                self.ps("is");
                self.print_adjective_list(adjectives);
                self.ps(")");
            }
            Formula::Qualifying { subject, ty, .. } => {
                self.ps("(");
                self.print_term(subject);
                self.ps("is");
                self.print_type(ty);
                self.ps(")");
            }
            Formula::Universal { segment, scope, .. } => {
                self.ps("(");
                self.ps("for");
                self.print_variable_segment(segment);
                self.ps("holds");
                self.print_formula(scope);
                self.ps(")");
            }
            Formula::Existential { segment, scope, .. } => {
                self.ps("(");
                self.ps("ex");
                self.print_variable_segment(segment);
                self.ps("st");
                self.print_formula(scope);
                self.ps(")");
            }
            Formula::Contradiction { .. } => self.ps("contradiction"),
            Formula::Thesis { .. } => self.ps("thesis"),
            Formula::Incorrect { .. } => {}
            Formula::RightSideOfPredicative { .. } => {}
        }
    }

    /// The postqualification of Fraenkel terms.
    fn print_postqualification(&mut self, postqualification: &[QualifiedSegment]) {
        let mut print_where = true;
        let n = postqualification.len();
        for (i, s) in postqualification.iter().enumerate() {
            match s {
                QualifiedSegment::Implicit { identifier, .. } => {
                    self.ps("where");
                    self.print_variable(identifier);
                }
                QualifiedSegment::Explicit {
                    identifiers, ty, ..
                } => {
                    if print_where {
                        self.ps("where");
                        print_where = false;
                    }
                    self.print_variables(identifiers);
                    self.ps("is");
                    self.print_type(ty);
                    if i + 1 < n {
                        self.ps(",");
                    }
                }
            }
        }
    }

    fn print_term(&mut self, trm: &Term) {
        match trm {
            Term::Placeholder { locus_nr, .. } => {
                self.print_char(b'$');
                self.print_number(*locus_nr);
            }
            Term::Simple { ident, ms, .. } => {
                if self.ms {
                    let ms = ms.as_ref().expect("MSSimpleTermPtr of a SimpleTermObj");
                    self.print_char(var_first_letter(ms.origin));
                    self.print_number(ms.serial_nr);
                } else {
                    self.ident(*ident);
                }
            }
            Term::Numeral { value, .. } => self.print_number(*value),
            Term::Infix {
                functor_symbol,
                left_args,
                right_args,
                ..
            } => {
                self.ps("(");
                if !left_args.is_empty() {
                    self.print_term_list(left_args);
                }
                self.name(|n| &n.functor_name, *functor_symbol);
                if !right_args.is_empty() {
                    self.print_term_list(right_args);
                }
                self.ps(")");
            }
            Term::Circumfix {
                left_bracket_symbol,
                right_bracket_symbol,
                args,
                ..
            } => {
                self.name(|n| &n.left_bracket_name, *left_bracket_symbol);
                self.print_open_term_list(args);
                self.name(|n| &n.right_bracket_name, *right_bracket_symbol);
            }
            Term::PrivateFunctor {
                functor_ident,
                args,
                ms,
                ..
            } => {
                if self.ms {
                    let ms = ms
                        .as_ref()
                        .expect("MSPrivateFunctorTermPtr of a PrivateFunctorTermObj");
                    self.print_char(var_first_letter(ms.kind));
                    self.print_number(ms.serial_nr);
                } else {
                    self.ident(*functor_ident);
                }
                self.ps("(");
                self.print_open_term_list(args);
                self.ps(")");
            }
            Term::Aggregate {
                struct_symbol,
                args,
                ..
            } => {
                self.name(|n| &n.structure_name, *struct_symbol);
                self.ps("(#");
                self.print_open_term_list(args);
                self.ps("#)");
            }
            Term::Selector {
                selector_symbol,
                arg,
                ..
            } => {
                self.ps("(");
                self.ps("the");
                self.name(|n| &n.selector_name, *selector_symbol);
                self.ps("of");
                self.print_term(arg);
                self.ps(")");
            }
            Term::InternalSelector {
                selector_symbol, ..
            } => {
                self.ps("the");
                self.name(|n| &n.selector_name, *selector_symbol);
            }
            Term::ForgetfulFunctor {
                struct_symbol, arg, ..
            } => {
                self.ps("(");
                self.ps("the");
                self.name(|n| &n.structure_name, *struct_symbol);
                self.ps("of");
                self.print_term(arg);
                self.ps(")");
            }
            Term::InternalForgetfulFunctor { struct_symbol, .. } => {
                self.ps("(");
                self.ps("the");
                self.name(|n| &n.structure_name, *struct_symbol);
                self.ps(")");
            }
            Term::Fraenkel {
                postqualification,
                sample,
                formula,
                ..
            } => {
                self.ps("{");
                self.print_term(sample);
                self.print_postqualification(postqualification);
                self.ps(":");
                self.print_formula(formula);
                self.ps("}");
            }
            Term::SimpleFraenkel {
                postqualification,
                sample,
                ..
            } => {
                self.ps("(");
                self.ps("the");
                self.ps("set");
                self.ps("of");
                self.ps("all");
                self.print_term(sample);
                self.print_postqualification(postqualification);
                self.ps(")");
            }
            Term::Qualified {
                subject,
                qualification,
                ..
            } => {
                self.ps("(");
                self.print_term(subject);
                self.ps("qua");
                self.print_type(qualification);
                self.ps(")");
            }
            Term::Exactly { subject, .. } => {
                self.print_term(subject);
                self.ps("exactly");
            }
            Term::Choice { choice_type, .. } => {
                self.ps("(");
                self.ps("the");
                self.print_type(choice_type);
                self.ps(")");
            }
            Term::It { .. } => self.ps("it"),
            Term::Incorrect { .. } => {}
        }
    }

    fn print_type_list(&mut self, type_list: &[Type]) {
        for (i, t) in type_list.iter().enumerate() {
            if i > 0 {
                self.ps(",");
            }
            self.print_type(t);
        }
    }

    fn print_label(&mut self, lab: Option<&Label>) {
        let Some(lab) = lab else { return };
        if self.ms {
            let ms = lab.ms.expect("MSLabelPtr of a LabelObj");
            self.print_char(b'L');
            self.print_number(ms.serial_nr);
            self.ps(":");
        } else if lab.label_id_nr > 0 {
            self.ident(lab.label_id_nr);
            self.ps(":");
        }
    }

    fn print_proposition(&mut self, prop: &Proposition) {
        self.print_label(prop.lab.as_ref());
        self.print_formula(&prop.sentence);
    }

    fn print_compact_statement(&mut self, c_stm: &CompactStatement, block: Option<BlockId>) {
        self.print_proposition(&c_stm.prop);
        self.print_justification(&c_stm.justification, block);
    }

    fn print_linkage(&mut self) {
        if !self.ms {
            self.ps("then");
        }
    }

    /// The `if (nInfSort = infStraightforwardJustification) and nLinked
    /// then Print_Linkage` of several statements.
    fn print_linkage_of(&mut self, j: &Justification) {
        if j.inf_sort == InferenceKind::InfStraightforwardJustification {
            if let JustificationBody::Straightforward { linked: true, .. } = j.body {
                self.print_linkage();
            }
        }
    }

    fn print_regular_statement(&mut self, r_stm: &RegularStatement, block: Option<BlockId>) {
        match r_stm.statement_sort() {
            RegularStatementKind::StDiffuseStatement => {
                let RegularStatement::Diffuse { lab, .. } = r_stm else {
                    panic!("a stDiffuseStatement that is not a DiffuseStatementObj")
                };
                self.print_label(lab.as_ref());
                self.print_block(block);
            }
            RegularStatementKind::StCompactStatement => {
                let c = r_stm.as_compact();
                self.print_linkage_of(&c.justification);
                self.print_compact_statement(c, block);
            }
            RegularStatementKind::StIterativeEquality => {
                let c = r_stm.as_compact();
                self.print_linkage_of(&c.justification);
                self.print_compact_statement(c, None);
                let RegularStatement::IterativeEquality(it) = r_stm else {
                    panic!("a stIterativeEquality that is not an IterativeEqualityObj")
                };
                for step in &it.iter_steps {
                    self.print_new_line();
                    self.ps(".=");
                    self.print_term(&step.term);
                    self.print_justification(&step.justification, None);
                }
            }
        }
    }

    fn print_references(&mut self, refs: &[Reference]) {
        let n = refs.len();
        for (i, r) in refs.iter().enumerate() {
            match r {
                Reference::Local { lab_id, ms, .. } => {
                    if self.ms {
                        let ms = ms.expect("MSLocalReferencePtr of a LocalReferenceObj");
                        self.print_char(b'L');
                        self.print_number(ms.ref_nr);
                    } else {
                        self.ident(*lab_id);
                    }
                }
                Reference::Theorem {
                    article_nr,
                    theo_nr,
                    ..
                } => {
                    self.name(|n| &n.mml_identifier_name, *article_nr);
                    self.ps(":");
                    self.print_number(*theo_nr);
                }
                Reference::Definition {
                    article_nr, def_nr, ..
                } => {
                    self.name(|n| &n.mml_identifier_name, *article_nr);
                    self.ps(":");
                    self.ps("def");
                    self.print_number(*def_nr);
                }
            }
            if i + 1 < n {
                self.ps(",");
            }
        }
    }

    fn print_justification(&mut self, inf: &Justification, block: Option<BlockId>) {
        match inf.inf_sort {
            InferenceKind::InfStraightforwardJustification => {
                let JustificationBody::Straightforward { references, .. } = &inf.body else {
                    panic!("an infStraightforwardJustification that is not a StraightforwardJustificationObj")
                };
                if !references.is_empty() {
                    self.ps("by");
                    self.print_references(references);
                }
            }
            InferenceKind::InfSchemeJustification => {
                let JustificationBody::Scheme {
                    references,
                    sch_file_nr,
                    scheme_id_nr,
                    ..
                } = &inf.body
                else {
                    panic!("an infSchemeJustification that is not a SchemeJustificationObj")
                };
                self.ps("from");
                if *sch_file_nr > 0 {
                    self.name(|n| &n.mml_identifier_name, *sch_file_nr);
                    self.ps(":");
                    self.ps("sch");
                    self.print_number(*scheme_id_nr);
                } else if *scheme_id_nr > 0 {
                    self.ident(*scheme_id_nr);
                }
                if !references.is_empty() {
                    self.ps("(");
                    self.print_references(references);
                    self.ps(")");
                }
            }
            InferenceKind::InfError | InferenceKind::InfSkippedProof => {}
            InferenceKind::InfProof => self.print_block(block),
        }
    }

    fn print_conditions(&mut self, cond: &[Proposition]) {
        self.ps("that");
        self.print_new_line();
        self.print_proposition(&cond[0]);
        for p in &cond[1..] {
            self.ps("and");
            self.print_new_line();
            self.print_proposition(p);
        }
    }

    fn print_assumption_conditions(&mut self, a: &Assumption) {
        match a.assumption_sort {
            AssumptionKind::SingleAssumption => {
                let AssumptionBody::Single { prop } = &a.body else {
                    panic!("a SingleAssumption that is not a SingleAssumptionObj")
                };
                self.print_proposition(prop);
            }
            AssumptionKind::CollectiveAssumption => {
                let (AssumptionBody::Collective { conditions }
                | AssumptionBody::Existential { conditions, .. }) = &a.body
                else {
                    panic!("a CollectiveAssumption that is not a CollectiveAssumptionObj")
                };
                self.print_conditions(conditions);
            }
            AssumptionKind::ExistentialAssumption => {}
        }
    }

    fn print_locus(&mut self, locus: &Locus) {
        if self.ms {
            let ms = locus.ms.expect("MSLocusPtr of a LocusObj");
            self.print_char(var_first_letter(ms.origin));
            self.print_number(ms.serial_nr);
        } else {
            self.ident(locus.var_id);
        }
    }

    fn print_loci(&mut self, loci: &[Locus]) {
        for (i, l) in loci.iter().enumerate() {
            if i > 0 {
                self.ps(",");
            }
            self.print_locus(l);
        }
    }

    fn print_pattern(&mut self, pattern: &Pattern) {
        match pattern.pattern_sort {
            ItemKind::ItDefPred => {
                let PatternBody::Predicate {
                    pred_symbol,
                    left_args,
                    right_args,
                } = &pattern.body
                else {
                    panic!("an itDefPred pattern that is not a PredicatePatternObj")
                };
                self.print_loci(left_args);
                self.name(|n| &n.predicate_name, *pred_symbol);
                self.print_loci(right_args);
            }
            ItemKind::ItDefFunc => match &pattern.body {
                PatternBody::InfixFunctor {
                    oper_symb,
                    left_args,
                    right_args,
                } => {
                    if left_args.len() > 1 {
                        self.ps("(");
                    }
                    self.print_loci(left_args);
                    if left_args.len() > 1 {
                        self.ps(")");
                    }
                    self.name(|n| &n.functor_name, *oper_symb);
                    if right_args.len() > 1 {
                        self.ps("(");
                    }
                    self.print_loci(right_args);
                    if right_args.len() > 1 {
                        self.ps(")");
                    }
                }
                PatternBody::CircumfixFunctor {
                    left_bracket_symb,
                    right_bracket_symb,
                    args,
                } => {
                    self.name(|n| &n.left_bracket_name, *left_bracket_symb);
                    self.print_loci(args);
                    self.name(|n| &n.right_bracket_name, *right_bracket_symb);
                }
                _ => panic!("an itDefFunc pattern that is not a FunctorPatternObj"),
            },
            ItemKind::ItDefMode => {
                let PatternBody::Mode { mode_symbol, args } = &pattern.body else {
                    panic!("an itDefMode pattern that is not a ModePatternObj")
                };
                self.name(|n| &n.mode_name, *mode_symbol);
                if !args.is_empty() {
                    self.ps("of");
                    self.print_loci(args);
                }
            }
            ItemKind::ItDefAttr => {
                let PatternBody::Attribute {
                    attr_symbol,
                    arg,
                    args,
                } = &pattern.body
                else {
                    panic!("an itDefAttr pattern that is not an AttributePatternObj")
                };
                self.print_locus(arg);
                self.ps("is");
                self.print_loci(args);
                self.name(|n| &n.attribute_name, *attr_symbol);
            }
            _ => {}
        }
    }

    fn print_def_expression(&mut self, e: &DefExpression) {
        match (e.expr_kind, &e.expr) {
            (ExpKind::ExTerm, DefExpr::Term(t)) => self.print_term(t),
            (ExpKind::ExFormula, DefExpr::Formula(f)) => self.print_formula(f),
            (ExpKind::ExTerm | ExpKind::ExFormula, _) => {
                panic!("a definiens expression of the wrong kind")
            }
            _ => {}
        }
    }

    fn print_definiens(&mut self, def: Option<&Definiens>) {
        let Some(def) = def else { return };
        if let Some(lab) = &def.def_label {
            if lab.label_id_nr > 0 {
                self.ps(":");
                self.print_label(Some(lab));
            }
        }
        match &def.body {
            DefiniensBody::Simple { expression } => self.print_def_expression(expression),
            DefiniensBody::Conditional {
                conditional_definiens_list,
                otherwise,
            } => {
                let n = conditional_definiens_list.len();
                for (i, p) in conditional_definiens_list.iter().enumerate() {
                    self.print_def_expression(&p.part_definiens);
                    self.ps("if");
                    self.print_formula(&p.guard);
                    if i + 1 < n {
                        self.ps(",");
                        self.print_new_line();
                    }
                }
                if let Some(o) = otherwise {
                    self.ps("otherwise");
                    self.print_def_expression(o);
                }
            }
        }
    }

    fn print_block(&mut self, block: Option<BlockId>) {
        let tree = self.tree;
        let b = tree.block(block.expect("Print_Block of a nil block"));
        let indent = self.indent;
        self.print_new_line();
        self.print_indent();
        match b.block_kind {
            BlockKind::BlDiffuse | BlockKind::BlHereby => {
                self.ps("now");
                self.print_new_line();
            }
            BlockKind::BlProof => {
                self.ps("proof");
                self.print_new_line();
            }
            BlockKind::BlDefinition => {
                self.ps("definition");
                self.print_new_line();
            }
            BlockKind::BlNotation => {
                self.ps("notation");
                self.print_new_line();
            }
            BlockKind::BlRegistration => {
                self.ps("registration");
                self.print_new_line();
            }
            BlockKind::BlCase => self.ps("case"),
            BlockKind::BlSuppose => self.ps("suppose"),
            _ => {}
        }
        for &item in &b.items {
            self.print_item(item);
        }
        self.indent = indent;
        self.print_indent();
        self.ps("end");
    }

    /// Print_TextProper
    pub fn print_text_proper(&mut self) {
        let tree = self.tree;
        for &item in &tree.block(WsTextProper::MAIN).items {
            self.print_item(item);
        }
    }

    fn print_item(&mut self, item_id: ItemId) {
        let tree = self.tree;
        let item = tree.item(item_id);
        self.cur_pos = Some(item.item_pos);
        let block = item.block;
        let content = item.content.as_ref();
        let mismatch =
            || -> ! { panic!("item kind {:?} with content {:?}", item.item_kind, content) };
        let end = |p: &mut Self| {
            p.ps(";");
            p.print_new_line();
        };
        match item.item_kind {
            ItemKind::ItDefinition | ItemKind::ItSchemeBlock | ItemKind::ItCaseBlock => {
                self.print_block(block);
                end(self);
            }
            ItemKind::ItSchemeHead => {
                let Some(ItemContent::Scheme(sch)) = content else {
                    mismatch()
                };
                self.ps("scheme");
                self.ident(sch.scheme_id_nr);
                self.ps("{");
                let n = sch.scheme_params.len();
                for (j, segm) in sch.scheme_params.iter().enumerate() {
                    self.print_variables(&segm.vars);
                    match segm.segm_sort {
                        SchemeSegmentKind::PredicateSegment => {
                            self.ps("[");
                            self.print_type_list(&segm.type_exp_list);
                            self.ps("]");
                        }
                        SchemeSegmentKind::FunctorSegment => {
                            self.ps("(");
                            self.print_type_list(&segm.type_exp_list);
                            self.ps(")");
                            self.ps("->");
                            self.print_type(
                                segm.specification
                                    .as_ref()
                                    .expect("a FunctorSegment without specification"),
                            );
                        }
                    }
                    if j + 1 < n {
                        self.ps(",");
                    }
                }
                self.ps("}");
                self.ps(":");
                self.print_new_line();
                self.print_formula(&sch.scheme_conclusion);
                self.print_new_line();
                if !sch.scheme_premises.is_empty() {
                    self.ps("provided");
                    self.print_proposition(&sch.scheme_premises[0]);
                    for p in &sch.scheme_premises[1..] {
                        self.ps("and");
                        self.print_new_line();
                        self.print_proposition(p);
                    }
                }
                self.ps("proof");
                self.print_new_line();
            }
            ItemKind::ItTheorem => {
                let Some(ItemContent::RegularStatement(r)) = content else {
                    mismatch()
                };
                let c = r.as_compact();
                self.print_new_line();
                self.indent = 0;
                self.ps("theorem");
                self.print_label(c.prop.lab.as_ref());
                self.print_new_line();
                self.indent = 2;
                self.print_indent();
                self.print_formula(&c.prop.sentence);
                self.indent = 0;
                self.print_justification(&c.justification, block);
                end(self);
            }
            ItemKind::ItAxiom => {}
            ItemKind::ItReservation => {
                let Some(ItemContent::ReservationSegment(r)) = content else {
                    mismatch()
                };
                self.print_new_line();
                self.ps("reserve");
                self.print_variables(&r.identifiers);
                self.ps("for");
                self.print_type(&r.res_type);
                end(self);
            }
            ItemKind::ItSection => {
                self.print_new_line();
                self.ps("begin");
                self.print_new_line();
            }
            ItemKind::ItRegularStatement => {
                let Some(ItemContent::RegularStatement(r)) = content else {
                    mismatch()
                };
                self.print_regular_statement(r, block);
                end(self);
            }
            ItemKind::ItChoice => {
                let Some(ItemContent::ChoiceStatement(c)) = content else {
                    mismatch()
                };
                self.print_linkage_of(&c.justification);
                self.ps("consider");
                for (i, s) in c.qual_vars.iter().enumerate() {
                    if i > 0 {
                        self.ps(",");
                    }
                    self.print_variable_segment(s);
                }
                if c.qual_vars.is_empty() {
                    panic!("a ChoiceStatement without variables");
                }
                if !c.conditions.is_empty() {
                    self.ps("such");
                    self.print_conditions(&c.conditions);
                }
                self.print_justification(&c.justification, None);
                end(self);
            }
            ItemKind::ItReconsider => {
                let Some(ItemContent::TypeChangingStatement(t)) = content else {
                    mismatch()
                };
                self.print_linkage_of(&t.justification);
                self.ps("reconsider");
                let n = t.type_change_list.len();
                for (i, tc) in t.type_change_list.iter().enumerate() {
                    match tc.type_change_kind {
                        TypeChangeSort::Equating => {
                            self.print_variable(&tc.var);
                            self.ps("=");
                            self.print_term(
                                tc.term_expr
                                    .as_ref()
                                    .expect("an Equating type change without a term"),
                            );
                        }
                        TypeChangeSort::VariableIdentifier => self.print_variable(&tc.var),
                    }
                    if i + 1 < n {
                        self.ps(",");
                    }
                }
                self.ps("as");
                self.print_type(&t.type_expr);
                self.print_justification(&t.justification, None);
                end(self);
            }
            ItemKind::ItPrivFuncDefinition => {
                let Some(ItemContent::PrivateFunctorDefinition(d)) = content else {
                    mismatch()
                };
                self.ps("deffunc");
                self.print_variable(&d.func_id);
                self.ps("(");
                self.print_type_list(&d.type_exp_list);
                self.ps(")");
                self.ps("=");
                self.print_term(&d.term_expr);
                end(self);
            }
            ItemKind::ItPrivPredDefinition => {
                let Some(ItemContent::PrivatePredicateDefinition(d)) = content else {
                    mismatch()
                };
                self.ps("defpred");
                self.print_variable(&d.pred_id);
                self.ps("[");
                self.print_type_list(&d.type_exp_list);
                self.ps("]");
                self.ps("means");
                self.print_formula(&d.sentence);
                end(self);
            }
            ItemKind::ItConstantDefinition => {
                let Some(ItemContent::ConstantDefinition(d)) = content else {
                    mismatch()
                };
                self.ps("set");
                self.print_variable(&d.var_id);
                self.ps("=");
                self.print_term(&d.term_expr);
                end(self);
            }
            ItemKind::ItLociDeclaration | ItemKind::ItGeneralization => {
                let Some(ItemContent::QualifiedSegment(s)) = content else {
                    mismatch()
                };
                self.ps("let");
                self.print_variable_segment(s);
                end(self);
            }
            ItemKind::ItAssumption => {
                let Some(ItemContent::Assumption(a)) = content else {
                    mismatch()
                };
                self.ps("assume");
                self.print_assumption_conditions(a);
                end(self);
            }
            ItemKind::ItExistentialAssumption => {
                let Some(ItemContent::Assumption(a)) = content else {
                    mismatch()
                };
                let AssumptionBody::Existential { q_vars, conditions } = &a.body else {
                    mismatch()
                };
                self.ps("given");
                self.print_variable_segment(&q_vars[0]);
                for s in &q_vars[1..] {
                    self.ps(",");
                    self.print_variable_segment(s);
                }
                self.ps("such");
                self.ps("that");
                self.print_new_line();
                self.print_proposition(&conditions[0]);
                for p in &conditions[1..] {
                    self.ps("and");
                    self.print_new_line();
                    self.print_proposition(p);
                }
                end(self);
            }
            ItemKind::ItExemplification => {
                let Some(ItemContent::Example(e)) = content else {
                    mismatch()
                };
                self.ps("take");
                if let Some(v) = &e.var_id {
                    self.print_variable(v);
                    if e.term_expr.is_some() {
                        self.ps("=");
                    }
                }
                if let Some(t) = &e.term_expr {
                    self.print_term(t);
                }
                end(self);
            }
            ItemKind::ItPerCases => {
                let Some(ItemContent::Justification(j)) = content else {
                    mismatch()
                };
                self.print_linkage_of(j);
                self.ps("per");
                self.ps("cases");
                self.print_justification(j, None);
                end(self);
            }
            ItemKind::ItConclusion => {
                let Some(ItemContent::RegularStatement(r)) = content else {
                    mismatch()
                };
                self.ps("thus");
                self.print_regular_statement(r, block);
                end(self);
            }
            ItemKind::ItCaseHead | ItemKind::ItSupposeHead => {
                let Some(ItemContent::Assumption(a)) = content else {
                    mismatch()
                };
                self.print_assumption_conditions(a);
                end(self);
            }
            ItemKind::ItCorrCond => {
                let Some(ItemContent::CorrectnessCondition(c)) = content else {
                    mismatch()
                };
                self.print_string(c.corr_cond_sort.name());
                self.print_justification(&c.justification, block);
                end(self);
            }
            ItemKind::ItCorrectness => {
                let Some(ItemContent::CorrectnessConditions(c)) = content else {
                    mismatch()
                };
                self.ps("correctness");
                self.print_justification(&c.justification, block);
                end(self);
            }
            ItemKind::ItProperty => {
                let Some(ItemContent::Property(p)) = content else {
                    mismatch()
                };
                self.print_string(p.property_sort.name());
                self.print_justification(&p.justification, block);
                end(self);
            }
            ItemKind::ItDefMode => {
                let Some(ItemContent::ModeDefinition(m)) = content else {
                    mismatch()
                };
                if m.redefinition {
                    self.ps("redefine");
                }
                self.ps("mode");
                self.print_pattern(&m.def_mode_pattern);
                match &m.body {
                    ModeDefinitionBody::Expandable { expansion } => {
                        self.ps("is");
                        self.print_type(expansion);
                    }
                    ModeDefinitionBody::Standard {
                        specification,
                        definiens,
                    } => {
                        if let Some(spec) = specification {
                            self.ps("->");
                            self.print_type(spec);
                        }
                        if definiens.is_some() {
                            self.ps("means");
                            self.print_new_line();
                            self.print_definiens(definiens.as_ref());
                        }
                    }
                }
                end(self);
            }
            ItemKind::ItDefAttr => {
                let Some(ItemContent::AttributeDefinition(d)) = content else {
                    mismatch()
                };
                if d.redefinition {
                    self.ps("redefine");
                }
                self.ps("attr");
                self.print_pattern(&d.def_attr_pattern);
                self.ps("means");
                self.print_new_line();
                self.print_definiens(d.definiens.as_ref());
                end(self);
            }
            ItemKind::ItDefPred => {
                let Some(ItemContent::PredicateDefinition(d)) = content else {
                    mismatch()
                };
                if d.redefinition {
                    self.ps("redefine");
                }
                self.ps("pred");
                self.print_pattern(&d.def_pred_pattern);
                if d.definiens.is_some() {
                    self.ps("means");
                    self.print_new_line();
                    self.print_definiens(d.definiens.as_ref());
                }
                end(self);
            }
            ItemKind::ItDefFunc => {
                let Some(ItemContent::FunctorDefinition(d)) = content else {
                    mismatch()
                };
                if d.redefinition {
                    self.ps("redefine");
                }
                self.ps("func");
                self.print_pattern(&d.def_func_pattern);
                if let Some(spec) = &d.specification {
                    self.ps("->");
                    self.print_type(spec);
                }
                match d.defining_way {
                    HowToDefine::DfEmpty => {}
                    HowToDefine::DfMeans => {
                        self.ps("means");
                        self.print_new_line();
                    }
                    HowToDefine::DfEquals => self.ps("equals"),
                }
                self.print_definiens(d.definiens.as_ref());
                end(self);
            }
            ItemKind::ItDefStruct => {
                let Some(ItemContent::StructureDefinition(d)) = content else {
                    mismatch()
                };
                let PatternBody::Mode { mode_symbol, args } = &d.def_struct_pattern.body else {
                    mismatch()
                };
                self.ps("struct");
                if !d.ancestors.is_empty() {
                    self.ps("(");
                    self.print_type_list(&d.ancestors);
                    self.ps(")");
                }
                self.name(|n| &n.structure_name, *mode_symbol);
                if !args.is_empty() {
                    self.ps("over");
                    self.print_loci(args);
                }
                self.ps("(#");
                let n = d.sgm_fields.len();
                for (i, fs) in d.sgm_fields.iter().enumerate() {
                    self.name(|n| &n.selector_name, fs.fields[0].field_symbol);
                    for f in &fs.fields[1..] {
                        self.ps(",");
                        self.name(|n| &n.selector_name, f.field_symbol);
                    }
                    self.ps("->");
                    self.print_type(&fs.specification);
                    if i + 1 < n {
                        self.ps(",");
                    }
                }
                self.ps("#)");
                end(self);
            }
            ItemKind::ItPredSynonym
            | ItemKind::ItFuncNotation
            | ItemKind::ItModeNotation
            | ItemKind::ItAttrSynonym
            | ItemKind::ItPredAntonym
            | ItemKind::ItAttrAntonym => {
                let Some(ItemContent::NotationDeclaration(n)) = content else {
                    mismatch()
                };
                if matches!(
                    item.item_kind,
                    ItemKind::ItPredAntonym | ItemKind::ItAttrAntonym
                ) {
                    self.ps("antonym");
                } else {
                    self.ps("synonym");
                }
                self.print_pattern(&n.new_pattern);
                self.ps("for");
                self.print_pattern(&n.origin_pattern);
                end(self);
            }
            ItemKind::ItCluster => {
                let Some(ItemContent::Cluster(c)) = content else {
                    mismatch()
                };
                self.ps("cluster");
                match &c.body {
                    ClusterBody::Existential => {
                        self.print_adjective_list(&c.consequent);
                        self.ps("for");
                        self.print_type(
                            c.cluster_type
                                .as_ref()
                                .expect("an EClusterObj without a type"),
                        );
                    }
                    ClusterBody::Conditional { antecedent } => {
                        self.print_adjective_list(antecedent);
                        self.ps("->");
                        self.print_adjective_list(&c.consequent);
                        self.ps("for");
                        self.print_type(
                            c.cluster_type
                                .as_ref()
                                .expect("a CClusterObj without a type"),
                        );
                    }
                    ClusterBody::Functorial { cluster_term } => {
                        self.print_term(cluster_term);
                        self.ps("->");
                        self.print_adjective_list(&c.consequent);
                        if let Some(t) = &c.cluster_type {
                            self.ps("for");
                            self.print_type(t);
                        }
                    }
                }
                end(self);
            }
            ItemKind::ItIdentify => {
                let Some(ItemContent::IdentifyRegistration(r)) = content else {
                    mismatch()
                };
                self.ps("identify");
                self.print_pattern(&r.new_pattern);
                self.ps("with");
                self.print_pattern(&r.origin_pattern);
                if !r.eq_loci_list.is_empty() {
                    self.ps("when");
                    let n = r.eq_loci_list.len();
                    for (i, eq) in r.eq_loci_list.iter().enumerate() {
                        self.print_locus(&eq.left_locus);
                        self.ps("=");
                        self.print_locus(&eq.right_locus);
                        if i + 1 < n {
                            self.ps(",");
                        }
                    }
                }
                end(self);
            }
            ItemKind::ItPropertyRegistration => {
                let Some(ItemContent::PropertyRegistration(r)) = content else {
                    mismatch()
                };
                if r.property_sort == PropertyKind::SySethood {
                    self.print_string(r.property_sort.name());
                    self.ps("of");
                    self.print_type(
                        r.sethood_type
                            .as_ref()
                            .expect("a sethood registration without a type"),
                    );
                    let j = r
                        .justification
                        .as_ref()
                        .expect("a sethood registration without a justification");
                    self.print_justification(j, block);
                    end(self);
                }
            }
            ItemKind::ItReduction => {
                let Some(ItemContent::ReduceRegistration(r)) = content else {
                    mismatch()
                };
                self.ps("reduce");
                self.print_term(&r.origin_term);
                self.ps("to");
                self.print_term(&r.new_term);
                end(self);
            }
            ItemKind::ItPragma => {
                let Some(ItemContent::Pragma(p)) = content else {
                    mismatch()
                };
                self.print_new_line();
                let mut s = b"::".to_vec();
                s.extend_from_slice(&p.pragma_str);
                self.print_string(&s);
                self.print_new_line();
            }
            ItemKind::ItIncorrItem | ItemKind::ItCanceled => {}
        }
    }
}

/// The MS data of a private functor/predicate (MsLocalDef).
type MsLocalDefRef = crate::abstract_syntax::MsLocalDef;

/// The printer on `tree` with the given names; returns the text and the
/// last CurPos.
pub fn print_text(
    tree: &WsTextProper,
    names: &ScannerNames,
    ms: bool,
) -> (Vec<u8>, Option<Position>) {
    let mut p = WsMizarPrinter::new(tree, names, ms);
    p.print_text_proper();
    (p.out, p.cur_pos)
}

fn print_article(
    tree: &WsTextProper,
    file_name: &str,
    miz_file_name: &str,
    ms: bool,
) -> io::Result<Option<Position>> {
    let names = ScannerNames::load(miz_file_name)?;
    let (out, cur_pos) = print_text(tree, &names, ms);
    std::fs::write(file_name, out)?;
    Ok(cur_pos)
}

/// Print_WSMizArticle(aWSTextProper, aFileName): InitScannerNames (from
/// `<miz_file_name>.dct`/`.idx`) and the .wsm file. Returns the last CurPos.
pub fn print_ws_miz_article(
    tree: &WsTextProper,
    file_name: &str,
    miz_file_name: &str,
) -> io::Result<Option<Position>> {
    print_article(tree, file_name, miz_file_name, false)
}

/// Print_MSMizArticle(aMSTextProper, aFileName): the .msm file.
pub fn print_ms_miz_article(
    tree: &WsTextProper,
    file_name: &str,
    miz_file_name: &str,
) -> io::Result<Option<Position>> {
    print_article(tree, file_name, miz_file_name, true)
}

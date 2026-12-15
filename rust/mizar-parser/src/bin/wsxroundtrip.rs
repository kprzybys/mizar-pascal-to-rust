// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Test driver for the .wsx writer: rebuilds the article tree from a .wsx
//! file written by the Pascal Write_WSMizArticle, writes it again with the
//! Rust writer (spellings from the .dct and .idx next to it) and compares
//! the bytes.
//!   wsxroundtrip FILE.wsx...
//! Prints "OK name" or "DIFF name line N" per file; exit code 1 if any
//! differ. The tree reconstruction is a test aid, not a port of the Pascal
//! reader (Read_WSMizArticle): fields that the writer does not output get
//! dummy values.

use mizar_parser::abstract_syntax::*;
use mizar_parser::mscanner::{CorrectnessKind, PropertyKind};
use mizar_parser::syntax::{BlockKind, ExpKind, ItemKind};
use mizar_parser::wsm::*;
use mizar_parser::{write_wsx, Position, ScannerNames};
use std::process::ExitCode;

struct Elem {
    name: Vec<u8>,
    attrs: Vec<(Vec<u8>, Vec<u8>)>,
    children: Vec<Elem>,
}

impl Elem {
    fn attr(&self, a: &str) -> Option<&[u8]> {
        self.attrs
            .iter()
            .find(|(n, _)| n == a.as_bytes())
            .map(|(_, v)| v.as_slice())
    }
    fn int(&self, a: &str) -> i32 {
        let v = self
            .attr(a)
            .unwrap_or_else(|| panic!("no attribute {a} in {}", self.name()));
        std::str::from_utf8(v).unwrap().parse().unwrap()
    }
    fn pos(&self) -> Position {
        Position {
            line: self.int("line"),
            col: self.int("col"),
        }
    }
    fn end_pos(&self) -> Position {
        Position {
            line: self.int("posline"),
            col: self.int("poscol"),
        }
    }
    fn name(&self) -> String {
        String::from_utf8_lossy(&self.name).into_owned()
    }
    fn is(&self, n: &[u8]) -> bool {
        self.name == n
    }
}

/// A minimal parser for the XML that XMLOutStreamObj writes.
fn parse_xml(data: &[u8]) -> Elem {
    let mut stack: Vec<Elem> = vec![Elem {
        name: Vec::new(),
        attrs: Vec::new(),
        children: Vec::new(),
    }];
    let mut i = 0;
    while let Some(off) = data[i..].iter().position(|&c| c == b'<') {
        i += off + 1;
        let end = i + data[i..].iter().position(|&c| c == b'>').unwrap();
        let tag = &data[i..end];
        i = end + 1;
        if tag.starts_with(b"?") {
            continue;
        }
        if let Some(name) = tag.strip_prefix(b"/") {
            let e = stack.pop().unwrap();
            assert_eq!(e.name, name);
            stack.last_mut().unwrap().children.push(e);
            continue;
        }
        let (tag, empty) = match tag.strip_suffix(b"/") {
            Some(t) => (t, true),
            None => (tag, false),
        };
        let n = tag.iter().position(|&c| c == b' ').unwrap_or(tag.len());
        let mut e = Elem {
            name: tag[..n].to_vec(),
            attrs: Vec::new(),
            children: Vec::new(),
        };
        let mut rest = &tag[n..];
        while let Some(eq) = rest.iter().position(|&c| c == b'=') {
            let an = rest[..eq].iter().copied().filter(|&c| c != b' ').collect();
            let v = &rest[eq + 2..];
            let q = v.iter().position(|&c| c == b'"').unwrap();
            e.attrs.push((an, v[..q].to_vec()));
            rest = &v[q + 1..];
        }
        if empty {
            stack.last_mut().unwrap().children.push(e);
        } else {
            stack.push(e);
        }
    }
    assert_eq!(stack.len(), 1);
    stack.pop().unwrap().children.pop().unwrap()
}

fn unquote(s: &[u8]) -> Vec<u8> {
    let mut r = Vec::new();
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(b"&#x") {
            let h = std::str::from_utf8(&s[i + 3..i + 5]).unwrap();
            r.push(u8::from_str_radix(h, 16).unwrap());
            i += 6;
        } else {
            r.push(s[i]);
            i += 1;
        }
    }
    r
}

fn index_of(table: &[&[u8]], name: &[u8]) -> Option<usize> {
    table.iter().position(|&n| n == name)
}

const DUMMY: Position = Position { line: 0, col: 0 };

struct Builder {
    tp: WsTextProper,
}

impl Builder {
    fn variable(&self, e: &Elem) -> Variable {
        assert!(e.is(b"Variable"), "{}", e.name());
        Variable::new(e.pos(), e.int("idnr"))
    }

    fn label(&self, e: &Elem) -> Label {
        Label::new(e.int("idnr"), e.pos())
    }

    fn adjective(&self, e: &Elem) -> Adjective {
        if e.is(b"NegatedAdjective") {
            Adjective::negated_adjective(e.pos(), self.adjective(&e.children[0]))
        } else {
            assert!(e.is(b"Adjective"));
            Adjective::new(e.pos(), e.int("nr"), self.terms(&e.children))
        }
    }

    fn adjectives(&self, e: &Elem) -> Vec<Adjective> {
        assert!(e.is(b"Adjective-Cluster"));
        e.children.iter().map(|c| self.adjective(c)).collect()
    }

    fn ty(&self, e: &Elem) -> Type {
        match index_of(&TYPE_NAME, &e.name).unwrap_or_else(|| panic!("type {}", e.name())) {
            0 => Type::incorrect_type(e.pos()),
            1 => Type::standard_type(e.pos(), e.int("nr"), self.terms(&e.children)),
            2 => Type::struct_type(e.pos(), e.int("nr"), self.terms(&e.children)),
            3 => Type::clustered_type(
                e.pos(),
                self.adjectives(&e.children[0]),
                self.ty(&e.children[1]),
            ),
            _ => panic!(),
        }
    }

    fn segment(&self, e: &Elem) -> QualifiedSegment {
        if e.is(b"Implicitly-Qualified-Segment") {
            QualifiedSegment::implicitly_qualified(e.pos(), self.variable(&e.children[0]))
        } else {
            assert!(e.is(b"Explicitly-Qualified-Segment"), "{}", e.name());
            let vars = e.children[0]
                .children
                .iter()
                .map(|v| self.variable(v))
                .collect();
            QualifiedSegment::explicitly_qualified(e.pos(), vars, self.ty(&e.children[1]))
        }
    }

    fn terms(&self, es: &[Elem]) -> Vec<Term> {
        es.iter().map(|e| self.term(e)).collect()
    }

    fn is_term(e: &Elem) -> bool {
        index_of(&TERM_NAME, &e.name).is_some()
    }

    fn term(&self, e: &Elem) -> Term {
        let p = || e.pos();
        let c = &e.children;
        match index_of(&TERM_NAME, &e.name).unwrap_or_else(|| panic!("term {}", e.name())) {
            0 => Term::incorrect_term(DUMMY),
            1 => Term::placeholder_term(p(), e.int("nr")),
            2 => Term::numeral_term(p(), e.int("number")),
            3 => Term::simple_term(p(), e.int("idnr")),
            4 => Term::private_functor_term(p(), e.int("idnr"), self.terms(c)),
            5 => Term::infix_term(
                p(),
                e.int("nr"),
                self.terms(&c[0].children),
                self.terms(&c[1].children),
            ),
            6 => {
                assert!(c[0].is(b"Right-Circumflex-Symbol"));
                Term::circumfix_term(p(), e.int("nr"), c[0].int("nr"), self.terms(&c[1..]))
            }
            7 => Term::aggregate_term(p(), e.int("nr"), self.terms(c)),
            8 => Term::forgetful_functor_term(p(), e.int("nr"), self.term(&c[0])),
            9 => Term::internal_forgetful_functor_term(p(), e.int("nr")),
            10 => Term::selector_term(p(), e.int("nr"), self.term(&c[0])),
            11 => Term::internal_selector_term(p(), e.int("nr")),
            12 if c.len() == 1 => Term::exactly_term(p(), self.term(&c[0])),
            12 => Term::qualified_term(p(), self.term(&c[0]), self.ty(&c[1])),
            13 => Term::choice_term(p(), self.ty(&c[0])),
            14 => {
                let n = c.len();
                Term::simple_fraenkel_term(
                    p(),
                    c[..n - 1].iter().map(|s| self.segment(s)).collect(),
                    self.term(&c[n - 1]),
                )
            }
            15 => {
                let n = c.len();
                Term::fraenkel_term(
                    p(),
                    c[..n - 2].iter().map(|s| self.segment(s)).collect(),
                    self.term(&c[n - 2]),
                    self.formula(&c[n - 1]),
                )
            }
            16 => Term::it_term(p()),
            _ => panic!(),
        }
    }

    fn formula(&self, e: &Elem) -> Formula {
        let p = e.pos();
        let c = &e.children;
        let bin = |f: fn(Position, Formula, Formula) -> Formula| {
            f(p, self.formula(&c[0]), self.formula(&c[1]))
        };
        match index_of(&FORMULA_NAME, &e.name).unwrap_or_else(|| panic!("formula {}", e.name())) {
            0 => Formula::incorrect_formula(p),
            1 => Formula::thesis_formula(p),
            2 => Formula::contradiction_formula(p),
            3 => Formula::right_side_of_predicative_formula(
                p,
                e.int("nr"),
                self.terms(&c[0].children),
            ),
            4 => Formula::predicative_formula(
                p,
                e.int("nr"),
                self.terms(&c[0].children),
                self.terms(&c[1].children),
            ),
            5 => Formula::multi_predicative_formula(p, c.iter().map(|f| self.formula(f)).collect()),
            6 => Formula::private_predicative_formula(p, e.int("idnr"), self.terms(c)),
            7 => Formula::attributive_formula(p, self.term(&c[0]), self.adjectives(&c[1])),
            8 => Formula::qualifying_formula(p, self.term(&c[0]), self.ty(&c[1])),
            9 => Formula::universal_formula(p, self.segment(&c[0]), self.formula(&c[1])),
            10 => Formula::existential_formula(p, self.segment(&c[0]), self.formula(&c[1])),
            11 => Formula::negative_formula(p, self.formula(&c[0])),
            12 => bin(Formula::conjunctive_formula),
            13 => bin(Formula::disjunctive_formula),
            14 => bin(Formula::conditional_formula),
            15 => bin(Formula::biconditional_formula),
            16 => bin(Formula::flexary_conjunctive_formula),
            17 => bin(Formula::flexary_disjunctive_formula),
            _ => panic!(),
        }
    }

    fn proposition(&self, e: &Elem) -> Proposition {
        assert!(e.is(b"Proposition"));
        let (lab, f) = match e.children.len() {
            1 => (None, &e.children[0]),
            _ => (Some(self.label(&e.children[0])), &e.children[1]),
        };
        Proposition::new(lab, self.formula(f), DUMMY)
    }

    fn references(&self, es: &[Elem]) -> Vec<Reference> {
        es.iter()
            .map(|r| {
                match index_of(&REFERENCE_KIND_NAME, &r.name)
                    .unwrap_or_else(|| panic!("ref {}", r.name()))
                {
                    0 => Reference::local_reference(r.int("idnr"), r.pos()),
                    1 => Reference::theorem_reference(r.int("nr"), r.int("number"), r.pos()),
                    _ => Reference::definition_reference(r.int("nr"), r.int("number"), r.pos()),
                }
            })
            .collect()
    }

    /// A justification element; a Block is a proof, stored as the item's
    /// block.
    fn justification(&mut self, e: &Elem, block: &mut Option<BlockId>) -> Justification {
        if e.is(b"Block") {
            *block = Some(self.block(e));
            return Justification::new(InferenceKind::InfProof, DUMMY);
        }
        match index_of(&INFERENCE_NAME, &e.name)
            .unwrap_or_else(|| panic!("justification {}", e.name()))
        {
            0 => Justification::new(InferenceKind::InfError, e.pos()),
            4 => Justification::new(InferenceKind::InfSkippedProof, e.pos()),
            1 => {
                let linked = e.children.first().is_some_and(|c| c.is(b"Link"));
                let link_pos = if linked { e.children[0].pos() } else { DUMMY };
                let mut j = Justification::straightforward(e.pos(), linked, link_pos);
                *j.references_mut() = self.references(&e.children[linked as usize..]);
                j
            }
            2 => {
                let mut j = Justification::scheme(e.pos(), e.int("nr"), e.int("idnr"));
                if let JustificationBody::Scheme { scheme_inf_pos, .. } = &mut j.body {
                    *scheme_inf_pos = e.end_pos();
                }
                *j.references_mut() = self.references(&e.children);
                j
            }
            _ => panic!(),
        }
    }

    fn loci(&self, e: &Elem) -> Vec<Locus> {
        assert!(e.is(b"Loci"));
        e.children.iter().map(|l| self.locus(l)).collect()
    }

    fn locus(&self, e: &Elem) -> Locus {
        assert!(e.is(b"Locus"));
        Locus::new(e.pos(), e.int("idnr"))
    }

    fn pattern(&self, e: &Elem) -> Pattern {
        let c = &e.children;
        match e.name.as_slice() {
            b"Predicate-Pattern" => {
                Pattern::predicate_pattern(e.pos(), self.loci(&c[0]), e.int("nr"), self.loci(&c[1]))
            }
            b"Operation-Functor-Pattern" => Pattern::infix_functor_pattern(
                e.pos(),
                self.loci(&c[0]),
                e.int("nr"),
                self.loci(&c[1]),
            ),
            b"Bracket-Functor-Pattern" => Pattern::circumfix_functor_pattern(
                e.pos(),
                e.int("nr"),
                c[0].int("nr"),
                self.loci(&c[1]),
            ),
            b"Mode-Pattern" => Pattern::mode_pattern(e.pos(), e.int("nr"), self.loci(&c[0])),
            b"Attribute-Pattern" => Pattern::attribute_pattern(
                e.pos(),
                self.locus(&c[0]),
                e.int("nr"),
                self.loci(&c[1]),
            ),
            _ => panic!("pattern {}", e.name()),
        }
    }

    fn def_expression(&self, e: &Elem) -> DefExpression {
        if Self::is_term(e) {
            DefExpression::new(ExpKind::ExTerm, DefExpr::Term(self.term(e)))
        } else {
            DefExpression::new(ExpKind::ExFormula, DefExpr::Formula(self.formula(e)))
        }
    }

    fn definiens(&self, e: &Elem) -> Definiens {
        assert!(e.is(b"Definiens"));
        let mut c: &[Elem] = &e.children;
        let lab = match c.first() {
            Some(l) if l.is(b"Label") => {
                c = &c[1..];
                Some(self.label(l))
            }
            _ => None,
        };
        let shape = ExpKind::ALL[index_of(&EXP_NAME, e.attr("shape").unwrap()).unwrap()];
        if e.attr("kind").unwrap() == b"Simple-Definiens" {
            let mut d = self.def_expression(&c[0]);
            d.expr_kind = shape;
            Definiens::simple_definiens(e.pos(), lab, d)
        } else {
            let mut parts = Vec::new();
            let mut otherwise = None;
            for p in c {
                if p.is(b"Partial-Definiens") {
                    parts.push(PartDef::new(
                        self.def_expression(&p.children[0]),
                        self.formula(&p.children[1]),
                    ));
                } else {
                    otherwise = Some(self.def_expression(p));
                }
            }
            Definiens::conditional_definiens(e.pos(), lab, parts, otherwise)
        }
    }

    fn type_specification(&self, e: &Elem) -> Type {
        assert!(e.is(b"Type-Specification"));
        self.ty(&e.children[0])
    }

    fn type_list(&self, e: &Elem) -> Vec<Type> {
        assert!(e.is(b"Type-List"));
        e.children.iter().map(|t| self.ty(t)).collect()
    }

    fn conditions(&self, e: &Elem) -> Vec<Proposition> {
        assert!(e.is(b"Conditions"));
        e.children.iter().map(|p| self.proposition(p)).collect()
    }

    fn block(&mut self, e: &Elem) -> BlockId {
        assert!(e.is(b"Block"));
        let kind = BlockKind::ALL[index_of(&BLOCK_NAME, e.attr("kind").unwrap()).unwrap()];
        let id = self.tp.new_block(kind, DUMMY, e.pos());
        self.tp.block_mut(id).block_end_pos = e.end_pos();
        for i in &e.children {
            let item = self.item(i);
            self.tp.insert_item(id, item);
        }
        id
    }

    fn item(&mut self, e: &Elem) -> ItemId {
        assert!(e.is(b"Item"));
        let kind = ItemKind::ALL[index_of(&ITEM_NAME, e.attr("kind").unwrap()).unwrap()];
        let c = &e.children;
        let mut block = None;
        use ItemKind::*;
        let content = match kind {
            ItDefinition | ItSchemeBlock | ItCaseBlock => {
                if let Some(b) = c.first() {
                    block = Some(self.block(b));
                }
                None
            }
            ItSchemeHead => {
                let params = c[1]
                    .children
                    .iter()
                    .map(|s| {
                        let vars = s.children[0]
                            .children
                            .iter()
                            .map(|v| self.variable(v))
                            .collect();
                        let types = self.type_list(&s.children[1]);
                        if s.is(b"Functor-Segment") {
                            SchemeSegment::functor_segment(
                                s.pos(),
                                vars,
                                types,
                                self.type_specification(&s.children[2]),
                            )
                        } else {
                            SchemeSegment::new(
                                s.pos(),
                                SchemeSegmentKind::PredicateSegment,
                                vars,
                                types,
                            )
                        }
                    })
                    .collect();
                let prems = c
                    .get(3)
                    .map(|p| p.children.iter().map(|p| self.proposition(p)).collect())
                    .unwrap_or_default();
                Some(ItemContent::Scheme(Box::new(Scheme::new(
                    c[0].int("idnr"),
                    DUMMY,
                    params,
                    prems,
                    self.formula(&c[2]),
                ))))
            }
            ItTheorem => {
                let prop = self.proposition(&c[0]);
                let j = self.justification(&c[1], &mut block);
                Some(ItemContent::RegularStatement(Box::new(
                    RegularStatement::Compact(CompactStatement::new(prop, j)),
                )))
            }
            ItReservation => {
                let vars = c[0].children.iter().map(|v| self.variable(v)).collect();
                Some(ItemContent::ReservationSegment(Box::new(
                    ReservationSegment::new(vars, self.ty(&c[1])),
                )))
            }
            ItConclusion | ItRegularStatement => {
                let r = match e.attr("shape").unwrap() {
                    b"Diffuse-Statement" => {
                        let lab = if c.len() == 2 {
                            Some(self.label(&c[0]))
                        } else {
                            None
                        };
                        block = Some(self.block(c.last().unwrap()));
                        RegularStatement::diffuse_statement(
                            lab,
                            RegularStatementKind::StDiffuseStatement,
                        )
                    }
                    b"Compact-Statement" => {
                        let prop = self.proposition(&c[0]);
                        RegularStatement::Compact(CompactStatement::new(
                            prop,
                            self.justification(&c[1], &mut block),
                        ))
                    }
                    _ => {
                        let prop = self.proposition(&c[0]);
                        let j = self.justification(&c[1], &mut block);
                        let steps = c[2..]
                            .iter()
                            .map(|s| {
                                let j = self.justification(&s.children[1], &mut None);
                                IterativeStep::new(s.pos(), self.term(&s.children[0]), j)
                            })
                            .collect();
                        RegularStatement::IterativeEquality(IterativeEquality::new(prop, j, steps))
                    }
                };
                Some(ItemContent::RegularStatement(Box::new(r)))
            }
            ItChoice => {
                let n = c.len();
                let segs = c[..n - 2].iter().map(|s| self.segment(s)).collect();
                let conds = self.conditions(&c[n - 2]);
                let j = self.justification(&c[n - 1], &mut None);
                Some(ItemContent::ChoiceStatement(Box::new(
                    ChoiceStatement::new(segs, conds, j),
                )))
            }
            ItReconsider => {
                let n = c.len();
                let changes = c[..n - 2]
                    .iter()
                    .map(|t| {
                        if t.is(b"Equality") {
                            TypeChange::new(
                                TypeChangeSort::Equating,
                                self.variable(&t.children[0]),
                                Some(self.term(&t.children[1])),
                            )
                        } else {
                            TypeChange::new(
                                TypeChangeSort::VariableIdentifier,
                                self.variable(t),
                                None,
                            )
                        }
                    })
                    .collect();
                let ty = self.ty(&c[n - 2]);
                let j = self.justification(&c[n - 1], &mut None);
                Some(ItemContent::TypeChangingStatement(Box::new(
                    TypeChangingStatement::new(changes, ty, j),
                )))
            }
            ItPrivFuncDefinition => Some(ItemContent::PrivateFunctorDefinition(Box::new(
                PrivateFunctorDefinition::new(
                    self.variable(&c[0]),
                    self.type_list(&c[1]),
                    self.term(&c[2]),
                ),
            ))),
            ItPrivPredDefinition => Some(ItemContent::PrivatePredicateDefinition(Box::new(
                PrivatePredicateDefinition::new(
                    self.variable(&c[0]),
                    self.type_list(&c[1]),
                    self.formula(&c[2]),
                ),
            ))),
            ItConstantDefinition => Some(ItemContent::ConstantDefinition(Box::new(
                ConstantDefinition::new(self.variable(&c[0]), self.term(&c[1])),
            ))),
            ItGeneralization | ItLociDeclaration => {
                Some(ItemContent::QualifiedSegment(Box::new(self.segment(&c[0]))))
            }
            ItCaseHead | ItSupposeHead | ItAssumption => {
                let a = &c[0];
                let asm = if a.is(b"Single-Assumption") {
                    Assumption::single_assumption(a.pos(), self.proposition(&a.children[0]))
                } else {
                    assert!(a.is(b"Collective-Assumption"));
                    Assumption::collective_assumption(a.pos(), self.conditions(&a.children[0]))
                };
                Some(ItemContent::Assumption(Box::new(asm)))
            }
            ItExistentialAssumption => {
                let n = c.len();
                let segs = c[..n - 1].iter().map(|s| self.segment(s)).collect();
                Some(ItemContent::Assumption(Box::new(
                    Assumption::existential_assumption(DUMMY, segs, self.conditions(&c[n - 1])),
                )))
            }
            ItExemplification => {
                let (v, t) = match c.as_slice() {
                    [] => (None, None),
                    [v, t] => (Some(self.variable(v)), Some(self.term(t))),
                    [x] if x.is(b"Variable") => (Some(self.variable(x)), None),
                    [x] => (None, Some(self.term(x))),
                    _ => panic!(),
                };
                Some(ItemContent::Example(Box::new(Example::new(v, t))))
            }
            ItPerCases => Some(ItemContent::Justification(Box::new(
                self.justification(&c[0], &mut None),
            ))),
            ItCorrCond => {
                let k = CorrectnessKind::ALL
                    .into_iter()
                    .find(|k| k.name() == e.attr("condition").unwrap())
                    .unwrap();
                let j = self.justification(&c[0], &mut block);
                Some(ItemContent::CorrectnessCondition(Box::new(
                    CorrectnessCondition::new(DUMMY, k, j),
                )))
            }
            ItCorrectness => {
                let mut set = CorrectnessConditionsSet::new();
                for s in &c[0].children {
                    set.include(
                        CorrectnessKind::ALL
                            .into_iter()
                            .find(|k| k.name() == s.attr("condition").unwrap())
                            .unwrap(),
                    );
                }
                let j = self.justification(&c[1], &mut block);
                Some(ItemContent::CorrectnessConditions(Box::new(
                    CorrectnessConditions::new(DUMMY, set, j),
                )))
            }
            ItProperty => {
                let k = PropertyKind::ALL
                    .into_iter()
                    .find(|k| k.name() == e.attr("property").unwrap())
                    .unwrap();
                let j = self.justification(&c[0], &mut block);
                Some(ItemContent::Property(Box::new(Property::new(DUMMY, k, j))))
            }
            ItDefMode | ItDefAttr | ItDefPred | ItDefFunc => {
                let redef = c[0].is(b"Redefine");
                let c = &c[redef as usize..];
                let pattern = self.pattern(&c[0]);
                let c = &c[1..];
                Some(match kind {
                    ItDefMode => {
                        let m = &c[0];
                        let md = if m.is(b"Expandable-Mode") {
                            let mut md = ModeDefinition::expandable_mode_definition(
                                DUMMY,
                                pattern,
                                self.ty(&m.children[0]),
                            );
                            md.redefinition = redef;
                            md
                        } else {
                            let mut mc: &[Elem] = &m.children;
                            let spec = match mc.first() {
                                Some(s) if s.is(b"Type-Specification") => {
                                    mc = &mc[1..];
                                    Some(self.type_specification(s))
                                }
                                _ => None,
                            };
                            let def = mc.first().map(|d| self.definiens(d));
                            ModeDefinition::standard_mode_definition(
                                DUMMY, redef, pattern, spec, def,
                            )
                        };
                        ItemContent::ModeDefinition(Box::new(md))
                    }
                    ItDefAttr => {
                        ItemContent::AttributeDefinition(Box::new(AttributeDefinition::new(
                            DUMMY,
                            redef,
                            pattern,
                            c.first().map(|d| self.definiens(d)),
                        )))
                    }
                    ItDefPred => {
                        ItemContent::PredicateDefinition(Box::new(PredicateDefinition::new(
                            DUMMY,
                            redef,
                            pattern,
                            c.first().map(|d| self.definiens(d)),
                        )))
                    }
                    _ => {
                        let mut c = c;
                        let spec = match c.first() {
                            Some(s) if s.is(b"Type-Specification") => {
                                c = &c[1..];
                                Some(self.type_specification(s))
                            }
                            _ => None,
                        };
                        let way = [
                            HowToDefine::DfEmpty,
                            HowToDefine::DfMeans,
                            HowToDefine::DfEquals,
                        ][index_of(&DEFINING_WAY_NAME, e.attr("shape").unwrap()).unwrap()];
                        ItemContent::FunctorDefinition(Box::new(FunctorDefinition::new(
                            DUMMY,
                            redef,
                            pattern,
                            spec,
                            way,
                            c.first().map(|d| self.definiens(d)),
                        )))
                    }
                })
            }
            ItDefStruct => {
                let anc = c[0].children.iter().map(|t| self.ty(t)).collect();
                let p = &c[1];
                let fields = p.children[1..]
                    .iter()
                    .map(|fs| {
                        let n = fs.children.len();
                        let syms = fs.children[..n - 1]
                            .iter()
                            .map(|s| FieldSymbol::new(s.pos(), s.int("nr")))
                            .collect();
                        FieldSegment::new(fs.pos(), syms, self.ty(&fs.children[n - 1]))
                    })
                    .collect();
                Some(ItemContent::StructureDefinition(Box::new(
                    StructureDefinition::new(
                        p.pos(),
                        anc,
                        p.int("nr"),
                        self.loci(&p.children[0]),
                        fields,
                    ),
                )))
            }
            ItPredSynonym | ItPredAntonym | ItFuncNotation | ItModeNotation | ItAttrSynonym
            | ItAttrAntonym => Some(ItemContent::NotationDeclaration(Box::new(
                NotationDeclaration::new(DUMMY, kind, self.pattern(&c[1]), self.pattern(&c[0])),
            ))),
            ItCluster => {
                let r = &c[0];
                let rc = &r.children;
                let cl = match r.name.as_slice() {
                    b"Existential-Registration" => {
                        Cluster::e_cluster(r.pos(), self.adjectives(&rc[0]), Some(self.ty(&rc[1])))
                    }
                    b"Conditional-Registration" => Cluster::c_cluster(
                        r.pos(),
                        self.adjectives(&rc[0]),
                        self.adjectives(&rc[1]),
                        Some(self.ty(&rc[2])),
                    ),
                    _ => Cluster::f_cluster(
                        r.pos(),
                        self.term(&rc[0]),
                        self.adjectives(&rc[1]),
                        rc.get(2).map(|t| self.ty(t)),
                    ),
                };
                Some(ItemContent::Cluster(Box::new(cl)))
            }
            ItIdentify => {
                let eqs = c[2..]
                    .iter()
                    .map(|q| {
                        LociEquality::new(
                            q.pos(),
                            self.locus(&q.children[0]),
                            self.locus(&q.children[1]),
                        )
                    })
                    .collect();
                Some(ItemContent::IdentifyRegistration(Box::new(
                    IdentifyRegistration::new(DUMMY, self.pattern(&c[1]), self.pattern(&c[0]), eqs),
                )))
            }
            ItReduction => Some(ItemContent::ReduceRegistration(Box::new(
                ReduceRegistration::new(DUMMY, self.term(&c[0]), self.term(&c[1])),
            ))),
            ItPropertyRegistration => {
                let k = PropertyKind::ALL
                    .into_iter()
                    .find(|k| k.name() == e.attr("property").unwrap())
                    .unwrap();
                let r = if k == PropertyKind::SySethood {
                    let mut r =
                        PropertyRegistration::sethood_registration(DUMMY, k, self.ty(&c[0]));
                    r.justification = Some(self.justification(&c[1], &mut block));
                    r
                } else {
                    PropertyRegistration::new(DUMMY, k)
                };
                Some(ItemContent::PropertyRegistration(Box::new(r)))
            }
            ItPragma => Some(ItemContent::Pragma(Pragma::new(&unquote(
                e.attr("spelling").unwrap(),
            )))),
            ItAxiom | ItSection | ItIncorrItem | ItCanceled => None,
        };
        let id = self.tp.new_item(kind, DUMMY, e.pos());
        let item = self.tp.item_mut(id);
        item.item_end_pos = e.end_pos();
        item.content = content;
        item.block = block;
        id
    }
}

fn main() -> ExitCode {
    let mut failed = false;
    for path in std::env::args().skip(1) {
        let base = path.strip_suffix(".wsx").expect("a .wsx file");
        let data = std::fs::read(&path).unwrap();
        let root = parse_xml(&data);
        assert!(root.is(b"Text-Proper"));
        let mut b = Builder {
            tp: WsTextProper::new(
                root.attr("articleid").unwrap(),
                root.attr("articleext").unwrap(),
                root.pos(),
            ),
        };
        for i in &root.children {
            let item = b.item(i);
            b.tp.insert_item(WsTextProper::MAIN, item);
        }
        let names = ScannerNames::load(base).unwrap();
        let mut out = Vec::new();
        write_wsx(&b.tp, &names, &mut out).unwrap();
        if out == data {
            println!("OK {path}");
        } else {
            failed = true;
            let line = out
                .split(|&c| c == b'\n')
                .zip(data.split(|&c| c == b'\n'))
                .position(|(a, b)| a != b);
            println!("DIFF {path} line {}", line.map_or(0, |l| l + 1));
        }
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

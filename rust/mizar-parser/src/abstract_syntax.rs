// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the expression tree of base/abstract_syntax.pas: types, terms,
//! formulas, adjectives, variables and qualified segments.
//!
//! The Pascal object hierarchies (TermExpressionObj and its descendants,
//! ...) become enums with one variant per Pascal object; the sort field
//! (nTermSort, ...) of the Pascal objects is given by the variant, see the
//! `sort` methods. The constructors (`Term::simple_term`, ...) mirror the
//! Pascal Init constructors, argument for argument. Pascal lists (PList)
//! become vectors, owned pointers boxes. Field names are the Pascal ones
//! without the "n" prefix, in snake case; the Pascal nXxxPos fields are
//! `pos`.
//!
//! The MS objects of base/first_identification.pas (MSVariableObj,
//! MSSimpleTermObj, ...), which the MSM stage puts in place of the objects
//! of the parser, are the same variants with their additional fields set:
//! the `ms` fields are None until the MSM stage replaces the object.
//! WithinExprObj, the expression visitor, is in `within_expr`.

use crate::mobjects::Int2PairOfIntFunc;
use mizar_scanner::Position;

/// VariableKind (first_identification.pas); the ordinal is written into
/// the substitutions of the reserved types (`ord`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VariableKind {
    #[default]
    FreeVar,
    ReservedVar,
    Bound,
    Constant,
    DefConstant,
    SchematicFunc,
    PrivateFunc,
    SchematicPred,
    PrivatePred,
}

/// VariableKindName
pub const VARIABLE_KIND_NAME: [&[u8]; 9] = [
    b"Free",
    b"Reserved",
    b"Bound",
    b"Constant",
    b"DefConstant",
    b"SchemataFunc",
    b"PrivateFunc",
    b"SchemataPred",
    b"PrivatePred",
];

impl VariableKind {
    /// VariableKindName[self]
    pub fn name(self) -> &'static [u8] {
        VARIABLE_KIND_NAME[self as usize]
    }
}

/// The fields that MSVariableObj, MSLocusObj and MSSimpleTermObj add to
/// their ancestors.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MsVar {
    /// nOrigin
    pub origin: VariableKind,
    /// nVarKind
    pub var_kind: VariableKind,
    /// nSerialNr
    pub serial_nr: i32,
    /// nVarNr
    pub var_nr: i32,
}

/// The fields that MSPrivateFunctorTermObj and
/// MSPrivatePredicativeFormulaObj add (nFuncKind/nPredKind, nSerialNr,
/// nFuncNr/nPredNr).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MsLocalDef {
    /// nFuncKind, nPredKind: a LocalDefinitionsKind (SchematicFunc..PrivatePred)
    pub kind: VariableKind,
    /// nSerialNr
    pub serial_nr: i32,
    /// nFuncNr, nPredNr
    pub nr: i32,
}

/// MSReservedDscrTypeObj (nTypeSort = wsReservedDscrType): the type of a
/// reserved variable, by the number of its reservation, with the
/// substitution for the reserved variables it depends on. It is never
/// part of a type expression, so it is not a variant of `Type`.
#[derive(Clone, Debug, PartialEq)]
pub struct ReservedDscrType {
    /// nTypePos
    pub pos: Position,
    /// nIdent
    pub ident: i32,
    /// nResTypeNr
    pub res_type_nr: i32,
    /// nResSubst: reserved variable -> (ord VariableKind, number)
    pub res_subst: Int2PairOfIntFunc,
}

impl ReservedDscrType {
    /// MSReservedDscrTypeObj.Init
    pub fn new(pos: Position, ident: i32, res_typ: i32) -> ReservedDscrType {
        ReservedDscrType {
            pos,
            ident,
            res_type_nr: res_typ,
            res_subst: Int2PairOfIntFunc::default(),
        }
    }
}

/// TypeSort
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TypeSort {
    WsErrorType,
    WsStandardType,
    WsStructureType,
    WsClusteredType,
    WsReservedDscrType,
}

/// TermSort
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TermSort {
    WsErrorTerm,
    WsPlaceholderTerm,
    WsNumeralTerm,
    WsSimpleTerm,
    WsPrivateFunctorTerm,
    WsInfixTerm,
    WsCircumfixTerm,
    WsAggregateTerm,
    WsForgetfulFunctorTerm,
    WsInternalForgetfulFunctorTerm,
    WsSelectorTerm,
    WsInternalSelectorTerm,
    WsQualificationTerm,
    WsGlobalChoiceTerm,
    WsSimpleFraenkelTerm,
    WsFraenkelTerm,
    WsItTerm,
    WsExactlyTerm,
}

impl TermSort {
    /// All sorts in their Pascal (ordinal) order.
    pub const ALL: [TermSort; 18] = [
        TermSort::WsErrorTerm,
        TermSort::WsPlaceholderTerm,
        TermSort::WsNumeralTerm,
        TermSort::WsSimpleTerm,
        TermSort::WsPrivateFunctorTerm,
        TermSort::WsInfixTerm,
        TermSort::WsCircumfixTerm,
        TermSort::WsAggregateTerm,
        TermSort::WsForgetfulFunctorTerm,
        TermSort::WsInternalForgetfulFunctorTerm,
        TermSort::WsSelectorTerm,
        TermSort::WsInternalSelectorTerm,
        TermSort::WsQualificationTerm,
        TermSort::WsGlobalChoiceTerm,
        TermSort::WsSimpleFraenkelTerm,
        TermSort::WsFraenkelTerm,
        TermSort::WsItTerm,
        TermSort::WsExactlyTerm,
    ];
}

/// FormulaSort
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FormulaSort {
    WsErrorFormula,
    WsThesis,
    WsContradiction,
    WsRightSideOfPredicativeFormula,
    WsPredicativeFormula,
    WsMultiPredicativeFormula,
    WsPrivatePredicateFormula,
    WsAttributiveFormula,
    WsQualifyingFormula,
    WsUniversalFormula,
    WsExistentialFormula,
    WsNegatedFormula,
    WsConjunctiveFormula,
    WsDisjunctiveFormula,
    WsConditionalFormula,
    WsBiconditionalFormula,
    WsFlexaryConjunctiveFormula,
    WsFlexaryDisjunctiveFormula,
}

impl FormulaSort {
    /// All sorts in their Pascal (ordinal) order.
    pub const ALL: [FormulaSort; 18] = [
        FormulaSort::WsErrorFormula,
        FormulaSort::WsThesis,
        FormulaSort::WsContradiction,
        FormulaSort::WsRightSideOfPredicativeFormula,
        FormulaSort::WsPredicativeFormula,
        FormulaSort::WsMultiPredicativeFormula,
        FormulaSort::WsPrivatePredicateFormula,
        FormulaSort::WsAttributiveFormula,
        FormulaSort::WsQualifyingFormula,
        FormulaSort::WsUniversalFormula,
        FormulaSort::WsExistentialFormula,
        FormulaSort::WsNegatedFormula,
        FormulaSort::WsConjunctiveFormula,
        FormulaSort::WsDisjunctiveFormula,
        FormulaSort::WsConditionalFormula,
        FormulaSort::WsBiconditionalFormula,
        FormulaSort::WsFlexaryConjunctiveFormula,
        FormulaSort::WsFlexaryDisjunctiveFormula,
    ];
}

/// AdjectiveSort
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdjectiveSort {
    WsNegatedAdjective,
    WsAdjective,
}

/// SegmentKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SegmentKind {
    IkImplQualifiedSegm,
    IkExplQualifiedSegm,
}

/// AdjectiveExpressionObj and its descendants.
#[derive(Clone, Debug, PartialEq)]
pub enum Adjective {
    /// NegatedAdjectiveObj (wsNegatedAdjective)
    Negated { pos: Position, arg: Box<Adjective> },
    /// AdjectiveObj (wsAdjective). `negated` (nNegated) is not set by the
    /// Pascal constructor (zero-filled, i.e. false) and is not written.
    Positive {
        pos: Position,
        adjective_symbol: i32,
        negated: bool,
        args: Vec<Term>,
    },
}

impl Adjective {
    /// NegatedAdjectiveObj.Init
    pub fn negated_adjective(pos: Position, arg: Adjective) -> Adjective {
        Adjective::Negated {
            pos,
            arg: Box::new(arg),
        }
    }

    /// AdjectiveObj.Init
    pub fn new(pos: Position, adjective_nr: i32, args: Vec<Term>) -> Adjective {
        Adjective::Positive {
            pos,
            adjective_symbol: adjective_nr,
            negated: false,
            args,
        }
    }

    /// nAdjectiveSort
    pub fn sort(&self) -> AdjectiveSort {
        match self {
            Adjective::Negated { .. } => AdjectiveSort::WsNegatedAdjective,
            Adjective::Positive { .. } => AdjectiveSort::WsAdjective,
        }
    }

    /// nAdjectivePos
    pub fn pos(&self) -> Position {
        match self {
            Adjective::Negated { pos, .. } | Adjective::Positive { pos, .. } => *pos,
        }
    }
}

/// VariableObj
#[derive(Clone, Debug, PartialEq)]
pub struct Variable {
    /// nIdent: identifier number
    pub ident: i32,
    /// nVarPos
    pub pos: Position,
    /// MSVariableObj
    pub ms: Option<MsVar>,
}

impl Variable {
    /// VariableObj.Init
    pub fn new(pos: Position, ident_nr: i32) -> Variable {
        Variable {
            ident: ident_nr,
            pos,
            ms: None,
        }
    }

    /// MSVariableObj.Init
    pub fn ms_variable(
        pos: Position,
        ident_nr: i32,
        origin: VariableKind,
        var_kind: VariableKind,
        nr: i32,
        var_nr: i32,
    ) -> Variable {
        Variable {
            ident: ident_nr,
            pos,
            ms: Some(MsVar {
                origin,
                var_kind,
                serial_nr: nr,
                var_nr,
            }),
        }
    }

    /// MSVariablePtr(self)^: the MS fields; the Pascal cast of a variable
    /// that is not an MSVariableObj reads memory past the object, here it
    /// panics.
    pub fn ms(&self) -> &MsVar {
        self.ms.as_ref().expect("MSVariablePtr of a VariableObj")
    }

    pub fn ms_mut(&mut self) -> &mut MsVar {
        self.ms.as_mut().expect("MSVariablePtr of a VariableObj")
    }
}

/// QualifiedSegmentObj and its descendants.
#[derive(Clone, Debug, PartialEq)]
pub enum QualifiedSegment {
    /// ImplicitlyQualifiedSegmentObj (ikImplQualifiedSegm); `res_type`
    /// is the nResType of an MSImplicitlyQualifiedSegmentObj
    Implicit {
        pos: Position,
        identifier: Variable,
        res_type: Option<Box<ReservedDscrType>>,
    },
    /// ExplicitlyQualifiedSegmentObj (ikExplQualifiedSegm)
    Explicit {
        pos: Position,
        identifiers: Vec<Variable>,
        ty: Type,
    },
}

impl QualifiedSegment {
    /// ImplicitlyQualifiedSegmentObj.Init
    pub fn implicitly_qualified(pos: Position, identifier: Variable) -> QualifiedSegment {
        QualifiedSegment::Implicit {
            pos,
            identifier,
            res_type: None,
        }
    }

    /// MSImplicitlyQualifiedSegmentObj.Init
    pub fn ms_implicitly_qualified(
        pos: Position,
        identifier: Variable,
        res_typ: ReservedDscrType,
    ) -> QualifiedSegment {
        QualifiedSegment::Implicit {
            pos,
            identifier,
            res_type: Some(Box::new(res_typ)),
        }
    }

    /// ExplicitlyQualifiedSegmentObj.Init
    pub fn explicitly_qualified(
        pos: Position,
        identifiers: Vec<Variable>,
        ty: Type,
    ) -> QualifiedSegment {
        QualifiedSegment::Explicit {
            pos,
            identifiers,
            ty,
        }
    }

    /// nSegmentSort
    pub fn sort(&self) -> SegmentKind {
        match self {
            QualifiedSegment::Implicit { .. } => SegmentKind::IkImplQualifiedSegm,
            QualifiedSegment::Explicit { .. } => SegmentKind::IkExplQualifiedSegm,
        }
    }

    /// nSegmPos
    pub fn pos(&self) -> Position {
        match self {
            QualifiedSegment::Implicit { pos, .. } | QualifiedSegment::Explicit { pos, .. } => *pos,
        }
    }
}

/// TermExpressionObj and its descendants.
#[derive(Clone, Debug, PartialEq)]
pub enum Term {
    /// IncorrectTermObj (wsErrorTerm)
    Incorrect { pos: Position },
    /// PlaceholderTermObj (wsPlaceholderTerm): $1, ...
    Placeholder { pos: Position, locus_nr: i32 },
    /// NumeralTermObj (wsNumeralTerm)
    Numeral { pos: Position, value: i32 },
    /// SimpleTermObj (wsSimpleTerm); MSSimpleTermObj with `ms`
    Simple {
        pos: Position,
        ident: i32,
        ms: Option<MsVar>,
    },
    /// PrivateFunctorTermObj (wsPrivateFunctorTerm);
    /// MSPrivateFunctorTermObj with `ms`
    PrivateFunctor {
        pos: Position,
        functor_ident: i32,
        args: Vec<Term>,
        ms: Option<MsLocalDef>,
    },
    /// InfixTermObj (wsInfixTerm)
    Infix {
        pos: Position,
        functor_symbol: i32,
        left_args: Vec<Term>,
        right_args: Vec<Term>,
    },
    /// CircumfixTermObj (wsCircumfixTerm)
    Circumfix {
        pos: Position,
        left_bracket_symbol: i32,
        right_bracket_symbol: i32,
        args: Vec<Term>,
    },
    /// AggregateTermObj (wsAggregateTerm)
    Aggregate {
        pos: Position,
        struct_symbol: i32,
        args: Vec<Term>,
    },
    /// ForgetfulFunctorTermObj (wsForgetfulFunctorTerm)
    ForgetfulFunctor {
        pos: Position,
        struct_symbol: i32,
        arg: Box<Term>,
    },
    /// InternalForgetfulFunctorTermObj (wsInternalForgetfulFunctorTerm)
    InternalForgetfulFunctor { pos: Position, struct_symbol: i32 },
    /// SelectorTermObj (wsSelectorTerm)
    Selector {
        pos: Position,
        selector_symbol: i32,
        arg: Box<Term>,
    },
    /// InternalSelectorTermObj (wsInternalSelectorTerm);
    /// MSInternalSelectorTermObj with `ms_var_nr` (its nVarNr)
    InternalSelector {
        pos: Position,
        selector_symbol: i32,
        ms_var_nr: Option<i32>,
    },
    /// QualifiedTermObj (wsQualificationTerm)
    Qualified {
        pos: Position,
        subject: Box<Term>,
        qualification: Box<Type>,
    },
    /// ChoiceTermObj (wsGlobalChoiceTerm)
    Choice {
        pos: Position,
        choice_type: Box<Type>,
    },
    /// SimpleFraenkelTermObj (wsSimpleFraenkelTerm)
    SimpleFraenkel {
        pos: Position,
        postqualification: Vec<QualifiedSegment>,
        sample: Box<Term>,
    },
    /// FraenkelTermObj (wsFraenkelTerm)
    Fraenkel {
        pos: Position,
        postqualification: Vec<QualifiedSegment>,
        sample: Box<Term>,
        formula: Box<Formula>,
    },
    /// ItTermObj (wsItTerm)
    It { pos: Position },
    /// ExactlyTermObj (wsExactlyTerm)
    Exactly { pos: Position, subject: Box<Term> },
}

impl Term {
    /// SimpleTermObj.Init
    pub fn simple_term(pos: Position, ident_nr: i32) -> Term {
        Term::Simple {
            pos,
            ident: ident_nr,
            ms: None,
        }
    }

    /// PlaceholderTermObj.Init
    pub fn placeholder_term(pos: Position, locus_nr: i32) -> Term {
        Term::Placeholder { pos, locus_nr }
    }

    /// NumeralTermObj.Init
    pub fn numeral_term(pos: Position, value: i32) -> Term {
        Term::Numeral { pos, value }
    }

    /// InfixTermObj.Init
    pub fn infix_term(
        pos: Position,
        functor_nr: i32,
        left_args: Vec<Term>,
        right_args: Vec<Term>,
    ) -> Term {
        Term::Infix {
            pos,
            functor_symbol: functor_nr,
            left_args,
            right_args,
        }
    }

    /// CircumfixTermObj.Init
    pub fn circumfix_term(
        pos: Position,
        left_bracket_nr: i32,
        right_bracket_nr: i32,
        args: Vec<Term>,
    ) -> Term {
        Term::Circumfix {
            pos,
            left_bracket_symbol: left_bracket_nr,
            right_bracket_symbol: right_bracket_nr,
            args,
        }
    }

    /// PrivateFunctorTermObj.Init
    pub fn private_functor_term(pos: Position, functor_id_nr: i32, args: Vec<Term>) -> Term {
        Term::PrivateFunctor {
            pos,
            functor_ident: functor_id_nr,
            args,
            ms: None,
        }
    }

    /// SelectorTermObj.Init
    pub fn selector_term(pos: Position, selector_nr: i32, arg: Term) -> Term {
        Term::Selector {
            pos,
            selector_symbol: selector_nr,
            arg: Box::new(arg),
        }
    }

    /// InternalSelectorTermObj.Init
    pub fn internal_selector_term(pos: Position, selector_nr: i32) -> Term {
        Term::InternalSelector {
            pos,
            selector_symbol: selector_nr,
            ms_var_nr: None,
        }
    }

    /// AggregateTermObj.Init
    pub fn aggregate_term(pos: Position, struct_symbol: i32, args: Vec<Term>) -> Term {
        Term::Aggregate {
            pos,
            struct_symbol,
            args,
        }
    }

    /// ForgetfulFunctorTermObj.Init
    pub fn forgetful_functor_term(pos: Position, struct_symbol: i32, arg: Term) -> Term {
        Term::ForgetfulFunctor {
            pos,
            struct_symbol,
            arg: Box::new(arg),
        }
    }

    /// InternalForgetfulFunctorTermObj.Init
    pub fn internal_forgetful_functor_term(pos: Position, struct_symbol: i32) -> Term {
        Term::InternalForgetfulFunctor { pos, struct_symbol }
    }

    /// SimpleFraenkelTermObj.Init
    pub fn simple_fraenkel_term(
        pos: Position,
        postqual: Vec<QualifiedSegment>,
        sample: Term,
    ) -> Term {
        Term::SimpleFraenkel {
            pos,
            postqualification: postqual,
            sample: Box::new(sample),
        }
    }

    /// FraenkelTermObj.Init
    pub fn fraenkel_term(
        pos: Position,
        postqual: Vec<QualifiedSegment>,
        sample: Term,
        formula: Formula,
    ) -> Term {
        Term::Fraenkel {
            pos,
            postqualification: postqual,
            sample: Box::new(sample),
            formula: Box::new(formula),
        }
    }

    /// ExactlyTermObj.Init
    pub fn exactly_term(pos: Position, subject: Term) -> Term {
        Term::Exactly {
            pos,
            subject: Box::new(subject),
        }
    }

    /// QualifiedTermObj.Init
    pub fn qualified_term(pos: Position, subject: Term, ty: Type) -> Term {
        Term::Qualified {
            pos,
            subject: Box::new(subject),
            qualification: Box::new(ty),
        }
    }

    /// ChoiceTermObj.Init
    pub fn choice_term(pos: Position, ty: Type) -> Term {
        Term::Choice {
            pos,
            choice_type: Box::new(ty),
        }
    }

    /// ItTermObj.Init
    pub fn it_term(pos: Position) -> Term {
        Term::It { pos }
    }

    /// IncorrectTermObj.Init
    pub fn incorrect_term(pos: Position) -> Term {
        Term::Incorrect { pos }
    }

    /// nTermSort
    pub fn sort(&self) -> TermSort {
        match self {
            Term::Incorrect { .. } => TermSort::WsErrorTerm,
            Term::Placeholder { .. } => TermSort::WsPlaceholderTerm,
            Term::Numeral { .. } => TermSort::WsNumeralTerm,
            Term::Simple { .. } => TermSort::WsSimpleTerm,
            Term::PrivateFunctor { .. } => TermSort::WsPrivateFunctorTerm,
            Term::Infix { .. } => TermSort::WsInfixTerm,
            Term::Circumfix { .. } => TermSort::WsCircumfixTerm,
            Term::Aggregate { .. } => TermSort::WsAggregateTerm,
            Term::ForgetfulFunctor { .. } => TermSort::WsForgetfulFunctorTerm,
            Term::InternalForgetfulFunctor { .. } => TermSort::WsInternalForgetfulFunctorTerm,
            Term::Selector { .. } => TermSort::WsSelectorTerm,
            Term::InternalSelector { .. } => TermSort::WsInternalSelectorTerm,
            Term::Qualified { .. } => TermSort::WsQualificationTerm,
            Term::Choice { .. } => TermSort::WsGlobalChoiceTerm,
            Term::SimpleFraenkel { .. } => TermSort::WsSimpleFraenkelTerm,
            Term::Fraenkel { .. } => TermSort::WsFraenkelTerm,
            Term::It { .. } => TermSort::WsItTerm,
            Term::Exactly { .. } => TermSort::WsExactlyTerm,
        }
    }

    /// nTermPos
    pub fn pos(&self) -> Position {
        match self {
            Term::Incorrect { pos }
            | Term::Placeholder { pos, .. }
            | Term::Numeral { pos, .. }
            | Term::Simple { pos, .. }
            | Term::PrivateFunctor { pos, .. }
            | Term::Infix { pos, .. }
            | Term::Circumfix { pos, .. }
            | Term::Aggregate { pos, .. }
            | Term::ForgetfulFunctor { pos, .. }
            | Term::InternalForgetfulFunctor { pos, .. }
            | Term::Selector { pos, .. }
            | Term::InternalSelector { pos, .. }
            | Term::Qualified { pos, .. }
            | Term::Choice { pos, .. }
            | Term::SimpleFraenkel { pos, .. }
            | Term::Fraenkel { pos, .. }
            | Term::It { pos }
            | Term::Exactly { pos, .. } => *pos,
        }
    }
}

/// TypeExpressionObj and its descendants. The object for
/// wsReservedDscrType, MSReservedDscrTypeObj, is `ReservedDscrType`.
#[derive(Clone, Debug, PartialEq)]
pub enum Type {
    /// IncorrectTypeObj (wsErrorType)
    Incorrect { pos: Position },
    /// StandardTypeObj (wsStandardType)
    Standard {
        pos: Position,
        mode_symbol: i32,
        args: Vec<Term>,
    },
    /// StructTypeObj (wsStructureType)
    Struct {
        pos: Position,
        struct_symbol: i32,
        args: Vec<Term>,
    },
    /// ClusteredTypeObj (wsClusteredType)
    Clustered {
        pos: Position,
        adjective_cluster: Vec<Adjective>,
        ty: Box<Type>,
    },
}

impl Type {
    /// StandardTypeObj.Init
    pub fn standard_type(pos: Position, mode_symbol: i32, args: Vec<Term>) -> Type {
        Type::Standard {
            pos,
            mode_symbol,
            args,
        }
    }

    /// StructTypeObj.Init
    pub fn struct_type(pos: Position, struct_symbol: i32, args: Vec<Term>) -> Type {
        Type::Struct {
            pos,
            struct_symbol,
            args,
        }
    }

    /// ClusteredTypeObj.Init
    pub fn clustered_type(pos: Position, cluster: Vec<Adjective>, ty: Type) -> Type {
        Type::Clustered {
            pos,
            adjective_cluster: cluster,
            ty: Box::new(ty),
        }
    }

    /// IncorrectTypeObj.Init
    pub fn incorrect_type(pos: Position) -> Type {
        Type::Incorrect { pos }
    }

    /// nTypeSort
    pub fn sort(&self) -> TypeSort {
        match self {
            Type::Incorrect { .. } => TypeSort::WsErrorType,
            Type::Standard { .. } => TypeSort::WsStandardType,
            Type::Struct { .. } => TypeSort::WsStructureType,
            Type::Clustered { .. } => TypeSort::WsClusteredType,
        }
    }

    /// nTypePos
    pub fn pos(&self) -> Position {
        match self {
            Type::Incorrect { pos }
            | Type::Standard { pos, .. }
            | Type::Struct { pos, .. }
            | Type::Clustered { pos, .. } => *pos,
        }
    }
}

/// FormulaExpressionObj and its descendants. The binary formulas
/// (BinaryArgumentsFormula descendants) have `left_arg` and `right_arg`;
/// the quantified ones (QuantifiedFormulaObj descendants) `segment` and
/// `scope`.
#[derive(Clone, Debug, PartialEq)]
pub enum Formula {
    /// IncorrectFormula (wsErrorFormula)
    Incorrect { pos: Position },
    /// ThesisFormulaObj (wsThesis)
    Thesis { pos: Position },
    /// ContradictionFormulaObj (wsContradiction)
    Contradiction { pos: Position },
    /// RightSideOfPredicativeFormulaObj (wsRightSideOfPredicativeFormula)
    RightSideOfPredicative {
        pos: Position,
        pred_nr: i32,
        right_args: Vec<Term>,
    },
    /// PredicativeFormulaObj (wsPredicativeFormula)
    Predicative {
        pos: Position,
        pred_nr: i32,
        left_args: Vec<Term>,
        right_args: Vec<Term>,
    },
    /// MultiPredicativeFormulaObj (wsMultiPredicativeFormula)
    MultiPredicative { pos: Position, scraps: Vec<Formula> },
    /// PrivatePredicativeFormulaObj (wsPrivatePredicateFormula);
    /// MSPrivatePredicativeFormulaObj with `ms`
    PrivatePredicative {
        pos: Position,
        pred_id_nr: i32,
        args: Vec<Term>,
        ms: Option<MsLocalDef>,
    },
    /// AttributiveFormulaObj (wsAttributiveFormula)
    Attributive {
        pos: Position,
        subject: Box<Term>,
        adjectives: Vec<Adjective>,
    },
    /// QualifyingFormulaObj (wsQualifyingFormula)
    Qualifying {
        pos: Position,
        subject: Box<Term>,
        ty: Box<Type>,
    },
    /// UniversalFormulaObj (wsUniversalFormula)
    Universal {
        pos: Position,
        segment: Box<QualifiedSegment>,
        scope: Box<Formula>,
    },
    /// ExistentialFormulaObj (wsExistentialFormula)
    Existential {
        pos: Position,
        segment: Box<QualifiedSegment>,
        scope: Box<Formula>,
    },
    /// NegativeFormulaObj (wsNegatedFormula)
    Negative { pos: Position, arg: Box<Formula> },
    /// ConjunctiveFormulaObj (wsConjunctiveFormula)
    Conjunctive {
        pos: Position,
        left_arg: Box<Formula>,
        right_arg: Box<Formula>,
    },
    /// DisjunctiveFormulaObj (wsDisjunctiveFormula)
    Disjunctive {
        pos: Position,
        left_arg: Box<Formula>,
        right_arg: Box<Formula>,
    },
    /// ConditionalFormulaObj (wsConditionalFormula)
    Conditional {
        pos: Position,
        left_arg: Box<Formula>,
        right_arg: Box<Formula>,
    },
    /// BiconditionalFormulaObj (wsBiconditionalFormula)
    Biconditional {
        pos: Position,
        left_arg: Box<Formula>,
        right_arg: Box<Formula>,
    },
    /// FlexaryConjunctiveFormulaObj (wsFlexaryConjunctiveFormula)
    FlexaryConjunctive {
        pos: Position,
        left_arg: Box<Formula>,
        right_arg: Box<Formula>,
    },
    /// FlexaryDisjunctiveFormulaObj (wsFlexaryDisjunctiveFormula)
    FlexaryDisjunctive {
        pos: Position,
        left_arg: Box<Formula>,
        right_arg: Box<Formula>,
    },
}

impl Formula {
    /// RightSideOfPredicativeFormulaObj.Init
    pub fn right_side_of_predicative_formula(
        pos: Position,
        pred_nr: i32,
        right_args: Vec<Term>,
    ) -> Formula {
        Formula::RightSideOfPredicative {
            pos,
            pred_nr,
            right_args,
        }
    }

    /// PredicativeFormulaObj.Init
    pub fn predicative_formula(
        pos: Position,
        pred_nr: i32,
        left_args: Vec<Term>,
        right_args: Vec<Term>,
    ) -> Formula {
        Formula::Predicative {
            pos,
            pred_nr,
            left_args,
            right_args,
        }
    }

    /// MultiPredicativeFormulaObj.Init
    pub fn multi_predicative_formula(pos: Position, scraps: Vec<Formula>) -> Formula {
        Formula::MultiPredicative { pos, scraps }
    }

    /// AttributiveFormulaObj.Init
    pub fn attributive_formula(
        pos: Position,
        subject: Term,
        adjectives: Vec<Adjective>,
    ) -> Formula {
        Formula::Attributive {
            pos,
            subject: Box::new(subject),
            adjectives,
        }
    }

    /// PrivatePredicativeFormulaObj.Init
    pub fn private_predicative_formula(pos: Position, pred_id_nr: i32, args: Vec<Term>) -> Formula {
        Formula::PrivatePredicative {
            pos,
            pred_id_nr,
            args,
            ms: None,
        }
    }

    /// QualifyingFormulaObj.Init
    pub fn qualifying_formula(pos: Position, subject: Term, ty: Type) -> Formula {
        Formula::Qualifying {
            pos,
            subject: Box::new(subject),
            ty: Box::new(ty),
        }
    }

    /// NegativeFormulaObj.Init
    pub fn negative_formula(pos: Position, arg: Formula) -> Formula {
        Formula::Negative {
            pos,
            arg: Box::new(arg),
        }
    }

    /// ConjunctiveFormulaObj.Init
    pub fn conjunctive_formula(pos: Position, left_arg: Formula, right_arg: Formula) -> Formula {
        Formula::Conjunctive {
            pos,
            left_arg: Box::new(left_arg),
            right_arg: Box::new(right_arg),
        }
    }

    /// DisjunctiveFormulaObj.Init
    pub fn disjunctive_formula(pos: Position, left_arg: Formula, right_arg: Formula) -> Formula {
        Formula::Disjunctive {
            pos,
            left_arg: Box::new(left_arg),
            right_arg: Box::new(right_arg),
        }
    }

    /// ConditionalFormulaObj.Init
    pub fn conditional_formula(pos: Position, left_arg: Formula, right_arg: Formula) -> Formula {
        Formula::Conditional {
            pos,
            left_arg: Box::new(left_arg),
            right_arg: Box::new(right_arg),
        }
    }

    /// BiconditionalFormulaObj.Init
    pub fn biconditional_formula(pos: Position, left_arg: Formula, right_arg: Formula) -> Formula {
        Formula::Biconditional {
            pos,
            left_arg: Box::new(left_arg),
            right_arg: Box::new(right_arg),
        }
    }

    /// FlexaryConjunctiveFormulaObj.Init
    pub fn flexary_conjunctive_formula(
        pos: Position,
        left_arg: Formula,
        right_arg: Formula,
    ) -> Formula {
        Formula::FlexaryConjunctive {
            pos,
            left_arg: Box::new(left_arg),
            right_arg: Box::new(right_arg),
        }
    }

    /// FlexaryDisjunctiveFormulaObj.Init
    pub fn flexary_disjunctive_formula(
        pos: Position,
        left_arg: Formula,
        right_arg: Formula,
    ) -> Formula {
        Formula::FlexaryDisjunctive {
            pos,
            left_arg: Box::new(left_arg),
            right_arg: Box::new(right_arg),
        }
    }

    /// UniversalFormulaObj.Init
    pub fn universal_formula(pos: Position, segment: QualifiedSegment, scope: Formula) -> Formula {
        Formula::Universal {
            pos,
            segment: Box::new(segment),
            scope: Box::new(scope),
        }
    }

    /// ExistentialFormulaObj.Init
    pub fn existential_formula(
        pos: Position,
        segment: QualifiedSegment,
        scope: Formula,
    ) -> Formula {
        Formula::Existential {
            pos,
            segment: Box::new(segment),
            scope: Box::new(scope),
        }
    }

    /// ContradictionFormulaObj.Init
    pub fn contradiction_formula(pos: Position) -> Formula {
        Formula::Contradiction { pos }
    }

    /// ThesisFormulaObj.Init
    pub fn thesis_formula(pos: Position) -> Formula {
        Formula::Thesis { pos }
    }

    /// IncorrectFormula.Init
    pub fn incorrect_formula(pos: Position) -> Formula {
        Formula::Incorrect { pos }
    }

    /// nFormulaSort
    pub fn sort(&self) -> FormulaSort {
        match self {
            Formula::Incorrect { .. } => FormulaSort::WsErrorFormula,
            Formula::Thesis { .. } => FormulaSort::WsThesis,
            Formula::Contradiction { .. } => FormulaSort::WsContradiction,
            Formula::RightSideOfPredicative { .. } => FormulaSort::WsRightSideOfPredicativeFormula,
            Formula::Predicative { .. } => FormulaSort::WsPredicativeFormula,
            Formula::MultiPredicative { .. } => FormulaSort::WsMultiPredicativeFormula,
            Formula::PrivatePredicative { .. } => FormulaSort::WsPrivatePredicateFormula,
            Formula::Attributive { .. } => FormulaSort::WsAttributiveFormula,
            Formula::Qualifying { .. } => FormulaSort::WsQualifyingFormula,
            Formula::Universal { .. } => FormulaSort::WsUniversalFormula,
            Formula::Existential { .. } => FormulaSort::WsExistentialFormula,
            Formula::Negative { .. } => FormulaSort::WsNegatedFormula,
            Formula::Conjunctive { .. } => FormulaSort::WsConjunctiveFormula,
            Formula::Disjunctive { .. } => FormulaSort::WsDisjunctiveFormula,
            Formula::Conditional { .. } => FormulaSort::WsConditionalFormula,
            Formula::Biconditional { .. } => FormulaSort::WsBiconditionalFormula,
            Formula::FlexaryConjunctive { .. } => FormulaSort::WsFlexaryConjunctiveFormula,
            Formula::FlexaryDisjunctive { .. } => FormulaSort::WsFlexaryDisjunctiveFormula,
        }
    }

    /// nFormulaPos
    pub fn pos(&self) -> Position {
        match self {
            Formula::Incorrect { pos }
            | Formula::Thesis { pos }
            | Formula::Contradiction { pos }
            | Formula::RightSideOfPredicative { pos, .. }
            | Formula::Predicative { pos, .. }
            | Formula::MultiPredicative { pos, .. }
            | Formula::PrivatePredicative { pos, .. }
            | Formula::Attributive { pos, .. }
            | Formula::Qualifying { pos, .. }
            | Formula::Universal { pos, .. }
            | Formula::Existential { pos, .. }
            | Formula::Negative { pos, .. }
            | Formula::Conjunctive { pos, .. }
            | Formula::Disjunctive { pos, .. }
            | Formula::Conditional { pos, .. }
            | Formula::Biconditional { pos, .. }
            | Formula::FlexaryConjunctive { pos, .. }
            | Formula::FlexaryDisjunctive { pos, .. } => *pos,
        }
    }
}

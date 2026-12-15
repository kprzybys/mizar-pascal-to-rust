// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the article tree of base/wsmarticle.pas (the "weakly strict
//! Mizar" article: interface section and the constructors of the
//! implementation) and its name tables.
//!
//! Blocks and items point at each other in Pascal (wsBlock.nItems,
//! wsItem.nBlock) and the parser keeps pointers to the last block and item
//! while it fills them. Here all blocks and items live in two arenas of the
//! WsTextProper and are referred to by BlockId and ItemId; WsTextProper::MAIN
//! is the text proper itself (wsTextProper is a wsBlock in Pascal).
//!
//! The content of an item (nContent: PObject, cast by the item kind) is the
//! ItemContent enum. Objects whose Pascal kind field is set by the
//! constructor from an argument (JustificationObj.Init, PatternObj, the
//! assumptions, DiffuseStatementObj.Init, ...) keep that field, since the
//! writer dispatches on it; the others derive it from the variant.
//!
//! Optional pointers that the writer tests for nil are Options; lists that
//! the writer treats as empty when nil (Out_Loci, nSchemePremises,
//! nEqLociList) are plain vectors (pass an empty vector for nil).

use crate::abstract_syntax::{
    Adjective, Formula, MsVar, QualifiedSegment, ReservedDscrType, Term, Type, Variable,
};
use crate::mscanner::{CorrectnessKind, PropertyKind};
use crate::syntax::{BlockKind, ExpKind, ItemKind};
use mizar_scanner::Position;

/// Index of a block in WsTextProper (a wsBlockPtr).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlockId(pub usize);

/// Index of an item in WsTextProper (a wsItemPtr).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ItemId(pub usize);

/// wsBlock
#[derive(Clone, Debug, PartialEq)]
pub struct WsBlock {
    /// nBlockKind
    pub block_kind: BlockKind,
    /// nItems
    pub items: Vec<ItemId>,
    /// nBlockPos
    pub block_pos: Position,
    /// nBlockEndPos
    pub block_end_pos: Position,
}

impl WsBlock {
    /// wsBlock.Init
    pub fn new(block_kind: BlockKind, pos: Position) -> WsBlock {
        WsBlock {
            block_kind,
            items: Vec::new(),
            block_pos: pos,
            block_end_pos: pos,
        }
    }
}

/// wsItem
#[derive(Clone, Debug, PartialEq)]
pub struct WsItem {
    /// nItemKind
    pub item_kind: ItemKind,
    /// nItemPos
    pub item_pos: Position,
    /// nItemEndPos
    pub item_end_pos: Position,
    /// nContent
    pub content: Option<ItemContent>,
    /// nBlock
    pub block: Option<BlockId>,
}

impl WsItem {
    /// wsItem.Init
    pub fn new(item_kind: ItemKind, pos: Position) -> WsItem {
        WsItem {
            item_kind,
            item_pos: pos,
            item_end_pos: pos,
            content: None,
            block: None,
        }
    }
}

/// wsTextProper: the article, owner of all its blocks and items.
#[derive(Clone, Debug, PartialEq)]
pub struct WsTextProper {
    /// nArticleID
    pub article_id: Vec<u8>,
    /// nArticleExt
    pub article_ext: Vec<u8>,
    /// All blocks; blocks\[0] is the text proper's own block (MAIN).
    pub blocks: Vec<WsBlock>,
    /// All items.
    pub items: Vec<WsItem>,
}

impl WsTextProper {
    /// The text proper as a block (the wsBlock part of wsTextProper).
    pub const MAIN: BlockId = BlockId(0);

    /// wsTextProper.Init: a blMain block at aPos.
    pub fn new(article_id: &[u8], article_ext: &[u8], pos: Position) -> WsTextProper {
        WsTextProper {
            article_id: article_id.to_vec(),
            article_ext: article_ext.to_vec(),
            blocks: vec![WsBlock::new(BlockKind::BlMain, pos)],
            items: Vec::new(),
        }
    }

    /// wsTextProper.NewBlock. Quirk kept: the Pascal method ignores aPos
    /// and creates the block at the scanner's global CurPos; pass that as
    /// `cur_pos`.
    pub fn new_block(
        &mut self,
        block_kind: BlockKind,
        _a_pos: Position,
        cur_pos: Position,
    ) -> BlockId {
        self.blocks.push(WsBlock::new(block_kind, cur_pos));
        BlockId(self.blocks.len() - 1)
    }

    /// wsTextProper.NewItem. Quirk kept: the Pascal method ignores aPos
    /// and creates the item at the scanner's global CurPos; pass that as
    /// `cur_pos`. The item is not inserted in any block (see insert_item).
    pub fn new_item(&mut self, item_kind: ItemKind, _a_pos: Position, cur_pos: Position) -> ItemId {
        self.items.push(WsItem::new(item_kind, cur_pos));
        ItemId(self.items.len() - 1)
    }

    /// aBlock^.nItems.Insert(aItem)
    pub fn insert_item(&mut self, block: BlockId, item: ItemId) {
        self.blocks[block.0].items.push(item);
    }

    pub fn block(&self, id: BlockId) -> &WsBlock {
        &self.blocks[id.0]
    }

    pub fn block_mut(&mut self, id: BlockId) -> &mut WsBlock {
        &mut self.blocks[id.0]
    }

    pub fn item(&self, id: ItemId) -> &WsItem {
        &self.items[id.0]
    }

    pub fn item_mut(&mut self, id: ItemId) -> &mut WsItem {
        &mut self.items[id.0]
    }
}

/// The content of an item (wsItem.nContent), by the Pascal object stored.
/// The item kinds that use each variant are given in brackets.
#[derive(Clone, Debug, PartialEq)]
pub enum ItemContent {
    /// PragmaObj \[itPragma]
    Pragma(Pragma),
    /// SchemeObj \[itSchemeHead]
    Scheme(Box<Scheme>),
    /// RegularStatementObj descendants [itRegularStatement, itConclusion;
    /// itTheorem stores a CompactStatementObj, i.e. the Compact variant]
    RegularStatement(Box<RegularStatement>),
    /// ReservationSegmentObj \[itReservation]
    ReservationSegment(Box<ReservationSegment>),
    /// ChoiceStatementObj \[itChoice]
    ChoiceStatement(Box<ChoiceStatement>),
    /// TypeChangingStatementObj \[itReconsider]
    TypeChangingStatement(Box<TypeChangingStatement>),
    /// PrivateFunctorDefinitionObj \[itPrivFuncDefinition]
    PrivateFunctorDefinition(Box<PrivateFunctorDefinition>),
    /// PrivatePredicateDefinitionObj \[itPrivPredDefinition]
    PrivatePredicateDefinition(Box<PrivatePredicateDefinition>),
    /// ConstantDefinitionObj \[itConstantDefinition]
    ConstantDefinition(Box<ConstantDefinition>),
    /// QualifiedSegmentObj descendants [itGeneralization, itLociDeclaration]
    QualifiedSegment(Box<QualifiedSegment>),
    /// AssumptionObj descendants [itAssumption, itCaseHead, itSupposeHead,
    /// itExistentialAssumption]
    Assumption(Box<Assumption>),
    /// ExampleObj \[itExemplification]
    Example(Box<Example>),
    /// JustificationObj descendants \[itPerCases]
    Justification(Box<Justification>),
    /// CorrectnessConditionObj \[itCorrCond]
    CorrectnessCondition(Box<CorrectnessCondition>),
    /// CorrectnessConditionsObj \[itCorrectness]
    CorrectnessConditions(Box<CorrectnessConditions>),
    /// PropertyObj \[itProperty]
    Property(Box<Property>),
    /// ModeDefinitionObj descendants \[itDefMode]
    ModeDefinition(Box<ModeDefinition>),
    /// AttributeDefinitionObj \[itDefAttr]
    AttributeDefinition(Box<AttributeDefinition>),
    /// PredicateDefinitionObj \[itDefPred]
    PredicateDefinition(Box<PredicateDefinition>),
    /// FunctorDefinitionObj \[itDefFunc]
    FunctorDefinition(Box<FunctorDefinition>),
    /// StructureDefinitionObj \[itDefStruct]
    StructureDefinition(Box<StructureDefinition>),
    /// NotationDeclarationObj [itPredSynonym, itPredAntonym, itFuncNotation,
    /// itModeNotation, itAttrSynonym, itAttrAntonym]
    NotationDeclaration(Box<NotationDeclaration>),
    /// ClusterObj descendants \[itCluster]
    Cluster(Box<Cluster>),
    /// IdentifyRegistrationObj \[itIdentify]
    IdentifyRegistration(Box<IdentifyRegistration>),
    /// PropertyRegistrationObj, SethoodRegistrationObj
    /// \[itPropertyRegistration]
    PropertyRegistration(Box<PropertyRegistration>),
    /// ReduceRegistrationObj \[itReduction]
    ReduceRegistration(Box<ReduceRegistration>),
}

/// PragmaObj
#[derive(Clone, Debug, PartialEq)]
pub struct Pragma {
    /// nPragmaStr
    pub pragma_str: Vec<u8>,
}

impl Pragma {
    /// PragmaObj.Init
    pub fn new(s: &[u8]) -> Pragma {
        Pragma {
            pragma_str: s.to_vec(),
        }
    }
}

/// The fields that MSLabelObj adds to LabelObj.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MsLabel {
    /// nSerialNr
    pub serial_nr: i32,
    /// nLabelNr
    pub label_nr: i32,
}

/// LabelObj; MSLabelObj with `ms`
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    /// nLabelIdNr
    pub label_id_nr: i32,
    /// nLabelPos
    pub pos: Position,
    /// MSLabelObj
    pub ms: Option<MsLabel>,
}

impl Label {
    /// LabelObj.Init
    pub fn new(label_id: i32, pos: Position) -> Label {
        Label {
            label_id_nr: label_id,
            pos,
            ms: None,
        }
    }

    /// MSLabelObj.Init
    pub fn ms_label(label_id: i32, pos: Position, nr: i32, label_nr: i32) -> Label {
        Label {
            label_id_nr: label_id,
            pos,
            ms: Some(MsLabel {
                serial_nr: nr,
                label_nr,
            }),
        }
    }
}

/// PropositionObj
#[derive(Clone, Debug, PartialEq)]
pub struct Proposition {
    /// nLab
    pub lab: Option<Label>,
    /// nSntPos
    pub snt_pos: Position,
    /// nSentence
    pub sentence: Formula,
}

impl Proposition {
    /// PropositionObj.Init
    pub fn new(lab: Option<Label>, sentence: Formula, snt_pos: Position) -> Proposition {
        Proposition {
            lab,
            snt_pos,
            sentence,
        }
    }
}

/// ReferenceKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReferenceKind {
    LocalReference,
    TheoremReference,
    DefinitionReference,
}

/// InferenceKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InferenceKind {
    InfError,
    InfStraightforwardJustification,
    InfSchemeJustification,
    InfProof,
    InfSkippedProof,
}

/// The fields that MSLocalReferenceObj adds to LocalReferenceObj.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MsLocalReference {
    /// nRefNr
    pub ref_nr: i32,
    /// nLabNr
    pub lab_nr: i32,
}

/// ReferenceObj and its descendants.
#[derive(Clone, Debug, PartialEq)]
pub enum Reference {
    /// LocalReferenceObj; MSLocalReferenceObj with `ms`
    Local {
        pos: Position,
        lab_id: i32,
        ms: Option<MsLocalReference>,
    },
    /// TheoremReferenceObj
    Theorem {
        pos: Position,
        article_nr: i32,
        theo_nr: i32,
    },
    /// DefinitionReferenceObj
    Definition {
        pos: Position,
        article_nr: i32,
        def_nr: i32,
    },
}

impl Reference {
    /// LocalReferenceObj.Init
    pub fn local_reference(lab_id: i32, pos: Position) -> Reference {
        Reference::Local {
            pos,
            lab_id,
            ms: None,
        }
    }

    /// MSLocalReferenceObj.Init
    pub fn ms_local_reference(lab_id: i32, pos: Position, ref_nr: i32, lab_nr: i32) -> Reference {
        Reference::Local {
            pos,
            lab_id,
            ms: Some(MsLocalReference { ref_nr, lab_nr }),
        }
    }

    /// TheoremReferenceObj.Init
    pub fn theorem_reference(article_nr: i32, theo_nr: i32, pos: Position) -> Reference {
        Reference::Theorem {
            pos,
            article_nr,
            theo_nr,
        }
    }

    /// DefinitionReferenceObj.Init
    pub fn definition_reference(article_nr: i32, def_nr: i32, pos: Position) -> Reference {
        Reference::Definition {
            pos,
            article_nr,
            def_nr,
        }
    }

    /// nRefSort
    pub fn sort(&self) -> ReferenceKind {
        match self {
            Reference::Local { .. } => ReferenceKind::LocalReference,
            Reference::Theorem { .. } => ReferenceKind::TheoremReference,
            Reference::Definition { .. } => ReferenceKind::DefinitionReference,
        }
    }

    /// nRefPos
    pub fn pos(&self) -> Position {
        match self {
            Reference::Local { pos, .. }
            | Reference::Theorem { pos, .. }
            | Reference::Definition { pos, .. } => *pos,
        }
    }
}

/// JustificationObj and its descendants: the common part. `inf_sort` is
/// the Pascal nInfSort, which JustificationObj.Init takes as an argument;
/// the writer dispatches on it and expects the matching body.
#[derive(Clone, Debug, PartialEq)]
pub struct Justification {
    /// nInfSort
    pub inf_sort: InferenceKind,
    /// nInfPos
    pub inf_pos: Position,
    pub body: JustificationBody,
}

/// The fields of the JustificationObj descendants.
#[derive(Clone, Debug, PartialEq)]
pub enum JustificationBody {
    /// JustificationObj itself (infProof, infSkippedProof, infError)
    Plain,
    /// StraightforwardJustificationObj (a SimpleJustificationObj)
    Straightforward {
        /// nReferences
        references: Vec<Reference>,
        /// nLinked
        linked: bool,
        /// nLinkPos
        link_pos: Position,
    },
    /// SchemeJustificationObj (a SimpleJustificationObj)
    Scheme {
        /// nReferences
        references: Vec<Reference>,
        /// nSchFileNr: 0 for schemes of the current article, > 0 for library
        /// references
        sch_file_nr: i32,
        /// nSchemeIdNr: the number of a library scheme (nSchFileNr > 0) or
        /// the identifier number of a scheme of the current article
        scheme_id_nr: i32,
        /// nSchemeInfPos
        scheme_inf_pos: Position,
        /// MSSchemeJustificationObj.nSchemeNr (0 for library schemes)
        ms_scheme_nr: Option<i32>,
    },
}

impl Justification {
    /// JustificationObj.Init
    pub fn new(infer_sort: InferenceKind, pos: Position) -> Justification {
        Justification {
            inf_sort: infer_sort,
            inf_pos: pos,
            body: JustificationBody::Plain,
        }
    }

    /// StraightforwardJustificationObj.Init
    pub fn straightforward(pos: Position, linked: bool, link_pos: Position) -> Justification {
        Justification {
            inf_sort: InferenceKind::InfStraightforwardJustification,
            inf_pos: pos,
            body: JustificationBody::Straightforward {
                references: Vec::new(),
                linked,
                link_pos,
            },
        }
    }

    /// SchemeJustificationObj.Init
    pub fn scheme(pos: Position, article_nr: i32, nr: i32) -> Justification {
        Justification {
            inf_sort: InferenceKind::InfSchemeJustification,
            inf_pos: pos,
            body: JustificationBody::Scheme {
                references: Vec::new(),
                sch_file_nr: article_nr,
                scheme_id_nr: nr,
                scheme_inf_pos: pos,
                ms_scheme_nr: None,
            },
        }
    }

    /// SimpleJustificationPtr(self)^.nReferences. Panics for a plain
    /// JustificationObj (an invalid cast in Pascal).
    pub fn references_mut(&mut self) -> &mut Vec<Reference> {
        match &mut self.body {
            JustificationBody::Straightforward { references, .. }
            | JustificationBody::Scheme { references, .. } => references,
            JustificationBody::Plain => {
                panic!("references of a JustificationObj that is not a SimpleJustificationObj")
            }
        }
    }
}

/// SchemeSegmentKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SchemeSegmentKind {
    PredicateSegment,
    FunctorSegment,
}

/// SchemeSegmentObj and FunctorSegmentObj (the latter has a specification).
#[derive(Clone, Debug, PartialEq)]
pub struct SchemeSegment {
    /// nSegmPos
    pub pos: Position,
    /// nSegmSort
    pub segm_sort: SchemeSegmentKind,
    /// nVars
    pub vars: Vec<Variable>,
    /// nTypeExpList
    pub type_exp_list: Vec<Type>,
    /// FunctorSegmentObj.nSpecification; None for a SchemeSegmentObj
    pub specification: Option<Type>,
}

impl SchemeSegment {
    /// SchemeSegmentObj.Init
    pub fn new(
        pos: Position,
        segm_sort: SchemeSegmentKind,
        vars: Vec<Variable>,
        type_exp_list: Vec<Type>,
    ) -> SchemeSegment {
        SchemeSegment {
            pos,
            segm_sort,
            vars,
            type_exp_list,
            specification: None,
        }
    }

    /// FunctorSegmentObj.Init
    pub fn functor_segment(
        pos: Position,
        vars: Vec<Variable>,
        type_exp_list: Vec<Type>,
        specification: Type,
    ) -> SchemeSegment {
        SchemeSegment {
            pos,
            segm_sort: SchemeSegmentKind::FunctorSegment,
            vars,
            type_exp_list,
            specification: Some(specification),
        }
    }
}

/// SchemeObj
#[derive(Clone, Debug, PartialEq)]
pub struct Scheme {
    /// nSchemeIdNr
    pub scheme_id_nr: i32,
    /// nSchemePos
    pub scheme_pos: Position,
    /// nSchemeParams
    pub scheme_params: Vec<SchemeSegment>,
    /// nSchemeConclusion
    pub scheme_conclusion: Formula,
    /// nSchemePremises (nil and empty are written alike)
    pub scheme_premises: Vec<Proposition>,
    /// MSSchemeObj.nSchemeNr
    pub ms_scheme_nr: Option<i32>,
}

impl Scheme {
    /// SchemeObj.Init
    pub fn new(
        id_nr: i32,
        pos: Position,
        params: Vec<SchemeSegment>,
        prems: Vec<Proposition>,
        concl: Formula,
    ) -> Scheme {
        Scheme {
            scheme_id_nr: id_nr,
            scheme_pos: pos,
            scheme_params: params,
            scheme_conclusion: concl,
            scheme_premises: prems,
            ms_scheme_nr: None,
        }
    }
}

/// The fields that MSReservationSegmentObj adds to ReservationSegmentObj.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MsReservation {
    /// nResVars: the reserved variables the type depends on (a NatSet)
    pub res_vars: Vec<i32>,
    /// nFreeVars: their MSReservedDscrTypeObj types
    pub free_vars: Vec<ReservedDscrType>,
}

/// ReservationSegmentObj; MSReservationSegmentObj with `ms`
#[derive(Clone, Debug, PartialEq)]
pub struct ReservationSegment {
    /// nIdentifiers
    pub identifiers: Vec<Variable>,
    /// nResType
    pub res_type: Type,
    /// MSReservationSegmentObj
    pub ms: Option<MsReservation>,
}

impl ReservationSegment {
    /// ReservationSegmentObj.Init
    pub fn new(identifiers: Vec<Variable>, ty: Type) -> ReservationSegment {
        ReservationSegment {
            identifiers,
            res_type: ty,
            ms: None,
        }
    }
}

/// PrivateFunctorDefinitionObj
#[derive(Clone, Debug, PartialEq)]
pub struct PrivateFunctorDefinition {
    /// nFuncId
    pub func_id: Variable,
    /// nTypeExpList
    pub type_exp_list: Vec<Type>,
    /// nTermExpr
    pub term_expr: Term,
}

impl PrivateFunctorDefinition {
    /// PrivateFunctorDefinitionObj.Init
    pub fn new(
        func_id: Variable,
        type_exp_list: Vec<Type>,
        term: Term,
    ) -> PrivateFunctorDefinition {
        PrivateFunctorDefinition {
            func_id,
            type_exp_list,
            term_expr: term,
        }
    }
}

/// PrivatePredicateDefinitionObj
#[derive(Clone, Debug, PartialEq)]
pub struct PrivatePredicateDefinition {
    /// nPredId
    pub pred_id: Variable,
    /// nTypeExpList
    pub type_exp_list: Vec<Type>,
    /// nSentence
    pub sentence: Formula,
}

impl PrivatePredicateDefinition {
    /// PrivatePredicateDefinitionObj.Init
    pub fn new(
        pred_id: Variable,
        type_exp_list: Vec<Type>,
        snt: Formula,
    ) -> PrivatePredicateDefinition {
        PrivatePredicateDefinition {
            pred_id,
            type_exp_list,
            sentence: snt,
        }
    }
}

/// ConstantDefinitionObj
#[derive(Clone, Debug, PartialEq)]
pub struct ConstantDefinition {
    /// nVarId
    pub var_id: Variable,
    /// nTermExpr
    pub term_expr: Term,
}

impl ConstantDefinition {
    /// ConstantDefinitionObj.Init
    pub fn new(var_id: Variable, term: Term) -> ConstantDefinition {
        ConstantDefinition {
            var_id,
            term_expr: term,
        }
    }
}

/// TypeChangeSort
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TypeChangeSort {
    Equating,
    VariableIdentifier,
}

/// TypeChangeObj
#[derive(Clone, Debug, PartialEq)]
pub struct TypeChange {
    /// nTypeChangeKind
    pub type_change_kind: TypeChangeSort,
    /// nVar
    pub var: Variable,
    /// nTermExpr (nil for a VariableIdentifier)
    pub term_expr: Option<Term>,
}

impl TypeChange {
    /// TypeChangeObj.Init
    pub fn new(kind: TypeChangeSort, var: Variable, term: Option<Term>) -> TypeChange {
        TypeChange {
            type_change_kind: kind,
            var,
            term_expr: term,
        }
    }
}

/// ExampleObj
#[derive(Clone, Debug, PartialEq)]
pub struct Example {
    /// nVarId
    pub var_id: Option<Variable>,
    /// nTermExpr
    pub term_expr: Option<Term>,
}

impl Example {
    /// ExampleObj.Init
    pub fn new(var_id: Option<Variable>, term: Option<Term>) -> Example {
        Example {
            var_id,
            term_expr: term,
        }
    }
}

/// TypeChangingStatementObj
#[derive(Clone, Debug, PartialEq)]
pub struct TypeChangingStatement {
    /// nTypeChangeList
    pub type_change_list: Vec<TypeChange>,
    /// nTypeExpr
    pub type_expr: Type,
    /// nJustification
    pub justification: Justification,
}

impl TypeChangingStatement {
    /// TypeChangingStatementObj.Init
    pub fn new(
        type_change_list: Vec<TypeChange>,
        type_expr: Type,
        justification: Justification,
    ) -> TypeChangingStatement {
        TypeChangingStatement {
            type_change_list,
            type_expr,
            justification,
        }
    }
}

/// ChoiceStatementObj
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceStatement {
    /// nQualVars
    pub qual_vars: Vec<QualifiedSegment>,
    /// nConditions
    pub conditions: Vec<Proposition>,
    /// nJustification
    pub justification: Justification,
}

impl ChoiceStatement {
    /// ChoiceStatementObj.Init
    pub fn new(
        qual_vars: Vec<QualifiedSegment>,
        conds: Vec<Proposition>,
        justification: Justification,
    ) -> ChoiceStatement {
        ChoiceStatement {
            qual_vars,
            conditions: conds,
            justification,
        }
    }
}

/// RegularStatementKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RegularStatementKind {
    StDiffuseStatement,
    StCompactStatement,
    StIterativeEquality,
}

/// RegularStatementObj descendants.
#[derive(Clone, Debug, PartialEq)]
pub enum RegularStatement {
    /// DiffuseStatementObj; `statement_sort` is the argument of its Init.
    Diffuse {
        statement_sort: RegularStatementKind,
        lab: Option<Label>,
    },
    /// CompactStatementObj (stCompactStatement)
    Compact(CompactStatement),
    /// IterativeEqualityObj (stIterativeEquality)
    IterativeEquality(IterativeEquality),
}

impl RegularStatement {
    /// DiffuseStatementObj.Init
    pub fn diffuse_statement(
        lab: Option<Label>,
        statement_sort: RegularStatementKind,
    ) -> RegularStatement {
        RegularStatement::Diffuse {
            statement_sort,
            lab,
        }
    }

    /// nStatementSort
    pub fn statement_sort(&self) -> RegularStatementKind {
        match self {
            RegularStatement::Diffuse { statement_sort, .. } => *statement_sort,
            RegularStatement::Compact(_) => RegularStatementKind::StCompactStatement,
            RegularStatement::IterativeEquality(_) => RegularStatementKind::StIterativeEquality,
        }
    }

    /// CompactStatementPtr(self): the compact statement part of a
    /// CompactStatementObj or IterativeEqualityObj. Panics for a
    /// DiffuseStatementObj (an invalid cast in Pascal).
    pub fn as_compact(&self) -> &CompactStatement {
        match self {
            RegularStatement::Compact(c) => c,
            RegularStatement::IterativeEquality(i) => &i.compact,
            RegularStatement::Diffuse { .. } => {
                panic!("a DiffuseStatementObj used as a CompactStatementObj")
            }
        }
    }
}

/// CompactStatementObj
#[derive(Clone, Debug, PartialEq)]
pub struct CompactStatement {
    /// nProp
    pub prop: Proposition,
    /// nJustification
    pub justification: Justification,
}

impl CompactStatement {
    /// CompactStatementObj.Init
    pub fn new(prop: Proposition, justification: Justification) -> CompactStatement {
        CompactStatement {
            prop,
            justification,
        }
    }
}

/// IterativeStepObj
#[derive(Clone, Debug, PartialEq)]
pub struct IterativeStep {
    /// nIterPos
    pub iter_pos: Position,
    /// nTerm
    pub term: Term,
    /// nJustification
    pub justification: Justification,
}

impl IterativeStep {
    /// IterativeStepObj.Init
    pub fn new(pos: Position, term: Term, justification: Justification) -> IterativeStep {
        IterativeStep {
            iter_pos: pos,
            term,
            justification,
        }
    }
}

/// IterativeEqualityObj (a CompactStatementObj)
#[derive(Clone, Debug, PartialEq)]
pub struct IterativeEquality {
    /// The CompactStatementObj part (nProp, nJustification).
    pub compact: CompactStatement,
    /// nIterSteps
    pub iter_steps: Vec<IterativeStep>,
}

impl IterativeEquality {
    /// IterativeEqualityObj.Init
    pub fn new(
        prop: Proposition,
        justification: Justification,
        iters: Vec<IterativeStep>,
    ) -> IterativeEquality {
        IterativeEquality {
            compact: CompactStatement::new(prop, justification),
            iter_steps: iters,
        }
    }
}

/// FieldSymbolObj
#[derive(Clone, Debug, PartialEq)]
pub struct FieldSymbol {
    /// nFieldPos
    pub field_pos: Position,
    /// nFieldSymbol
    pub field_symbol: i32,
}

impl FieldSymbol {
    /// FieldSymbolObj.Init
    pub fn new(pos: Position, field_symb_nr: i32) -> FieldSymbol {
        FieldSymbol {
            field_pos: pos,
            field_symbol: field_symb_nr,
        }
    }
}

/// FieldSegmentObj
#[derive(Clone, Debug, PartialEq)]
pub struct FieldSegment {
    /// nFieldSegmPos
    pub field_segm_pos: Position,
    /// nFields
    pub fields: Vec<FieldSymbol>,
    /// nSpecification
    pub specification: Type,
}

impl FieldSegment {
    /// FieldSegmentObj.Init
    pub fn new(pos: Position, fields: Vec<FieldSymbol>, spec: Type) -> FieldSegment {
        FieldSegment {
            field_segm_pos: pos,
            fields,
            specification: spec,
        }
    }
}

/// LocusObj; MSLocusObj with `ms`
#[derive(Clone, Debug, PartialEq)]
pub struct Locus {
    /// nVarId
    pub var_id: i32,
    /// nVarIdPos
    pub var_id_pos: Position,
    /// MSLocusObj
    pub ms: Option<MsVar>,
}

impl Locus {
    /// LocusObj.Init
    pub fn new(pos: Position, ident_nr: i32) -> Locus {
        Locus {
            var_id: ident_nr,
            var_id_pos: pos,
            ms: None,
        }
    }
}

/// FunctorSort
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FunctorSort {
    InfixFunctor,
    CircumfixFunctor,
}

/// PatternObj and its descendants: the common part. `pattern_sort` is
/// nPatternSort (itDefMode, itDefAttr, itDefPred, itDefFunc, or itDefStruct
/// for the pattern of a StructureDefinitionObj); Out_Pattern dispatches on
/// it.
#[derive(Clone, Debug, PartialEq)]
pub struct Pattern {
    /// nPatternPos
    pub pattern_pos: Position,
    /// nPatternSort
    pub pattern_sort: ItemKind,
    pub body: PatternBody,
}

/// The fields of the PatternObj descendants. The loci lists may be nil in
/// Pascal; Out_Loci writes nil and empty alike, so nil is an empty vector.
#[derive(Clone, Debug, PartialEq)]
pub enum PatternBody {
    /// ModePatternObj
    Mode { mode_symbol: i32, args: Vec<Locus> },
    /// AttributePatternObj
    Attribute {
        attr_symbol: i32,
        arg: Locus,
        args: Vec<Locus>,
    },
    /// PredicatePatternObj
    Predicate {
        pred_symbol: i32,
        left_args: Vec<Locus>,
        right_args: Vec<Locus>,
    },
    /// InfixFunctorPatternObj (a FunctorPatternObj, InfixFunctor)
    InfixFunctor {
        oper_symb: i32,
        left_args: Vec<Locus>,
        right_args: Vec<Locus>,
    },
    /// CircumfixFunctorPatternObj (a FunctorPatternObj, CircumfixFunctor)
    CircumfixFunctor {
        left_bracket_symb: i32,
        right_bracket_symb: i32,
        args: Vec<Locus>,
    },
}

impl Pattern {
    /// ModePatternObj.Init
    pub fn mode_pattern(pos: Position, symb: i32, args: Vec<Locus>) -> Pattern {
        Pattern {
            pattern_pos: pos,
            pattern_sort: ItemKind::ItDefMode,
            body: PatternBody::Mode {
                mode_symbol: symb,
                args,
            },
        }
    }

    /// AttributePatternObj.Init
    pub fn attribute_pattern(pos: Position, arg: Locus, symb: i32, args: Vec<Locus>) -> Pattern {
        Pattern {
            pattern_pos: pos,
            pattern_sort: ItemKind::ItDefAttr,
            body: PatternBody::Attribute {
                attr_symbol: symb,
                arg,
                args,
            },
        }
    }

    /// PredicatePatternObj.Init
    pub fn predicate_pattern(
        pos: Position,
        l_args: Vec<Locus>,
        symb: i32,
        r_args: Vec<Locus>,
    ) -> Pattern {
        Pattern {
            pattern_pos: pos,
            pattern_sort: ItemKind::ItDefPred,
            body: PatternBody::Predicate {
                pred_symbol: symb,
                left_args: l_args,
                right_args: r_args,
            },
        }
    }

    /// CircumfixFunctorPatternObj.Init
    pub fn circumfix_functor_pattern(
        pos: Position,
        lb_symb: i32,
        rb_symb: i32,
        args: Vec<Locus>,
    ) -> Pattern {
        Pattern {
            pattern_pos: pos,
            pattern_sort: ItemKind::ItDefFunc,
            body: PatternBody::CircumfixFunctor {
                left_bracket_symb: lb_symb,
                right_bracket_symb: rb_symb,
                args,
            },
        }
    }

    /// InfixFunctorPatternObj.Init
    pub fn infix_functor_pattern(
        pos: Position,
        l_args: Vec<Locus>,
        symb: i32,
        r_args: Vec<Locus>,
    ) -> Pattern {
        Pattern {
            pattern_pos: pos,
            pattern_sort: ItemKind::ItDefFunc,
            body: PatternBody::InfixFunctor {
                oper_symb: symb,
                left_args: l_args,
                right_args: r_args,
            },
        }
    }

    /// FunctorPatternObj.nFunctKind (None if not a functor pattern)
    pub fn funct_kind(&self) -> Option<FunctorSort> {
        match self.body {
            PatternBody::InfixFunctor { .. } => Some(FunctorSort::InfixFunctor),
            PatternBody::CircumfixFunctor { .. } => Some(FunctorSort::CircumfixFunctor),
            _ => None,
        }
    }
}

/// StructureDefinitionObj
#[derive(Clone, Debug, PartialEq)]
pub struct StructureDefinition {
    /// nStrPos
    pub str_pos: Position,
    /// nAncestors
    pub ancestors: Vec<Type>,
    /// nDefStructPattern: a ModePatternObj with nPatternSort = itDefStruct
    pub def_struct_pattern: Pattern,
    /// nSgmFields
    pub sgm_fields: Vec<FieldSegment>,
}

impl StructureDefinition {
    /// StructureDefinitionObj.Init
    pub fn new(
        pos: Position,
        ancestors: Vec<Type>,
        struct_symb: i32,
        over_args: Vec<Locus>,
        fields: Vec<FieldSegment>,
    ) -> StructureDefinition {
        let mut def_struct_pattern = Pattern::mode_pattern(pos, struct_symb, over_args);
        def_struct_pattern.pattern_sort = ItemKind::ItDefStruct;
        StructureDefinition {
            str_pos: pos,
            ancestors,
            def_struct_pattern,
            sgm_fields: fields,
        }
    }
}

/// HowToDefine
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HowToDefine {
    DfEmpty,
    DfMeans,
    DfEquals,
}

/// DefiniensSort
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DefiniensSort {
    SimpleDefiniens,
    ConditionalDefiniens,
}

/// The expression of a DefExpressionObj (nExpr, cast by nExprKind).
#[derive(Clone, Debug, PartialEq)]
pub enum DefExpr {
    Term(Term),
    Formula(Formula),
}

/// DefExpressionObj
#[derive(Clone, Debug, PartialEq)]
pub struct DefExpression {
    /// nExprKind
    pub expr_kind: ExpKind,
    /// nExpr
    pub expr: DefExpr,
}

impl DefExpression {
    /// DefExpressionObj.Init
    pub fn new(kind: ExpKind, expr: DefExpr) -> DefExpression {
        DefExpression {
            expr_kind: kind,
            expr,
        }
    }
}

/// PartDefObj
#[derive(Clone, Debug, PartialEq)]
pub struct PartDef {
    /// nPartDefiniens
    pub part_definiens: DefExpression,
    /// nGuard
    pub guard: Formula,
}

impl PartDef {
    /// PartDefObj.Init
    pub fn new(part_def: DefExpression, guard: Formula) -> PartDef {
        PartDef {
            part_definiens: part_def,
            guard,
        }
    }
}

/// DefiniensObj and its descendants.
#[derive(Clone, Debug, PartialEq)]
pub struct Definiens {
    /// nDefPos
    pub def_pos: Position,
    /// nDefLabel
    pub def_label: Option<Label>,
    pub body: DefiniensBody,
}

/// The fields of the DefiniensObj descendants (nDefSort is the variant).
#[derive(Clone, Debug, PartialEq)]
pub enum DefiniensBody {
    /// SimpleDefiniensObj
    Simple { expression: DefExpression },
    /// ConditionalDefiniensObj
    Conditional {
        conditional_definiens_list: Vec<PartDef>,
        otherwise: Option<DefExpression>,
    },
}

impl Definiens {
    /// SimpleDefiniensObj.Init
    pub fn simple_definiens(pos: Position, lab: Option<Label>, def: DefExpression) -> Definiens {
        Definiens {
            def_pos: pos,
            def_label: lab,
            body: DefiniensBody::Simple { expression: def },
        }
    }

    /// ConditionalDefiniensObj.Init
    pub fn conditional_definiens(
        pos: Position,
        lab: Option<Label>,
        partial_defs: Vec<PartDef>,
        otherwise: Option<DefExpression>,
    ) -> Definiens {
        Definiens {
            def_pos: pos,
            def_label: lab,
            body: DefiniensBody::Conditional {
                conditional_definiens_list: partial_defs,
                otherwise,
            },
        }
    }

    /// nDefSort
    pub fn def_sort(&self) -> DefiniensSort {
        match self.body {
            DefiniensBody::Simple { .. } => DefiniensSort::SimpleDefiniens,
            DefiniensBody::Conditional { .. } => DefiniensSort::ConditionalDefiniens,
        }
    }
}

/// ModeDefinitionSort
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModeDefinitionSort {
    DefExpandableMode,
    DefStandardMode,
}

/// ModeDefinitionObj and its descendants.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeDefinition {
    /// nDefModePos
    pub def_mode_pos: Position,
    /// nDefModePattern
    pub def_mode_pattern: Pattern,
    /// nRedefinition
    pub redefinition: bool,
    pub body: ModeDefinitionBody,
}

/// The fields of the ModeDefinitionObj descendants (nDefKind is the
/// variant).
#[derive(Clone, Debug, PartialEq)]
pub enum ModeDefinitionBody {
    /// ExpandableModeDefinitionObj
    Expandable { expansion: Type },
    /// StandardModeDefinitionObj
    Standard {
        specification: Option<Type>,
        definiens: Option<Definiens>,
    },
}

impl ModeDefinition {
    /// ExpandableModeDefinitionObj.Init (nRedefinition is false)
    pub fn expandable_mode_definition(
        pos: Position,
        pattern: Pattern,
        exp: Type,
    ) -> ModeDefinition {
        ModeDefinition {
            def_mode_pos: pos,
            def_mode_pattern: pattern,
            redefinition: false,
            body: ModeDefinitionBody::Expandable { expansion: exp },
        }
    }

    /// StandardModeDefinitionObj.Init
    pub fn standard_mode_definition(
        pos: Position,
        redef: bool,
        pattern: Pattern,
        spec: Option<Type>,
        def: Option<Definiens>,
    ) -> ModeDefinition {
        ModeDefinition {
            def_mode_pos: pos,
            def_mode_pattern: pattern,
            redefinition: redef,
            body: ModeDefinitionBody::Standard {
                specification: spec,
                definiens: def,
            },
        }
    }

    /// nDefKind
    pub fn def_kind(&self) -> ModeDefinitionSort {
        match self.body {
            ModeDefinitionBody::Expandable { .. } => ModeDefinitionSort::DefExpandableMode,
            ModeDefinitionBody::Standard { .. } => ModeDefinitionSort::DefStandardMode,
        }
    }
}

/// AttributeDefinitionObj
#[derive(Clone, Debug, PartialEq)]
pub struct AttributeDefinition {
    /// nDefAttrPos
    pub def_attr_pos: Position,
    /// nDefAttrPattern
    pub def_attr_pattern: Pattern,
    /// nRedefinition
    pub redefinition: bool,
    /// nDefiniens
    pub definiens: Option<Definiens>,
}

impl AttributeDefinition {
    /// AttributeDefinitionObj.Init
    pub fn new(
        pos: Position,
        redef: bool,
        pattern: Pattern,
        def: Option<Definiens>,
    ) -> AttributeDefinition {
        AttributeDefinition {
            def_attr_pos: pos,
            def_attr_pattern: pattern,
            redefinition: redef,
            definiens: def,
        }
    }
}

/// PredicateDefinitionObj
#[derive(Clone, Debug, PartialEq)]
pub struct PredicateDefinition {
    /// nDefPredPos
    pub def_pred_pos: Position,
    /// nDefPredPattern
    pub def_pred_pattern: Pattern,
    /// nRedefinition
    pub redefinition: bool,
    /// nDefiniens
    pub definiens: Option<Definiens>,
}

impl PredicateDefinition {
    /// PredicateDefinitionObj.Init
    pub fn new(
        pos: Position,
        redef: bool,
        pattern: Pattern,
        def: Option<Definiens>,
    ) -> PredicateDefinition {
        PredicateDefinition {
            def_pred_pos: pos,
            def_pred_pattern: pattern,
            redefinition: redef,
            definiens: def,
        }
    }
}

/// FunctorDefinitionObj
#[derive(Clone, Debug, PartialEq)]
pub struct FunctorDefinition {
    /// nDefFuncPos
    pub def_func_pos: Position,
    /// nDefFuncPattern
    pub def_func_pattern: Pattern,
    /// nRedefinition
    pub redefinition: bool,
    /// nSpecification
    pub specification: Option<Type>,
    /// nDefiningWay
    pub defining_way: HowToDefine,
    /// nDefiniens
    pub definiens: Option<Definiens>,
}

impl FunctorDefinition {
    /// FunctorDefinitionObj.Init
    pub fn new(
        pos: Position,
        redef: bool,
        pattern: Pattern,
        spec: Option<Type>,
        def_way: HowToDefine,
        def: Option<Definiens>,
    ) -> FunctorDefinition {
        FunctorDefinition {
            def_func_pos: pos,
            def_func_pattern: pattern,
            redefinition: redef,
            specification: spec,
            defining_way: def_way,
            definiens: def,
        }
    }
}

/// NotationDeclarationObj
#[derive(Clone, Debug, PartialEq)]
pub struct NotationDeclaration {
    /// nNotationPos
    pub notation_pos: Position,
    /// nNotationSort
    pub notation_sort: ItemKind,
    /// nOriginPattern
    pub origin_pattern: Pattern,
    /// nNewPattern
    pub new_pattern: Pattern,
}

impl NotationDeclaration {
    /// NotationDeclarationObj.Init (note the order: new pattern first)
    pub fn new(
        pos: Position,
        n_sort: ItemKind,
        new_patt: Pattern,
        orig_patt: Pattern,
    ) -> NotationDeclaration {
        NotationDeclaration {
            notation_pos: pos,
            notation_sort: n_sort,
            origin_pattern: orig_patt,
            new_pattern: new_patt,
        }
    }
}

/// AssumptionKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AssumptionKind {
    SingleAssumption,
    CollectiveAssumption,
    ExistentialAssumption,
}

/// AssumptionObj and its descendants: the common part.
#[derive(Clone, Debug, PartialEq)]
pub struct Assumption {
    /// nAssumptionPos
    pub assumption_pos: Position,
    /// nAssumptionSort. Quirk kept: ExistentialAssumptionObj.Init sets
    /// CollectiveAssumption, never ExistentialAssumption.
    pub assumption_sort: AssumptionKind,
    pub body: AssumptionBody,
}

/// The fields of the AssumptionObj descendants.
#[derive(Clone, Debug, PartialEq)]
pub enum AssumptionBody {
    /// SingleAssumptionObj
    Single { prop: Proposition },
    /// CollectiveAssumptionObj
    Collective { conditions: Vec<Proposition> },
    /// ExistentialAssumptionObj (a CollectiveAssumptionObj)
    Existential {
        q_vars: Vec<QualifiedSegment>,
        conditions: Vec<Proposition>,
    },
}

impl Assumption {
    /// SingleAssumptionObj.Init
    pub fn single_assumption(pos: Position, prop: Proposition) -> Assumption {
        Assumption {
            assumption_pos: pos,
            assumption_sort: AssumptionKind::SingleAssumption,
            body: AssumptionBody::Single { prop },
        }
    }

    /// CollectiveAssumptionObj.Init
    pub fn collective_assumption(pos: Position, props: Vec<Proposition>) -> Assumption {
        Assumption {
            assumption_pos: pos,
            assumption_sort: AssumptionKind::CollectiveAssumption,
            body: AssumptionBody::Collective { conditions: props },
        }
    }

    /// ExistentialAssumptionObj.Init (sort CollectiveAssumption, as in
    /// Pascal)
    pub fn existential_assumption(
        pos: Position,
        q_vars: Vec<QualifiedSegment>,
        props: Vec<Proposition>,
    ) -> Assumption {
        Assumption {
            assumption_pos: pos,
            assumption_sort: AssumptionKind::CollectiveAssumption,
            body: AssumptionBody::Existential {
                q_vars,
                conditions: props,
            },
        }
    }
}

/// CorrectnessConditionObj (a CorrectnessObj)
#[derive(Clone, Debug, PartialEq)]
pub struct CorrectnessCondition {
    /// nCorrCondPos
    pub corr_cond_pos: Position,
    /// nJustification
    pub justification: Justification,
    /// nCorrCondSort
    pub corr_cond_sort: CorrectnessKind,
}

impl CorrectnessCondition {
    /// CorrectnessConditionObj.Init
    pub fn new(
        pos: Position,
        sort: CorrectnessKind,
        justification: Justification,
    ) -> CorrectnessCondition {
        CorrectnessCondition {
            corr_cond_pos: pos,
            justification,
            corr_cond_sort: sort,
        }
    }
}

/// CorrectnessConditionsSet: set of CorrectnessKind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CorrectnessConditionsSet(u8);

impl CorrectnessConditionsSet {
    /// The empty set [].
    pub fn new() -> CorrectnessConditionsSet {
        CorrectnessConditionsSet(0)
    }

    /// include(set, k)
    pub fn include(&mut self, k: CorrectnessKind) {
        self.0 |= 1 << (k as u8);
    }

    /// exclude(set, k)
    pub fn exclude(&mut self, k: CorrectnessKind) {
        self.0 &= !(1 << (k as u8));
    }

    /// k in set
    pub fn contains(self, k: CorrectnessKind) -> bool {
        self.0 & (1 << (k as u8)) != 0
    }

    /// for s in set: the members in ordinal order.
    pub fn iter(self) -> impl Iterator<Item = CorrectnessKind> {
        CorrectnessKind::ALL
            .into_iter()
            .filter(move |&k| self.contains(k))
    }
}

/// CorrectnessConditionsObj (a CorrectnessObj)
#[derive(Clone, Debug, PartialEq)]
pub struct CorrectnessConditions {
    /// nCorrCondPos
    pub corr_cond_pos: Position,
    /// nJustification
    pub justification: Justification,
    /// nConditions
    pub conditions: CorrectnessConditionsSet,
}

impl CorrectnessConditions {
    /// CorrectnessConditionsObj.Init
    pub fn new(
        pos: Position,
        conds: CorrectnessConditionsSet,
        justification: Justification,
    ) -> CorrectnessConditions {
        CorrectnessConditions {
            corr_cond_pos: pos,
            justification,
            conditions: conds,
        }
    }
}

/// PropertyObj
#[derive(Clone, Debug, PartialEq)]
pub struct Property {
    /// nPropertyPos
    pub property_pos: Position,
    /// nPropertySort
    pub property_sort: PropertyKind,
    /// nJustification
    pub justification: Justification,
}

impl Property {
    /// PropertyObj.Init
    pub fn new(pos: Position, sort: PropertyKind, justification: Justification) -> Property {
        Property {
            property_pos: pos,
            property_sort: sort,
            justification,
        }
    }
}

/// ClusterRegistrationKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClusterRegistrationKind {
    ExistentialRegistration,
    ConditionalRegistration,
    FunctorialRegistration,
}

/// ClusterObj and its descendants: the common part.
#[derive(Clone, Debug, PartialEq)]
pub struct Cluster {
    /// nClusterPos
    pub cluster_pos: Position,
    /// nConsequent
    pub consequent: Vec<Adjective>,
    /// nClusterType
    pub cluster_type: Option<Type>,
    pub body: ClusterBody,
}

/// The fields of the ClusterObj descendants (nClusterKind is the variant).
#[derive(Clone, Debug, PartialEq)]
pub enum ClusterBody {
    /// EClusterObj
    Existential,
    /// CClusterObj
    Conditional { antecedent: Vec<Adjective> },
    /// FClusterObj
    Functorial { cluster_term: Term },
}

impl Cluster {
    /// EClusterObj.Init
    pub fn e_cluster(pos: Position, cons: Vec<Adjective>, typ: Option<Type>) -> Cluster {
        Cluster {
            cluster_pos: pos,
            consequent: cons,
            cluster_type: typ,
            body: ClusterBody::Existential,
        }
    }

    /// CClusterObj.Init
    pub fn c_cluster(
        pos: Position,
        antec: Vec<Adjective>,
        cons: Vec<Adjective>,
        typ: Option<Type>,
    ) -> Cluster {
        Cluster {
            cluster_pos: pos,
            consequent: cons,
            cluster_type: typ,
            body: ClusterBody::Conditional { antecedent: antec },
        }
    }

    /// FClusterObj.Init
    pub fn f_cluster(pos: Position, trm: Term, cons: Vec<Adjective>, typ: Option<Type>) -> Cluster {
        Cluster {
            cluster_pos: pos,
            consequent: cons,
            cluster_type: typ,
            body: ClusterBody::Functorial { cluster_term: trm },
        }
    }

    /// nClusterKind
    pub fn cluster_kind(&self) -> ClusterRegistrationKind {
        match self.body {
            ClusterBody::Existential => ClusterRegistrationKind::ExistentialRegistration,
            ClusterBody::Conditional { .. } => ClusterRegistrationKind::ConditionalRegistration,
            ClusterBody::Functorial { .. } => ClusterRegistrationKind::FunctorialRegistration,
        }
    }
}

/// LociEqualityObj
#[derive(Clone, Debug, PartialEq)]
pub struct LociEquality {
    /// nEqPos
    pub eq_pos: Position,
    /// nLeftLocus
    pub left_locus: Locus,
    /// nRightLocus
    pub right_locus: Locus,
}

impl LociEquality {
    /// LociEqualityObj.Init
    pub fn new(pos: Position, left_locus: Locus, right_locus: Locus) -> LociEquality {
        LociEquality {
            eq_pos: pos,
            left_locus,
            right_locus,
        }
    }
}

/// IdentifyRegistrationObj
#[derive(Clone, Debug, PartialEq)]
pub struct IdentifyRegistration {
    /// nIdentifyPos
    pub identify_pos: Position,
    /// nOriginPattern
    pub origin_pattern: Pattern,
    /// nNewPattern
    pub new_pattern: Pattern,
    /// nEqLociList (nil and empty are written alike)
    pub eq_loci_list: Vec<LociEquality>,
}

impl IdentifyRegistration {
    /// IdentifyRegistrationObj.Init (note the order: new pattern first)
    pub fn new(
        pos: Position,
        new_patt: Pattern,
        orig_patt: Pattern,
        eq_list: Vec<LociEquality>,
    ) -> IdentifyRegistration {
        IdentifyRegistration {
            identify_pos: pos,
            origin_pattern: orig_patt,
            new_pattern: new_patt,
            eq_loci_list: eq_list,
        }
    }
}

/// PropertyRegistrationObj and SethoodRegistrationObj.
#[derive(Clone, Debug, PartialEq)]
pub struct PropertyRegistration {
    /// nPropertyPos
    pub property_pos: Position,
    /// nPropertySort
    pub property_sort: PropertyKind,
    /// SethoodRegistrationObj.nSethoodType; None for a
    /// PropertyRegistrationObj
    pub sethood_type: Option<Type>,
    /// SethoodRegistrationObj.nJustification (nil after Init, set by the
    /// parser later)
    pub justification: Option<Justification>,
}

impl PropertyRegistration {
    /// PropertyRegistrationObj.Init
    pub fn new(pos: Position, kind: PropertyKind) -> PropertyRegistration {
        PropertyRegistration {
            property_pos: pos,
            property_sort: kind,
            sethood_type: None,
            justification: None,
        }
    }

    /// SethoodRegistrationObj.Init
    pub fn sethood_registration(
        pos: Position,
        kind: PropertyKind,
        ty: Type,
    ) -> PropertyRegistration {
        PropertyRegistration {
            property_pos: pos,
            property_sort: kind,
            sethood_type: Some(ty),
            justification: None,
        }
    }
}

/// ReduceRegistrationObj
#[derive(Clone, Debug, PartialEq)]
pub struct ReduceRegistration {
    /// nReducePos
    pub reduce_pos: Position,
    /// nOriginTerm
    pub origin_term: Term,
    /// nNewTerm
    pub new_term: Term,
}

impl ReduceRegistration {
    /// ReduceRegistrationObj.Init
    pub fn new(pos: Position, orig_term: Term, new_term: Term) -> ReduceRegistration {
        ReduceRegistration {
            reduce_pos: pos,
            origin_term: orig_term,
            new_term,
        }
    }
}

// The name tables of the interface of wsmarticle.pas, indexed by the
// ordinal of the enumeration.

/// BlockName
pub const BLOCK_NAME: [&[u8]; 10] = [
    b"Text-Proper",
    b"Now-Reasoning",
    b"Hereby-Reasoning",
    b"Proof",
    b"Definitional-Block",
    b"Notation-Block",
    b"Registration-Block",
    b"Case",
    b"Suppose",
    b"Scheme-Block",
];

/// ItemName (note 'canceled-pragmma', as in Pascal)
pub const ITEM_NAME: [&[u8]; 44] = [
    b"Incorrect-Item",
    b"Definition-Item",
    b"Scheme-Block-Item",
    b"Scheme-Head",
    b"Theorem-Item",
    b"Axiom-Item",
    b"Reservation",
    b"canceled-pragmma",
    b"Section-Pragma",
    b"Regular-Statement",
    b"Choice-Statement",
    b"Type-Changing-Statement",
    b"Private-Functor-Definition",
    b"Private-Predicate-Definition",
    b"Constant-Definition",
    b"Generalization",
    b"Loci-Declaration",
    b"Existential-Assumption",
    b"Exemplification",
    b"Per-Cases",
    b"Conclusion",
    b"Case-Block",
    b"Case-Head",
    b"Suppose-Head",
    b"Assumption",
    b"Correctness-Condition",
    b"Correctness",
    b"Property",
    b"Predicate-Definition",
    b"Functor-Definition",
    b"Mode-Definition",
    b"Attribute-Definition",
    b"Structure-Definition",
    b"Pred-Synonym",
    b"Pred-Antonym",
    b"Func-Synonym",
    b"Mode-Synonym",
    b"Attr-Synonym",
    b"Attr-Antonym",
    b"Cluster",
    b"Identify",
    b"Reduction",
    b"Property-Registration",
    b"Pragma",
];

/// ExpName
pub const EXP_NAME: [&[u8]; 6] = [
    b"Null-Expression",
    b"Type-Expression",
    b"Term-Expression",
    b"Formula-Expression",
    b"Reservation-Type",
    b"Adjective-Cluster",
];

/// SegmentKindName
pub const SEGMENT_KIND_NAME: [&[u8]; 2] = [
    b"Implicitly-Qualified-Segment",
    b"Explicitly-Qualified-Segment",
];

/// TypeName
pub const TYPE_NAME: [&[u8]; 5] = [
    b"Type-Error",
    b"Standard-Type",
    b"Struct-Type",
    b"Clustered-Type",
    b"ReservedDscr-Type",
];

/// TermName
pub const TERM_NAME: [&[u8]; 18] = [
    b"Term-Error",
    b"Placeholder-Term",
    b"Numeral-Term",
    b"Simple-Term",
    b"Private-Functor-Term",
    b"Infix-Term",
    b"Circumfix-Term",
    b"Aggregate-Term",
    b"Forgetful-Functor-Term",
    b"Internal-Forgetful-Functor-Term",
    b"Selector-Term",
    b"Internal-Selector-Term",
    b"Qualification-Term",
    b"Global-Choice-Term",
    b"Simple-Fraenkel-Term",
    b"Fraenkel-Term",
    b"it-Term",
    b"Exactly-Qualification-Term",
];

/// FormulaName
pub const FORMULA_NAME: [&[u8]; 18] = [
    b"Formula-Error",
    b"Thesis",
    b"Contradiction",
    b"RightSideOf-Predicative-Formula",
    b"Predicative-Formula",
    b"Multi-Predicative-Formula",
    b"Private-Predicate-Formula",
    b"Attributive-Formula",
    b"Qualifying-Formula",
    b"Universal-Quantifier-Formula",
    b"Existential-Quantifier-Formula",
    b"Negated-Formula",
    b"Conjunctive-Formula",
    b"Disjunctive-Formula",
    b"Conditional-Formula",
    b"Biconditional-Formula",
    b"FlexaryConjunctive-Formula",
    b"FlexaryDisjunctive-Formula",
];

/// AdjectiveSortName
pub const ADJECTIVE_SORT_NAME: [&[u8]; 2] = [b"NegatedAdjective", b"Adjective"];

/// ReferenceKindName
pub const REFERENCE_KIND_NAME: [&[u8]; 3] = [
    b"Local-Reference",
    b"Theorem-Reference",
    b"Definition-Reference",
];

/// InferenceName
pub const INFERENCE_NAME: [&[u8]; 5] = [
    b"Inference-Error",
    b"Straightforward-Justification",
    b"Scheme-Justification",
    b"Proof",
    b"SkippedProof",
];

/// RegularStatementName
pub const REGULAR_STATEMENT_NAME: [&[u8]; 3] = [
    b"Diffuse-Statement",
    b"Compact-Statement",
    b"Iterative-Equality",
];

/// ClusterRegistrationName
pub const CLUSTER_REGISTRATION_NAME: [&[u8]; 3] = [
    b"Existential-Registration",
    b"Conditional-Registration",
    b"Functorial-Registration",
];

/// ModeDefinitionSortName
pub const MODE_DEFINITION_SORT_NAME: [&[u8]; 2] = [b"Expandable-Mode", b"Standard-Mode"];

/// DefiningWayName
pub const DEFINING_WAY_NAME: [&[u8]; 3] = [b"No-Definiens", b"Means", b"Equals"];

/// DefiniensKindName
pub const DEFINIENS_KIND_NAME: [&[u8]; 2] = [b"Simple-Definiens", b"Conditional-Definiens"];

/// DefPatternName: array[itDefPred..itDefStruct]; use def_pattern_name.
pub const DEF_PATTERN_NAME: [&[u8]; 5] = [
    b"Predicate-Pattern",
    b"Functor-Pattern",
    b"Mode-Pattern",
    b"Attribute-Pattern",
    b"Structure-Pattern",
];

/// DefPatternName\[k] for k in itDefPred..itDefStruct.
pub fn def_pattern_name(k: ItemKind) -> &'static [u8] {
    DEF_PATTERN_NAME[k as usize - ItemKind::ItDefPred as usize]
}

/// FunctorPatternName
pub const FUNCTOR_PATTERN_NAME: [&[u8]; 2] =
    [b"Operation-Functor-Pattern", b"Bracket-Functor-Pattern"];

/// AssumptionKindName
pub const ASSUMPTION_KIND_NAME: [&[u8]; 3] = [
    b"Single-Assumption",
    b"Collective-Assumption",
    b"Existential-Assumption",
];

/// SchemeSegmentName
pub const SCHEME_SEGMENT_NAME: [&[u8]; 2] = [b"Predicate-Segment", b"Functor-Segment"];

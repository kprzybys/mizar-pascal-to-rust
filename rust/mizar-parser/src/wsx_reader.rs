// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the .wsx reader of base/wsmarticle.pas: InWSMizFileObj,
//! Read_WSMizArticle, InitWSLookupTables / DisposeWSLookupTables and the
//! Str2... look-ups. The routines are in the Pascal order and carry the
//! Pascal names; the tree is the one of wsm.rs, as the parser builds it.
//!
//! The reader keeps the scanner's global CurPos as `cur_pos`: Read_Item,
//! Read_Block and Read_TextProper set it, and items, justifications and
//! definitions are created at it. Its last value is returned by `read_wsx`.
//!
//! Where Pascal leaves a result undefined (no branch of an if-chain taken,
//! a pointer that is dereferenced later), the Rust reader panics; where it
//! stores nil in a field that the Rust tree has as a list, the list is
//! empty. See PORTING_NOTES.md ("The .wsx reader") for the quirks kept.
//!
//! The MSM stage (first_identification.pas) reads its .msx file with
//! MSInMizFileObj, a descendant that overrides some Read_ methods: with
//! `ms` set, these methods dispatch to its methods (`ms_read_...`, in
//! first_identification.rs).

use crate::abstract_syntax::{
    Adjective, AdjectiveSort, Formula, FormulaSort, QualifiedSegment, SegmentKind, Term, TermSort,
    Type, TypeSort, Variable,
};
use crate::mscanner::{CorrectnessKind, PropertyKind, CORRECTNESS_NAME, PROPERTY_NAME};
use crate::syntax::{BlockKind, ExpKind, ItemKind};
use crate::wsm::*;
use crate::xml::{XmlAttrKind as At, XmlElemKind as El, XML_ATTR_NAME, XML_ELEM_NAME};
use crate::xml_parser::{val_int, xml_to_str, ElementState, XmlParser};
use mizar_scanner::Position;
use std::cell::Cell;
use std::io;
use std::rc::Rc;

use ElementState::{EEnd, EStart};

/// One look-up table (an MSortedStrList of the names of an enumeration,
/// inserted in ordinal order). Insert does not insert a name equal to one
/// already there, and IndexOfStr gives the insertion index, i.e. the
/// position among the distinct names. No name table has duplicates, so
/// this is the ordinal.
struct StrLookupTable(Vec<&'static [u8]>);

impl StrLookupTable {
    fn init(names: &[&'static [u8]]) -> StrLookupTable {
        let mut t = Vec::new();
        for &n in names {
            if !t.contains(&n) {
                t.push(n);
            }
        }
        StrLookupTable(t)
    }

    /// IndexOfStr (-1 is None)
    fn index_of_str(&self, s: &[u8]) -> Option<usize> {
        self.0.iter().position(|&n| n == s)
    }
}

/// The look-up tables of InitWSLookupTables (globals in Pascal).
/// DisposeWSLookupTables is dropping them.
pub struct WsLookupTables {
    elem: StrLookupTable,
    attr: StrLookupTable,
    block: StrLookupTable,
    item: StrLookupTable,
    formula_kind: StrLookupTable,
    term_kind: StrLookupTable,
    pattern_kind: StrLookupTable,
    correctness_kind: StrLookupTable,
    property_kind: StrLookupTable,
}

/// InitWSLookupTables
pub fn init_ws_lookup_tables() -> WsLookupTables {
    WsLookupTables {
        elem: StrLookupTable::init(&XML_ELEM_NAME),
        attr: StrLookupTable::init(&XML_ATTR_NAME),
        block: StrLookupTable::init(&BLOCK_NAME),
        item: StrLookupTable::init(&ITEM_NAME),
        formula_kind: StrLookupTable::init(&FORMULA_NAME),
        term_kind: StrLookupTable::init(&TERM_NAME),
        pattern_kind: StrLookupTable::init(&DEF_PATTERN_NAME),
        correctness_kind: StrLookupTable::init(&CORRECTNESS_NAME),
        property_kind: StrLookupTable::init(&PROPERTY_NAME),
    }
}

impl WsLookupTables {
    /// Str2XMLElemKind (elUnknown if not found)
    pub fn str2_xml_elem_kind(&self, s: &[u8]) -> El {
        const ALL: [El; 48] = [
            El::ElUnknown,
            El::ElAdjective,
            El::ElAdjectiveCluster,
            El::ElArticleID,
            El::ElAncestors,
            El::ElArguments,
            El::ElBlock,
            El::ElConditions,
            El::ElCorrectnessConditions,
            El::ElDefiniens,
            El::ElDirective,
            El::ElEnviron,
            El::ElEquality,
            El::ElFieldSegment,
            El::ElFormat,
            El::ElFormats,
            El::ElIdent,
            El::ElItem,
            El::ElIterativeStep,
            El::ElLabel,
            El::ElLink,
            El::ElLoci,
            El::ElLociEquality,
            El::ElLocus,
            El::ElNegatedAdjective,
            El::ElPartialDefiniens,
            El::ElPriority,
            El::ElProposition,
            El::ElProvisionalFormulas,
            El::ElRedefine,
            El::ElRightCircumflexSymbol,
            El::ElSchematicVariables,
            El::ElScheme,
            El::ElSelector,
            El::ElSetMember,
            El::ElSkippedProof,
            El::ElSymbol,
            El::ElSymbolCount,
            El::ElSymbols,
            El::ElSubstitution,
            El::ElToken,
            El::ElTokens,
            El::ElTypeSpecification,
            El::ElTypeList,
            El::ElVariable,
            El::ElVariables,
            El::ElVocabularies,
            El::ElVocabulary,
        ];
        self.elem.index_of_str(s).map_or(El::ElUnknown, |i| ALL[i])
    }

    /// Str2XMLAttrKind (atUnknown if not found)
    pub fn str2_xml_attr_kind(&self, s: &[u8]) -> At {
        const ALL: [At; 39] = [
            At::AtUnknown,
            At::AtAid,
            At::AtArgNr,
            At::AtArticleId,
            At::AtArticleExt,
            At::AtCol,
            At::AtCondition,
            At::AtConstrNr,
            At::AtIdNr,
            At::AtInfinitive,
            At::AtKind,
            At::AtLabelNr,
            At::AtLeftArgNr,
            At::AtLine,
            At::AtMizfiles,
            At::AtName,
            At::AtNegated,
            At::AtNr,
            At::AtNumber,
            At::AtOrigin,
            At::AtPosLine,
            At::AtPosCol,
            At::AtPriority,
            At::AtProperty,
            At::AtRightSymbolNr,
            At::AtSchNr,
            At::AtSerialNr,
            At::AtShape,
            At::AtSpelling,
            At::AtSymbolNr,
            At::AtValue,
            At::AtVarNr,
            At::AtVarSort,
            At::AtX,
            At::AtX1,
            At::AtX2,
            At::AtY,
            At::AtY1,
            At::AtY2,
        ];
        self.attr.index_of_str(s).map_or(At::AtUnknown, |i| ALL[i])
    }

    /// Str2BlockKind (blMain if not found)
    pub fn str2_block_kind(&self, s: &[u8]) -> BlockKind {
        self.block
            .index_of_str(s)
            .map_or(BlockKind::BlMain, |i| BlockKind::ALL[i])
    }

    /// Str2ItemKind (itIncorrItem if not found)
    pub fn str2_item_kind(&self, s: &[u8]) -> ItemKind {
        self.item
            .index_of_str(s)
            .map_or(ItemKind::ItIncorrItem, |i| ItemKind::ALL[i])
    }

    /// Str2PatterenKind (itIncorrItem if not found)
    pub fn str2_pattern_kind(&self, s: &[u8]) -> ItemKind {
        self.pattern_kind
            .index_of_str(s)
            .map_or(ItemKind::ItIncorrItem, |i| {
                ItemKind::ALL[ItemKind::ItDefPred as usize + i]
            })
    }

    /// Str2FormulaKind (wsErrorFormula if not found)
    pub fn str2_formula_kind(&self, s: &[u8]) -> FormulaSort {
        self.formula_kind
            .index_of_str(s)
            .map_or(FormulaSort::WsErrorFormula, |i| FormulaSort::ALL[i])
    }

    /// Str2TermKind (wsErrorTerm if not found)
    pub fn str2_term_kind(&self, s: &[u8]) -> TermSort {
        self.term_kind
            .index_of_str(s)
            .map_or(TermSort::WsErrorTerm, |i| TermSort::ALL[i])
    }

    /// Str2PropertyKind. Not found leaves the Pascal result undefined;
    /// here it panics.
    pub fn str2_property_kind(&self, s: &[u8]) -> PropertyKind {
        match self.property_kind.index_of_str(s) {
            Some(i) => PropertyKind::ALL[i],
            None => panic!(
                "Str2PropertyKind: unknown property {}",
                String::from_utf8_lossy(s)
            ),
        }
    }

    /// Str2CorrectnessKind. Not found leaves the Pascal result undefined;
    /// here it panics.
    pub fn str2_correctness_kind(&self, s: &[u8]) -> CorrectnessKind {
        match self.correctness_kind.index_of_str(s) {
            Some(i) => CorrectnessKind::ALL[i],
            None => panic!(
                "Str2CorrectnessKind: unknown condition {}",
                String::from_utf8_lossy(s)
            ),
        }
    }
}

/// The nil justification of a CorrectnessCondition(s)Obj created by
/// Read_ItemContentsAttr, until Read_ItemContents reads it. The Rust tree
/// has no nil justification; this stands for it (see PORTING_NOTES.md).
fn nil_justification(pos: Position) -> Justification {
    Justification::new(InferenceKind::InfError, pos)
}

fn at(a: At) -> &'static [u8] {
    a.name()
}

fn el(e: El) -> &'static [u8] {
    e.name()
}

/// InWSMizFileObj: the .wsx reader.
pub struct InWsMizFile {
    /// The XML input (the XMLInStreamObj ancestor).
    pub p: XmlParser,
    /// The look-up tables (globals in Pascal).
    pub tables: WsLookupTables,
    /// The scanner's global CurPos, shared with the panic hook of the stage.
    pub cur_pos: Rc<Cell<Position>>,
    /// An MSInMizFileObj (the .msx reader)
    pub ms: bool,
    /// The article being read (its block and item arenas).
    tree: WsTextProper,
}

impl InWsMizFile {
    /// InWSMizFileObj.OpenFile on the contents of the file
    /// (nDisplayInformationOnScreen is false; the display is not ported).
    pub fn open(data: Vec<u8>, tables: WsLookupTables, cur_pos: Position) -> InWsMizFile {
        InWsMizFile {
            p: XmlParser::init_parsing(data),
            tables,
            cur_pos: Rc::new(Cell::new(cur_pos)),
            ms: false,
            tree: WsTextProper::new(b"", b"", Position::default()),
        }
    }

    pub(crate) fn next(&mut self) {
        self.p.next_element_state();
    }

    pub(crate) fn state(&self) -> ElementState {
        self.p.state
    }

    pub(crate) fn el_is(&self, name: &[u8]) -> bool {
        self.p.el_name == name
    }

    pub(crate) fn int_attr(&self, a: At) -> i32 {
        self.p.get_int_attr(at(a))
    }

    /// InWSMizFileObj.GetAttrValue ('' if missing)
    pub fn get_attr_value(&self, attr_name: &[u8]) -> Vec<u8> {
        self.p
            .attr_object_of(attr_name)
            .map_or_else(Vec::new, |v| v.to_vec())
    }

    /// InWSMizFileObj.GetAttrPos: line and col, 1,1 unless both present.
    pub fn get_attr_pos(&self) -> Position {
        let mut result = Position { line: 1, col: 1 };
        let line = self.p.attr_object_of(at(At::AtLine));
        let col = self.p.attr_object_of(at(At::AtCol));
        if let (Some(line), Some(col)) = (line, col) {
            result.line = val_int(line);
            result.col = val_int(col);
        }
        result
    }

    /// Read_TermList
    pub fn read_term_list(&mut self) -> Vec<Term> {
        let mut result = Vec::new();
        while self.state() != EEnd {
            result.push(self.read_term());
        }
        result
    }

    /// Read_Adjective
    pub fn read_adjective(&mut self) -> Adjective {
        if self.el_is(ADJECTIVE_SORT_NAME[AdjectiveSort::WsAdjective as usize]) {
            let pos = self.get_attr_pos();
            let attr_nr = self.int_attr(At::AtNr);
            self.next();
            let result = Adjective::new(pos, attr_nr, self.read_term_list());
            self.next();
            result
        } else {
            let pos = self.get_attr_pos();
            self.next();
            let result = Adjective::negated_adjective(pos, self.read_adjective());
            self.next();
            result
        }
    }

    /// Read_AdjectiveList
    pub fn read_adjective_list(&mut self) -> Vec<Adjective> {
        let mut result = Vec::new();
        self.next();
        while self.state() != EEnd {
            result.push(self.read_adjective());
        }
        self.next();
        result
    }

    /// Read_Type
    pub fn read_type(&mut self) -> Type {
        // MSInMizFileObj.Read_Type reads a ReservedDscr-Type element as an
        // MSReservedDscrTypeObj, which is not a `Type` here; the .msx
        // writer puts such elements only in the type list of a
        // reservation, which `ms_read_reservation_segment` reads.
        assert!(
            !(self.ms && self.el_is(TYPE_NAME[TypeSort::WsReservedDscrType as usize])),
            "an MSReservedDscrTypeObj where a type expression is expected"
        );
        if self.el_is(TYPE_NAME[TypeSort::WsStandardType as usize]) {
            let pos = self.get_attr_pos();
            let mode_symbol = self.int_attr(At::AtNr);
            self.next();
            let result = Type::standard_type(pos, mode_symbol, self.read_term_list());
            self.next();
            result
        } else if self.el_is(TYPE_NAME[TypeSort::WsStructureType as usize]) {
            let pos = self.get_attr_pos();
            let mode_symbol = self.int_attr(At::AtNr);
            self.next();
            let result = Type::struct_type(pos, mode_symbol, self.read_term_list());
            self.next();
            result
        } else if self.el_is(TYPE_NAME[TypeSort::WsClusteredType as usize]) {
            let pos = self.get_attr_pos();
            self.next();
            let list = self.read_adjective_list();
            let result = Type::clustered_type(pos, list, self.read_type());
            self.next();
            result
        } else {
            // wsErrorType
            let pos = self.get_attr_pos();
            self.next();
            let result = Type::incorrect_type(pos);
            self.next();
            result
        }
    }

    /// Read_Variable
    pub fn read_variable(&mut self) -> Variable {
        if self.ms {
            return self.ms_read_variable();
        }
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        self.next();
        let result = Variable::new(pos, nr);
        self.next();
        result
    }

    /// Read_ImplicitlyQualifiedSegment
    pub fn read_implicitly_qualified_segment(&mut self) -> QualifiedSegment {
        if self.ms {
            return self.ms_read_implicitly_qualified_segment();
        }
        let pos = self.get_attr_pos();
        self.next();
        let result = QualifiedSegment::implicitly_qualified(pos, self.read_variable());
        self.next();
        result
    }

    /// Read_VariableSegment. Neither segment name leaves the Pascal result
    /// undefined; here it panics.
    pub fn read_variable_segment(&mut self) -> QualifiedSegment {
        if self.el_is(SEGMENT_KIND_NAME[SegmentKind::IkImplQualifiedSegm as usize]) {
            self.read_implicitly_qualified_segment()
        } else if self.el_is(SEGMENT_KIND_NAME[SegmentKind::IkExplQualifiedSegm as usize]) {
            let pos = self.get_attr_pos();
            self.next();
            let mut list = Vec::new();
            self.next(); // elVariables
            while self.state() == EStart && self.el_is(el(El::ElVariable)) {
                list.push(self.read_variable());
            }
            self.next();
            let result = QualifiedSegment::explicitly_qualified(pos, list, self.read_type());
            self.next();
            result
        } else {
            panic!(
                "Read_VariableSegment: undefined result for {}",
                String::from_utf8_lossy(&self.p.el_name)
            )
        }
    }

    /// Read_PrivatePredicativeFormula
    pub fn read_private_predicative_formula(&mut self) -> Formula {
        if self.ms {
            return self.ms_read_private_predicative_formula();
        }
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        self.next();
        let result = Formula::private_predicative_formula(pos, nr, self.read_term_list());
        self.next();
        result
    }

    /// Read_Formula
    pub fn read_formula(&mut self) -> Formula {
        use FormulaSort::*;
        type Binary = fn(Position, Formula, Formula) -> Formula;
        let kind = self.tables.str2_formula_kind(&self.p.el_name);
        let binary: Option<Binary> = match kind {
            WsConjunctiveFormula => Some(Formula::conjunctive_formula),
            WsDisjunctiveFormula => Some(Formula::disjunctive_formula),
            WsConditionalFormula => Some(Formula::conditional_formula),
            WsBiconditionalFormula => Some(Formula::biconditional_formula),
            WsFlexaryConjunctiveFormula => Some(Formula::flexary_conjunctive_formula),
            WsFlexaryDisjunctiveFormula => Some(Formula::flexary_disjunctive_formula),
            _ => None,
        };
        if let Some(init) = binary {
            let pos = self.get_attr_pos();
            self.next();
            let frm = self.read_formula();
            let result = init(pos, frm, self.read_formula());
            self.next();
            return result;
        }
        match kind {
            WsNegatedFormula => {
                let pos = self.get_attr_pos();
                self.next();
                let result = Formula::negative_formula(pos, self.read_formula());
                self.next();
                result
            }
            WsPredicativeFormula => {
                let pos = self.get_attr_pos();
                let nr = self.int_attr(At::AtNr);
                self.next();
                self.next(); // Arguments
                let list = self.read_term_list();
                self.next(); // Arguments
                self.next(); // Arguments
                let result = Formula::predicative_formula(pos, nr, list, self.read_term_list());
                self.next();
                self.next();
                result
            }
            WsRightSideOfPredicativeFormula => {
                let pos = self.get_attr_pos();
                let nr = self.int_attr(At::AtNr);
                self.next();
                self.next(); // Arguments
                let result =
                    Formula::right_side_of_predicative_formula(pos, nr, self.read_term_list());
                self.next();
                self.next();
                result
            }
            WsMultiPredicativeFormula => {
                let pos = self.get_attr_pos();
                self.next();
                let mut list = Vec::new();
                while self.state() != EEnd {
                    list.push(self.read_formula());
                }
                let result = Formula::multi_predicative_formula(pos, list);
                self.next();
                result
            }
            WsPrivatePredicateFormula => self.read_private_predicative_formula(),
            WsAttributiveFormula => {
                let pos = self.get_attr_pos();
                self.next();
                let trm = self.read_term();
                let result = Formula::attributive_formula(pos, trm, self.read_adjective_list());
                self.next();
                result
            }
            WsQualifyingFormula => {
                let pos = self.get_attr_pos();
                self.next();
                let trm = self.read_term();
                let result = Formula::qualifying_formula(pos, trm, self.read_type());
                self.next();
                result
            }
            WsUniversalFormula => {
                let pos = self.get_attr_pos();
                self.next();
                let sgm = self.read_variable_segment();
                let result = Formula::universal_formula(pos, sgm, self.read_formula());
                self.next();
                result
            }
            WsExistentialFormula => {
                let pos = self.get_attr_pos();
                self.next();
                let sgm = self.read_variable_segment();
                let result = Formula::existential_formula(pos, sgm, self.read_formula());
                self.next();
                result
            }
            WsContradiction => {
                let pos = self.get_attr_pos();
                self.next();
                let result = Formula::contradiction_formula(pos);
                self.next();
                result
            }
            WsThesis => {
                let pos = self.get_attr_pos();
                self.next();
                let result = Formula::thesis_formula(pos);
                self.next();
                result
            }
            WsErrorFormula => {
                let pos = self.get_attr_pos();
                self.next();
                let result = Formula::incorrect_formula(pos);
                self.next();
                result
            }
            WsConjunctiveFormula
            | WsDisjunctiveFormula
            | WsConditionalFormula
            | WsBiconditionalFormula
            | WsFlexaryConjunctiveFormula
            | WsFlexaryDisjunctiveFormula => unreachable!(),
        }
    }

    /// Read_SimpleTerm
    pub fn read_simple_term(&mut self) -> Term {
        if self.ms {
            return self.ms_read_simple_term();
        }
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        self.next();
        let result = Term::simple_term(pos, nr);
        self.next();
        result
    }

    /// Read_PrivateFunctorTerm
    pub fn read_private_functor_term(&mut self) -> Term {
        if self.ms {
            return self.ms_read_private_functor_term();
        }
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        self.next();
        let result = Term::private_functor_term(pos, nr, self.read_term_list());
        self.next();
        result
    }

    /// Read_InternalSelectorTerm
    pub fn read_internal_selector_term(&mut self) -> Term {
        if self.ms {
            return self.ms_read_internal_selector_term();
        }
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtNr);
        self.next();
        let result = Term::internal_selector_term(pos, nr);
        self.next();
        result
    }

    /// The segments of a Fraenkel term (a loop of Read_Term).
    fn read_postqualification(&mut self) -> Vec<QualifiedSegment> {
        let mut list = Vec::new();
        while self.state() == EStart
            && (self.el_is(SEGMENT_KIND_NAME[SegmentKind::IkImplQualifiedSegm as usize])
                || self.el_is(SEGMENT_KIND_NAME[SegmentKind::IkExplQualifiedSegm as usize]))
        {
            list.push(self.read_variable_segment());
        }
        list
    }

    /// Read_Term
    pub fn read_term(&mut self) -> Term {
        use TermSort::*;
        match self.tables.str2_term_kind(&self.p.el_name) {
            WsPlaceholderTerm => {
                let pos = self.get_attr_pos();
                let nr = self.int_attr(At::AtNr);
                self.next();
                let result = Term::placeholder_term(pos, nr);
                self.next();
                result
            }
            WsSimpleTerm => self.read_simple_term(),
            WsNumeralTerm => {
                let pos = self.get_attr_pos();
                let nr = self.int_attr(At::AtNumber);
                self.next();
                let result = Term::numeral_term(pos, nr);
                self.next();
                result
            }
            WsInfixTerm => {
                let pos = self.get_attr_pos();
                let nr = self.int_attr(At::AtNr);
                self.next();
                self.next(); // Arguments
                let list = self.read_term_list();
                self.next(); // Arguments
                self.next(); // Arguments
                let result = Term::infix_term(pos, nr, list, self.read_term_list());
                self.next();
                self.next();
                result
            }
            WsCircumfixTerm => {
                let pos = self.get_attr_pos();
                let nr = self.int_attr(At::AtNr);
                self.next();
                self.next();
                let r_nr = self.int_attr(At::AtNr);
                let _r_pos = self.get_attr_pos();
                self.next();
                let result = Term::circumfix_term(pos, nr, r_nr, self.read_term_list());
                self.next();
                result
            }
            WsPrivateFunctorTerm => self.read_private_functor_term(),
            WsAggregateTerm => {
                let pos = self.get_attr_pos();
                let nr = self.int_attr(At::AtNr);
                self.next();
                let result = Term::aggregate_term(pos, nr, self.read_term_list());
                self.next();
                result
            }
            WsSelectorTerm => {
                let pos = self.get_attr_pos();
                let nr = self.int_attr(At::AtNr);
                self.next();
                let result = Term::selector_term(pos, nr, self.read_term());
                self.next();
                result
            }
            WsInternalSelectorTerm => self.read_internal_selector_term(),
            WsForgetfulFunctorTerm => {
                let pos = self.get_attr_pos();
                let nr = self.int_attr(At::AtNr);
                self.next();
                let result = Term::forgetful_functor_term(pos, nr, self.read_term());
                self.next();
                result
            }
            WsInternalForgetfulFunctorTerm => {
                let pos = self.get_attr_pos();
                let nr = self.int_attr(At::AtNr);
                self.next();
                let result = Term::internal_forgetful_functor_term(pos, nr);
                self.next();
                result
            }
            WsFraenkelTerm => {
                let pos = self.get_attr_pos();
                self.next();
                let list = self.read_postqualification();
                let trm = self.read_term();
                let result = Term::fraenkel_term(pos, list, trm, self.read_formula());
                self.next();
                result
            }
            WsSimpleFraenkelTerm => {
                let pos = self.get_attr_pos();
                self.next();
                let list = self.read_postqualification();
                let trm = self.read_term();
                let result = Term::simple_fraenkel_term(pos, list, trm);
                self.next();
                result
            }
            WsQualificationTerm => {
                let pos = self.get_attr_pos();
                self.next();
                let trm = self.read_term();
                let result = Term::qualified_term(pos, trm, self.read_type());
                self.next();
                result
            }
            WsExactlyTerm => {
                let pos = self.get_attr_pos();
                self.next();
                let result = Term::exactly_term(pos, self.read_term());
                self.next();
                result
            }
            WsGlobalChoiceTerm => {
                let pos = self.get_attr_pos();
                self.next();
                let result = Term::choice_term(pos, self.read_type());
                self.next();
                result
            }
            WsItTerm => {
                let pos = self.get_attr_pos();
                self.next();
                let result = Term::it_term(pos);
                self.next();
                result
            }
            WsErrorTerm => {
                let pos = self.get_attr_pos();
                self.next();
                let result = Term::incorrect_term(pos);
                self.next();
                result
            }
        }
    }

    /// Read_TypeList
    pub fn read_type_list(&mut self) -> Vec<Type> {
        self.next();
        let mut result = Vec::new();
        while self.state() != EEnd {
            result.push(self.read_type());
        }
        self.next();
        result
    }

    /// Read_Locus
    pub fn read_locus(&mut self) -> Locus {
        if self.ms {
            return self.ms_read_locus();
        }
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        self.next();
        let result = Locus::new(pos, nr);
        self.next();
        result
    }

    /// Read_Loci
    pub fn read_loci(&mut self) -> Vec<Locus> {
        self.next();
        let mut result = Vec::new();
        while self.state() != EEnd {
            result.push(self.read_locus());
        }
        self.next();
        result
    }

    /// Read_ModePattern
    pub fn read_mode_pattern(&mut self) -> Pattern {
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtNr);
        self.next();
        let result = Pattern::mode_pattern(pos, nr, self.read_loci());
        self.next();
        result
    }

    /// Read_AttributePattern
    pub fn read_attribute_pattern(&mut self) -> Pattern {
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtNr);
        self.next();
        let arg = self.read_locus();
        let result = Pattern::attribute_pattern(pos, arg, nr, self.read_loci());
        self.next();
        result
    }

    /// Read_FunctorPattern. None where the Pascal result is undefined (not
    /// at a start tag, or neither functor pattern name).
    pub fn read_functor_pattern(&mut self) -> Option<Pattern> {
        if self.state() != EStart {
            return None;
        }
        if self.el_is(FUNCTOR_PATTERN_NAME[FunctorSort::InfixFunctor as usize]) {
            let pos = self.get_attr_pos();
            let nr = self.int_attr(At::AtNr);
            self.next();
            let args = self.read_loci();
            let result = Pattern::infix_functor_pattern(pos, args, nr, self.read_loci());
            self.next();
            Some(result)
        } else if self.el_is(FUNCTOR_PATTERN_NAME[FunctorSort::CircumfixFunctor as usize]) {
            let pos = self.get_attr_pos();
            let nr = self.int_attr(At::AtNr);
            self.next();
            let r_nr = self.int_attr(At::AtNr);
            self.next();
            self.next();
            let result = Pattern::circumfix_functor_pattern(pos, nr, r_nr, self.read_loci());
            self.next();
            Some(result)
        } else {
            None
        }
    }

    /// Read_PredicatePattern
    pub fn read_predicate_pattern(&mut self) -> Pattern {
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtNr);
        self.next();
        let args = self.read_loci();
        let result = Pattern::predicate_pattern(pos, args, nr, self.read_loci());
        self.next();
        result
    }

    /// Read_Pattern. None for nil (and for an undefined functor pattern).
    pub fn read_pattern(&mut self) -> Option<Pattern> {
        match self.tables.str2_pattern_kind(&self.p.el_name) {
            ItemKind::ItDefPred => Some(self.read_predicate_pattern()),
            ItemKind::ItDefFunc => self.read_functor_pattern(),
            ItemKind::ItDefMode => Some(self.read_mode_pattern()),
            ItemKind::ItDefAttr => Some(self.read_attribute_pattern()),
            _ => {
                if self.el_is(FUNCTOR_PATTERN_NAME[FunctorSort::InfixFunctor as usize])
                    || self.el_is(FUNCTOR_PATTERN_NAME[FunctorSort::CircumfixFunctor as usize])
                {
                    self.read_functor_pattern()
                } else {
                    None
                }
            }
        }
    }

    /// The definiens expression: a term if the shape is Term-Expression,
    /// else a formula.
    fn read_def_expression(&mut self, shape: &[u8]) -> DefExpression {
        let mut exp_kind = ExpKind::ExFormula;
        if shape == EXP_NAME[ExpKind::ExTerm as usize] {
            exp_kind = ExpKind::ExTerm;
        }
        let expr = match exp_kind {
            ExpKind::ExTerm => DefExpr::Term(self.read_term()),
            _ => DefExpr::Formula(self.read_formula()),
        };
        DefExpression::new(exp_kind, expr)
    }

    /// Read_Definiens
    pub fn read_definiens(&mut self) -> Option<Definiens> {
        if !(self.state() == EStart && self.el_is(el(El::ElDefiniens))) {
            return None;
        }
        let pos = self.get_attr_pos();
        let kind = self.p.get_attr(at(At::AtKind));
        let shape = self.p.get_attr(at(At::AtShape));
        self.next();
        let lab = self.read_label();
        let result = if kind == DEFINIENS_KIND_NAME[DefiniensSort::SimpleDefiniens as usize] {
            let expr = self.read_def_expression(&shape);
            Definiens::simple_definiens(pos, lab, expr)
        } else {
            let mut list = Vec::new();
            while self.state() == EStart && self.el_is(el(El::ElPartialDefiniens)) {
                self.next();
                let expr = self.read_def_expression(&shape);
                list.push(PartDef::new(expr, self.read_formula()));
                self.next();
            }
            let mut otherwise = None;
            if self.state() != EEnd {
                otherwise = Some(self.read_def_expression(&shape));
            }
            Definiens::conditional_definiens(pos, lab, list, otherwise)
        };
        self.next();
        Some(result)
    }

    /// Read_Label
    pub fn read_label(&mut self) -> Option<Label> {
        if self.ms {
            return self.ms_read_label();
        }
        if self.state() == EStart && self.el_is(el(El::ElLabel)) {
            let lab_id = self.int_attr(At::AtIdNr);
            let lab_pos = self.get_attr_pos();
            self.next();
            self.next();
            Some(Label::new(lab_id, lab_pos))
        } else {
            None
        }
    }

    /// Read_Proposition. Quirk kept: the sentence position (lPos) is never
    /// assigned; Pascal stores an uninitialized local, here the default
    /// position 0,0. The writer does not write it.
    pub fn read_proposition(&mut self) -> Proposition {
        let pos = Position::default();
        self.next();
        let lab = self.read_label();
        let result = Proposition::new(lab, self.read_formula(), pos);
        self.next();
        result
    }

    /// Read_LocalReference
    pub fn read_local_reference(&mut self) -> Reference {
        if self.ms {
            return self.ms_read_local_reference();
        }
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        self.next();
        self.next();
        Reference::local_reference(nr, pos)
    }

    /// Read_References. Quirk kept: an element of another name is never
    /// consumed (endless loop).
    pub fn read_references(&mut self) -> Vec<Reference> {
        let mut result = Vec::new();
        while self.state() != EEnd {
            if self.el_is(REFERENCE_KIND_NAME[ReferenceKind::LocalReference as usize]) {
                result.push(self.read_local_reference());
            } else if self.el_is(REFERENCE_KIND_NAME[ReferenceKind::TheoremReference as usize]) {
                let pos = self.get_attr_pos();
                let file_nr = self.int_attr(At::AtNr);
                let nr = self.int_attr(At::AtNumber);
                self.next();
                self.next();
                result.push(Reference::theorem_reference(file_nr, nr, pos));
            } else if self.el_is(REFERENCE_KIND_NAME[ReferenceKind::DefinitionReference as usize]) {
                let pos = self.get_attr_pos();
                let file_nr = self.int_attr(At::AtNr);
                let nr = self.int_attr(At::AtNumber);
                self.next();
                self.next();
                result.push(Reference::definition_reference(file_nr, nr, pos));
            }
        }
        result
    }

    /// Read_ReservationSegment
    pub fn read_reservation_segment(&mut self) -> ReservationSegment {
        if self.ms {
            return self.ms_read_reservation_segment();
        }
        let mut list = Vec::new();
        self.next(); // elVariables
        while self.state() == EStart && self.el_is(el(El::ElVariable)) {
            list.push(self.read_variable());
        }
        self.next();
        ReservationSegment::new(list, self.read_type())
    }

    /// Read_SchemeNameInSchemeHead: the identifier number and the
    /// position of the SchemeObj it creates (with nil parameters,
    /// premises and conclusion, filled in by Read_ItemContents), and the
    /// nSchemeNr of an MSSchemeObj (MSInMizFileObj).
    pub fn read_scheme_name_in_scheme_head(&mut self) -> (i32, Position, Option<i32>) {
        if self.ms {
            return self.ms_read_scheme_name_in_scheme_head();
        }
        let pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtIdNr);
        (nr, pos, None)
    }

    /// Read_CompactStatement
    pub fn read_compact_statement(&mut self) -> CompactStatement {
        let prop = self.read_proposition();
        CompactStatement::new(prop, self.read_justification())
    }

    /// Read_StraightforwardJustification. Quirk kept: Link is recognised
    /// by nElName alone, also when the justification element is empty
    /// (nState = eEnd, nElName still the justification's name).
    pub fn read_straightforward_justification(&mut self) -> Justification {
        if self.ms {
            return self.ms_read_straightforward_justification();
        }
        let pos = self.get_attr_pos();
        self.next();
        let mut linked = false;
        let mut link_pos = pos;
        if self.el_is(el(El::ElLink)) {
            linked = true;
            link_pos = self.get_attr_pos();
            self.next();
            self.next();
        }
        let mut result = Justification::straightforward(pos, linked, link_pos);
        *result.references_mut() = self.read_references();
        self.next();
        result
    }

    /// Read_SchemeJustification
    pub fn read_scheme_justification(&mut self) -> Justification {
        if self.ms {
            return self.ms_read_scheme_justification();
        }
        let inf_pos = self.get_attr_pos();
        let nr = self.int_attr(At::AtNr);
        let id_nr = self.int_attr(At::AtIdNr);
        let pos = Position {
            line: self.int_attr(At::AtPosLine),
            col: self.int_attr(At::AtPosCol),
        };
        self.next();
        let mut result = Justification::scheme(inf_pos, nr, id_nr);
        if let JustificationBody::Scheme { scheme_inf_pos, .. } = &mut result.body {
            *scheme_inf_pos = pos;
        }
        *result.references_mut() = self.read_references();
        self.next();
        result
    }

    /// Read_Justification. Any other element (a Block) is a proof at
    /// CurPos, which consumes nothing. Not at a start tag the Pascal
    /// result is undefined; here it panics.
    pub fn read_justification(&mut self) -> Justification {
        assert!(
            self.state() == EStart,
            "Read_Justification: undefined result at an end tag"
        );
        if self.el_is(INFERENCE_NAME[InferenceKind::InfStraightforwardJustification as usize]) {
            self.read_straightforward_justification()
        } else if self.el_is(INFERENCE_NAME[InferenceKind::InfSchemeJustification as usize]) {
            self.read_scheme_justification()
        } else if self.el_is(INFERENCE_NAME[InferenceKind::InfError as usize]) {
            let pos = self.get_attr_pos();
            self.next();
            let result = Justification::new(InferenceKind::InfError, pos);
            self.next();
            result
        } else if self.el_is(INFERENCE_NAME[InferenceKind::InfSkippedProof as usize]) {
            let pos = self.get_attr_pos();
            self.next();
            let result = Justification::new(InferenceKind::InfSkippedProof, pos);
            self.next();
            result
        } else {
            Justification::new(InferenceKind::InfProof, self.cur_pos.get())
        }
    }

    /// Read_RegularStatement. An unknown shape leaves the Pascal result
    /// undefined; here it panics.
    pub fn read_regular_statement(&mut self, shape: &[u8]) -> RegularStatement {
        if shape == REGULAR_STATEMENT_NAME[RegularStatementKind::StDiffuseStatement as usize] {
            let lab = self.read_label();
            RegularStatement::diffuse_statement(lab, RegularStatementKind::StDiffuseStatement)
        } else if shape == REGULAR_STATEMENT_NAME[RegularStatementKind::StCompactStatement as usize]
        {
            RegularStatement::Compact(self.read_compact_statement())
        } else if shape
            == REGULAR_STATEMENT_NAME[RegularStatementKind::StIterativeEquality as usize]
        {
            let c_stm = self.read_compact_statement();
            let mut result = IterativeEquality::new(c_stm.prop, c_stm.justification, Vec::new());
            while self.state() == EStart && self.el_is(el(El::ElIterativeStep)) {
                let pos = self.get_attr_pos();
                self.next();
                let trm = self.read_term();
                result
                    .iter_steps
                    .push(IterativeStep::new(pos, trm, self.read_justification()));
                self.next();
            }
            RegularStatement::IterativeEquality(result)
        } else {
            panic!(
                "Read_RegularStatement: undefined result for shape {}",
                String::from_utf8_lossy(shape)
            )
        }
    }

    /// Read_ItemContentsAttr: the shape attribute of the item (or ''), and
    /// the content of itCorrCond, itCorrectness and itPragma items.
    pub fn read_item_contents_attr(&mut self, item: &mut WsItem) -> Vec<u8> {
        let mut shape = Vec::new();
        match item.item_kind {
            ItemKind::ItConclusion | ItemKind::ItRegularStatement | ItemKind::ItDefFunc => {
                shape = self.p.get_attr(at(At::AtShape));
            }
            ItemKind::ItCorrCond => {
                let kind = self
                    .tables
                    .str2_correctness_kind(&self.p.get_attr(at(At::AtCondition)));
                item.content = Some(ItemContent::CorrectnessCondition(Box::new(
                    CorrectnessCondition::new(
                        self.cur_pos.get(),
                        kind,
                        nil_justification(self.cur_pos.get()),
                    ),
                )));
            }
            ItemKind::ItCorrectness => {
                item.content = Some(ItemContent::CorrectnessConditions(Box::new(
                    CorrectnessConditions::new(
                        self.cur_pos.get(),
                        CorrectnessConditionsSet::new(),
                        nil_justification(self.cur_pos.get()),
                    ),
                )));
            }
            ItemKind::ItProperty | ItemKind::ItPropertyRegistration => {
                shape = self.p.get_attr(at(At::AtProperty));
            }
            ItemKind::ItPragma => {
                item.content = Some(ItemContent::Pragma(Pragma::new(&xml_to_str(
                    &self.p.get_attr(at(At::AtSpelling)),
                ))));
            }
            _ => {}
        }
        shape
    }

    /// The variables of a scheme segment (in its Variables element).
    fn read_segment_variables(&mut self) -> Vec<Variable> {
        let mut vars = Vec::new();
        self.next(); // elVariables
        while self.state() == EStart && self.el_is(el(El::ElVariable)) {
            vars.push(self.read_variable());
        }
        self.next();
        vars
    }

    /// The Redefine element of a definition.
    fn read_redefinition(&mut self) -> bool {
        let mut redefinition = false;
        if self.state() == EStart && self.el_is(el(El::ElRedefine)) {
            self.next();
            self.next();
            redefinition = true;
        }
        redefinition
    }

    /// The optional Type-Specification element.
    fn read_type_specification(&mut self) -> Option<Type> {
        let mut ty = None;
        if self.state() == EStart && self.el_is(el(El::ElTypeSpecification)) {
            self.next();
            ty = Some(self.read_type());
            self.next();
        }
        ty
    }

    /// The propositions of a Conditions element (loop of Read_Proposition).
    fn read_propositions(&mut self) -> Vec<Proposition> {
        let mut conds = Vec::new();
        while self.state() == EStart && self.el_is(el(El::ElProposition)) {
            conds.push(self.read_proposition());
        }
        conds
    }

    /// Read_ItemContents
    pub fn read_item_contents(&mut self, item: &mut WsItem, shape: &[u8]) {
        let mut pos = self.cur_pos.get();
        let pattern_missing = || -> ! { panic!("Read_Pattern: nil or undefined pattern") };
        match item.item_kind {
            ItemKind::ItSchemeHead => {
                let (id_nr, sch_pos, ms_scheme_nr) = self.read_scheme_name_in_scheme_head();
                self.next();
                self.next();
                self.next(); // elSchematicVariables
                let mut list = Vec::new();
                while self.state() == EStart
                    && (self
                        .el_is(SCHEME_SEGMENT_NAME[SchemeSegmentKind::PredicateSegment as usize])
                        || self
                            .el_is(SCHEME_SEGMENT_NAME[SchemeSegmentKind::FunctorSegment as usize]))
                {
                    if self.el_is(SCHEME_SEGMENT_NAME[SchemeSegmentKind::PredicateSegment as usize])
                    {
                        pos = self.get_attr_pos();
                        self.next();
                        let vars = self.read_segment_variables();
                        list.push(SchemeSegment::new(
                            pos,
                            SchemeSegmentKind::PredicateSegment,
                            vars,
                            self.read_type_list(),
                        ));
                        self.next();
                    } else {
                        pos = self.get_attr_pos();
                        self.next();
                        let vars = self.read_segment_variables();
                        let typs = self.read_type_list();
                        self.next();
                        list.push(SchemeSegment::functor_segment(
                            pos,
                            vars,
                            typs,
                            self.read_type(),
                        ));
                        self.next();
                        self.next();
                    }
                }
                self.next(); // elSchematicVariables
                let conclusion = self.read_formula();
                let mut conds = Vec::new();
                if self.state() == EStart && self.el_is(el(El::ElProvisionalFormulas)) {
                    self.next();
                    conds = self.read_propositions();
                    self.next();
                }
                let mut sch = Scheme::new(id_nr, sch_pos, list, conds, conclusion);
                sch.ms_scheme_nr = ms_scheme_nr;
                item.content = Some(ItemContent::Scheme(Box::new(sch)));
            }
            ItemKind::ItTheorem => {
                item.content = Some(ItemContent::RegularStatement(Box::new(
                    RegularStatement::Compact(self.read_compact_statement()),
                )));
            }
            ItemKind::ItReservation => {
                item.content = Some(ItemContent::ReservationSegment(Box::new(
                    self.read_reservation_segment(),
                )));
            }
            ItemKind::ItChoice => {
                let list = self.read_postqualification();
                self.next();
                // lConds:=nil unless a Proposition follows; nil is empty here
                let mut conds = Vec::new();
                if self.el_is(el(El::ElProposition)) {
                    conds = self.read_propositions();
                }
                self.next();
                item.content = Some(ItemContent::ChoiceStatement(Box::new(
                    ChoiceStatement::new(list, conds, self.read_justification()),
                )));
            }
            ItemKind::ItReconsider => {
                let mut list = Vec::new();
                while self.state() == EStart
                    && (self.el_is(el(El::ElEquality)) || self.el_is(el(El::ElVariable)))
                {
                    if self.el_is(el(El::ElVariable)) {
                        list.push(TypeChange::new(
                            TypeChangeSort::VariableIdentifier,
                            self.read_variable(),
                            None,
                        ));
                    } else {
                        self.next();
                        let var = self.read_variable();
                        list.push(TypeChange::new(
                            TypeChangeSort::Equating,
                            var,
                            Some(self.read_term()),
                        ));
                        self.next();
                    }
                }
                let ty = self.read_type();
                item.content = Some(ItemContent::TypeChangingStatement(Box::new(
                    TypeChangingStatement::new(list, ty, self.read_justification()),
                )));
            }
            ItemKind::ItPrivFuncDefinition => {
                let var = self.read_variable();
                let list = self.read_type_list();
                item.content = Some(ItemContent::PrivateFunctorDefinition(Box::new(
                    PrivateFunctorDefinition::new(var, list, self.read_term()),
                )));
            }
            ItemKind::ItPrivPredDefinition => {
                let var = self.read_variable();
                let list = self.read_type_list();
                item.content = Some(ItemContent::PrivatePredicateDefinition(Box::new(
                    PrivatePredicateDefinition::new(var, list, self.read_formula()),
                )));
            }
            ItemKind::ItConstantDefinition => {
                let var = self.read_variable();
                item.content = Some(ItemContent::ConstantDefinition(Box::new(
                    ConstantDefinition::new(var, self.read_term()),
                )));
            }
            ItemKind::ItLociDeclaration | ItemKind::ItGeneralization => {
                item.content = Some(ItemContent::QualifiedSegment(Box::new(
                    self.read_variable_segment(),
                )));
            }
            ItemKind::ItPerCases => {
                item.content = Some(ItemContent::Justification(Box::new(
                    self.read_justification(),
                )));
            }
            ItemKind::ItCorrCond => {
                let j = self.read_justification();
                match &mut item.content {
                    Some(ItemContent::CorrectnessCondition(c)) => c.justification = j,
                    _ => unreachable!("itCorrCond content is made by Read_ItemContentsAttr"),
                }
            }
            ItemKind::ItCorrectness => {
                self.next();
                let mut conds = CorrectnessConditionsSet::new();
                while self.state() == EStart
                    && self.el_is(ITEM_NAME[ItemKind::ItCorrectness as usize])
                {
                    self.next();
                    conds.include(
                        self.tables
                            .str2_correctness_kind(&self.p.get_attr(at(At::AtCondition))),
                    );
                    self.next();
                }
                self.next();
                // CorrectnessConditionPtr(nContent)^.nJustification: the
                // field of the common ancestor CorrectnessObj
                let j = self.read_justification();
                match &mut item.content {
                    Some(ItemContent::CorrectnessConditions(c)) => {
                        for k in conds.iter() {
                            c.conditions.include(k);
                        }
                        c.justification = j;
                    }
                    _ => unreachable!("itCorrectness content is made by Read_ItemContentsAttr"),
                }
            }
            ItemKind::ItProperty => {
                let kind = self.tables.str2_property_kind(shape);
                item.content = Some(ItemContent::Property(Box::new(Property::new(
                    pos,
                    kind,
                    self.read_justification(),
                ))));
            }
            ItemKind::ItConclusion | ItemKind::ItRegularStatement => {
                item.content = Some(ItemContent::RegularStatement(Box::new(
                    self.read_regular_statement(shape),
                )));
            }
            ItemKind::ItCaseHead | ItemKind::ItSupposeHead | ItemKind::ItAssumption => {
                if self.state() == EStart {
                    if self.el_is(ASSUMPTION_KIND_NAME[AssumptionKind::SingleAssumption as usize]) {
                        pos = self.get_attr_pos();
                        self.next();
                        item.content = Some(ItemContent::Assumption(Box::new(
                            Assumption::single_assumption(pos, self.read_proposition()),
                        )));
                        self.next();
                    } else if self
                        .el_is(ASSUMPTION_KIND_NAME[AssumptionKind::CollectiveAssumption as usize])
                    {
                        pos = self.get_attr_pos();
                        self.next();
                        self.next();
                        let conds = self.read_propositions();
                        item.content = Some(ItemContent::Assumption(Box::new(
                            Assumption::collective_assumption(pos, conds),
                        )));
                        self.next();
                        self.next();
                    }
                }
            }
            ItemKind::ItExistentialAssumption => {
                let q_vars = self.read_postqualification();
                self.next();
                let conds = self.read_propositions();
                self.next();
                item.content = Some(ItemContent::Assumption(Box::new(
                    Assumption::existential_assumption(pos, q_vars, conds),
                )));
            }
            ItemKind::ItExemplification => {
                let mut var = None;
                if self.state() == EStart && self.el_is(el(El::ElVariable)) {
                    var = Some(self.read_variable());
                }
                let mut trm = None;
                if self.state() != EEnd {
                    trm = Some(self.read_term());
                }
                item.content = Some(ItemContent::Example(Box::new(Example::new(var, trm))));
            }
            ItemKind::ItDefPred => {
                let redefinition = self.read_redefinition();
                let pattern = self.read_predicate_pattern();
                item.content = Some(ItemContent::PredicateDefinition(Box::new(
                    PredicateDefinition::new(pos, redefinition, pattern, self.read_definiens()),
                )));
            }
            ItemKind::ItDefFunc => {
                let redefinition = self.read_redefinition();
                let pattern = self.read_functor_pattern();
                let ty = self.read_type_specification();
                let def = if shape == DEFINING_WAY_NAME[HowToDefine::DfMeans as usize] {
                    HowToDefine::DfMeans
                } else if shape == DEFINING_WAY_NAME[HowToDefine::DfEquals as usize] {
                    HowToDefine::DfEquals
                } else {
                    HowToDefine::DfEmpty
                };
                let pattern = pattern.unwrap_or_else(|| pattern_missing());
                let definiens = match def {
                    HowToDefine::DfEquals | HowToDefine::DfMeans => self.read_definiens(),
                    HowToDefine::DfEmpty => None,
                };
                item.content = Some(ItemContent::FunctorDefinition(Box::new(
                    FunctorDefinition::new(pos, redefinition, pattern, ty, def, definiens),
                )));
            }
            ItemKind::ItDefMode => {
                let redefinition = self.read_redefinition();
                let pattern = self.read_mode_pattern();
                if self.state() == EStart
                    && self.el_is(
                        MODE_DEFINITION_SORT_NAME[ModeDefinitionSort::DefExpandableMode as usize],
                    )
                {
                    self.next();
                    item.content = Some(ItemContent::ModeDefinition(Box::new(
                        ModeDefinition::expandable_mode_definition(
                            self.cur_pos.get(),
                            pattern,
                            self.read_type(),
                        ),
                    )));
                    self.next();
                } else if self.state() == EStart
                    && self.el_is(
                        MODE_DEFINITION_SORT_NAME[ModeDefinitionSort::DefStandardMode as usize],
                    )
                {
                    self.next();
                    let ty = self.read_type_specification();
                    item.content = Some(ItemContent::ModeDefinition(Box::new(
                        ModeDefinition::standard_mode_definition(
                            self.cur_pos.get(),
                            redefinition,
                            pattern,
                            ty,
                            self.read_definiens(),
                        ),
                    )));
                    self.next();
                }
            }
            ItemKind::ItDefAttr => {
                let redefinition = self.read_redefinition();
                let pattern = self.read_attribute_pattern();
                item.content = Some(ItemContent::AttributeDefinition(Box::new(
                    AttributeDefinition::new(
                        self.cur_pos.get(),
                        redefinition,
                        pattern,
                        self.read_definiens(),
                    ),
                )));
            }
            ItemKind::ItDefStruct => {
                self.next();
                let mut typs = Vec::new();
                while self.state() != EEnd {
                    typs.push(self.read_type());
                }
                self.next();
                pos = self.get_attr_pos();
                let nr = self.int_attr(At::AtNr);
                self.next();
                // lList:=nil unless there is a Loci element; nil is empty
                let mut list = Vec::new();
                if self.state() == EStart && self.el_is(el(El::ElLoci)) {
                    list = self.read_loci();
                }
                let mut fields = Vec::new();
                while self.state() == EStart && self.el_is(el(El::ElFieldSegment)) {
                    let field_sgm_pos = self.get_attr_pos();
                    self.next();
                    let mut sels = Vec::new();
                    while self.state() == EStart && self.el_is(el(El::ElSelector)) {
                        sels.push(FieldSymbol::new(
                            self.get_attr_pos(),
                            self.int_attr(At::AtNr),
                        ));
                        self.next();
                        self.next();
                    }
                    fields.push(FieldSegment::new(field_sgm_pos, sels, self.read_type()));
                    self.next();
                }
                self.next();
                item.content = Some(ItemContent::StructureDefinition(Box::new(
                    StructureDefinition::new(pos, typs, nr, list, fields),
                )));
            }
            ItemKind::ItPredSynonym
            | ItemKind::ItPredAntonym
            | ItemKind::ItFuncNotation
            | ItemKind::ItModeNotation
            | ItemKind::ItAttrSynonym
            | ItemKind::ItAttrAntonym => {
                let pattern = self.read_pattern();
                let new_pattern = self.read_pattern();
                item.content = Some(ItemContent::NotationDeclaration(Box::new(
                    NotationDeclaration::new(
                        pos,
                        item.item_kind,
                        new_pattern.unwrap_or_else(|| pattern_missing()),
                        pattern.unwrap_or_else(|| pattern_missing()),
                    ),
                )));
            }
            ItemKind::ItCluster => {
                if self.state() == EStart {
                    if self.el_is(
                        CLUSTER_REGISTRATION_NAME
                            [ClusterRegistrationKind::ExistentialRegistration as usize],
                    ) {
                        pos = self.get_attr_pos();
                        self.next();
                        let list = self.read_adjective_list();
                        item.content = Some(ItemContent::Cluster(Box::new(Cluster::e_cluster(
                            pos,
                            list,
                            Some(self.read_type()),
                        ))));
                        self.next();
                    } else if self.el_is(
                        CLUSTER_REGISTRATION_NAME
                            [ClusterRegistrationKind::ConditionalRegistration as usize],
                    ) {
                        pos = self.get_attr_pos();
                        self.next();
                        let list = self.read_adjective_list();
                        let cons = self.read_adjective_list();
                        item.content = Some(ItemContent::Cluster(Box::new(Cluster::c_cluster(
                            pos,
                            list,
                            cons,
                            Some(self.read_type()),
                        ))));
                        self.next();
                    } else if self.el_is(
                        CLUSTER_REGISTRATION_NAME
                            [ClusterRegistrationKind::FunctorialRegistration as usize],
                    ) {
                        pos = self.get_attr_pos();
                        self.next();
                        let trm = self.read_term();
                        let cons = self.read_adjective_list();
                        let mut ty = None;
                        if self.state() != EEnd {
                            ty = Some(self.read_type());
                        }
                        item.content = Some(ItemContent::Cluster(Box::new(Cluster::f_cluster(
                            pos, trm, cons, ty,
                        ))));
                        self.next();
                    }
                }
            }
            ItemKind::ItIdentify => {
                let pattern = self.read_pattern();
                let new_pattern = self.read_pattern();
                // the registration is created (at lPos) before the loop
                // that reuses lPos
                let identify_pos = pos;
                let mut eq_loci_list = Vec::new();
                while self.state() == EStart && self.el_is(el(El::ElLociEquality)) {
                    pos = self.get_attr_pos();
                    self.next();
                    let locus = self.read_locus();
                    eq_loci_list.push(LociEquality::new(pos, locus, self.read_locus()));
                    self.next();
                }
                item.content = Some(ItemContent::IdentifyRegistration(Box::new(
                    IdentifyRegistration::new(
                        identify_pos,
                        new_pattern.unwrap_or_else(|| pattern_missing()),
                        pattern.unwrap_or_else(|| pattern_missing()),
                        eq_loci_list,
                    ),
                )));
            }
            ItemKind::ItPropertyRegistration => {
                let property_sort = self.tables.str2_property_kind(shape);
                if property_sort == PropertyKind::SySethood {
                    let mut r = PropertyRegistration::sethood_registration(
                        pos,
                        property_sort,
                        self.read_type(),
                    );
                    r.justification = Some(self.read_justification());
                    item.content = Some(ItemContent::PropertyRegistration(Box::new(r)));
                }
            }
            ItemKind::ItReduction => {
                // Quirk kept: the first term read becomes the new term
                let trm = self.read_term();
                item.content = Some(ItemContent::ReduceRegistration(Box::new(
                    ReduceRegistration::new(pos, self.read_term(), trm),
                )));
            }
            ItemKind::ItIncorrItem
            | ItemKind::ItDefinition
            | ItemKind::ItSchemeBlock
            | ItemKind::ItAxiom
            | ItemKind::ItCanceled
            | ItemKind::ItSection
            | ItemKind::ItCaseBlock
            | ItemKind::ItPragma => {}
        }
    }

    /// Read_TextProper
    pub fn read_text_proper(&mut self) -> WsTextProper {
        self.next();
        let pos = Position {
            line: self.int_attr(At::AtLine),
            col: self.int_attr(At::AtCol),
        };
        self.tree = WsTextProper::new(
            &self.p.get_attr(at(At::AtArticleId)),
            &self.p.get_attr(at(At::AtArticleExt)),
            pos,
        );
        self.cur_pos
            .set(self.tree.block(WsTextProper::MAIN).block_pos);
        if self.state() == EStart && self.el_is(BLOCK_NAME[BlockKind::BlMain as usize]) {
            self.next();
            while self.state() == EStart && self.el_is(el(El::ElItem)) {
                let item = self.read_item();
                self.tree.insert_item(WsTextProper::MAIN, item);
            }
        }
        self.next();
        std::mem::replace(
            &mut self.tree,
            WsTextProper::new(b"", b"", Position::default()),
        )
    }

    /// Read_Block
    pub fn read_block(&mut self) -> BlockId {
        let pos = Position {
            line: self.int_attr(At::AtLine),
            col: self.int_attr(At::AtCol),
        };
        let kind = self
            .tables
            .str2_block_kind(&self.p.get_attr(at(At::AtKind)));
        self.tree.blocks.push(WsBlock::new(kind, pos));
        let result = BlockId(self.tree.blocks.len() - 1);
        let end_pos = Position {
            line: self.int_attr(At::AtPosLine),
            col: self.int_attr(At::AtPosCol),
        };
        self.tree.block_mut(result).block_end_pos = end_pos;
        self.cur_pos.set(self.tree.block(result).block_pos);
        self.next();
        while self.state() == EStart && self.el_is(el(El::ElItem)) {
            let item = self.read_item();
            self.tree.insert_item(result, item);
        }
        self.cur_pos.set(self.tree.block(result).block_end_pos);
        self.next();
        result
    }

    /// Read_Item
    pub fn read_item(&mut self) -> ItemId {
        let item_kind = self.tables.str2_item_kind(&self.p.get_attr(at(At::AtKind)));
        let mut pos = Position {
            line: self.int_attr(At::AtLine),
            col: self.int_attr(At::AtCol),
        };
        self.cur_pos.set(pos);
        // the item gets its arena slot now (Pascal allocates it here) and
        // is filled in at the end
        self.tree.items.push(WsItem::new(item_kind, pos));
        let result = ItemId(self.tree.items.len() - 1);
        let mut item = WsItem::new(item_kind, pos);
        pos = Position {
            line: self.int_attr(At::AtPosLine),
            col: self.int_attr(At::AtPosCol),
        };
        item.item_end_pos = pos;
        item.content = None;
        let shape = self.read_item_contents_attr(&mut item);
        self.next();
        let mut start_tag_nbr: i32 = 0;
        if self.state() != EEnd {
            self.read_item_contents(&mut item, &shape);
            if self.state() == EStart && self.el_is(el(El::ElBlock)) {
                item.block = Some(self.read_block());
            } else if item.content.is_none() {
                loop {
                    if self.state() == EStart {
                        start_tag_nbr += 1;
                    } else {
                        start_tag_nbr -= 1;
                    }
                    self.next();
                    if (self.state() == EEnd && start_tag_nbr == 0)
                        || (self.state() == EStart && self.el_is(el(El::ElBlock)))
                    {
                        break;
                    }
                }
                if self.state() == EStart && self.el_is(el(El::ElBlock)) {
                    item.block = Some(self.read_block());
                }
            }
        }
        self.cur_pos.set(pos);
        self.next();
        *self.tree.item_mut(result) = item;
        result
    }
}

/// Read_WSMizArticle on the contents of a .wsx file: the article tree and
/// the value the reader leaves in the global CurPos (`cur_pos` is its
/// value before; the reader sets it before reading it).
pub fn read_wsx(data: Vec<u8>, cur_pos: Position) -> (WsTextProper, Position) {
    let tables = init_ws_lookup_tables();
    let mut in_file = InWsMizFile::open(data, tables, cur_pos);
    let result = in_file.read_text_proper();
    // dispose(lInFile,Done); DisposeWSLookupTables
    (result, in_file.cur_pos.get())
}

/// Read_WSMizArticle(aFileName)
pub fn read_ws_miz_article(file_name: &str) -> io::Result<WsTextProper> {
    let data = std::fs::read(file_name)?;
    Ok(read_wsx(data, Position::default()).0)
}

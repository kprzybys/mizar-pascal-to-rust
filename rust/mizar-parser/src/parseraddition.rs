// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of base/parseraddition.pas: the verifier's descendants of the
//! parser objects (extBlockObj, extItemObj, extExpressionObj,
//! extSubexpObj), which build the wsMizArticle tree, collect the formats of
//! the new notations, look up the formats of the symbols used, and report
//! errors; and InitWsMizarArticle.
//!
//! The virtual methods are methods of `Parser` called directly by the
//! parser (each returns at once, after calling the matching hook if there
//! is one, when `H::ADDITION` is false: a tool with its own descendants,
//! see hooks.rs): the
//! methods of extBlockObj are `blk_*`, of extItemObj `itm_*`, of
//! extSubexpObj `sub_*` (Pascal name in snake case after the prefix). The
//! objects themselves are the stacks `Addition::blocks`, `items`, `subexps`
//! (gBlockPtr, gItemPtr, gSubexpPtr are their tops). The methods that the
//! base objects of syntax.pas leave empty and the ext objects do not
//! override are not called at all.
//!
//! Pascal pointers become owned values. Where the Pascal code keeps a
//! pointer and stores it in the tree (gLastFormula, gLastTerm, the term
//! stack, ...) the value is cloned when it is stored: the objects are not
//! changed after they are shared, so the output is the same. Nil pointers
//! are `None`; where a Pascal constructor receives a pointer that the tree
//! (and the Pascal writer) requires, a nil one panics here ("nil ...").
//!
//! Quirks of the Pascal code are kept, see PORTING_NOTES.md.

use crate::abstract_syntax::{Adjective, Formula, QualifiedSegment, Term, Type, Variable};
use crate::formats::Formats;
use crate::hooks::Hooks;
use crate::mscanner::*;
use crate::parser::Parser;
use crate::syntax::{BlockKind, ExpKind, ItemKind};
use crate::wsm::*;
use mizar_scanner::Position;

/// MaxSubTermNbr
const MAX_SUB_TERM_NBR: usize = 64;
/// extSubexpObj.Init: MaxArgListNbr
const MAX_ARG_LIST_NBR: usize = 20;

/// extBlockObj
#[derive(Debug)]
pub struct ExtBlock {
    pub block_kind: BlockKind,
    pub last_ws_item: Option<ItemId>,
    pub last_ws_block: BlockId,
    pub linked: bool,
    pub link_allowed: bool,
    pub link_prohibited: bool,
    pub link_pos: Position,
    pub in_diffuse: bool,
    pub last_sentence: Option<Formula>,
    pub has_assumptions: bool,
}

/// extItemObj
#[derive(Debug)]
pub struct ExtItem {
    pub item_kind: ItemKind,
    pub item_pos: Position,
    pub last_ws_item: Option<ItemId>,
    pub label_id_nr: i32,
    pub label_id_pos: Position,
    pub label: Option<Label>,
    pub prop_pos: Position,
    pub inference: Option<Justification>,
    pub linkable: bool,
    pub regular_statement_kind: RegularStatementKind,
    pub it_allowed: bool,
}

/// One entry of nFunc.
#[derive(Clone, Copy, Debug, Default)]
pub struct FuncEntry {
    pub instance: i32,
    pub sym_pri: i32,
    pub func_pos: Position,
}

/// extSubexpObj (the fields not set by Init are zero, as in Pascal).
#[derive(Debug)]
pub struct ExtSubexp {
    pub term_base: i32,
    pub right_arg_base: i32,
    pub subexp_pos: Position,
    pub not_pos: Position,
    pub restr_pos: Position,
    pub qua_pos: Position,
    pub spelling: i32,
    pub symbol_nr: i32,
    pub r_symbol_nr: i32,
    pub connective: TokenKind,
    pub next_word: TokenKind,
    pub mode_kind: TokenKind,
    pub mode_nr: i32,
    pub right_side_of_pred_pos: Position,
    pub multi_predicate_list: Vec<Formula>,
    pub sample: Option<Term>,
    pub all_pos: Position,
    pub post_qual_list: Vec<QualifiedSegment>,
    pub qualified_segments: Vec<QualifiedSegment>,
    pub segment_ident_coll: Vec<Variable>,
    pub segment_pos: Position,
    pub first_sentential_operand: Option<Formula>,
    pub restriction: Option<Formula>,
    pub attr_collection: Vec<Adjective>,
    pub none_occ: bool,
    pub non_pos: Position,
    pub post_negated: bool,
    pub arg_list_nbr: usize,
    /// nArgList: (Start, Length)
    pub arg_list: Vec<(i32, i32)>,
    pub func: Vec<FuncEntry>,
}

/// The global variables of parseraddition.pas (interface and
/// implementation), the object stacks, the article tree and gFormatsColl.
#[derive(Debug)]
pub struct Addition {
    pub blocks: Vec<ExtBlock>,
    pub items: Vec<ExtItem>,
    pub subexps: Vec<ExtSubexp>,
    /// gExpPtr <> nil (it is never reset after the first expression)
    pub exp_created: bool,

    pub ws_text_proper: WsTextProper,
    pub last_ws_block: BlockId,
    pub last_ws_item: Option<ItemId>,
    pub formats: Formats,
    pub formats_base: usize,

    pub last_type: Option<Type>,
    pub last_term: Option<Term>,
    pub last_formula: Option<Formula>,
    pub last_adjective: Option<Adjective>,
    pub sub_item_kind: TokenKind,
    pub scheme_params: Option<Vec<SchemeSegment>>,
    pub type_list: Vec<Type>,
    pub sch_var_ids: Vec<Variable>,
    pub the_file_nr: i32,
    pub definitional: bool,
    pub private_id: i32,
    pub private_id_pos: Position,
    pub reconsider_list: Option<Vec<TypeChange>>,
    pub param_nbr: i32,
    pub left_loci_nbr: i32,
    pub def_kind: ItemKind,
    pub fields_nbr: i32,
    pub def_lab_id: i32,
    pub def_lab_pos: Position,
    pub def_label: Option<Label>,
    pub qualified_segment: Vec<Variable>,
    pub qualified_segment_list: Option<Vec<QualifiedSegment>>,
    pub segment_pos: Position,
    pub correctness_conditions: CorrectnessConditionsSet,
    pub defining_way: HowToDefine,
    pub redefinitions: bool,
    pub constructor_nr: i32,
    pub proof_cnt: i32,
    pub dol_allowed: bool,
    pub it_allowed: bool,
    pub in_aggr_pattern: bool,
    pub res_idents: Option<Vec<Variable>>,
    pub res_pos: Position,
    pub sub_item_pos: Position,

    /// TermNbr and Term
    pub term_nbr: i32,
    pub term: Vec<Option<Term>>,
    pub left_loci: Option<Vec<Locus>>,
    pub params: Option<Vec<Locus>>,
    pub def_pos: Position,
    pub locus: Option<Locus>,
    pub pattern_pos: Position,
    pub pattern: Option<Pattern>,
    pub new_pattern_pos: Position,
    pub new_pattern: Option<Pattern>,
    pub left_term_in_reduction: Option<Term>,
    pub left_locus: Option<Locus>,
    pub idenify_eq_loci_list: Option<Vec<LociEquality>>,
    pub struct_prefixes: Option<Vec<Type>>,
    pub sgm_pos: Position,
    pub struct_fields: Option<Vec<FieldSegment>>,
    pub struct_fields_segment: Option<Vec<FieldSymbol>>,
    pub definiens_prohibited: bool,
    pub expandable: bool,
    pub specification: Option<Type>,
    pub definiens: Option<Definiens>,
    pub partial_defs: Option<Vec<PartDef>>,
    pub part_def: Option<DefExpr>,
    pub means_pos: Position,
    pub otherwise: Option<DefExpr>,
    pub attr_coll: Option<Vec<Adjective>>,
    pub antecedent: Option<Vec<Adjective>>,
    pub consequent: Option<Vec<Adjective>>,
    pub cluster_term: Option<Term>,
    pub cluster_sort: ClusterRegistrationKind,
    pub property_sort: PropertyKind,
    pub corr_cond_sort: CorrectnessKind,
    pub local_scheme: bool,
    pub scheme_id_nr: i32,
    pub scheme_pos: Position,
    pub scheme_id_pos: Position,
    pub scheme_conclusion: Option<Formula>,
    pub scheme_premises: Option<Vec<Proposition>>,
    pub such_that_occ: bool,
    pub such_pos: Position,
    pub that_pos: Position,
    pub premises: Option<Vec<Proposition>>,
    pub iter_pos: Position,
    pub iterative_steps: Option<Vec<IterativeStep>>,
    pub iterative_last_formula: Option<Formula>,
    pub inference: Option<Justification>,
}

fn nil<T>(what: &str) -> T {
    panic!("nil {what}")
}

/// The number of right arguments of a predicate or of its negation; None
/// for other formulas
fn right_args_nbr(frm: &Formula) -> Option<i32> {
    match frm {
        Formula::Negative { arg, .. } => match &**arg {
            Formula::Negative { .. } => None,
            f => right_args_nbr(f),
        },
        Formula::RightSideOfPredicative { right_args, .. }
        | Formula::Predicative { right_args, .. } => Some(right_args.len() as i32),
        _ => None,
    }
}

impl Addition {
    /// The global variables at program start (zero), with gWSTextProper,
    /// gLastWSBlock and gLastWSItem of InitWsMizarArticle.
    fn new(article_id: &[u8], article_ext: &[u8], cur_pos: Position) -> Addition {
        Addition {
            blocks: Vec::new(),
            items: Vec::new(),
            subexps: Vec::new(),
            exp_created: false,
            ws_text_proper: WsTextProper::new(article_id, article_ext, cur_pos),
            last_ws_block: WsTextProper::MAIN,
            last_ws_item: None,
            formats: Formats::default(),
            formats_base: 0,
            last_type: None,
            last_term: None,
            last_formula: None,
            last_adjective: None,
            sub_item_kind: 0,
            scheme_params: None,
            type_list: Vec::new(),
            sch_var_ids: Vec::new(),
            the_file_nr: 0,
            definitional: false,
            private_id: 0,
            private_id_pos: Position::default(),
            reconsider_list: None,
            param_nbr: 0,
            left_loci_nbr: 0,
            def_kind: ItemKind::ItIncorrItem,
            fields_nbr: 0,
            def_lab_id: 0,
            def_lab_pos: Position::default(),
            def_label: None,
            qualified_segment: Vec::new(),
            qualified_segment_list: None,
            segment_pos: Position::default(),
            correctness_conditions: CorrectnessConditionsSet::new(),
            defining_way: HowToDefine::DfEmpty,
            redefinitions: false,
            constructor_nr: 0,
            proof_cnt: 0,
            dol_allowed: false,
            it_allowed: false,
            in_aggr_pattern: false,
            res_idents: None,
            res_pos: Position::default(),
            sub_item_pos: Position::default(),
            term_nbr: 0,
            term: Vec::new(),
            left_loci: None,
            params: None,
            def_pos: Position::default(),
            locus: None,
            pattern_pos: Position::default(),
            pattern: None,
            new_pattern_pos: Position::default(),
            new_pattern: None,
            left_term_in_reduction: None,
            left_locus: None,
            idenify_eq_loci_list: None,
            struct_prefixes: None,
            sgm_pos: Position::default(),
            struct_fields: None,
            struct_fields_segment: None,
            definiens_prohibited: false,
            expandable: false,
            specification: None,
            definiens: None,
            partial_defs: None,
            part_def: None,
            means_pos: Position::default(),
            otherwise: None,
            attr_coll: None,
            antecedent: None,
            consequent: None,
            cluster_term: None,
            cluster_sort: ClusterRegistrationKind::ExistentialRegistration,
            property_sort: PropertyKind::SErrProperty,
            corr_cond_sort: CorrectnessKind::SyCorrectness,
            local_scheme: false,
            scheme_id_nr: 0,
            scheme_pos: Position::default(),
            scheme_id_pos: Position::default(),
            scheme_conclusion: None,
            scheme_premises: None,
            such_that_occ: false,
            such_pos: Position::default(),
            that_pos: Position::default(),
            premises: None,
            iter_pos: Position::default(),
            iterative_steps: None,
            iterative_last_formula: None,
            inference: None,
        }
    }

    /// CreateArgs: pops the arguments from aBase on from the term stack.
    pub fn create_args(&mut self, base: i32) -> Vec<Term> {
        let mut list = Vec::new();
        for k in base..=self.term_nbr {
            list.push(self.term_at(k));
        }
        self.term_nbr = base - 1;
        list
    }

    /// Term[k]
    fn term_at(&self, k: i32) -> Term {
        let k = usize::try_from(k).expect("Term index below 0");
        self.term[k].clone().unwrap_or_else(|| nil("Term[k]"))
    }

    fn set_term(&mut self, k: i32, t: Option<Term>) {
        let k = usize::try_from(k).expect("Term index below 0");
        self.term[k] = t;
    }

    /// CheckTermLimit
    fn check_term_limit(&mut self) {
        if self.term_nbr as usize >= self.term.len() {
            let l = 2 * self.term.len();
            self.term.resize(l, None);
        }
    }

    fn top_block(&mut self) -> &mut ExtBlock {
        self.blocks.last_mut().expect("gBlockPtr = nil")
    }

    fn top_item(&mut self) -> &mut ExtItem {
        self.items.last_mut().expect("gItemPtr = nil")
    }

    fn top_sub(&mut self) -> &mut ExtSubexp {
        self.subexps.last_mut().expect("gSubexpPtr = nil")
    }

    fn insert_item(&mut self, item: ItemId) {
        let b = self.last_ws_block;
        self.ws_text_proper.insert_item(b, item);
    }

    fn last_type(&self) -> Type {
        self.last_type.clone().unwrap_or_else(|| nil("gLastType"))
    }

    fn last_term(&self) -> Term {
        self.last_term.clone().unwrap_or_else(|| nil("gLastTerm"))
    }

    fn last_formula(&self) -> Formula {
        self.last_formula
            .clone()
            .unwrap_or_else(|| nil("gLastFormula"))
    }

    fn pattern(&self) -> Pattern {
        self.pattern.clone().unwrap_or_else(|| nil("gPattern"))
    }

    fn new_pattern(&self) -> Pattern {
        self.new_pattern
            .clone()
            .unwrap_or_else(|| nil("gNewPattern"))
    }
}

fn inference(item: &ExtItem) -> Justification {
    item.inference.clone().unwrap_or_else(|| nil("nInference"))
}

impl<H: Hooks> Parser<H> {
    /// GetIdentifier
    pub fn get_identifier(&self) -> i32 {
        if self.scan.cur_word.kind == IDENTIFIER {
            self.scan.cur_word.nr
        } else {
            0
        }
    }

    /// InitWsMizarArticle; `frm` is the contents of the .frm file read by
    /// extBlockObj.Init(blMain).
    pub fn init_ws_mizar_article(&mut self, article_id: &[u8], article_ext: &[u8], frm: &[u8]) {
        self.add = Addition::new(article_id, article_ext, self.scan.cur_pos);
        self.add.formats = Formats::load_checked(frm);
        self.blk_init(BlockKind::BlMain);
    }

    /// extBlockObj.Init: creates and pushes the block.
    pub fn blk_init(&mut self, kind: BlockKind) {
        if !H::ADDITION {
            return;
        }
        let cur_pos = self.scan.cur_pos;
        let a = &mut self.add;
        let mut b = ExtBlock {
            block_kind: kind,
            last_ws_item: a.last_ws_item,
            last_ws_block: a.last_ws_block,
            linked: false,
            link_allowed: false,
            link_prohibited: true,
            link_pos: cur_pos,
            in_diffuse: false,
            last_sentence: None,
            has_assumptions: false,
        };
        a.redefinitions = false;
        if kind == BlockKind::BlMain {
            b.in_diffuse = true;
            a.proof_cnt = 0;
            // FileExam and LoadFormats(.frm) are done by init_ws_mizar_article
            a.formats_base = a.formats.count();
            a.term = vec![None; MAX_SUB_TERM_NBR];
        } else {
            a.last_ws_block = a.ws_text_proper.new_block(kind, cur_pos, cur_pos);
            let last = a.last_ws_item.expect("mizassert 2341");
            let item = a.ws_text_proper.item_mut(last);
            use ItemKind::*;
            if matches!(
                item.item_kind,
                ItDefinition
                    | ItRegularStatement
                    | ItSchemeBlock
                    | ItTheorem
                    | ItConclusion
                    | ItCaseBlock
                    | ItCorrCond
                    | ItCorrectness
                    | ItProperty
                    | ItPropertyRegistration
            ) {
                item.block = Some(a.last_ws_block);
            }
            match kind {
                BlockKind::BlDefinition | BlockKind::BlNotation => b.in_diffuse = false,
                BlockKind::BlDiffuse | BlockKind::BlHereby => b.in_diffuse = true,
                BlockKind::BlProof => {
                    b.last_sentence = a.last_formula.clone();
                    a.proof_cnt += 1;
                }
                BlockKind::BlCase | BlockKind::BlSuppose => {
                    b.in_diffuse = a.blocks.last().expect("Previous").in_diffuse;
                }
                BlockKind::BlRegistration | BlockKind::BlPublicScheme => b.in_diffuse = false,
                BlockKind::BlMain => unreachable!(),
            }
        }
        self.add.blocks.push(b);
    }

    /// extBlockObj.Pop, for the block just removed from the stack.
    pub fn blk_pop(&mut self, b: ExtBlock) {
        if !H::ADDITION {
            return;
        }
        let cur_pos = self.scan.cur_pos;
        let a = &mut self.add;
        a.ws_text_proper.block_mut(a.last_ws_block).block_end_pos = cur_pos;
        if b.block_kind == BlockKind::BlProof {
            a.last_formula = b.last_sentence;
            a.proof_cnt -= 1;
        }
        a.last_ws_item = b.last_ws_item;
        a.last_ws_block = b.last_ws_block;
    }

    /// extBlockObj.ProcessBegin
    pub fn blk_process_begin(&mut self) {
        if !H::ADDITION {
            H::process_begin(self);
            return;
        }
        let cur_pos = self.scan.cur_pos;
        let a = &mut self.add;
        let item = a
            .ws_text_proper
            .new_item(ItemKind::ItSection, cur_pos, cur_pos);
        a.last_ws_item = Some(item);
        let b = a.top_block();
        b.link_allowed = false;
        b.link_prohibited = true;
        b.last_ws_item = Some(item);
        a.insert_item(item);
    }

    /// extBlockObj.ProcessPragma
    pub fn blk_process_pragma(&mut self) {
        if !H::ADDITION {
            H::process_pragma(self);
            return;
        }
        let cur_pos = self.scan.cur_pos;
        let a = &mut self.add;
        let item = a
            .ws_text_proper
            .new_item(ItemKind::ItPragma, cur_pos, cur_pos);
        a.ws_text_proper.item_mut(item).content = Some(ItemContent::Pragma(Pragma::new(
            &self.scan.cur_word.spelling,
        )));
        a.last_ws_item = Some(item);
        let b = a.top_block();
        b.link_allowed = false;
        b.link_prohibited = true;
        b.last_ws_item = Some(item);
        a.insert_item(item);
    }

    /// extBlockObj.StartProperText
    pub fn blk_start_proper_text(&mut self) {
        if !H::ADDITION {
            return;
        }
        let cur_pos = self.scan.cur_pos;
        self.add
            .ws_text_proper
            .block_mut(WsTextProper::MAIN)
            .block_pos = cur_pos;
    }

    /// extBlockObj.ProcessRedefine
    pub fn blk_process_redefine(&mut self) {
        if !H::ADDITION {
            H::process_redefine(self);
            return;
        }
        self.add.redefinitions = self.scan.cur_word.kind == SY_REDEFINE;
    }

    /// extBlockObj.ProcessLink
    pub fn blk_process_link(&mut self) {
        if !H::ADDITION {
            H::process_link(self);
            return;
        }
        if matches!(self.scan.cur_word.kind, SY_THEN | SY_HENCE) {
            if self.add.top_block().link_prohibited {
                self.err_imm(164);
            }
            let cur_pos = self.scan.cur_pos;
            let b = self.add.top_block();
            b.linked = true;
            b.link_pos = cur_pos;
        }
    }

    /// extBlockObj.StartSchemeDemonstration
    pub fn blk_start_scheme_demonstration(&mut self) {
        if !H::ADDITION {
            H::start_scheme_demonstration(self);
            return;
        }
        self.add.proof_cnt += 1;
        if !self.proof_pragma {
            let p = self.scan.cur_pos;
            let a = &mut self.add;
            let item = a.ws_text_proper.new_item(ItemKind::ItConclusion, p, p);
            a.last_ws_item = Some(item);
            a.ws_text_proper.item_mut(item).content = Some(ItemContent::RegularStatement(
                Box::new(RegularStatement::Compact(CompactStatement::new(
                    Proposition::new(Some(Label::new(0, p)), Formula::thesis_formula(p), p),
                    Justification::new(InferenceKind::InfSkippedProof, p),
                ))),
            ));
            a.insert_item(item);
        }
    }

    /// extBlockObj.FinishSchemeDemonstration
    pub fn blk_finish_scheme_demonstration(&mut self) {
        if !H::ADDITION {
            H::finish_scheme_demonstration(self);
            return;
        }
        self.add.proof_cnt -= 1;
    }

    /// extBlockObj.CreateItem: extItemObj.Init, pushing the item.
    pub fn create_item(&mut self, kind: ItemKind) {
        if !H::ADDITION {
            H::create_item(self, kind);
            return;
        }
        use ItemKind::*;
        let cur_pos = self.scan.cur_pos;
        let mut it = ExtItem {
            item_kind: kind,
            item_pos: cur_pos,
            last_ws_item: None,
            label_id_nr: 0,
            label_id_pos: Position::default(),
            label: None,
            prop_pos: Position::default(),
            inference: None,
            linkable: false,
            regular_statement_kind: RegularStatementKind::StDiffuseStatement,
            it_allowed: false,
        };
        {
            let a = &mut self.add;
            a.cluster_sort = ClusterRegistrationKind::ExistentialRegistration;
            a.it_allowed = false;
            a.in_aggr_pattern = false;
            a.dol_allowed = false;
            a.specification = None;
            a.last_type = None;
            a.last_formula = None;
            a.last_term = None;
            a.definiens_prohibited = false;
            a.defining_way = HowToDefine::DfEmpty;
            a.definiens = None;
            a.partial_defs = None;
        }
        let creates_item = !matches!(
            kind,
            ItReservation
                | ItConstantDefinition
                | ItExemplification
                | ItGeneralization
                | ItLociDeclaration
        );
        if creates_item {
            let item = self.add.ws_text_proper.new_item(kind, cur_pos, cur_pos);
            self.add.last_ws_item = Some(item);
            it.last_ws_item = Some(item);
        }
        let cur_nr = self.scan.cur_word.nr;
        let ahead_kind = self.scan.ahead_word.kind;
        match kind {
            ItExistentialAssumption => self.add.top_block().has_assumptions = true,
            ItProperty => {
                let sort = PropertyKind::from_ordinal(cur_nr);
                self.add.property_sort = sort;
                use PropertyKind::*;
                let def_kind = self.add.def_kind;
                match sort {
                    SySymmetry | SyReflexivity | SyIrreflexivity | SyTransitivity
                    | SyConnectedness | SyAsymmetry => {
                        if def_kind != ItDefPred {
                            self.err_imm(81);
                            self.add.property_sort = SErrProperty;
                        }
                    }
                    SyAssociativity | SyCommutativity | SyIdempotence => {
                        if def_kind != ItDefFunc {
                            self.err_imm(82);
                            self.add.property_sort = SErrProperty;
                        }
                    }
                    SyInvolutiveness | SyProjectivity => {
                        if def_kind != ItDefFunc {
                            self.err_imm(83);
                            self.add.property_sort = SErrProperty;
                        }
                    }
                    SySethood => {
                        if def_kind != ItDefMode || self.add.expandable {
                            self.err_imm(86);
                            self.add.property_sort = SErrProperty;
                        }
                    }
                    SErrProperty | SyAbstractness => {}
                }
            }
            ItReconsider => self.add.reconsider_list = Some(Vec::new()),
            ItRegularStatement | ItConclusion | ItTheorem => it.linkable = true,
            ItCaseHead | ItSupposeHead => {
                if ahead_kind != SY_THAT {
                    it.linkable = true;
                }
            }
            ItAxiom => {
                if !self.axioms_allowed {
                    self.err_imm(66);
                }
            }
            ItAssumption => {
                if ahead_kind != SY_THAT {
                    it.linkable = true;
                }
                self.add.premises = None;
            }
            ItDefMode => {
                it.it_allowed = true;
                let a = &mut self.add;
                a.correctness_conditions = CorrectnessConditionsSet::new();
                a.expandable = false;
                a.def_pos = cur_pos;
                a.def_kind = kind;
            }
            ItDefFunc => {
                it.it_allowed = true;
                let a = &mut self.add;
                a.correctness_conditions = CorrectnessConditionsSet::new();
                a.def_pos = cur_pos;
                a.def_kind = kind;
            }
            ItDefAttr | ItAttrSynonym | ItAttrAntonym | ItModeNotation | ItFuncNotation
            | ItDefPred | ItPredSynonym | ItCluster | ItIdentify | ItReduction => {
                let a = &mut self.add;
                a.correctness_conditions = CorrectnessConditionsSet::new();
                a.def_pos = cur_pos;
                a.def_kind = kind;
            }
            ItPropertyRegistration => {
                let a = &mut self.add;
                a.correctness_conditions = CorrectnessConditionsSet::new();
                a.def_pos = cur_pos;
                a.def_kind = kind;
                a.property_sort = PropertyKind::from_ordinal(cur_nr);
            }
            ItDefStruct => {
                let a = &mut self.add;
                a.correctness_conditions = CorrectnessConditionsSet::new();
                a.def_pos = cur_pos;
                a.def_kind = kind;
                a.struct_prefixes = Some(Vec::new());
            }
            ItCanceled => self.err_imm(88),
            ItCorrCond => {
                let k = CorrectnessKind::from_ordinal(cur_nr);
                if self.add.correctness_conditions.contains(k) {
                    self.add.correctness_conditions.exclude(k);
                    self.add.corr_cond_sort = k;
                    if self.add.redefinitions
                        && k == CorrectnessKind::SyCoherence
                        && self.add.top_block().has_assumptions
                    {
                        self.err_imm(243);
                    }
                } else {
                    self.err_imm(72);
                    self.add.corr_cond_sort = CorrectnessKind::from_ordinal(0);
                }
            }
            ItCorrectness => {
                if self.add.redefinitions && self.add.top_block().has_assumptions {
                    self.err_imm(243);
                }
            }
            ItSchemeBlock => {
                self.add.local_scheme = self.scan.cur_word.kind != SY_SCHEME;
                self.add.scheme_pos = cur_pos;
            }
            _ => {}
        }
        if creates_item {
            let item = self.add.last_ws_item.expect("gLastWSItem");
            self.add.insert_item(item);
        }
        self.add.items.push(it);
    }

    /// extItemObj.Pop, for the item just removed from the stack.
    pub fn itm_pop(&mut self, mut it: ExtItem) {
        if !H::ADDITION {
            return;
        }
        use ItemKind::*;
        let prev_pos = self.scan.prev_pos;
        let cur_pos = self.scan.cur_pos;
        let last = self.add.last_ws_item.unwrap_or_else(|| nil("gLastWSItem"));
        self.add.ws_text_proper.item_mut(last).item_end_pos = prev_pos;
        if matches!(it.item_kind, ItDefPred | ItDefFunc | ItDefMode | ItDefAttr) {
            if self.add.defining_way != HowToDefine::DfEmpty {
                if self.add.definiens_prohibited && !self.axioms_allowed {
                    let p = self.add.means_pos;
                    self.error(p, 254);
                    self.add.defining_way = HowToDefine::DfEmpty;
                }
            } else if !self.add.redefinitions
                && !self.add.definiens_prohibited
                && !self.axioms_allowed
            {
                self.sem_err(253);
            }
        }
        let a = &mut self.add;
        let mut content: Option<ItemContent> = None;
        match it.item_kind {
            ItTheorem => {
                content = Some(ItemContent::RegularStatement(Box::new(
                    RegularStatement::Compact(CompactStatement::new(
                        Proposition::new(it.label.clone(), a.last_formula(), it.prop_pos),
                        inference(&it),
                    )),
                )));
            }
            ItPerCases => content = Some(ItemContent::Justification(Box::new(inference(&it)))),
            ItReconsider => {
                content = Some(ItemContent::TypeChangingStatement(Box::new(
                    TypeChangingStatement::new(
                        a.reconsider_list
                            .clone()
                            .unwrap_or_else(|| nil("gReconsiderList")),
                        a.last_type(),
                        inference(&it),
                    ),
                )));
            }
            ItChoice => {
                content = Some(ItemContent::ChoiceStatement(Box::new(
                    ChoiceStatement::new(
                        a.qualified_segment_list
                            .clone()
                            .unwrap_or_else(|| nil("gQualifiedSegmentList")),
                        a.premises.take().unwrap_or_else(|| nil("gPremises")),
                        inference(&it),
                    ),
                )));
            }
            ItConclusion | ItRegularStatement => {
                let st = match it.regular_statement_kind {
                    RegularStatementKind::StDiffuseStatement => {
                        RegularStatement::diffuse_statement(
                            it.label.clone(),
                            RegularStatementKind::StDiffuseStatement,
                        )
                    }
                    RegularStatementKind::StCompactStatement => {
                        RegularStatement::Compact(CompactStatement::new(
                            Proposition::new(it.label.clone(), a.last_formula(), it.prop_pos),
                            inference(&it),
                        ))
                    }
                    RegularStatementKind::StIterativeEquality => {
                        RegularStatement::IterativeEquality(IterativeEquality::new(
                            Proposition::new(
                                it.label.clone(),
                                a.iterative_last_formula
                                    .clone()
                                    .unwrap_or_else(|| nil("gIterativeLastFormula")),
                                it.prop_pos,
                            ),
                            a.inference.clone().unwrap_or_else(|| nil("gInference")),
                            a.iterative_steps
                                .clone()
                                .unwrap_or_else(|| nil("gIterativeSteps")),
                        ))
                    }
                };
                content = Some(ItemContent::RegularStatement(Box::new(st)));
            }
            ItGeneralization | ItLociDeclaration => {
                let list = a
                    .qualified_segment_list
                    .take()
                    .unwrap_or_else(|| nil("gQualifiedSegmentList"));
                let n = list.len();
                let next_pos: Vec<Position> = list.iter().map(|s| s.pos()).collect();
                for (k, segm) in list.into_iter().enumerate() {
                    let item = a.ws_text_proper.new_item(it.item_kind, segm.pos(), cur_pos);
                    a.last_ws_item = Some(item);
                    it.last_ws_item = Some(item);
                    let w = a.ws_text_proper.item_mut(item);
                    w.content = Some(ItemContent::QualifiedSegment(Box::new(segm)));
                    w.item_end_pos = if k == n - 1 {
                        prev_pos
                    } else {
                        next_pos[k + 1]
                    };
                    a.insert_item(item);
                }
                if let Some(premises) = a.premises.take() {
                    let item = a.ws_text_proper.new_item(ItAssumption, a.such_pos, cur_pos);
                    a.last_ws_item = Some(item);
                    let w = a.ws_text_proper.item_mut(item);
                    w.content = Some(ItemContent::Assumption(Box::new(
                        Assumption::collective_assumption(a.that_pos, premises),
                    )));
                    w.item_end_pos = prev_pos;
                    it.last_ws_item = Some(item);
                    a.insert_item(item);
                }
            }
            ItExistentialAssumption => {
                content = Some(ItemContent::Assumption(Box::new(
                    Assumption::existential_assumption(
                        it.item_pos,
                        a.qualified_segment_list
                            .clone()
                            .unwrap_or_else(|| nil("gQualifiedSegmentList")),
                        a.premises.take().unwrap_or_else(|| nil("gPremises")),
                    ),
                )));
            }
            ItSupposeHead | ItCaseHead | ItAssumption => {
                let c = if let Some(premises) = a.premises.take() {
                    Assumption::collective_assumption(a.that_pos, premises)
                } else {
                    Assumption::single_assumption(
                        it.item_pos,
                        Proposition::new(it.label.clone(), a.last_formula(), it.prop_pos),
                    )
                };
                let last = a.last_ws_item.unwrap_or_else(|| nil("gLastWSItem"));
                a.ws_text_proper.item_mut(last).content =
                    Some(ItemContent::Assumption(Box::new(c)));
            }
            ItDefMode => {
                let d = if a.expandable {
                    ModeDefinition::expandable_mode_definition(
                        a.pattern_pos,
                        a.pattern(),
                        a.last_type(),
                    )
                } else {
                    let d = ModeDefinition::standard_mode_definition(
                        a.pattern_pos,
                        a.redefinitions,
                        a.pattern(),
                        a.specification.clone(),
                        a.definiens.clone(),
                    );
                    if !a.redefinitions {
                        a.correctness_conditions
                            .include(CorrectnessKind::SyExistence);
                    }
                    d
                };
                content = Some(ItemContent::ModeDefinition(Box::new(d)));
            }
            ItDefFunc => {
                content = Some(ItemContent::FunctorDefinition(Box::new(
                    FunctorDefinition::new(
                        a.pattern_pos,
                        a.redefinitions,
                        a.pattern(),
                        a.specification.clone(),
                        a.defining_way,
                        a.definiens.clone(),
                    ),
                )));
            }
            ItDefAttr => {
                content = Some(ItemContent::AttributeDefinition(Box::new(
                    AttributeDefinition::new(
                        a.pattern_pos,
                        a.redefinitions,
                        a.pattern(),
                        a.definiens.clone(),
                    ),
                )));
            }
            ItDefPred => {
                content = Some(ItemContent::PredicateDefinition(Box::new(
                    PredicateDefinition::new(
                        a.pattern_pos,
                        a.redefinitions,
                        a.pattern(),
                        a.definiens.clone(),
                    ),
                )));
            }
            ItDefStruct => {
                content = Some(ItemContent::StructureDefinition(Box::new(
                    StructureDefinition::new(
                        a.pattern_pos,
                        a.struct_prefixes
                            .clone()
                            .unwrap_or_else(|| nil("gStructPrefixes")),
                        a.constructor_nr,
                        a.params.clone().unwrap_or_default(),
                        a.struct_fields
                            .clone()
                            .unwrap_or_else(|| nil("gStructFields")),
                    ),
                )));
            }
            ItPredSynonym | ItPredAntonym | ItFuncNotation | ItModeNotation | ItAttrSynonym
            | ItAttrAntonym => {
                content = Some(ItemContent::NotationDeclaration(Box::new(
                    NotationDeclaration::new(
                        a.new_pattern_pos,
                        it.item_kind,
                        a.new_pattern(),
                        a.pattern(),
                    ),
                )));
            }
            ItCluster => {
                let consequent = || a.consequent.clone().unwrap_or_else(|| nil("gConsequent"));
                let c = match a.cluster_sort {
                    ClusterRegistrationKind::ExistentialRegistration => {
                        Cluster::e_cluster(it.item_pos, consequent(), a.last_type.clone())
                    }
                    ClusterRegistrationKind::ConditionalRegistration => Cluster::c_cluster(
                        it.item_pos,
                        a.antecedent.clone().unwrap_or_else(|| nil("gAntecedent")),
                        consequent(),
                        a.last_type.clone(),
                    ),
                    ClusterRegistrationKind::FunctorialRegistration => Cluster::f_cluster(
                        it.item_pos,
                        a.cluster_term
                            .clone()
                            .unwrap_or_else(|| nil("gClusterTerm")),
                        consequent(),
                        a.last_type.clone(),
                    ),
                };
                a.correctness_conditions.include(match a.cluster_sort {
                    ClusterRegistrationKind::ExistentialRegistration => {
                        CorrectnessKind::SyExistence
                    }
                    _ => CorrectnessKind::SyCoherence,
                });
                content = Some(ItemContent::Cluster(Box::new(c)));
            }
            ItIdentify => {
                content = Some(ItemContent::IdentifyRegistration(Box::new(
                    IdentifyRegistration::new(
                        it.item_pos,
                        a.new_pattern(),
                        a.pattern(),
                        a.idenify_eq_loci_list.clone().unwrap_or_default(),
                    ),
                )));
                a.correctness_conditions
                    .include(CorrectnessKind::SyCompatibility);
            }
            ItReduction => {
                content = Some(ItemContent::ReduceRegistration(Box::new(
                    ReduceRegistration::new(
                        it.item_pos,
                        a.left_term_in_reduction
                            .clone()
                            .unwrap_or_else(|| nil("gLeftTermInReduction")),
                        a.last_term(),
                    ),
                )));
                a.correctness_conditions
                    .include(CorrectnessKind::SyReducibility);
            }
            ItPropertyRegistration => {
                let id = it.last_ws_item.expect("nLastWSItem");
                match &mut a.ws_text_proper.item_mut(id).content {
                    Some(ItemContent::PropertyRegistration(r)) => {
                        r.justification = it.inference.clone()
                    }
                    _ => nil::<()>("nContent of itPropertyRegistration"),
                }
            }
            ItCorrCond => {
                content = Some(ItemContent::CorrectnessCondition(Box::new(
                    CorrectnessCondition::new(it.item_pos, a.corr_cond_sort, inference(&it)),
                )));
            }
            ItCorrectness => {
                content = Some(ItemContent::CorrectnessConditions(Box::new(
                    CorrectnessConditions::new(
                        it.item_pos,
                        a.correctness_conditions,
                        inference(&it),
                    ),
                )));
            }
            ItProperty => {
                content = Some(ItemContent::Property(Box::new(Property::new(
                    it.item_pos,
                    a.property_sort,
                    inference(&it),
                ))));
            }
            ItSchemeHead => {
                content = Some(ItemContent::Scheme(Box::new(Scheme::new(
                    a.scheme_id_nr,
                    a.scheme_id_pos,
                    a.scheme_params
                        .clone()
                        .unwrap_or_else(|| nil("gSchemeParams")),
                    a.scheme_premises.clone().unwrap_or_default(),
                    a.scheme_conclusion
                        .clone()
                        .unwrap_or_else(|| nil("gSchemeConclusion")),
                ))));
            }
            _ => {}
        }
        if let Some(c) = content {
            let id = it.last_ws_item.unwrap_or_else(|| nil("nLastWSItem"));
            a.ws_text_proper.item_mut(id).content = Some(c);
        }
        let still_correct = self.still_correct;
        let b = self.add.top_block();
        let linked = b.linked;
        let link_pos = b.link_pos;
        if linked {
            self.add.top_block().linked = false;
            self.error(link_pos, 178);
        }
        let b = self.add.top_block();
        b.link_allowed = it.linkable;
        b.link_prohibited = !it.linkable;
        if !still_correct {
            b.link_allowed = false;
            b.link_prohibited = false;
        }
        let a = &mut self.add;
        if a.defining_way != HowToDefine::DfEmpty {
            let def = a.definiens.as_ref().unwrap_or_else(|| nil("gDefiniens"));
            if def.def_sort() == DefiniensSort::ConditionalDefiniens {
                a.correctness_conditions
                    .include(CorrectnessKind::SyConsistency);
            }
            if a.redefinitions {
                a.correctness_conditions
                    .include(CorrectnessKind::SyCompatibility);
            }
        }
    }

    /// extItemObj.ProcessModeSynonym, ProcessAttrSynonym, ProcessAttrAntonym,
    /// ProcessPredSynonym, ProcessPredAntonym, ProcessFuncSynonym,
    /// ProcessFuncIdentify (the same code).
    pub fn itm_process_synonym(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        a.new_pattern_pos = a.pattern_pos;
        a.new_pattern = a.pattern.clone();
    }

    /// extItemObj.StartAttributes
    pub fn itm_start_attributes(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.attr_coll = Some(Vec::new());
    }

    /// extItemObj.StartSentence
    pub fn itm_start_sentence(&mut self) {
        if !H::ADDITION {
            H::start_sentence(self);
            return;
        }
        let p = self.scan.cur_pos;
        self.add.top_item().prop_pos = p;
    }

    /// extItemObj.FinishAntecedent
    pub fn itm_finish_antecedent(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        a.cluster_sort = ClusterRegistrationKind::ConditionalRegistration;
        a.antecedent = a.attr_coll.clone();
    }

    /// extItemObj.FinishConsequent
    pub fn itm_finish_consequent(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        a.consequent = a.attr_coll.clone();
    }

    /// extItemObj.FinishClusterTerm
    pub fn itm_finish_cluster_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        a.cluster_sort = ClusterRegistrationKind::FunctorialRegistration;
        a.cluster_term = a.last_term.clone();
    }

    /// extItemObj.CompleteFuncIdentify
    pub fn itm_complete_func_identify(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.idenify_eq_loci_list = None;
        if self.scan.cur_word.kind == SY_WHEN {
            self.add.idenify_eq_loci_list = Some(Vec::new());
        }
    }

    /// extItemObj.ProcessLeftLocus
    pub fn itm_process_left_locus(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.left_locus = Some(Locus::new(self.scan.cur_pos, self.get_identifier()));
    }

    /// extItemObj.ProcessRightLocus
    pub fn itm_process_right_locus(&mut self) {
        if !H::ADDITION {
            return;
        }
        let right = Locus::new(self.scan.cur_pos, self.get_identifier());
        let prev_pos = self.scan.prev_pos;
        let a = &mut self.add;
        let left = a.left_locus.clone().unwrap_or_else(|| nil("gLeftLocus"));
        a.idenify_eq_loci_list
            .as_mut()
            .unwrap_or_else(|| nil("gIdenifyEqLociList"))
            .push(LociEquality::new(prev_pos, left, right));
    }

    /// extItemObj.ProcessFuncReduction
    pub fn itm_process_func_reduction(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        a.new_pattern_pos = a.pattern_pos;
        a.left_term_in_reduction = a.last_term.clone();
    }

    /// extItemObj.StartFixedVariables
    pub fn itm_start_fixed_variables(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.qualified_segment_list = Some(Vec::new());
    }

    /// extItemObj.StartFixedSegment
    pub fn itm_start_fixed_segment(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.qualified_segment = Vec::new();
        self.add.segment_pos = self.scan.cur_pos;
    }

    /// extItemObj.ProcessFixedVariable
    pub fn itm_process_fixed_variable(&mut self) {
        if !H::ADDITION {
            return;
        }
        let v = Variable::new(self.scan.cur_pos, self.get_identifier());
        self.add.qualified_segment.push(v);
    }

    /// extItemObj.ProcessBeing
    pub fn itm_process_being(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.last_type = None;
    }

    /// extItemObj.FinishFixedSegment
    pub fn itm_finish_fixed_segment(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let vars = std::mem::take(&mut a.qualified_segment);
        let list = a
            .qualified_segment_list
            .as_mut()
            .unwrap_or_else(|| nil("gQualifiedSegmentList"));
        if let Some(ty) = &a.last_type {
            list.push(QualifiedSegment::explicitly_qualified(
                a.segment_pos,
                vars,
                ty.clone(),
            ));
        } else {
            for v in vars {
                list.push(QualifiedSegment::implicitly_qualified(v.pos, v));
            }
        }
    }

    /// extItemObj.FinishFixedVariables
    pub fn itm_finish_fixed_variables(&mut self) {
        if !H::ADDITION {
            H::finish_fixed_variables(self);
            return;
        }
        self.add.such_that_occ = self.scan.cur_word.kind == SY_SUCH;
        self.add.such_pos = self.scan.cur_pos;
        self.add.premises = None;
    }

    /// extItemObj.StartAssumption, StartCollectiveAssumption
    pub fn itm_start_assumption(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.premises = Some(Vec::new());
        self.add.that_pos = self.scan.cur_pos;
    }

    /// extItemObj.FinishAssumption
    pub fn itm_finish_assumption(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.top_block().has_assumptions = true;
    }

    /// extItemObj.ProcessMeans, ProcessEquals
    pub fn itm_process_means(&mut self, way: HowToDefine) {
        if !H::ADDITION {
            if way == HowToDefine::DfMeans {
                H::process_means(self)
            } else {
                H::process_equals(self)
            }
            return;
        }
        let p = self.scan.cur_pos;
        let a = &mut self.add;
        a.def_lab_id = 0;
        a.def_lab_pos = p;
        a.defining_way = way;
        a.otherwise = None;
        a.means_pos = p;
    }

    /// extItemObj.FinishOtherwise
    pub fn itm_finish_otherwise(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        a.otherwise = if a.defining_way == HowToDefine::DfEquals {
            a.last_term.clone().map(DefExpr::Term)
        } else {
            a.last_formula.clone().map(DefExpr::Formula)
        };
    }

    /// extItemObj.StartDefiniens
    pub fn itm_start_definiens(&mut self) {
        if !H::ADDITION {
            H::start_definiens(self);
            return;
        }
        self.add.it_allowed = self.add.top_item().it_allowed;
    }

    /// extItemObj.StartGuard
    pub fn itm_start_guard(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        if a.partial_defs.is_none() {
            a.partial_defs = Some(Vec::new());
        }
        a.it_allowed = false;
        a.part_def = if a.defining_way == HowToDefine::DfMeans {
            a.last_formula.clone().map(DefExpr::Formula)
        } else {
            a.last_term.clone().map(DefExpr::Term)
        };
    }

    /// extItemObj.FinishGuard
    pub fn itm_finish_guard(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.it_allowed = self.add.top_item().it_allowed;
        let a = &mut self.add;
        let kind = match a.defining_way {
            HowToDefine::DfMeans => ExpKind::ExFormula,
            HowToDefine::DfEquals => ExpKind::ExTerm,
            HowToDefine::DfEmpty => return,
        };
        let part = a.part_def.clone().unwrap_or_else(|| nil("gPartDef"));
        let guard = a.last_formula();
        a.partial_defs
            .as_mut()
            .unwrap_or_else(|| nil("gPartialDefs"))
            .push(PartDef::new(DefExpression::new(kind, part), guard));
    }

    /// extItemObj.FinishSpecification, FinishConstructionType
    pub fn itm_finish_specification(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.specification = self.add.last_type.clone();
    }

    /// extItemObj.StartExpansion
    pub fn itm_start_expansion(&mut self) {
        if !H::ADDITION {
            return;
        }
        if self.add.redefinitions {
            self.err_imm(271);
        }
        self.add.definiens_prohibited = true;
        self.add.expandable = true;
    }

    /// extItemObj.StartAttributePattern
    pub fn itm_start_attribute_pattern(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.param_nbr = 0;
        self.add.params = None;
        self.add.locus = Some(Locus::new(self.scan.cur_pos, self.get_identifier()));
    }

    /// extItemObj.FinishAttributePattern
    pub fn itm_finish_attribute_pattern(&mut self) {
        if !H::ADDITION {
            return;
        }
        let cur = &self.scan.cur_word;
        if cur.kind == ATTRIBUTE_SYMBOL && self.still_correct {
            self.add
                .formats
                .collect_prefix_form(b'V', cur.nr, self.add.param_nbr);
        }
        let a = &mut self.add;
        a.pattern_pos = self.scan.cur_pos;
        a.constructor_nr = cur.nr;
        a.pattern = Some(Pattern::attribute_pattern(
            a.pattern_pos,
            a.locus.clone().unwrap_or_else(|| nil("gLocus")),
            a.constructor_nr,
            a.params.clone().unwrap_or_default(),
        ));
    }

    /// extItemObj.FinishSethoodProperties
    pub fn itm_finish_sethood_properties(&mut self) {
        if !H::ADDITION {
            return;
        }
        let it = self.add.items.last().expect("gItemPtr = nil");
        let (pos, id) = (it.item_pos, it.last_ws_item.expect("nLastWSItem"));
        let a = &mut self.add;
        let r = PropertyRegistration::sethood_registration(pos, a.property_sort, a.last_type());
        a.ws_text_proper.item_mut(id).content =
            Some(ItemContent::PropertyRegistration(Box::new(r)));
    }

    /// extItemObj.StartModePattern
    pub fn itm_start_mode_pattern(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        a.param_nbr = 0;
        a.params = None;
        a.pattern_pos = self.scan.cur_pos;
        a.constructor_nr = self.scan.cur_word.nr;
    }

    /// extItemObj.FinishModePattern
    pub fn itm_finish_mode_pattern(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        if self.still_correct {
            a.formats
                .collect_prefix_form(b'M', a.constructor_nr, a.param_nbr);
        }
        a.pattern = Some(Pattern::mode_pattern(
            a.pattern_pos,
            a.constructor_nr,
            a.params.clone().unwrap_or_default(),
        ));
    }

    /// extItemObj.StartPredicatePattern
    pub fn itm_start_predicate_pattern(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.param_nbr = 0;
        self.add.params = None;
    }

    /// extItemObj.ProcessPredicateSymbol
    pub fn itm_process_predicate_symbol(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        a.pattern_pos = self.scan.cur_pos;
        a.left_loci_nbr = a.param_nbr;
        a.left_loci = a.params.take();
        a.param_nbr = 0;
        a.constructor_nr = self.scan.cur_word.nr;
    }

    /// extItemObj.FinishPredicatePattern
    pub fn itm_finish_predicate_pattern(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        if self.still_correct {
            a.formats
                .collect_pred_form(a.constructor_nr, a.left_loci_nbr, a.param_nbr);
        }
        a.pattern = Some(Pattern::predicate_pattern(
            a.pattern_pos,
            a.left_loci.clone().unwrap_or_default(),
            a.constructor_nr,
            a.params.clone().unwrap_or_default(),
        ));
    }

    /// extItemObj.StartFunctorPattern
    pub fn itm_start_functor_pattern(&mut self) {
        if !H::ADDITION {
            return;
        }
        let cur = &self.scan.cur_word;
        let a = &mut self.add;
        a.pattern_pos = self.scan.cur_pos;
        a.sub_item_kind = cur.kind;
        match cur.kind {
            LEFT_CIRCUMFIX_SYMBOL => a.constructor_nr = cur.nr,
            SY_LEFT_SQUARE_BRACKET => {
                a.sub_item_kind = LEFT_CIRCUMFIX_SYMBOL;
                a.constructor_nr = SQUARE_BRACKET;
            }
            SY_LEFT_CURLY_BRACKET => {
                a.sub_item_kind = LEFT_CIRCUMFIX_SYMBOL;
                a.constructor_nr = CURLY_BRACKET;
            }
            _ => a.constructor_nr = 0,
        }
        a.param_nbr = 0;
        a.params = None;
    }

    /// extItemObj.ProcessFunctorSymbol
    pub fn itm_process_functor_symbol(&mut self) {
        if !H::ADDITION {
            return;
        }
        let cur = &self.scan.cur_word;
        let a = &mut self.add;
        a.pattern_pos = self.scan.cur_pos;
        if cur.kind == INFIX_OPERATOR_SYMBOL {
            a.sub_item_kind = INFIX_OPERATOR_SYMBOL;
            a.constructor_nr = cur.nr;
            a.left_loci_nbr = a.param_nbr;
            a.left_loci = a.params.take();
            a.param_nbr = 0;
        }
    }

    /// extItemObj.FinishFunctorPattern
    pub fn itm_finish_functor_pattern(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let params = a.params.clone().unwrap_or_default();
        match a.sub_item_kind {
            LEFT_CIRCUMFIX_SYMBOL => {
                let r = self.scan.cur_word.nr;
                if self.still_correct {
                    a.formats
                        .collect_bracket_form(a.constructor_nr, r, a.param_nbr, 0, 0);
                }
                a.pattern = Some(Pattern::circumfix_functor_pattern(
                    a.pattern_pos,
                    a.constructor_nr,
                    r,
                    params,
                ));
            }
            INFIX_OPERATOR_SYMBOL => {
                if self.still_correct {
                    a.formats
                        .collect_func_form(a.constructor_nr, a.left_loci_nbr, a.param_nbr);
                }
                a.pattern = Some(Pattern::infix_functor_pattern(
                    a.pattern_pos,
                    a.left_loci.clone().unwrap_or_default(),
                    a.constructor_nr,
                    params,
                ));
            }
            _ => {
                a.pattern = Some(Pattern::infix_functor_pattern(
                    a.pattern_pos,
                    a.left_loci.clone().unwrap_or_default(),
                    a.constructor_nr,
                    params,
                ));
            }
        }
    }

    /// extItemObj.StartVisible
    pub fn itm_start_visible(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.params = Some(Vec::new());
    }

    /// extItemObj.ProcessVisible
    pub fn itm_process_visible(&mut self) {
        if !H::ADDITION {
            return;
        }
        let l = Locus::new(self.scan.cur_pos, self.get_identifier());
        let a = &mut self.add;
        a.param_nbr += 1;
        if let Some(p) = &mut a.params {
            p.push(l);
        }
    }

    /// extItemObj.FinishPrefix
    pub fn itm_finish_prefix(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let t = a.last_type();
        a.struct_prefixes
            .as_mut()
            .unwrap_or_else(|| nil("gStructPrefixes"))
            .push(t);
    }

    /// extItemObj.ProcessStructureSymbol
    pub fn itm_process_structure_symbol(&mut self) {
        if !H::ADDITION {
            return;
        }
        let cur = &self.scan.cur_word;
        let a = &mut self.add;
        a.constructor_nr = 0;
        a.pattern_pos = self.scan.cur_pos;
        if cur.kind == STRUCTURE_SYMBOL {
            a.constructor_nr = cur.nr;
        }
        a.formats.collect_prefix_form(b'J', a.constructor_nr, 1);
        a.param_nbr = 0;
        a.params = None;
    }

    /// extItemObj.StartFields
    pub fn itm_start_fields(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        a.formats
            .collect_prefix_form(b'L', a.constructor_nr, a.param_nbr);
        a.in_aggr_pattern = true;
        a.struct_fields = Some(Vec::new());
        a.fields_nbr = 0;
    }

    /// extItemObj.FinishFields
    pub fn itm_finish_fields(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        a.formats
            .collect_prefix_form(b'G', a.constructor_nr, a.fields_nbr);
    }

    /// extItemObj.StartAggrPattSegment
    pub fn itm_start_aggr_patt_segment(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.struct_fields_segment = Some(Vec::new());
        self.add.sgm_pos = self.scan.cur_pos;
    }

    /// extItemObj.ProcessField
    pub fn itm_process_field(&mut self) {
        if !H::ADDITION {
            return;
        }
        let nr = self.scan.cur_word.nr;
        let p = self.scan.cur_pos;
        let a = &mut self.add;
        a.formats.collect_prefix_form(b'U', nr, 1);
        a.struct_fields_segment
            .as_mut()
            .unwrap_or_else(|| nil("gStructFieldsSegment"))
            .push(FieldSymbol::new(p, nr));
        a.fields_nbr += 1;
    }

    /// extItemObj.FinishAggrPattSegment
    pub fn itm_finish_aggr_patt_segment(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let seg = FieldSegment::new(
            a.sgm_pos,
            a.struct_fields_segment
                .clone()
                .unwrap_or_else(|| nil("gStructFieldsSegment")),
            a.last_type(),
        );
        a.struct_fields
            .as_mut()
            .unwrap_or_else(|| nil("gStructFields"))
            .push(seg);
    }

    /// extItemObj.ProcessSchemeName
    pub fn itm_process_scheme_name(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.scheme_id_nr = self.get_identifier();
        self.add.scheme_id_pos = self.scan.cur_pos;
        self.add.scheme_params = Some(Vec::new());
    }

    /// extItemObj.StartSchemeQualification
    pub fn itm_start_scheme_qualification(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.sub_item_kind = self.scan.cur_word.kind;
        self.add.type_list = Vec::new();
    }

    /// extItemObj.FinishSchemeQualification
    pub fn itm_finish_scheme_qualification(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.sub_item_pos = self.scan.cur_pos;
    }

    /// extItemObj.StartSchemeSegment
    pub fn itm_start_scheme_segment(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.sub_item_pos = self.scan.cur_pos;
        self.add.sch_var_ids = Vec::new();
    }

    /// extItemObj.ProcessSchemeVariable
    pub fn itm_process_scheme_variable(&mut self) {
        if !H::ADDITION {
            return;
        }
        let v = Variable::new(self.scan.cur_pos, self.get_identifier());
        self.add.sch_var_ids.push(v);
    }

    /// extItemObj.FinishSchemeSegment
    pub fn itm_finish_scheme_segment(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let seg = match a.sub_item_kind {
            SY_LEFT_PARANTHESIS => SchemeSegment::functor_segment(
                a.sub_item_pos,
                std::mem::take(&mut a.sch_var_ids),
                std::mem::take(&mut a.type_list),
                a.last_type(),
            ),
            SY_LEFT_SQUARE_BRACKET => SchemeSegment::new(
                a.sub_item_pos,
                SchemeSegmentKind::PredicateSegment,
                std::mem::take(&mut a.sch_var_ids),
                std::mem::take(&mut a.type_list),
            ),
            _ => return,
        };
        a.scheme_params
            .as_mut()
            .unwrap_or_else(|| nil("gSchemeParams"))
            .push(seg);
    }

    /// extItemObj.FinishSchemeThesis
    pub fn itm_finish_scheme_thesis(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.scheme_conclusion = self.add.last_formula.clone();
        self.add.scheme_premises = Some(Vec::new());
    }

    /// extItemObj.FinishSchemePremise
    pub fn itm_finish_scheme_premise(&mut self) {
        if !H::ADDITION {
            return;
        }
        let it = self.add.items.last().expect("gItemPtr = nil");
        let prop = Proposition::new(it.label.clone(), self.add.last_formula(), it.prop_pos);
        self.add
            .scheme_premises
            .as_mut()
            .unwrap_or_else(|| nil("gSchemePremises"))
            .push(prop);
    }

    /// extItemObj.StartReservationSegment
    pub fn itm_start_reservation_segment(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.res_idents = Some(Vec::new());
        self.add.res_pos = self.scan.cur_pos;
    }

    /// extItemObj.ProcessReservedIdentifier
    pub fn itm_process_reserved_identifier(&mut self) {
        if !H::ADDITION {
            return;
        }
        let v = Variable::new(self.scan.cur_pos, self.get_identifier());
        self.add
            .res_idents
            .as_mut()
            .unwrap_or_else(|| nil("gResIdents"))
            .push(v);
    }

    /// extItemObj.FinishReservationSegment
    pub fn itm_finish_reservation_segment(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (cur_pos, prev_pos) = (self.scan.cur_pos, self.scan.prev_pos);
        let a = &mut self.add;
        let item = a
            .ws_text_proper
            .new_item(ItemKind::ItReservation, a.res_pos, cur_pos);
        a.last_ws_item = Some(item);
        let seg = ReservationSegment::new(
            a.res_idents.clone().unwrap_or_else(|| nil("gResIdents")),
            a.last_type(),
        );
        let w = a.ws_text_proper.item_mut(item);
        w.content = Some(ItemContent::ReservationSegment(Box::new(seg)));
        w.item_end_pos = prev_pos;
        a.top_item().last_ws_item = Some(item);
        a.insert_item(item);
    }

    /// extItemObj.StartPrivateDefiniendum
    pub fn itm_start_private_definiendum(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.private_id = self.get_identifier();
        self.add.private_id_pos = self.scan.cur_pos;
        self.add.dol_allowed = true;
        self.add.type_list = Vec::new();
    }

    /// extItemObj.FinishLocusType
    pub fn itm_finish_locus_type(&mut self) {
        if !H::ADDITION {
            return;
        }
        let t = self.add.last_type();
        self.add.type_list.push(t);
    }

    /// extItemObj.CreateExpression: extExpressionObj.Init
    pub fn create_expression(&mut self, _kind: ExpKind) {
        if !H::ADDITION {
            return;
        }
        self.add.exp_created = true;
        self.add.term_nbr = 0;
    }

    /// extItemObj.FinishPrivateConstant
    pub fn itm_finish_private_constant(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (cur_pos, prev_pos) = (self.scan.cur_pos, self.scan.prev_pos);
        let a = &mut self.add;
        let item_pos = a.items.last().expect("gItemPtr = nil").item_pos;
        let item = a
            .ws_text_proper
            .new_item(ItemKind::ItConstantDefinition, item_pos, cur_pos);
        a.last_ws_item = Some(item);
        let d =
            ConstantDefinition::new(Variable::new(a.private_id_pos, a.private_id), a.last_term());
        let w = a.ws_text_proper.item_mut(item);
        w.content = Some(ItemContent::ConstantDefinition(Box::new(d)));
        w.item_end_pos = prev_pos;
        a.insert_item(item);
        let it = a.top_item();
        it.last_ws_item = Some(item);
        it.item_pos = cur_pos;
    }

    /// extItemObj.StartPrivateConstant, ProcessReconsideredVariable,
    /// ProcessExemplifyingVariable
    pub fn itm_start_private_constant(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.private_id = self.get_identifier();
        self.add.private_id_pos = self.scan.cur_pos;
    }

    /// extItemObj.StartPrivateDefiniens
    pub fn itm_start_private_definiens(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.dol_allowed = true;
    }

    /// extItemObj.FinishPrivateFuncDefinienition
    pub fn itm_finish_private_func_definienition(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let d = PrivateFunctorDefinition::new(
            Variable::new(a.private_id_pos, a.private_id),
            std::mem::take(&mut a.type_list),
            a.last_term(),
        );
        let id = a
            .items
            .last()
            .expect("gItemPtr = nil")
            .last_ws_item
            .expect("nLastWSItem");
        a.ws_text_proper.item_mut(id).content =
            Some(ItemContent::PrivateFunctorDefinition(Box::new(d)));
    }

    /// extItemObj.FinishPrivatePredDefinienition
    pub fn itm_finish_private_pred_definienition(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let d = PrivatePredicateDefinition::new(
            Variable::new(a.private_id_pos, a.private_id),
            std::mem::take(&mut a.type_list),
            a.last_formula(),
        );
        let id = a
            .items
            .last()
            .expect("gItemPtr = nil")
            .last_ws_item
            .expect("nLastWSItem");
        a.ws_text_proper.item_mut(id).content =
            Some(ItemContent::PrivatePredicateDefinition(Box::new(d)));
    }

    /// extItemObj.FinishReconsideredTerm
    pub fn itm_finish_reconsidered_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let c = TypeChange::new(
            TypeChangeSort::Equating,
            Variable::new(a.private_id_pos, a.private_id),
            Some(a.last_term()),
        );
        a.reconsider_list
            .as_mut()
            .unwrap_or_else(|| nil("gReconsiderList"))
            .push(c);
    }

    /// extItemObj.FinishDefaultTerm
    pub fn itm_finish_default_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let c = TypeChange::new(
            TypeChangeSort::VariableIdentifier,
            Variable::new(a.private_id_pos, a.private_id),
            None,
        );
        a.reconsider_list
            .as_mut()
            .unwrap_or_else(|| nil("gReconsiderList"))
            .push(c);
    }

    /// extItemObj.FinishCondition
    pub fn itm_finish_condition(&mut self) {
        if !H::ADDITION {
            return;
        }
        let it = self.add.items.last().expect("gItemPtr = nil");
        let prop = Proposition::new(it.label.clone(), self.add.last_formula(), it.prop_pos);
        self.add.premises.get_or_insert_with(Vec::new).push(prop);
    }

    /// extItemObj.FinishHypothesis
    pub fn itm_finish_hypothesis(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        if let Some(premises) = &mut a.premises {
            let it = a.items.last().expect("gItemPtr = nil");
            let f = a
                .last_formula
                .clone()
                .unwrap_or_else(|| nil("gLastFormula"));
            premises.push(Proposition::new(it.label.clone(), f, it.prop_pos));
        }
    }

    /// extItemObj.FinishExemplifyingVariable
    pub fn itm_finish_exemplifying_variable(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (cur_pos, prev_pos) = (self.scan.cur_pos, self.scan.prev_pos);
        let a = &mut self.add;
        let item_pos = a.items.last().expect("gItemPtr = nil").item_pos;
        let item = a
            .ws_text_proper
            .new_item(ItemKind::ItExemplification, item_pos, cur_pos);
        a.last_ws_item = Some(item);
        let e = Example::new(
            Some(Variable::new(a.private_id_pos, a.private_id)),
            a.last_term.clone(),
        );
        let w = a.ws_text_proper.item_mut(item);
        w.content = Some(ItemContent::Example(Box::new(e)));
        w.item_end_pos = prev_pos;
        a.insert_item(item);
        let it = a.top_item();
        it.last_ws_item = Some(item);
        it.item_pos = cur_pos;
    }

    /// extItemObj.StartExemplifyingTerm
    pub fn itm_start_exemplifying_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let in_diffuse = self.add.blocks.last().expect("gBlockPtr = nil").in_diffuse;
        if self.scan.cur_word.kind == IDENTIFIER
            && in_diffuse
            && matches!(self.scan.ahead_word.kind, SY_COMMA | SY_SEMICOLON)
        {
            self.add.private_id = self.get_identifier();
            self.add.private_id_pos = self.scan.cur_pos;
        } else {
            self.add.private_id = 0;
        }
    }

    /// extItemObj.FinishExemplifyingTerm
    pub fn itm_finish_exemplifying_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (cur_pos, prev_pos) = (self.scan.cur_pos, self.scan.prev_pos);
        let a = &mut self.add;
        let item_pos = a.items.last().expect("gItemPtr = nil").item_pos;
        let item = a
            .ws_text_proper
            .new_item(ItemKind::ItExemplification, item_pos, cur_pos);
        a.last_ws_item = Some(item);
        let e = if a.private_id != 0 {
            Example::new(Some(Variable::new(a.private_id_pos, a.private_id)), None)
        } else {
            Example::new(None, a.last_term.clone())
        };
        let w = a.ws_text_proper.item_mut(item);
        w.content = Some(ItemContent::Example(Box::new(e)));
        w.item_end_pos = prev_pos;
        a.insert_item(item);
        let it = a.top_item();
        it.last_ws_item = Some(item);
        it.item_pos = cur_pos;
    }

    /// extItemObj.ProcessCorrectness
    pub fn itm_process_correctness(&mut self) {
        if !H::ADDITION {
            return;
        }
        if self.scan.cur_word.kind != SY_CORRECTNESS
            && self.add.correctness_conditions != CorrectnessConditionsSet::new()
            && !self.axioms_allowed
        {
            let p = self.add.def_pos;
            self.error(p, 73);
        }
    }

    /// extItemObj.StartConstructionType
    pub fn itm_start_construction_type(&mut self) {
        if !H::ADDITION {
            return;
        }
        if self.add.redefinitions && self.scan.cur_word.kind == SY_ARROW {
            self.add
                .correctness_conditions
                .include(CorrectnessKind::SyCoherence);
        }
    }

    /// extItemObj.ProcessLabel
    pub fn itm_process_label(&mut self) {
        if !H::ADDITION {
            H::process_label(self);
            return;
        }
        let cur = &self.scan.cur_word;
        let mut nr = 0;
        if cur.kind == IDENTIFIER && self.scan.ahead_word.kind == SY_COLON {
            nr = cur.nr;
        }
        let p = self.scan.cur_pos;
        let it = self.add.top_item();
        it.label_id_nr = nr;
        it.label_id_pos = p;
        it.label = Some(Label::new(nr, p));
    }

    /// extItemObj.StartRegularStatement
    pub fn itm_start_regular_statement(&mut self) {
        if !H::ADDITION {
            return;
        }
        let k = if self.scan.cur_word.kind == SY_NOW {
            RegularStatementKind::StDiffuseStatement
        } else {
            RegularStatementKind::StCompactStatement
        };
        self.add.top_item().regular_statement_kind = k;
    }

    /// extItemObj.ProcessDefiniensLabel
    pub fn itm_process_definiens_label(&mut self) {
        if !H::ADDITION {
            H::process_definiens_label(self);
            return;
        }
        let cur = &self.scan.cur_word;
        let a = &mut self.add;
        a.def_lab_id = 0;
        a.def_lab_pos = self.scan.cur_pos;
        if cur.kind == IDENTIFIER && self.scan.ahead_word.kind == SY_COLON {
            a.def_lab_id = cur.nr;
        }
        a.def_label = Some(Label::new(a.def_lab_id, a.def_lab_pos));
    }

    fn scheme_justification(&mut self) -> (&mut i32, &mut i32, &mut Position) {
        match self.add.top_item().inference.as_mut().map(|j| &mut j.body) {
            Some(JustificationBody::Scheme {
                sch_file_nr,
                scheme_id_nr,
                scheme_inf_pos,
                ..
            }) => (sch_file_nr, scheme_id_nr, scheme_inf_pos),
            _ => nil("SchemeJustificationPtr(nInference)"),
        }
    }

    /// extItemObj.ProcessSchemeReference
    pub fn itm_process_scheme_reference(&mut self) {
        if !H::ADDITION {
            return;
        }
        if self.scan.cur_word.kind == IDENTIFIER {
            let (nr, p) = (self.scan.cur_word.nr, self.scan.cur_pos);
            let (_, id, pos) = self.scheme_justification();
            *id = nr;
            *pos = p;
        }
    }

    /// extItemObj.StartLibraryReferences, StartSchemeLibraryReference
    pub fn itm_start_library_references(&mut self) {
        if !H::ADDITION {
            H::start_library_references(self);
            return;
        }
        self.add.the_file_nr = self.scan.cur_word.nr;
    }

    fn references(&mut self) -> &mut Vec<Reference> {
        self.add
            .top_item()
            .inference
            .as_mut()
            .unwrap_or_else(|| nil("nInference"))
            .references_mut()
    }

    /// extItemObj.ProcessPrivateReference
    pub fn itm_process_private_reference(&mut self) {
        if !H::ADDITION {
            H::process_private_reference(self);
            return;
        }
        let r = Reference::local_reference(self.get_identifier(), self.scan.cur_pos);
        self.references().push(r);
    }

    /// extItemObj.ProcessDef
    pub fn itm_process_def(&mut self) {
        if !H::ADDITION {
            H::process_def(self);
            return;
        }
        self.add.definitional =
            self.scan.cur_word.kind == REFERENCE_SORT && self.scan.cur_word.nr == SY_DEF_REF;
    }

    /// extItemObj.ProcessTheoremNumber
    pub fn itm_process_theorem_number(&mut self) {
        if !H::ADDITION {
            H::process_theorem_number(self);
            return;
        }
        if self.scan.cur_word.kind != NUMERAL {
            return;
        }
        if self.scan.cur_word.nr == 0 {
            self.err_imm(146);
            return;
        }
        let (nr, p, f) = (
            self.scan.cur_word.nr,
            self.scan.cur_pos,
            self.add.the_file_nr,
        );
        let r = if self.add.definitional {
            Reference::definition_reference(f, nr, p)
        } else {
            Reference::theorem_reference(f, nr, p)
        };
        self.references().push(r);
    }

    /// extItemObj.ProcessSchemeNumber
    pub fn itm_process_scheme_number(&mut self) {
        if !H::ADDITION {
            return;
        }
        if self.scan.cur_word.kind != NUMERAL {
            return;
        }
        if self.scan.cur_word.nr == 0 {
            self.err_imm(146);
            return;
        }
        let (nr, p, f) = (
            self.scan.cur_word.nr,
            self.scan.prev_pos,
            self.add.the_file_nr,
        );
        let (file, id, pos) = self.scheme_justification();
        *file = f;
        *id = nr;
        *pos = p;
    }

    /// extItemObj.StartJustification
    pub fn itm_start_justification(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        let mut j = None;
        if self.scan.cur_word.kind == SY_PROOF {
            j = Some(if self.proof_pragma {
                Justification::new(InferenceKind::InfProof, p)
            } else {
                Justification::new(InferenceKind::InfSkippedProof, p)
            });
        }
        self.add.top_item().inference = j;
    }

    /// extItemObj.StartSimpleJustification
    pub fn itm_start_simple_justification(&mut self) {
        if !H::ADDITION {
            H::start_simple_justification(self);
            return;
        }
        let b = self.add.blocks.last().expect("gBlockPtr = nil");
        let (linked, link_pos) = (b.linked, b.link_pos);
        let j = match self.scan.cur_word.kind {
            SY_FROM => Justification::scheme(self.scan.cur_pos, 0, 0),
            SY_BY => Justification::straightforward(self.scan.cur_pos, linked, link_pos),
            _ => Justification::straightforward(self.scan.prev_pos, linked, link_pos),
        };
        self.add.top_item().inference = Some(j);
    }

    /// extItemObj.FinishSimpleJustification
    pub fn itm_finish_simple_justification(&mut self) {
        if !H::ADDITION {
            H::finish_simple_justification(self);
            return;
        }
        let still_correct = self.still_correct;
        let cur_kind = self.scan.cur_word.kind;
        let b = self.add.blocks.last().expect("gBlockPtr = nil");
        let (linked, link_allowed) = (b.linked, b.link_allowed);
        let j = self
            .add
            .top_item()
            .inference
            .as_mut()
            .unwrap_or_else(|| nil("nInference"));
        let scheme_id_0 = matches!(
            j.body,
            JustificationBody::Scheme {
                scheme_id_nr: 0,
                ..
            }
        );
        if !still_correct
            || (cur_kind != SY_SEMICOLON && cur_kind != SY_DOT_EQUALS)
            || (j.inf_sort == InferenceKind::InfStraightforwardJustification
                && linked
                && !link_allowed)
            || (j.inf_sort == InferenceKind::InfSchemeJustification && scheme_id_0)
        {
            j.inf_sort = InferenceKind::InfError;
        }
        if matches!(
            j.inf_sort,
            InferenceKind::InfStraightforwardJustification | InferenceKind::InfError
        ) {
            self.add.top_block().linked = false;
        }
    }

    /// extItemObj.FinishCompactStatement
    pub fn itm_finish_compact_statement(&mut self) {
        if !H::ADDITION {
            return;
        }
        if self.scan.cur_word.kind == SY_DOT_EQUALS {
            let a = &mut self.add;
            a.iterative_last_formula = a.last_formula.clone();
            a.top_block().linked = false;
            a.iterative_steps = Some(Vec::new());
            let it = a.top_item();
            it.regular_statement_kind = RegularStatementKind::StIterativeEquality;
            a.inference = a.items.last().unwrap().inference.clone();
        }
    }

    /// extItemObj.StartIterativeStep
    pub fn itm_start_iterative_step(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.iter_pos = self.scan.cur_pos;
    }

    /// extItemObj.FinishIterativeStep
    pub fn itm_finish_iterative_step(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let step = IterativeStep::new(
            a.iter_pos,
            a.last_term(),
            inference(a.items.last().expect("gItemPtr = nil")),
        );
        a.iterative_steps
            .as_mut()
            .unwrap_or_else(|| nil("gIterativeSteps"))
            .push(step);
    }

    /// extItemObj.FinishDefiniens
    pub fn itm_finish_definiens(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let (kind, last) = match a.defining_way {
            HowToDefine::DfMeans => (
                ExpKind::ExFormula,
                a.last_formula.clone().map(DefExpr::Formula),
            ),
            HowToDefine::DfEquals => (ExpKind::ExTerm, a.last_term.clone().map(DefExpr::Term)),
            HowToDefine::DfEmpty => (ExpKind::ExNull, None),
        };
        if kind != ExpKind::ExNull {
            a.definiens = Some(if let Some(parts) = a.partial_defs.clone() {
                let other = a.otherwise.clone().map(|o| DefExpression::new(kind, o));
                Definiens::conditional_definiens(a.means_pos, a.def_label.clone(), parts, other)
            } else {
                let e = last.unwrap_or_else(|| nil("the definiens expression"));
                Definiens::simple_definiens(
                    a.means_pos,
                    a.def_label.clone(),
                    DefExpression::new(kind, e),
                )
            });
        }
        let item_kind = a.items.last().expect("gItemPtr = nil").item_kind;
        if !a.redefinitions && item_kind == ItemKind::ItDefFunc {
            if a.defining_way == HowToDefine::DfMeans {
                let mut s = CorrectnessConditionsSet::new();
                s.include(CorrectnessKind::SyExistence);
                s.include(CorrectnessKind::SyUniqueness);
                a.correctness_conditions = s;
            } else if a.defining_way == HowToDefine::DfEquals {
                let mut s = CorrectnessConditionsSet::new();
                s.include(CorrectnessKind::SyCoherence);
                a.correctness_conditions = s;
            }
        }
    }

    // S u b e x p r e s s i o n s   h a n d l i n g

    /// extExpressionObj.CreateSubexpression: extSubexpObj.Init, pushing it.
    pub fn create_subexpression(&mut self) {
        if !H::ADDITION {
            return;
        }
        let t = self.add.term_nbr;
        let mut arg_list = vec![(0, 0); MAX_ARG_LIST_NBR + 1];
        arg_list[0].0 = t + 1;
        self.add.subexps.push(ExtSubexp {
            term_base: t,
            right_arg_base: 0,
            subexp_pos: Position::default(),
            not_pos: Position::default(),
            restr_pos: Position::default(),
            qua_pos: Position::default(),
            spelling: 0,
            symbol_nr: 0,
            r_symbol_nr: 0,
            connective: 0,
            next_word: 0,
            mode_kind: 0,
            mode_nr: 0,
            right_side_of_pred_pos: Position::default(),
            multi_predicate_list: Vec::new(),
            sample: None,
            all_pos: Position::default(),
            post_qual_list: Vec::new(),
            qualified_segments: Vec::new(),
            segment_ident_coll: Vec::new(),
            segment_pos: Position::default(),
            first_sentential_operand: None,
            restriction: None,
            attr_collection: Vec::new(),
            none_occ: false,
            non_pos: Position::default(),
            post_negated: false,
            arg_list_nbr: 0,
            arg_list,
            func: vec![FuncEntry::default(); MAX_ARG_LIST_NBR + 1],
        });
    }

    /// extSubexpObj.StartAttributes
    pub fn sub_start_attributes(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.top_sub().attr_collection = Vec::new();
        self.add.last_type = None;
    }

    /// extSubexpObj.ProcessNon
    pub fn sub_process_non(&mut self) {
        if !H::ADDITION {
            return;
        }
        let non = self.scan.cur_word.kind == SY_NON;
        let p = self.scan.cur_pos;
        let s = self.add.top_sub();
        s.none_occ = non;
        s.non_pos = p;
    }

    /// extSubexpObj.ProcessAttribute
    pub fn sub_process_attribute(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (cur, p) = (&self.scan.cur_word, self.scan.cur_pos);
        let a = &mut self.add;
        let term_base = a.top_sub().term_base;
        let adj = if cur.kind == ATTRIBUTE_SYMBOL {
            let n = a
                .formats
                .look_up_prefix_format(b'V', cur.nr, a.term_nbr - term_base + 1);
            if n == 0 {
                let adj = Adjective::new(p, 0, a.create_args(term_base + 1));
                self.err.error(p, 175);
                adj
            } else {
                let mut adj = Adjective::new(p, cur.nr, a.create_args(term_base + 1));
                let s = a.subexps.last().unwrap();
                if s.none_occ {
                    adj = Adjective::negated_adjective(s.non_pos, adj);
                }
                adj
            }
        } else {
            Adjective::new(p, 0, a.create_args(term_base + 1))
        };
        a.last_adjective = Some(adj.clone());
        a.top_sub().attr_collection.push(adj);
    }

    /// extSubexpObj.StartAttributeArguments
    pub fn sub_start_attribute_arguments(&mut self) {
        if !H::ADDITION {
            return;
        }
        let t = self.add.term_nbr;
        self.add.top_sub().term_base = t;
    }

    /// extSubexpObj.CompleteAttributeArguments, FinishAttributeArguments
    pub fn sub_complete_attribute_arguments(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (p, t) = (self.scan.cur_pos, self.add.term_nbr);
        let s = self.add.top_sub();
        s.subexp_pos = p;
        s.right_arg_base = t;
    }

    /// extSubexpObj.CompleteAdjectiveCluster
    pub fn sub_complete_adjective_cluster(&mut self) {
        if !H::ADDITION {
            return;
        }
        let list = std::mem::take(&mut self.add.top_sub().attr_collection);
        self.add.attr_coll = Some(list);
    }

    /// extSubexpObj.CompleteClusterTerm
    pub fn sub_complete_cluster_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let base = self.add.top_sub().term_base;
        if self.add.term_nbr - base > 1 {
            self.err_imm(379);
            self.add.last_term = Some(Term::incorrect_term(self.scan.cur_pos));
        }
    }

    /// extSubexpObj.ProcessSimpleTerm
    pub fn sub_process_simple_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.last_term = Some(Term::simple_term(self.scan.cur_pos, self.get_identifier()));
    }

    /// extSubexpObj.ProcessQua
    pub fn sub_process_qua(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        self.add.top_sub().qua_pos = p;
    }

    /// extSubexpObj.FinishQualifiedTerm
    pub fn sub_finish_qualified_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let q = a.subexps.last().expect("gSubexpPtr = nil").qua_pos;
        let t = Term::qualified_term(q, a.term_at(a.term_nbr), a.last_type());
        a.set_term(a.term_nbr, Some(t));
    }

    /// extSubexpObj.ProcessExactly
    pub fn sub_process_exactly(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        let a = &mut self.add;
        a.top_sub().qua_pos = p;
        let t = Term::exactly_term(p, a.term_at(a.term_nbr));
        a.set_term(a.term_nbr, Some(t));
    }

    /// extSubexpObj.FinishArgument
    pub fn sub_finish_argument(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        a.check_term_limit();
        a.term_nbr += 1;
        let t = a.last_term.clone();
        a.set_term(a.term_nbr, t);
    }

    /// extSubexpObj.FinishTerm
    pub fn sub_finish_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let k = usize::try_from(a.term_nbr).expect("Term index below 0");
        a.last_term = a.term[k].clone();
        a.term_nbr -= 1;
    }

    /// extSubexpObj.StartType
    pub fn sub_start_type(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.last_type = None;
    }

    /// extSubexpObj.ProcessModeSymbol
    pub fn sub_process_mode_symbol(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (cur, p) = (&self.scan.cur_word, self.scan.cur_pos);
        let s = self.add.subexps.last_mut().expect("gSubexpPtr = nil");
        s.mode_kind = cur.kind;
        s.mode_nr = cur.nr;
        if cur.kind == SY_SET {
            s.mode_kind = MODE_SYMBOL;
        }
        s.subexp_pos = p;
    }

    /// extSubexpObj.FinishType
    pub fn sub_finish_type(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        let (kind, nr, pos, base) = (s.mode_kind, s.mode_nr, s.subexp_pos, s.term_base);
        match kind {
            MODE_SYMBOL => {
                if a.formats.look_up_prefix_format(b'M', nr, a.term_nbr - base) == 0 {
                    self.err.error(pos, 151);
                }
                a.last_type = Some(Type::standard_type(pos, nr, a.create_args(base + 1)));
            }
            STRUCTURE_SYMBOL => {
                if a.formats.look_up_prefix_format(b'L', nr, a.term_nbr - base) == 0
                    && self.still_correct
                {
                    self.err.error(self.scan.cur_pos, 185);
                }
                a.last_type = Some(Type::struct_type(pos, nr, a.create_args(base + 1)));
            }
            _ => a.last_type = Some(Type::incorrect_type(self.scan.cur_pos)),
        }
    }

    /// extSubexpObj.InsertIncorrType
    pub fn sub_insert_incorr_type(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.last_type = Some(Type::incorrect_type(self.scan.cur_pos));
    }

    /// extSubexpObj.CompleteType
    pub fn sub_complete_type(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let ty = a.last_type.take().expect("mizassert 5433");
        let s = a.subexps.last_mut().expect("gSubexpPtr = nil");
        a.last_type = Some(if !s.attr_collection.is_empty() {
            Type::clustered_type(ty.pos(), std::mem::take(&mut s.attr_collection), ty)
        } else {
            ty
        });
    }

    /// extSubexpObj.StartLongTerm
    pub fn sub_start_long_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let t = self.add.term_nbr;
        let s = self.add.top_sub();
        s.arg_list_nbr = 0;
        s.arg_list[0].1 = t - s.term_base;
    }

    /// extSubexpObj.ProcessFunctorSymbol
    pub fn sub_process_functor_symbol(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (nr, p, t) = (self.scan.cur_word.nr, self.scan.cur_pos, self.add.term_nbr);
        let s = self.add.top_sub();
        s.arg_list_nbr += 1;
        if s.arg_list_nbr >= s.func.len() {
            let l = 2 * s.func.len() + 1;
            s.arg_list.resize(l, (0, 0));
            s.func.resize(l, FuncEntry::default());
        }
        let n = s.arg_list_nbr;
        s.arg_list[n].0 = t + 1;
        s.func[n].func_pos = p;
        s.func[n].instance = nr;
    }

    /// extSubexpObj.FinishArgList
    pub fn sub_finish_arg_list(&mut self) {
        if !H::ADDITION {
            return;
        }
        let t = self.add.term_nbr;
        let s = self.add.top_sub();
        let n = s.arg_list_nbr;
        s.arg_list[n].1 = t - s.arg_list[n].0 + 1;
    }

    /// extSubexpObj.FinishLongTerm: the balancing of the arguments of the
    /// infix functors (by their formats) and the building of the term by
    /// the priorities.
    pub fn sub_finish_long_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let s = self.add.subexps.last().expect("gSubexpPtr = nil");
        let n = s.arg_list_nbr;
        let arg_list = s.arg_list.clone();
        let mut func = s.func.clone();
        // ArgsLength (l, r), To_Right, Depo
        let mut al = vec![(0i32, 0i32); n + 1];
        let mut to_right = vec![false; n + 1];
        let prio = |a: &Addition, instance: i32| a.formats.priority.value(b'O' as i32, instance);
        al[1].0 = arg_list[0].1;
        to_right[0] = true;
        for k in 1..n {
            if prio(&self.add, func[k].instance) < prio(&self.add, func[k + 1].instance) {
                al[k].1 = 1;
                al[k + 1].0 = arg_list[k].1;
                to_right[k] = true;
            } else {
                al[k].1 = arg_list[k].1;
                al[k + 1].0 = 1;
                to_right[k] = false;
            }
        }
        al[n].1 = arg_list[n].1;
        to_right[n] = false;
        let exchange = |al: &mut Vec<(i32, i32)>, to_right: &mut Vec<bool>, i: usize| {
            let l = al[i].0;
            al[i].0 = al[i - 1].1;
            al[i - 1].1 = l;
            to_right[i - 1] = !to_right[i - 1];
        };
        let fmt = &self.add.formats;
        let look = |al: &Vec<(i32, i32)>, k: usize| {
            fmt.look_up_func_format(func[k].instance, al[k].0, al[k].1)
        };
        let mut errs: Vec<(Position, i32)> = Vec::new();
        'after_balance: {
            if n == 1 {
                if look(&al, 1) == 0 {
                    errs.push((func[1].func_pos, 165));
                }
                break 'after_balance;
            }
            let mut bl = 1;
            if look(&al, 1) == 0 {
                exchange(&mut al, &mut to_right, 2);
                bl = 2;
                if look(&al, 1) == 0 {
                    errs.push((func[1].func_pos, 166));
                    break 'after_balance;
                }
            }
            'ks: for k in 2..n {
                if look(&al, k) == 0 {
                    exchange(&mut al, &mut to_right, k + 1);
                    let mut new_bl = bl;
                    if look(&al, k) == 0 {
                        if bl == k {
                            errs.push((func[k - 1].func_pos, 168));
                            errs.push((func[k].func_pos, 169));
                            break 'after_balance;
                        }
                        exchange(&mut al, &mut to_right, k + 1);
                        exchange(&mut al, &mut to_right, k);
                        new_bl = k;
                        if look(&al, k) == 0 {
                            exchange(&mut al, &mut to_right, k + 1);
                            new_bl = k + 1;
                            if look(&al, k) == 0 {
                                errs.push((func[k].func_pos, 167));
                                break 'after_balance;
                            }
                        }
                        let mut j = k - 1;
                        while j > bl {
                            if look(&al, j) != 0 {
                                continue 'ks; // goto Corrected
                            }
                            exchange(&mut al, &mut to_right, j);
                            if look(&al, j) == 0 {
                                errs.push((func[j].func_pos, 168));
                                errs.push((func[k].func_pos, 169));
                                break 'after_balance;
                            }
                            j -= 1;
                        }
                        if look(&al, bl) == 0 {
                            errs.push((func[bl].func_pos, 170));
                            errs.push((func[k].func_pos, 171));
                            break 'after_balance;
                        }
                    }
                    bl = new_bl;
                }
            }
            let mut j = n;
            while j > bl {
                if look(&al, j) != 0 {
                    break 'after_balance;
                }
                exchange(&mut al, &mut to_right, j);
                if look(&al, j) == 0 {
                    errs.push((func[j].func_pos, 172));
                    errs.push((func[n].func_pos, 173));
                    break 'after_balance;
                }
                j -= 1;
            }
            if look(&al, bl) == 0 {
                errs.push((func[bl].func_pos, 174));
                errs.push((func[n].func_pos, 175));
                break 'after_balance;
            }
        }
        for (p, e) in errs {
            self.err.error(p, e);
        }
        // AfterBalance
        for f in func.iter_mut().take(n + 1).skip(1) {
            f.sym_pri = prio(&self.add, f.instance);
        }
        self.add.top_sub().func[1..=n].copy_from_slice(&func[1..=n]);
        let mut depo: Vec<(usize, Vec<Term>)> = vec![(0, Vec::new()); n + 1];
        let mut depo_nbr = 0usize;
        for kn in (2..=n).rev() {
            if to_right[kn - 1] {
                let a = &mut self.add;
                let right = a.create_args(arg_list[kn].0);
                let left = a.create_args(arg_list[kn - 1].0);
                let mut trm = Term::infix_term(func[kn].func_pos, func[kn].instance, left, right);
                let mut j = depo_nbr;
                while j >= 1 {
                    let f = func[depo[j].0];
                    if f.sym_pri <= func[kn - 1].sym_pri {
                        break;
                    }
                    depo_nbr -= 1;
                    trm = Term::infix_term(
                        f.func_pos,
                        f.instance,
                        vec![trm],
                        std::mem::take(&mut depo[j].1),
                    );
                    j -= 1;
                }
                a.last_term = Some(trm);
                self.sub_finish_argument();
            } else {
                depo_nbr += 1;
                let args = self.add.create_args(arg_list[kn].0);
                depo[depo_nbr] = (kn, args);
            }
        }
        let a = &mut self.add;
        let right = a.create_args(arg_list[1].0);
        let left = a.create_args(arg_list[0].0);
        let mut trm = Term::infix_term(func[1].func_pos, func[1].instance, left, right);
        for j in (1..=depo_nbr).rev() {
            let f = func[depo[j].0];
            trm = Term::infix_term(
                f.func_pos,
                f.instance,
                vec![trm],
                std::mem::take(&mut depo[j].1),
            );
        }
        a.last_term = Some(trm);
    }

    /// extSubexpObj.StartFraenkelTerm
    pub fn sub_start_fraenkel_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let t = self.add.last_term.clone();
        self.add.top_sub().sample = t;
    }

    /// extSubexpObj.StartPostqualification
    pub fn sub_start_postqualification(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.top_sub().post_qual_list = Vec::new();
    }

    /// extSubexpObj.StartPostqualifyingSegment, StartQualifiedSegment
    /// (without the position)
    pub fn sub_start_postqualifying_segment(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.top_sub().segment_ident_coll = Vec::new();
    }

    /// extSubexpObj.ProcessPostqualifiedVariable, ProcessVariable
    pub fn sub_process_variable(&mut self) {
        if !H::ADDITION {
            return;
        }
        let v = Variable::new(self.scan.cur_pos, self.get_identifier());
        self.add.top_sub().segment_ident_coll.push(v);
    }

    /// extSubexpObj.StartPostqualificationSpecyfication
    pub fn sub_start_postqualification_specyfication(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        self.add.top_sub().segment_pos = p;
        self.add.last_type = None;
    }

    /// extSubexpObj.FinishPostqualifyingSegment
    pub fn sub_finish_postqualifying_segment(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let ty = a.last_type.clone();
        let s = a.subexps.last_mut().expect("gSubexpPtr = nil");
        let vars = std::mem::take(&mut s.segment_ident_coll);
        if let Some(ty) = ty {
            s.post_qual_list
                .push(QualifiedSegment::explicitly_qualified(
                    s.segment_pos,
                    vars,
                    ty,
                ));
        } else {
            for v in vars {
                s.post_qual_list
                    .push(QualifiedSegment::implicitly_qualified(v.pos, v));
            }
        }
    }

    /// extSubexpObj.FinishFraenkelTerm
    pub fn sub_finish_fraenkel_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        let a = &mut self.add;
        let f = a.last_formula();
        let s = a.subexps.last_mut().expect("gSubexpPtr = nil");
        let sample = s.sample.clone().unwrap_or_else(|| nil("nSample"));
        a.last_term = Some(Term::fraenkel_term(
            p,
            std::mem::take(&mut s.post_qual_list),
            sample,
            f,
        ));
    }

    /// extSubexpObj.StartSimpleFraenkelTerm
    pub fn sub_start_simple_fraenkel_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        self.add.top_sub().all_pos = p;
    }

    /// extSubexpObj.FinishSimpleFraenkelTerm
    pub fn sub_finish_simple_fraenkel_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let s = a.subexps.last_mut().expect("gSubexpPtr = nil");
        let sample = s.sample.clone().unwrap_or_else(|| nil("nSample"));
        a.last_term = Some(Term::simple_fraenkel_term(
            s.all_pos,
            std::mem::take(&mut s.post_qual_list),
            sample,
        ));
    }

    /// extSubexpObj.StartPrivateTerm
    pub fn sub_start_private_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (p, nr) = (self.scan.cur_pos, self.scan.cur_word.nr);
        let s = self.add.top_sub();
        s.subexp_pos = p;
        s.spelling = nr;
    }

    /// extSubexpObj.FinishPrivateTerm
    pub fn sub_finish_private_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        let (p, sp, base) = (s.subexp_pos, s.spelling, s.term_base);
        a.last_term = Some(Term::private_functor_term(p, sp, a.create_args(base + 1)));
    }

    /// extSubexpObj.StartBracketedTerm, StartAggregateTerm
    pub fn sub_start_bracketed_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let nr = self.scan.cur_word.nr;
        self.add.top_sub().symbol_nr = nr;
    }

    /// extSubexpObj.FinishBracketedTerm
    pub fn sub_finish_bracketed_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        if self.still_correct {
            let (r, p) = (self.scan.cur_word.nr, self.scan.cur_pos);
            let a = &mut self.add;
            let s = a.subexps.last_mut().expect("gSubexpPtr = nil");
            s.r_symbol_nr = r;
            let (l, base) = (s.symbol_nr, s.term_base);
            if a.formats
                .look_up_bracket_format(l, r, a.term_nbr - base, 0, 0)
                == 0
            {
                self.sem_err(152);
            }
            let a = &mut self.add;
            a.last_term = Some(Term::circumfix_term(p, l, r, a.create_args(base + 1)));
        }
    }

    /// extSubexpObj.FinishAggregateTerm
    pub fn sub_finish_aggregate_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        let a = &mut self.add;
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        let (nr, base) = (s.symbol_nr, s.term_base);
        if a.formats.look_up_prefix_format(b'G', nr, a.term_nbr - base) == 0 {
            self.err.error(p, 176);
        }
        a.last_term = Some(Term::aggregate_term(p, nr, a.create_args(base + 1)));
    }

    /// extSubexpObj.StartSelectorTerm, StartForgetfulTerm
    pub fn sub_start_selector_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (nr, p, ahead) = (
            self.scan.cur_word.nr,
            self.scan.cur_pos,
            self.scan.ahead_word.kind,
        );
        let s = self.add.top_sub();
        s.symbol_nr = nr;
        s.subexp_pos = p;
        s.next_word = ahead;
    }

    /// extSubexpObj.FinishSelectorTerm
    pub fn sub_finish_selector_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        let (nr, p, next) = (s.symbol_nr, s.subexp_pos, s.next_word);
        if a.formats.look_up_prefix_format(b'U', nr, 1) == 0 {
            self.err.error(p, 182);
        }
        if next == SY_OF {
            a.last_term = Some(Term::selector_term(p, nr, a.last_term()));
        } else if a.in_aggr_pattern {
            a.last_term = Some(Term::internal_selector_term(p, nr));
        } else {
            a.last_term = Some(Term::incorrect_term(p));
            self.err.error(p, 329);
        }
    }

    /// extSubexpObj.FinishForgetfulTerm
    pub fn sub_finish_forgetful_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        let (nr, p) = (s.symbol_nr, s.subexp_pos);
        if self.still_correct && a.formats.look_up_prefix_format(b'J', nr, 1) == 0 {
            self.err.error(p, 184);
        }
        a.last_term = Some(Term::forgetful_functor_term(p, nr, a.last_term()));
    }

    /// extSubexpObj.StartChoiceTerm
    pub fn sub_start_choice_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        self.add.top_sub().subexp_pos = p;
    }

    /// extSubexpObj.FinishChoiceTerm
    pub fn sub_finish_choice_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let p = a.subexps.last().expect("gSubexpPtr = nil").subexp_pos;
        a.last_term = Some(Term::choice_term(p, a.last_type()));
    }

    /// extSubexpObj.ProcessNumeralTerm
    pub fn sub_process_numeral_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.last_term = Some(Term::numeral_term(self.scan.cur_pos, self.scan.cur_word.nr));
    }

    /// extSubexpObj.ProcessItTerm
    pub fn sub_process_it_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        if self.add.it_allowed {
            self.add.last_term = Some(Term::it_term(p));
        } else {
            self.add.last_term = Some(Term::incorrect_term(p));
            self.err_imm(251);
        }
    }

    /// extSubexpObj.ProcessLocusTerm
    pub fn sub_process_locus_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        if self.add.dol_allowed {
            self.add.last_term = Some(Term::placeholder_term(p, self.scan.cur_word.nr));
        } else {
            self.add.last_term = Some(Term::incorrect_term(p));
            self.err_imm(181);
        }
    }

    /// extSubexpObj.InsertIncorrTerm
    pub fn sub_insert_incorr_term(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.last_term = Some(Term::incorrect_term(self.scan.cur_pos));
    }

    /// extSubexpObj.InsertIncorrBasic
    pub fn sub_insert_incorr_basic(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.last_formula = Some(Formula::incorrect_formula(self.scan.cur_pos));
        let base = self.add.top_sub().term_base;
        self.add.term_nbr = base;
    }

    /// extSubexpObj.InsertIncorrFormula
    pub fn sub_insert_incorr_formula(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.last_formula = Some(Formula::incorrect_formula(self.scan.cur_pos));
    }

    /// extSubexpObj.ProcessThesis
    pub fn sub_process_thesis(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        if self.add.proof_cnt > 0 {
            self.add.last_formula = Some(Formula::thesis_formula(p));
        } else {
            self.err_imm(65);
            self.add.last_formula = Some(Formula::incorrect_formula(p));
        }
    }

    /// extSubexpObj.ProcessAtomicFormula
    pub fn sub_process_atomic_formula(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        {
            let s = self.add.top_sub();
            s.subexp_pos = p;
            s.symbol_nr = 0;
        }
        if self.scan.cur_word.kind == SY_IS {
            let base = self.add.top_sub().term_base;
            if self.add.term_nbr - base != 1 {
                self.err_imm(157);
                self.add.term_nbr = base;
                self.sub_insert_incorr_term();
                self.sub_finish_argument();
            }
        }
        let t = self.add.term_nbr;
        let s = self.add.top_sub();
        s.right_arg_base = t;
        s.term_base = t;
        s.post_negated = false;
        s.arg_list_nbr = 0;
        s.arg_list[0].0 = t + 1;
    }

    /// extSubexpObj.ProcessPredicateSymbol
    pub fn sub_process_predicate_symbol(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (cur, p, t) = (&self.scan.cur_word, self.scan.cur_pos, self.add.term_nbr);
        let s = self.add.subexps.last_mut().expect("gSubexpPtr = nil");
        s.subexp_pos = p;
        s.symbol_nr = if matches!(cur.kind, SY_EQUAL | PREDICATE_SYMBOL) {
            cur.nr
        } else {
            0
        };
        s.right_arg_base = t;
    }

    /// extSubexpObj.ProcessRightSideOfPredicateSymbol
    pub fn sub_process_right_side_of_predicate_symbol(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (cur, p, t) = (&self.scan.cur_word, self.scan.cur_pos, self.add.term_nbr);
        let s = self.add.subexps.last_mut().expect("gSubexpPtr = nil");
        s.right_side_of_pred_pos = p;
        s.symbol_nr = if matches!(cur.kind, SY_EQUAL | PREDICATE_SYMBOL) {
            cur.nr
        } else {
            0
        };
        s.right_arg_base = t;
    }

    /// extSubexpObj.FinishPredicativeFormula
    pub fn sub_finish_predicative_formula(&mut self) {
        if !H::ADDITION {
            H::finish_predicative_formula(self);
            return;
        }
        let a = &mut self.add;
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        let (nr, rb, tb, p) = (s.symbol_nr, s.right_arg_base, s.term_base, s.subexp_pos);
        if a.formats.look_up_pred_format(nr, rb - tb, a.term_nbr - rb) == 0 {
            self.err.error(p, 153);
        }
        let right = a.create_args(rb + 1);
        let left = a.create_args(tb + 1);
        a.last_formula = Some(Formula::predicative_formula(p, nr, left, right));
    }

    /// extSubexpObj.FinishRightSideOfPredicativeFormula
    pub fn sub_finish_right_side_of_predicative_formula(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        // PASCAL-ERROR 12 (PASCAL_ERRORS.md): gLastFormula can be a formula in
        // a right argument; the previous predicate is the last one of the list.
        let left_nbr = s
            .multi_predicate_list
            .last()
            .and_then(right_args_nbr)
            .unwrap_or_else(|| nil("RightSideOfPredicativeFormulaPtr(lFrm)"));
        let (nr, rb, p) = (s.symbol_nr, s.right_arg_base, s.subexp_pos);
        if a.formats.look_up_pred_format(nr, left_nbr, a.term_nbr - rb) == 0 {
            self.err.error(p, 153);
        }
        let right = a.create_args(rb + 1);
        let f = Formula::right_side_of_predicative_formula(p, nr, right);
        a.last_formula = Some(f.clone());
        a.top_sub().multi_predicate_list.push(f);
    }

    /// extSubexpObj.StartMultiPredicativeFormula
    pub fn sub_start_multi_predicative_formula(&mut self) {
        if !H::ADDITION {
            return;
        }
        let f = self.add.last_formula();
        self.add.top_sub().multi_predicate_list = vec![f];
    }

    /// extSubexpObj.FinishMultiPredicativeFormula
    pub fn sub_finish_multi_predicative_formula(&mut self) {
        if !H::ADDITION {
            return;
        }
        let s = self.add.top_sub();
        let f = Formula::multi_predicative_formula(
            s.subexp_pos,
            std::mem::take(&mut s.multi_predicate_list),
        );
        self.add.last_formula = Some(f);
    }

    /// extSubexpObj.FinishQualifyingFormula
    pub fn sub_finish_qualifying_formula(&mut self) {
        if !H::ADDITION {
            H::finish_qualifying_formula(self);
            return;
        }
        let a = &mut self.add;
        let mut ty = a.last_type.clone().expect("mizassert 5430");
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        if !s.attr_collection.is_empty() {
            // the adjectives stay in nAttrCollection too
            ty = Type::clustered_type(ty.pos(), s.attr_collection.clone(), ty);
        }
        a.last_type = Some(ty.clone());
        let (p, neg, not_pos) = (s.subexp_pos, s.post_negated, s.not_pos);
        let mut f = Formula::qualifying_formula(p, a.term_at(a.term_nbr), ty);
        if neg {
            f = Formula::negative_formula(not_pos, f);
        }
        a.last_formula = Some(f);
        a.term_nbr -= 1;
    }

    /// extSubexpObj.FinishAttributiveFormula
    pub fn sub_finish_attributive_formula(&mut self) {
        if !H::ADDITION {
            H::finish_attributive_formula(self);
            return;
        }
        let a = &mut self.add;
        let subj = a.term_at(a.term_nbr);
        let s = a.subexps.last_mut().expect("gSubexpPtr = nil");
        let mut f = Formula::attributive_formula(
            s.subexp_pos,
            subj,
            std::mem::take(&mut s.attr_collection),
        );
        if s.post_negated {
            f = Formula::negative_formula(s.not_pos, f);
        }
        a.last_formula = Some(f);
        a.term_nbr -= 1;
    }

    /// extSubexpObj.StartPrivateFormula
    pub fn sub_start_private_formula(&mut self) {
        if !H::ADDITION {
            H::start_private_formula(self);
            return;
        }
        let (p, nr, t) = (self.scan.cur_pos, self.scan.cur_word.nr, self.add.term_nbr);
        let s = self.add.top_sub();
        s.term_base = t;
        s.subexp_pos = p;
        s.spelling = nr;
    }

    /// extSubexpObj.FinishPrivateFormula
    pub fn sub_finish_private_formula(&mut self) {
        if !H::ADDITION {
            H::finish_private_formula(self);
            return;
        }
        let a = &mut self.add;
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        let (p, sp, base) = (s.subexp_pos, s.spelling, s.term_base);
        a.last_formula = Some(Formula::private_predicative_formula(
            p,
            sp,
            a.create_args(base + 1),
        ));
    }

    /// extSubexpObj.ProcessContradiction
    pub fn sub_process_contradiction(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.last_formula = Some(Formula::contradiction_formula(self.scan.cur_pos));
    }

    /// extSubexpObj.ProcessNegative
    pub fn sub_process_negative(&mut self) {
        if !H::ADDITION {
            return;
        }
        let f = self
            .add
            .last_formula
            .take()
            .unwrap_or_else(|| nil("gLastFormula"));
        self.add.last_formula = Some(Formula::negative_formula(self.scan.cur_pos, f));
    }

    /// `does not` before a later predicate of a chain. PASCAL-ERROR 15
    /// (PASCAL_ERRORS.md): Pascal calls ProcessNegative, which negates
    /// gLastFormula only; the list of the chain kept the predicate without
    /// the negation, so `A c= B does not c= A` was read as `A c= B c= A`.
    pub fn sub_process_negative_scrap(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.sub_process_negative();
        let f = self.add.last_formula();
        let s = self.add.top_sub();
        match s.multi_predicate_list.last_mut() {
            Some(last) => *last = f,
            None => nil("nMultiPredicateList"),
        }
    }

    /// extSubexpObj.ProcessNegation
    pub fn sub_process_negation(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        let s = self.add.top_sub();
        s.post_negated = !s.post_negated;
        s.not_pos = p;
    }

    /// extSubexpObj.ProcessBinaryConnective
    pub fn sub_process_binary_connective(&mut self) {
        if !H::ADDITION {
            return;
        }
        let (k, p) = (self.scan.cur_word.kind, self.scan.cur_pos);
        let f = self.add.last_formula.clone();
        let s = self.add.top_sub();
        s.connective = k;
        s.first_sentential_operand = f;
        s.subexp_pos = p;
    }

    /// extSubexpObj.ProcessFlexDisjunction, ProcessFlexConjunction
    pub fn sub_process_flex_disjunction(&mut self) {
        if !H::ADDITION {
            return;
        }
        let f = self.add.last_formula.clone();
        self.add.top_sub().first_sentential_operand = f;
    }

    /// extSubexpObj.StartRestriction
    pub fn sub_start_restriction(&mut self) {
        if !H::ADDITION {
            return;
        }
        let p = self.scan.cur_pos;
        self.add.top_sub().restr_pos = p;
    }

    /// extSubexpObj.FinishRestriction
    pub fn sub_finish_restriction(&mut self) {
        if !H::ADDITION {
            return;
        }
        let f = self.add.last_formula.clone();
        self.add.top_sub().restriction = f;
    }

    /// extSubexpObj.FinishBinaryFormula
    pub fn sub_finish_binary_formula(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let right = a.last_formula.take().unwrap_or_else(|| nil("gLastFormula"));
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        let left = s
            .first_sentential_operand
            .clone()
            .unwrap_or_else(|| nil("nFirstSententialOperand"));
        let p = s.subexp_pos;
        a.last_formula = Some(match s.connective {
            SY_IMPLIES => Formula::conditional_formula(p, left, right),
            SY_IFF => Formula::biconditional_formula(p, left, right),
            SY_OR => Formula::disjunctive_formula(p, left, right),
            SY_AMPERSAND => Formula::conjunctive_formula(p, left, right),
            _ => panic!("RunTimeError(3124)"),
        });
    }

    /// extSubexpObj.FinishFlexDisjunction
    pub fn sub_finish_flex_disjunction(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let right = a.last_formula.take().unwrap_or_else(|| nil("gLastFormula"));
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        let left = s
            .first_sentential_operand
            .clone()
            .unwrap_or_else(|| nil("nFirstSententialOperand"));
        a.last_formula = Some(Formula::flexary_disjunctive_formula(
            self.scan.cur_pos,
            left,
            right,
        ));
    }

    /// extSubexpObj.FinishFlexConjunction
    pub fn sub_finish_flex_conjunction(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let right = a.last_formula.take().unwrap_or_else(|| nil("gLastFormula"));
        let s = a.subexps.last().expect("gSubexpPtr = nil");
        let left = s
            .first_sentential_operand
            .clone()
            .unwrap_or_else(|| nil("nFirstSententialOperand"));
        a.last_formula = Some(Formula::flexary_conjunctive_formula(
            self.scan.cur_pos,
            left,
            right,
        ));
    }

    /// extSubexpObj.StartExistential, StartUniversal
    pub fn sub_start_quantified(&mut self) {
        if !H::ADDITION {
            if self.scan.cur_word.kind == SY_EX {
                H::start_existential(self);
            } else {
                H::start_universal(self);
            }
            return;
        }
        let p = self.scan.cur_pos;
        let s = self.add.top_sub();
        s.qualified_segments = Vec::new();
        s.subexp_pos = p;
    }

    /// extSubexpObj.StartQualifiedSegment
    pub fn sub_start_qualified_segment(&mut self) {
        if !H::ADDITION {
            H::start_qualified_segment(self);
            return;
        }
        let p = self.scan.cur_pos;
        let s = self.add.top_sub();
        s.segment_ident_coll = Vec::new();
        s.segment_pos = p;
    }

    /// extSubexpObj.StartQualifyingType
    pub fn sub_start_qualifying_type(&mut self) {
        if !H::ADDITION {
            return;
        }
        self.add.last_type = None;
    }

    /// extSubexpObj.FinishQualifiedSegment
    pub fn sub_finish_qualified_segment(&mut self) {
        if !H::ADDITION {
            H::finish_qualified_segment(self);
            return;
        }
        let a = &mut self.add;
        let ty = a.last_type.clone();
        let s = a.subexps.last_mut().expect("gSubexpPtr = nil");
        let vars = std::mem::take(&mut s.segment_ident_coll);
        match ty {
            None => {
                for v in vars {
                    s.qualified_segments
                        .push(QualifiedSegment::implicitly_qualified(v.pos, v));
                }
            }
            Some(ty) => s
                .qualified_segments
                .push(QualifiedSegment::explicitly_qualified(
                    s.segment_pos,
                    vars,
                    ty,
                )),
        }
    }

    /// extSubexpObj.FinishExistential
    pub fn sub_finish_existential(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let mut f = a.last_formula.take();
        let s = a.subexps.last_mut().expect("gSubexpPtr = nil");
        let segs = std::mem::take(&mut s.qualified_segments);
        for (k, seg) in segs.into_iter().enumerate().rev() {
            let p = if k == 0 { s.subexp_pos } else { seg.pos() };
            f = Some(Formula::existential_formula(
                p,
                seg,
                f.unwrap_or_else(|| nil("gLastFormula")),
            ));
        }
        a.last_formula = f;
    }

    /// extSubexpObj.FinishUniversal
    pub fn sub_finish_universal(&mut self) {
        if !H::ADDITION {
            return;
        }
        let a = &mut self.add;
        let mut f = a.last_formula.take();
        let s = a.subexps.last_mut().expect("gSubexpPtr = nil");
        if let Some(r) = &s.restriction {
            f = Some(Formula::conditional_formula(
                s.restr_pos,
                r.clone(),
                f.unwrap_or_else(|| nil("gLastFormula")),
            ));
        }
        let segs = std::mem::take(&mut s.qualified_segments);
        for (k, seg) in segs.into_iter().enumerate().rev() {
            let p = if k == 0 { s.subexp_pos } else { seg.pos() };
            f = Some(Formula::universal_formula(
                p,
                seg,
                f.unwrap_or_else(|| nil("gLastFormula")),
            ));
        }
        a.last_formula = f;
    }
}

impl Default for Addition {
    fn default() -> Self {
        Addition::new(b"", b"", Position::default())
    }
}

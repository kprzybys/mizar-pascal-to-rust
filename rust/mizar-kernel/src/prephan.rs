// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/prephan.pas: the preparator's parser of the article's
//! .xml (MPrepParser) and Prepare. Its state with the blocks of prepobj
//! (gPrBlockPtr is the last of `blocks`, nCurrItm the last item of a
//! block) is `Prep`; the handlers of StdBlockObj/StdItemObj and
//! MizPBlockObj/MizPItemObj are in stdprep.rs and mizprep.rs.
//! InFile.Current, which the parser uses to pass labels and numbers to
//! the handlers, is `cur_kind`, `cur_nr`.

use crate::correl::{CCluster, FCluster, RCluster};
use crate::correl::{Frm, Trm, Typ};
use crate::enums::ConstructorsKind;
use crate::identify::{Definiens, Identify, PropertyReg, Reduction};
use crate::inout::{xml_assert, MizXInStream};
use crate::iocorrel::{get_pos_attrs, in_end_pos, in_inference, in_nat_func, unexpected_elem};
use crate::justhan::{Inference, IterStep};
use crate::lexicon::IK_ERROR;
use crate::mizprep::PrepHooks;
use crate::prepobj::{Block, BlockKind, ItemKind};
use crate::propcoll::{PrepPropos, PropositionKind};
use crate::xmldict::*;
use crate::Kernel;

/// nLastDefCluster
pub enum DefCluster {
    R(RCluster),
    C(CCluster),
    F(FCluster),
}

/// MPrepParser with gPrBlockPtr, InFile.Current and the hooks of the
/// program (ChkInference and the virtual methods it overrides: PrepHooks)
pub struct Prep<'a, C: PrepHooks> {
    pub k: &'a mut Kernel,
    pub chk: &'a mut C,
    /// nSrc
    pub src: MizXInStream,
    /// gPrBlockPtr with its Previous blocks
    pub blocks: Vec<Block>,
    /// InFile.Current.Kind
    pub cur_kind: u8,
    /// InFile.Current.Nr
    pub cur_nr: i32,
    pub last_inference: Option<Inference>,
    pub last_iter_steps: Option<Vec<IterStep>>,
    pub last_definiens: Option<Definiens>,
    pub last_def_cluster: Option<DefCluster>,
    pub last_identify: Option<Identify>,
    pub last_reduction: Option<Reduction>,
    pub last_property: Option<PropertyReg>,
    pub last_proposition: Option<PrepPropos>,
    pub last_formula: Option<Frm>,
    pub last_term: Option<Trm>,
    pub last_type: Option<Typ>,
    pub last_type_list: Option<Vec<Typ>>,
    /// nLastConstructor: the constructor in Constr
    pub last_constructor: Option<(ConstructorsKind, usize)>,
    /// The exporter's objects (e_prep.rs) instead of StdBlockObj/MizPBlockObj
    pub ext: Option<crate::e_prep::ExtPrep>,
}

/// CorrPropKind
fn corr_prop_kind(el: &[u8]) -> PropositionKind {
    use PropositionKind::*;
    match el {
        EL_UNKNOWN_CORR_COND => CorrCondUnknown,
        EL_COHERENCE => CorrCondCoherence,
        EL_COMPATIBILITY => CorrCondCompatibility,
        EL_CONSISTENCY => CorrCondConsistency,
        EL_EXISTENCE => CorrCondCxistence,
        EL_UNIQUENESS => CorrCondUniqueness,
        EL_REDUCIBILITY => CorrCondReducibility,
        el => unexpected_elem(el, 7005),
    }
}

/// `in CorrElKinds`
fn is_corr_el(el: &[u8]) -> bool {
    matches!(
        el,
        EL_UNKNOWN_CORR_COND
            | EL_COHERENCE
            | EL_COMPATIBILITY
            | EL_CONSISTENCY
            | EL_EXISTENCE
            | EL_UNIQUENESS
            | EL_REDUCIBILITY
    )
}

/// PropertyPropositionKind
fn property_proposition_kind(p: crate::enums::PropertyKind) -> PropositionKind {
    use crate::enums::PropertyKind as P;
    use PropositionKind::*;
    match p {
        P::ErrProperty | P::Abstractness => UnexpectedProperty,
        P::Symmetry => SymmetryProperty,
        P::Reflexivity => ReflexivityProperty,
        P::Irreflexivity => IrreflexivityProperty,
        P::Associativity => AssociativityProperty,
        P::Transitivity => TransitivityProperty,
        P::Commutativity => CommutativityProperty,
        P::Connectedness => ConnectednessProperty,
        P::Asymmetry => AsymmetryProperty,
        P::Idempotence => IdempotenceProperty,
        P::Involutiveness => InvolutivenessProperty,
        P::Projectivity => ProjectivityProperty,
        P::Sethood => SethoodProperty,
    }
}

/// DefiniensItem
fn definiens_item(sym: u8, redef: bool, expand: bool) -> ItemKind {
    if expand {
        assert!(sym == b'M', "MizAssert 7005");
        return ItemKind::DefExpandMode;
    }
    match (redef, sym) {
        (true, b'V') => ItemKind::RedefPrAttr,
        (true, b'M') => ItemKind::RedefMode,
        (true, b'R') => ItemKind::RedefPred,
        (true, b'K') => ItemKind::RedefFunc,
        (false, b'V') => ItemKind::DefPrAttr,
        (false, b'M') => ItemKind::DefMode,
        (false, b'R') => ItemKind::DefPred,
        (false, b'K') => ItemKind::DefFunc,
        (false, b'G') => ItemKind::DefStruct,
        (_, s) => panic!("RunTimeError 7005: UnexpectedKind {}", s as char),
    }
}

/// The optional atNr as Val reads it (0 when absent; Val leaves 0 for
/// an invalid number, which the analyzer does not write)
fn opt_nr(s: &MizXInStream, at: &[u8]) -> i32 {
    s.get_opt_attr(at)
        .map(|v| {
            std::str::from_utf8(&v)
                .ok()
                .and_then(|x| x.parse().ok())
                .unwrap_or(0)
        })
        .unwrap_or(0)
}

/// Prepare: the article's .xml (`xml`) is read and prepared with the
/// main block (created before, in InitProcessing, here) on the stack
pub fn prepare<C: PrepHooks>(k: &mut Kernel, chk: &mut C, xml: Vec<u8>) {
    Prep::new(k, chk, MizXInStream::open_vrf(xml)).parse_main();
}

impl<'a, C: PrepHooks> Prep<'a, C> {
    /// The parser with the main block on the stack
    pub fn new(k: &'a mut Kernel, chk: &'a mut C, src: MizXInStream) -> Prep<'a, C> {
        Prep {
            k,
            chk,
            src,
            blocks: vec![Block::new(BlockKind::Main)],
            cur_kind: 0,
            cur_nr: 0,
            last_inference: None,
            last_iter_steps: None,
            last_definiens: None,
            last_def_cluster: None,
            last_identify: None,
            last_reduction: None,
            last_property: None,
            last_proposition: None,
            last_formula: None,
            last_term: None,
            last_type: None,
            last_type_list: None,
            last_constructor: None,
            ext: None,
        }
    }
}

impl<C: PrepHooks> Prep<'_, C> {
    fn nes(&mut self) {
        self.src.next_element_state();
    }

    fn el_is(&self, el: &[u8]) -> bool {
        self.src.el_is(el)
    }

    fn at_end(&self) -> bool {
        self.src.at_end()
    }

    /// Parse_Main
    pub(crate) fn parse_main(&mut self) {
        self.nes();
        xml_assert(self.el_is(EL_ARTICLE));
        self.nes();
        while !self.at_end() {
            match self.src.el() {
                EL_SECTION => self.parse_section(),
                EL_DEFINITION_BLOCK => self.parse_definition(),
                EL_REGISTRATION_BLOCK => self.parse_registration(),
                EL_NOTATION_BLOCK => self.parse_notation(),
                EL_RESERVATION => self.parse_reservation(),
                EL_SCHEME_BLOCK => self.parse_scheme(),
                EL_JUSTIFIED_THEOREM => self.parse_theorem(),
                EL_DEF_THEOREM => self.parse_definitional_theorem(),
                EL_DEFINIENS => self.parse_one_definiens(),
                EL_CANCELED => self.parse_canceled(),
                _ => self.parse_auxiliary_item(),
            }
        }
    }

    // ---------- Atomic parsing events

    /// Parse_Proposition
    fn parse_proposition(&mut self, kind: PropositionKind) {
        xml_assert(self.el_is(EL_PROPOSITION));
        self.cur_kind = b'E';
        let nr = opt_nr(&self.src, AT_NR);
        self.cur_nr = nr;
        self.process_label();
        self.k.cur_pos = get_pos_attrs(&self.src);
        let pos = self.k.cur_pos;
        self.nes();
        let f = self.k.in_formula(&mut self.src);
        self.last_proposition = Some(PrepPropos::new(nr, f, pos, kind));
        self.process_proposition();
        self.nes();
    }

    /// Parse_Formula
    fn parse_formula(&mut self) {
        self.last_formula = Some(self.k.in_formula(&mut self.src));
        self.process_formula();
    }

    /// Parse_Term
    fn parse_term(&mut self) {
        self.last_term = Some(self.k.in_term(&mut self.src));
        self.process_term();
    }

    /// Parse_TypeExpr
    fn parse_type_expr(&mut self) {
        self.last_type = Some(self.k.in_type(&mut self.src));
        self.process_type();
    }

    /// Parse_Types
    fn parse_types(&mut self) {
        self.last_type_list = Some(self.k.in_vrf_type_list(&mut self.src));
        self.process_type_list();
    }

    /// Parse_Inference
    fn parse_inference(&mut self) {
        self.last_inference = Some(in_inference(&mut self.src));
    }

    /// Parse_IterSteps
    fn parse_iter_steps(&mut self) {
        let mut l = Vec::new();
        while !self.at_end() {
            l.push(self.k.in_iter_step(&mut self.src));
        }
        self.last_iter_steps = Some(l);
        self.process_iter_steps();
    }

    /// Parse_Definiens
    fn parse_definiens(&mut self) {
        self.last_definiens = Some(self.k.in_vrf_definiens(&mut self.src));
    }

    /// Parse_ThesisExpansions (nLastThesisExpansions is not used)
    fn parse_thesis_expansions(&mut self) {
        in_nat_func(&mut self.src, EL_THESIS_EXPANSIONS);
    }

    /// Parse_DefCluster
    fn parse_def_cluster(&mut self) {
        self.last_def_cluster = None;
        match self.src.el() {
            EL_R_CLUSTER => {
                self.last_def_cluster = self.k.in_vrf_rcluster(&mut self.src).map(DefCluster::R);
            }
            EL_C_CLUSTER => {
                self.last_def_cluster = self.k.in_vrf_ccluster(&mut self.src).map(DefCluster::C);
            }
            EL_F_CLUSTER => {
                self.last_def_cluster = self.k.in_vrf_fcluster(&mut self.src).map(DefCluster::F);
            }
            el => unexpected_elem(el, 7005),
        }
        self.process_cluster();
    }

    // ---------- Some needed parts of items

    /// Parse_LabelAndPosition
    fn parse_label_and_position(&mut self) {
        self.cur_kind = b'E';
        self.cur_nr = opt_nr(&self.src, AT_NR);
        self.process_label();
        self.k.cur_pos = get_pos_attrs(&self.src);
    }

    /// Parse_BlockPositionAndLabel
    fn parse_block_position_and_label(&mut self) {
        self.k.cur_pos = get_pos_attrs(&self.src);
        self.process_block_position();
        self.cur_kind = b'E';
        self.cur_nr = opt_nr(&self.src, AT_NR);
        if !self.block().kind.is_quotable() && self.cur_nr != 0 {
            panic!("RunTimeError 7005: UnexpectedNumber {}", self.cur_nr);
        }
        self.process_block_label();
    }

    /// Parse_FixedVariables
    fn parse_fixed_variables(&mut self) {
        while !self.at_end() && self.el_is(EL_TYP) {
            self.parse_type_expr();
            self.finish_fixed_variable();
        }
    }

    /// Parse_QuotableProposition
    fn parse_quotable_proposition(&mut self, kind: PropositionKind) {
        assert!(!kind.is_unquotable(), "MizAssert 7009");
        self.parse_proposition(kind);
        self.finish_quotable_proposition();
    }

    /// Parse_UnquotableProposition
    fn parse_unquotable_proposition(&mut self, kind: PropositionKind) {
        assert!(kind.is_unquotable(), "MizAssert 7009");
        self.parse_proposition(kind);
        self.finish_unquotable_proposition();
    }

    /// Parse_QuotablePropositions
    fn parse_quotable_propositions(&mut self, kind: PropositionKind) {
        while !self.at_end() && self.el_is(EL_PROPOSITION) {
            self.parse_quotable_proposition(kind);
        }
    }

    // ---------- Skeleton items

    /// Parse_Generalization
    fn parse_generalization(&mut self) {
        xml_assert(self.el_is(EL_LET));
        self.create_item(ItemKind::Generalization);
        self.nes();
        self.parse_fixed_variables();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_Assumption
    fn parse_assumption(&mut self) {
        xml_assert(self.el_is(EL_ASSUME));
        self.create_item(ItemKind::Assumption);
        self.nes();
        self.parse_quotable_propositions(PropositionKind::Assumption);
        self.finish_last_item();
        self.nes();
    }

    /// Parse_ExistentialAssumption
    fn parse_existential_assumption(&mut self) {
        xml_assert(self.el_is(EL_GIVEN));
        self.create_item(ItemKind::ExistentialAssumption);
        self.nes();
        self.parse_unquotable_proposition(PropositionKind::ExistentialAssumption);
        self.parse_fixed_variables();
        self.parse_quotable_propositions(PropositionKind::ExistentialAssumptionResult);
        self.finish_last_item();
        self.nes();
    }

    /// Parse_SimpleExemplification
    fn parse_simple_exemplification(&mut self) {
        xml_assert(self.el_is(EL_TAKE));
        self.create_item(ItemKind::SimpleExemplification);
        self.nes();
        self.parse_term();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_ExemplificationWithEquality
    fn parse_exemplification_with_equality(&mut self) {
        xml_assert(self.el_is(EL_TAKE_AS_VAR));
        self.create_item(ItemKind::ExemplificationWithEquality);
        self.nes();
        self.parse_type_expr();
        self.start_exemplifying_term();
        self.parse_term();
        self.finish_exemplifying_term();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_Conclusion
    fn parse_conclusion(&mut self) {
        xml_assert(self.el_is(EL_CONCLUSION));
        self.create_item(ItemKind::Conclusion);
        self.nes();
        self.parse_private_statement();
        self.finish_last_item();
        self.nes();
    }

    // ---------- Auxiliary items

    /// Parse_Choice
    fn parse_choice(&mut self) {
        xml_assert(self.el_is(EL_CONSIDER));
        self.create_item(ItemKind::Choice);
        self.nes();
        self.parse_unquotable_proposition(PropositionKind::ChoiceJustification);
        self.parse_justification();
        self.parse_fixed_variables();
        self.parse_quotable_propositions(PropositionKind::ChoiceResult);
        self.finish_last_item();
        self.nes();
    }

    /// Parse_Reconsidering
    fn parse_reconsidering(&mut self) {
        xml_assert(self.el_is(EL_RECONSIDER));
        self.create_item(ItemKind::Reconsider);
        self.nes();
        while !self.at_end() && self.el_is(EL_TYP) {
            self.parse_type_expr();
            self.start_reconsidered_term();
            self.parse_term();
            self.finish_reconsidered_term();
        }
        self.parse_unquotable_proposition(PropositionKind::ReconsideringJustification);
        self.parse_justification();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_ConstantDefinition
    fn parse_constant_definition(&mut self) {
        xml_assert(self.el_is(EL_SET));
        self.create_item(ItemKind::ConstantDefinition);
        self.nes();
        self.parse_term();
        self.parse_type_expr();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_DefFunc
    fn parse_def_func(&mut self) {
        xml_assert(self.el_is(EL_DEF_FUNC));
        self.create_item(ItemKind::PrivFuncDefinition);
        self.nes();
        xml_assert(self.el_is(EL_ARG_TYPES));
        self.nes();
        self.parse_types();
        self.nes();
        self.parse_term();
        self.parse_type_expr();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_DefPred
    fn parse_def_pred(&mut self) {
        xml_assert(self.el_is(EL_DEF_PRED));
        self.create_item(ItemKind::PrivPredDefinition);
        self.nes();
        xml_assert(self.el_is(EL_ARG_TYPES));
        self.nes();
        self.parse_types();
        self.nes();
        self.parse_formula();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_Thesis
    fn parse_thesis(&mut self) {
        xml_assert(self.el_is(EL_THESIS));
        self.create_item(ItemKind::Thesis);
        self.nes();
        self.parse_formula();
        self.parse_thesis_expansions();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_CaseOrSupposeItem
    fn parse_case_or_suppose_item(&mut self, kind: ItemKind) {
        let pk = match kind {
            ItemKind::Case => PropositionKind::Case,
            ItemKind::Suppose => PropositionKind::Suppose,
            _ => panic!("RunTimeError 7002"),
        };
        self.create_item(kind);
        self.nes();
        self.parse_quotable_propositions(pk);
        self.finish_last_item();
        self.nes();
    }

    /// Parse_BlockThesis: the temporary theses (elThesis) are skipped
    /// `at_end`: that of a `now` or a block in it, read at its end
    fn parse_block_thesis(&mut self, at_end: bool) {
        xml_assert(self.el_is(EL_BLOCK_THESIS));
        self.nes();
        while self.el_is(EL_THESIS) {
            self.src.next_tag();
            self.src.skip_to(EL_THESIS);
            self.src.enter_element();
        }
        self.last_formula = Some(self.k.in_formula(&mut self.src));
        if at_end {
            self.expand_ended_privates();
        }
        self.process_formula();
        self.finish_block_thesis();
        self.nes();
    }

    /// Parse_CaseOrSupposeBlock
    fn parse_case_or_suppose_block(&mut self, kind: BlockKind, diffuse: bool) {
        xml_assert(self.el_is(EL_CASE_BLOCK) || self.el_is(EL_SUPPOSE_BLOCK));
        self.create_block(kind);
        self.parse_block_position_and_label();
        self.nes();
        if !diffuse {
            self.parse_block_thesis(false);
        }
        self.parse_case_or_suppose_item(if kind == BlockKind::Case {
            ItemKind::Case
        } else {
            ItemKind::Suppose
        });
        if !diffuse {
            self.parse_thesis();
        }
        self.parse_reasoning(diffuse);
        if diffuse {
            self.parse_block_thesis(true);
        }
        self.kill_block();
        self.nes();
    }

    /// Parse_SimpleJustification
    fn parse_simple_justification(&mut self) {
        self.parse_inference();
        C::finish_simple_justification(self);
    }

    /// Parse_AtSignProof
    fn parse_at_sign_proof(&mut self) {
        xml_assert(self.el_is(EL_SKIPPED_PROOF));
        self.src.accept_end_state();
        self.nes();
    }

    /// Parse_PerCasesJustification
    fn parse_per_cases_justification(&mut self) {
        xml_assert(self.el_is(EL_PER_CASES));
        self.create_item(ItemKind::PerCases);
        self.nes();
        self.parse_unquotable_proposition(PropositionKind::PerCasesJustification);
        self.parse_justification();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_CaseList
    fn parse_case_list(&mut self, diffuse: bool) {
        xml_assert(self.el_is(EL_PER_CASES_REASONING));
        self.create_block(BlockKind::CaseList);
        self.parse_block_position_and_label();
        self.nes();
        if !diffuse {
            self.parse_block_thesis(false);
        }
        while !self.at_end() && (self.el_is(EL_CASE_BLOCK) || self.el_is(EL_SUPPOSE_BLOCK)) {
            if self.el_is(EL_CASE_BLOCK) {
                self.parse_case_or_suppose_block(BlockKind::Case, diffuse);
            } else {
                self.parse_case_or_suppose_block(BlockKind::Suppose, diffuse);
            }
        }
        self.parse_per_cases_justification();
        if !diffuse {
            self.parse_thesis();
        }
        self.k.cur_pos = in_end_pos(&mut self.src);
        if diffuse {
            self.parse_block_thesis(true);
        }
        self.kill_block();
        self.nes();
    }

    /// Parse_Reasoning
    fn parse_reasoning(&mut self, diffuse: bool) {
        while !self.at_end() && !self.el_is(EL_END_POSITION) {
            let skeleton = match self.src.el() {
                EL_LET => {
                    self.parse_generalization();
                    true
                }
                EL_CONCLUSION => {
                    self.parse_conclusion();
                    true
                }
                EL_ASSUME => {
                    self.parse_assumption();
                    true
                }
                EL_GIVEN => {
                    self.parse_existential_assumption();
                    true
                }
                EL_TAKE => {
                    self.parse_simple_exemplification();
                    true
                }
                EL_TAKE_AS_VAR => {
                    self.parse_exemplification_with_equality();
                    true
                }
                EL_PER_CASES_REASONING => {
                    self.parse_case_list(diffuse);
                    false
                }
                _ => {
                    self.parse_auxiliary_item();
                    false
                }
            };
            // TryThesis
            if skeleton && !diffuse {
                self.parse_thesis();
            }
        }
        self.k.cur_pos = in_end_pos(&mut self.src);
    }

    /// Parse_Proof
    fn parse_proof(&mut self) {
        xml_assert(self.el_is(EL_PROOF));
        self.create_block(BlockKind::Proof);
        self.parse_block_position_and_label();
        self.nes();
        self.parse_block_thesis(false);
        self.parse_reasoning(false);
        self.kill_block();
        self.nes();
    }

    /// Parse_DiffuseReasoning
    fn parse_diffuse_reasoning(&mut self) {
        xml_assert(self.el_is(EL_NOW));
        self.create_block(BlockKind::Diffuse);
        self.parse_block_position_and_label();
        self.nes();
        self.parse_reasoning(true);
        self.parse_block_thesis(true);
        self.kill_block();
        self.nes();
    }

    /// Parse_Justification
    fn parse_justification(&mut self) {
        match self.src.el() {
            EL_BY | EL_FROM | EL_ERROR_INF => self.parse_simple_justification(),
            EL_PROOF => self.parse_proof(),
            EL_SKIPPED_PROOF => self.parse_at_sign_proof(),
            el => unexpected_elem(el, 7000),
        }
    }

    /// Parse_IterativeEquality
    fn parse_iterative_equality(&mut self) {
        xml_assert(self.el_is(EL_ITER_EQUALITY));
        self.parse_label_and_position();
        self.nes();
        self.parse_term();
        self.start_iter_equality();
        self.parse_iter_steps();
        C::finish_iter_equality(self);
        self.nes();
    }

    /// Parse_PrivateStatement
    fn parse_private_statement(&mut self) {
        self.create_item(ItemKind::PrivateStatement);
        match self.src.el() {
            EL_NOW => self.parse_diffuse_reasoning(),
            EL_ITER_EQUALITY => self.parse_iterative_equality(),
            EL_PROPOSITION => {
                self.parse_quotable_proposition(PropositionKind::NormalLemma);
                self.parse_justification();
            }
            el => unexpected_elem(el, 7005),
        }
        self.finish_last_item();
    }

    /// Parse_AuxiliaryItem
    fn parse_auxiliary_item(&mut self) {
        match self.src.el() {
            EL_PROPOSITION | EL_ITER_EQUALITY | EL_NOW => self.parse_private_statement(),
            EL_CONSIDER => self.parse_choice(),
            EL_SET => self.parse_constant_definition(),
            EL_RECONSIDER => self.parse_reconsidering(),
            EL_DEF_FUNC => self.parse_def_func(),
            EL_DEF_PRED => self.parse_def_pred(),
            el => unexpected_elem(el, 7005),
        }
    }

    /// Parse_Section
    fn parse_section(&mut self) {
        xml_assert(self.el_is(EL_SECTION));
        self.create_item(ItemKind::Section);
        self.finish_last_item();
        self.src.accept_end_state();
        self.nes();
    }

    /// Parse_Reservation
    fn parse_reservation(&mut self) {
        xml_assert(self.el_is(EL_RESERVATION));
        self.create_item(ItemKind::Reservation);
        self.nes();
        while self.el_is(EL_IDENT) {
            self.cur_kind = b'I';
            self.cur_nr = opt_nr(&self.src, AT_VID);
            self.src.enter_element();
        }
        self.parse_type_expr();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_Theorem
    fn parse_theorem(&mut self) {
        xml_assert(self.el_is(EL_JUSTIFIED_THEOREM));
        self.create_item(ItemKind::Theorem);
        self.nes();
        self.parse_quotable_proposition(PropositionKind::Theorem);
        self.finish_theorem_body();
        self.parse_justification();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_DefinitionalTheorem
    fn parse_definitional_theorem(&mut self) {
        xml_assert(self.el_is(EL_DEF_THEOREM));
        self.cur_kind = IK_ERROR;
        if self.src.get_opt_attr(AT_CONSTR_KIND).is_some() {
            self.src.get_lexem_attrs(
                AT_CONSTR_KIND,
                AT_CONSTR_NR,
                &mut self.cur_kind,
                &mut self.cur_nr,
            );
        }
        self.create_item(ItemKind::DefTheorem);
        self.nes();
        self.parse_quotable_proposition(PropositionKind::DefTheorem);
        self.finish_theorem_body();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_OneProperty
    fn parse_one_property(&mut self) {
        xml_assert(self.el_is(EL_JUSTIFIED_PROPERTY));
        self.nes();
        let kind = crate::xmldict::xml_elem_2_prop(self.src.el());
        self.create_item(ItemKind::Property);
        self.src.accept_end_state();
        self.nes();
        self.parse_unquotable_proposition(property_proposition_kind(kind));
        self.parse_justification();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_CorrCondition
    fn parse_corr_condition(&mut self) {
        xml_assert(is_corr_el(self.src.el()));
        let kind = corr_prop_kind(self.src.el());
        self.create_item(ItemKind::CorrCond);
        self.nes();
        self.parse_unquotable_proposition(kind);
        self.parse_justification();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_Correctness
    fn parse_correctness(&mut self) {
        xml_assert(self.el_is(EL_CORRECTNESS));
        self.create_item(ItemKind::Correctness);
        self.nes();
        while is_corr_el(self.src.el()) {
            self.nes();
            self.parse_formula();
            self.nes();
        }
        self.parse_unquotable_proposition(PropositionKind::CorrectnessConjunction);
        self.parse_justification();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_OneDefiniens
    fn parse_one_definiens(&mut self) {
        self.create_item(ItemKind::Definiens);
        self.parse_definiens();
        self.finish_last_item();
    }

    /// Parse_Canceled
    fn parse_canceled(&mut self) {
        xml_assert(self.el_is(EL_CANCELED));
        let kind = match *self
            .src
            .get_attr(AT_KIND)
            .first()
            .expect("GetAttr(atKind)[1] of an empty string")
        {
            b'D' => ItemKind::CanceledDef,
            b'T' => ItemKind::Canceled,
            b'S' => ItemKind::CanceledScheme,
            k => panic!(
                "Parse_Canceled: kind {} (an uninitialized item kind in Pascal)",
                k as char
            ),
        };
        self.create_item(kind);
        self.finish_last_item();
        self.nes();
        self.nes();
    }

    /// Parse_SchemeTypes
    fn parse_scheme_types(&mut self) {
        self.create_item(ItemKind::SchemeTypes);
        while !self.at_end() && (self.el_is(EL_SCHEME_FUNC_DECL) || self.el_is(EL_SCHEME_PRED_DECL))
        {
            if self.el_is(EL_SCHEME_FUNC_DECL) {
                self.nes();
                xml_assert(self.el_is(EL_ARG_TYPES));
                self.nes();
                self.parse_types();
                self.nes();
                self.parse_type_expr();
                self.finish_sch_func_segment();
                self.nes();
            } else {
                self.nes();
                xml_assert(self.el_is(EL_ARG_TYPES));
                self.nes();
                self.parse_types();
                self.src.accept_end_state();
                self.nes();
            }
        }
        self.finish_last_item();
    }

    /// Parse_SchemeStatement
    fn parse_scheme_statement(&mut self) {
        self.create_item(ItemKind::SchemeStatement);
        self.parse_unquotable_proposition(PropositionKind::SchemeThesis);
        self.finish_scheme_thesis();
        self.parse_justification();
        self.finish_last_item();
    }

    /// Parse_SchemePremises
    fn parse_scheme_premises(&mut self) {
        xml_assert(self.el_is(EL_SCHEME_PREMISES));
        self.create_item(ItemKind::SchemePremises);
        self.nes();
        while !self.at_end() && self.el_is(EL_PROPOSITION) {
            self.parse_quotable_proposition(PropositionKind::SchemePremise);
            self.finish_scheme_premise();
        }
        self.finish_last_item();
        self.nes();
    }

    /// Parse_Scheme
    fn parse_scheme(&mut self) {
        xml_assert(self.el_is(EL_SCHEME_BLOCK));
        self.create_block(BlockKind::PublicScheme);
        self.parse_block_position_and_label();
        self.cur_nr = self.src.get_int_attr(AT_SCHEME_NR);
        self.process_scheme_label();
        self.nes();
        self.parse_scheme_types();
        self.parse_scheme_premises();
        self.parse_scheme_statement();
        self.k.cur_pos = in_end_pos(&mut self.src);
        self.kill_block();
        self.nes();
    }

    /// Parse_OneConstructor
    fn parse_one_constructor(&mut self) {
        self.create_item(ItemKind::Constructor);
        let c = self.k.in_vrf_constructor1(&mut self.src);
        let kind = c.kind;
        let l = &mut self.k.tabs.constr[kind.index()];
        l.push(c);
        self.last_constructor = Some((kind, l.len() - 1));
        self.process_constructor();
        self.finish_last_item();
    }

    /// Parse_OneDefinition (the patterns are read and dropped)
    fn parse_one_definition(&mut self) {
        xml_assert(self.el_is(EL_DEFINITION));
        let redef = self
            .src
            .get_opt_attr(AT_REDEFINITION)
            .is_some_and(|v| v == b"true");
        let expand = self
            .src
            .get_opt_attr(AT_EXPANDABLE)
            .is_some_and(|v| v == b"true");
        let kind = definiens_item(
            *self
                .src
                .get_attr(AT_KIND)
                .first()
                .expect("GetAttr(atKind)[1] of an empty string"),
            redef,
            expand,
        );
        self.create_item(kind);
        if self.src.get_opt_attr(AT_NR).is_some() {
            self.cur_nr = opt_nr(&self.src, AT_NR);
            self.k.cur_pos = get_pos_attrs(&self.src);
        }
        self.nes();
        if kind == ItemKind::DefStruct {
            while !self.at_end() && self.el_is(EL_CONSTRUCTOR) {
                self.parse_one_constructor();
            }
            self.parse_one_cluster();
            while !self.at_end() && is_corr_el(self.src.el()) {
                self.parse_corr_condition();
            }
            if self.el_is(EL_CORRECTNESS) {
                self.parse_correctness();
            }
            while !self.at_end() && self.el_is(EL_PATTERN) {
                self.k.in_vrf_pattern(&mut self.src);
            }
        } else {
            while !self.at_end() && is_corr_el(self.src.el()) {
                self.parse_corr_condition();
            }
            if self.el_is(EL_CORRECTNESS) {
                self.parse_correctness();
            }
            while !self.at_end() && self.el_is(EL_JUSTIFIED_PROPERTY) {
                self.parse_one_property();
            }
            if !self.at_end() && self.el_is(EL_CONSTRUCTOR) {
                self.parse_one_constructor();
            }
            if !self.at_end() && self.el_is(EL_PATTERN) {
                self.k.in_vrf_pattern(&mut self.src);
            }
        }
        self.finish_last_item();
        self.nes();
    }

    /// Parse_Definition
    fn parse_definition(&mut self) {
        xml_assert(self.el_is(EL_DEFINITION_BLOCK));
        self.create_block(BlockKind::Definition);
        self.parse_block_position_and_label();
        self.nes();
        while !self.at_end() && !self.el_is(EL_END_POSITION) {
            match self.src.el() {
                EL_LET => self.parse_generalization(),
                EL_ASSUME => self.parse_assumption(),
                EL_GIVEN => self.parse_existential_assumption(),
                EL_CANCELED => self.parse_canceled(),
                EL_DEFINITION => self.parse_one_definition(),
                _ => self.parse_auxiliary_item(),
            }
        }
        self.k.cur_pos = in_end_pos(&mut self.src);
        self.kill_block();
        self.nes();
    }

    /// Parse_OneCluster
    fn parse_one_cluster(&mut self) {
        xml_assert(self.el_is(EL_REGISTRATION));
        self.nes();
        let kind = match self.src.el() {
            EL_R_CLUSTER => ItemKind::ExistentialCluster,
            EL_C_CLUSTER => ItemKind::ConditionalCluster,
            EL_F_CLUSTER => ItemKind::FunctorCluster,
            el => unexpected_elem(el, 7005),
        };
        self.create_item(kind);
        self.parse_def_cluster();
        while !self.at_end() && is_corr_el(self.src.el()) {
            self.parse_corr_condition();
        }
        if self.el_is(EL_CORRECTNESS) {
            self.parse_correctness();
        }
        self.finish_last_item();
        self.nes();
    }

    /// Parse_OneIdentify
    fn parse_one_identify(&mut self) {
        xml_assert(self.el_is(EL_IDENTIFY_REGISTRATION));
        self.nes();
        self.create_item(ItemKind::Identify);
        self.last_identify = self.k.in_vrf_identify(&mut self.src);
        while !self.at_end() && is_corr_el(self.src.el()) {
            self.parse_corr_condition();
        }
        if self.el_is(EL_CORRECTNESS) {
            self.parse_correctness();
        }
        self.finish_last_item();
        self.nes();
    }

    /// Parse_OneReduction
    fn parse_one_reduction(&mut self) {
        xml_assert(self.el_is(EL_REDUCTION_REGISTRATION));
        self.nes();
        self.create_item(ItemKind::Reduction);
        self.last_reduction = self.k.in_vrf_reduction(&mut self.src);
        while !self.at_end() && is_corr_el(self.src.el()) {
            self.parse_corr_condition();
        }
        if self.el_is(EL_CORRECTNESS) {
            self.parse_correctness();
        }
        self.finish_last_item();
        self.nes();
    }

    /// Parse_OnePropertyRegistration
    fn parse_one_property_registration(&mut self) {
        xml_assert(self.el_is(EL_PROPERTY_REGISTRATION));
        self.nes();
        self.create_item(ItemKind::PropertyReg);
        self.last_property = Some(self.k.in_vrf_property_reg(&mut self.src));
        self.process_property();
        self.parse_unquotable_proposition(PropositionKind::SethoodProperty);
        self.parse_justification();
        self.finish_last_item();
        self.nes();
    }

    /// Parse_Registration
    fn parse_registration(&mut self) {
        xml_assert(self.el_is(EL_REGISTRATION_BLOCK));
        self.create_block(BlockKind::Registration);
        self.parse_block_position_and_label();
        self.nes();
        while !self.el_is(EL_END_POSITION) {
            match self.src.el() {
                EL_LET => {
                    self.parse_generalization();
                    // a file cut after <Let>: nElKind stays elLet
                    if self.el_is(EL_LET) {
                        self.src.assert_not_cut();
                    }
                }
                EL_CANCELED => self.parse_canceled(),
                EL_REGISTRATION => self.parse_one_cluster(),
                EL_IDENTIFY_REGISTRATION => self.parse_one_identify(),
                EL_REDUCTION_REGISTRATION => self.parse_one_reduction(),
                EL_PROPERTY_REGISTRATION => self.parse_one_property_registration(),
                _ => self.parse_auxiliary_item(),
            }
        }
        self.k.cur_pos = in_end_pos(&mut self.src);
        self.kill_block();
        self.nes();
    }

    /// Parse_Notation
    fn parse_notation(&mut self) {
        xml_assert(self.el_is(EL_NOTATION_BLOCK));
        self.create_block(BlockKind::Notation);
        self.parse_block_position_and_label();
        self.nes();
        while !self.at_end() && !self.el_is(EL_END_POSITION) {
            match self.src.el() {
                EL_LET => self.parse_generalization(),
                EL_PATTERN => {
                    self.k.in_vrf_pattern(&mut self.src);
                }
                _ => self.parse_auxiliary_item(),
            }
        }
        self.k.cur_pos = in_end_pos(&mut self.src);
        self.kill_block();
        self.nes();
    }
}

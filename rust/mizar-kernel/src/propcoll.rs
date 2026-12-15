// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/propcoll.pas: the propositions available to the
//! checker stage (PrepProposObj in MPropList Propositions).

use crate::correl::{new_incor_frm, Frm};
use crate::justhan::Inference;
use mizar_parser::Position;

/// PropositionKind
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropositionKind {
    Unknown,
    Assumption,
    ExistentialAssumption,
    ExistentialAssumptionResult,
    ChoiceJustification,
    ChoiceResult,
    ReconsideringJustification,
    Case,
    Suppose,
    PerCasesJustification,
    NormalLemma,
    Theorem,
    DefTheorem,
    UnexpectedProperty,
    SymmetryProperty,
    ReflexivityProperty,
    IrreflexivityProperty,
    AssociativityProperty,
    TransitivityProperty,
    CommutativityProperty,
    ConnectednessProperty,
    AsymmetryProperty,
    IdempotenceProperty,
    InvolutivenessProperty,
    ProjectivityProperty,
    SethoodProperty,
    CorrCondUnknown,
    CorrCondCoherence,
    CorrCondCompatibility,
    CorrCondConsistency,
    CorrCondCxistence,
    CorrCondUniqueness,
    CorrCondReducibility,
    CorrectnessConjunction,
    SchemeThesis,
    SchemePremise,
    DiffuseResult,
    IterStep,
    IterResult,
}

impl PropositionKind {
    /// `in UnquotablePropKinds`
    pub fn is_unquotable(self) -> bool {
        use PropositionKind::*;
        matches!(
            self,
            ExistentialAssumption
                | ChoiceJustification
                | ReconsideringJustification
                | PerCasesJustification
                | UnexpectedProperty
                | SymmetryProperty
                | ReflexivityProperty
                | IrreflexivityProperty
                | AssociativityProperty
                | TransitivityProperty
                | CommutativityProperty
                | ConnectednessProperty
                | AsymmetryProperty
                | IdempotenceProperty
                | InvolutivenessProperty
                | ProjectivityProperty
                | SethoodProperty
                | CorrCondUnknown
                | CorrCondCoherence
                | CorrCondCompatibility
                | CorrCondConsistency
                | CorrCondCxistence
                | CorrCondUniqueness
                | CorrCondReducibility
                | CorrectnessConjunction
                | SchemeThesis
                | IterStep
        )
    }
}

/// PrepProposObj (PropositionObj with nKind and nSimpleJustif; nUserData
/// is never used)
#[derive(Clone, Debug)]
pub struct PrepPropos {
    pub lab_nr: i32,
    pub sentence: Frm,
    pub pos: Position,
    pub kind: PropositionKind,
    /// nSimpleJustif: the simple justification (By, From, or an iterative
    /// step) given to the proposition, set by MizPItemObj.Justify; read by
    /// the review tools (inf_prep)
    pub simple_justif: Option<Box<Inference>>,
}

impl PrepPropos {
    /// PrepProposObj.Init
    pub fn new(lab_nr: i32, sentence: Frm, pos: Position, kind: PropositionKind) -> PrepPropos {
        PrepPropos {
            lab_nr,
            sentence,
            pos,
            kind,
            simple_justif: None,
        }
    }
}

/// gUndefinedLab
pub const UNDEFINED_LAB: i32 = -1;

/// MPropList: the accessible propositions in their order; `labeled[i]`
/// is the index in `items` of the proposition with the label i
/// (gUndefinedLab for the 0th and for the reserved labels of blocks).
#[derive(Debug)]
pub struct PropList {
    pub items: Vec<PrepPropos>,
    pub labeled: Vec<i32>,
    /// gIncorrectProp
    incorrect: PrepPropos,
}

impl Default for PropList {
    fn default() -> Self {
        PropList::new()
    }
}

impl PropList {
    /// MPropList.Init
    pub fn new() -> PropList {
        PropList {
            items: Vec::new(),
            labeled: vec![UNDEFINED_LAB],
            incorrect: PrepPropos::new(
                0,
                new_incor_frm(),
                Position { line: 0, col: 0 },
                PropositionKind::Unknown,
            ),
        }
    }

    /// Count
    pub fn count(&self) -> i32 {
        self.items.len() as i32
    }

    /// InsertUnlabeled
    pub fn insert_unlabeled(&mut self, p: PrepPropos) {
        self.items.push(p);
    }

    /// InsertLabeled
    pub fn insert_labeled(&mut self, p: PrepPropos) {
        self.insert_unlabeled(p);
        self.labeled.push(self.count() - 1);
    }

    /// SkipBlockLabel
    pub fn skip_block_label(&mut self) {
        self.labeled.push(UNDEFINED_LAB);
    }

    /// ExtractCurrent
    pub fn extract_current(&mut self) -> PrepPropos {
        let p = self
            .items
            .pop()
            .expect("MList.At: index out of range (RunError 213)");
        if *self
            .labeled
            .last()
            .expect("IntSequence.Value: index out of range")
            == self.count()
        {
            self.labeled.pop();
        }
        p
    }

    /// GetByOrder (MList.At)
    fn get_by_order(&self, i: i32) -> &PrepPropos {
        usize::try_from(i)
            .ok()
            .and_then(|i| self.items.get(i))
            .expect("MList.At: index out of range (RunError 213)")
    }

    /// GetLabeled
    pub fn get_labeled(&self, lab: i32) -> &PrepPropos {
        if lab == 0 {
            return &self.incorrect;
        }
        let i = usize::try_from(lab)
            .ok()
            .and_then(|i| self.labeled.get(i))
            .expect("IntSequence.Value: index out of range");
        self.get_by_order(*i)
    }

    /// GetLastLab
    pub fn get_last_lab(&self) -> i32 {
        self.labeled.len() as i32 - 1
    }

    /// IndexOfQuotableBefore (private in Pascal): `index` is an index in
    /// `items`, not a label number
    fn index_of_quotable_before(&self, index: i32) -> i32 {
        let mut w = (index - 1).max(0);
        while w > 0 && self.get_by_order(w).kind.is_unquotable() {
            w -= 1;
        }
        w
    }

    /// FirstQuotableBefore: the first quotable proposition before the one
    /// with the label `lab`
    pub fn first_quotable_before(&self, lab: i32) -> &PrepPropos {
        let i = usize::try_from(lab)
            .ok()
            .and_then(|i| self.labeled.get(i))
            .expect("IntSequence.Value: index out of range");
        self.get_by_order(self.index_of_quotable_before(*i))
    }

    /// GetNthPrevQuotable: `offset` counted backwards from the current
    /// proposition, skipping the unquotable ones (gIncorrectProp when out
    /// of range; offset 0 gives gIncorrectProp too)
    pub fn get_nth_prev_quotable(&self, offset: i32) -> &PrepPropos {
        let mut j = self.count() - 1;
        for _ in 1..=offset {
            j = self.index_of_quotable_before(j);
        }
        if j < 1 || j >= self.count() - 1 {
            &self.incorrect
        } else {
            self.get_by_order(j)
        }
    }

    /// GetPrevProp
    pub fn get_prev_prop(&self) -> &PrepPropos {
        self.get_by_order(self.count() - 2)
    }

    /// GetCurrProp
    pub fn get_curr_prop(&self) -> &PrepPropos {
        self.get_by_order(self.count() - 1)
    }

    /// GetCurrProp, for nSimpleJustif := ...
    pub fn get_curr_prop_mut(&mut self) -> &mut PrepPropos {
        let i = self.count() - 1;
        usize::try_from(i)
            .ok()
            .and_then(|i| self.items.get_mut(i))
            .expect("MList.At: index out of range (RunError 213)")
    }

    /// FreePropsAndLabs: the propositions from `index` and the labels
    /// from `lab` are dropped (Labeled.fCount := aLab)
    pub fn free_props_and_labs(&mut self, index: i32, lab: i32) {
        free_items_from(&mut self.items, index);
        let lab = usize::try_from(lab).expect("FreePropsAndLabs: negative label count");
        assert!(
            lab <= self.labeled.len(),
            "FreePropsAndLabs: Labeled.fCount enlarged"
        );
        self.labeled.truncate(lab);
    }
}

/// MList.FreeItemsFrom: disposes the items from `index` on
pub fn free_items_from<T>(v: &mut Vec<T>, index: i32) {
    let index = usize::try_from(index).expect("FreeItemsFrom: negative index");
    assert!(index <= v.len(), "FreeItemsFrom: index out of range");
    v.truncate(index);
}

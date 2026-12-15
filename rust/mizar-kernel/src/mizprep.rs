// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/mizprep.pas: MizPBlockObj.InitPrepData (the
//! environment of the checker stage) and the justification of the
//! inferences by the preparator (MizPItemObj.FinishSimpleJustification,
//! FinishIterEquality, Justify; ChInferObj.Justify, SchemeInfer,
//! CollectRefs), with the hooks of the programs built on it
//! (`PrepHooks`; the verifier's ClassicalChecker is in prepstage.rs).

use crate::correl::{copy_term, new_eq_frm, new_neg, CopyCtx};
use crate::inout::ParInStream;
use crate::justhan::{first_that, object_of, refer_nbr_load, Inference};
use crate::lexicon::{IK_ERROR, IK_INF_BY, IK_INF_FROM};
use crate::prephan::Prep;
use crate::propcoll::{PrepPropos, PropositionKind};
use crate::schemhan::SchemeState;
use crate::Kernel;

/// The virtual methods of the verifier's block and item objects
/// (MizPBlockObj, MizPItemObj) that the programs built on the preparator
/// override, with ChkInference (a Procedure0 variable of mizprep) and the
/// progress display. The verifier's implementation is ClassicalChecker
/// (prepstage.rs); the review tools (relprem, chkrprem, relinfer,
/// reliters, trivdemo: libtools/relpprep.pas, inf_prep.pas, itr_prep.pas,
/// td_prep.pas) override `justify`, `finish_simple_justification`,
/// `finish_iter_equality` and `finish_quotable_block`. Their CreateItem and
/// CreateBlock only instantiate their own object types (the per-block
/// state td_prep adds, nExtLabs, is `Block::ext_labs`), so they have no
/// hook. The preparator (`Prep`) is generic over the implementation: the
/// calls are static.
///
/// The methods with a `Prep` argument are the virtual methods of the item
/// (or block) objects: the default calls the inherited method, which an
/// override may call too (`Prep::miz_justify`, ...). The tool's state is
/// `p.chk`.
pub trait PrepHooks: Sized {
    /// ChkInference(fBlock): checks an inference whose references are
    /// collected (Reference[1..PremNbr] in `k.reference`, the first the
    /// negated thesis) in a block with `var_nbr` fixed variables
    /// (fBlock^.nVarNbr; FixedVar, InferConstDef and the rest of the
    /// kernel's state in `k`)
    fn chk_inference(&mut self, k: &mut Kernel, var_nbr: i32);

    /// Called by MizPItemObj.Justify before ChInferObj.Justify: nothing
    /// in the verifier (the test driver chkdump records the scheme
    /// inferences here, as its DumpPItemObj.Justify does).
    fn justify_hook(&mut self, _k: &mut Kernel, _inf: &Inference) {}

    /// DisplayLine(CurPos.Line, ErrorNbr), where the preparator shows its
    /// progress (FinishLastItem, KillPBlock, each By and From): nothing
    /// by default (the verifier shows it on the console).
    fn display_line(&mut self, _k: &mut Kernel) {}

    /// MizPItemObj.Justify(fInferencePtr) (virtual)
    fn justify(p: &mut Prep<'_, Self>, inf: Inference) {
        p.miz_justify(inf)
    }

    /// MizPItemObj.FinishSimpleJustification (virtual)
    fn finish_simple_justification(p: &mut Prep<'_, Self>) {
        p.miz_finish_simple_justification()
    }

    /// MizPItemObj.FinishIterEquality (virtual)
    fn finish_iter_equality(p: &mut Prep<'_, Self>) {
        p.miz_finish_iter_equality()
    }

    /// StdBlockObj.FinishQuotableBlock (virtual), called by FinishProof
    /// and FinishDiffuse on the block being finished (the last of
    /// `p.blocks`)
    fn finish_quotable_block(p: &mut Prep<'_, Self>) {
        p.std_finish_quotable_block()
    }
}

impl Kernel {
    /// MizPBlockObj.InitPrepData: the reference counts of MizFileName.ref
    /// (SchReferNbr, TheoReferNbr, DefReferNbr), then
    /// StdBlockObj.InitPrepData(false)
    pub fn init_prep_data(&mut self, env_file_name: &str, miz_file_name: &str) {
        let name = format!("{miz_file_name}.ref");
        let buf = std::fs::read(&name).unwrap_or_else(|e| panic!("Can't open {name}: {e}"));
        let mut f = ParInStream::open(buf);
        self.sch_refer_nbr = refer_nbr_load(&mut f);
        self.theo_refer_nbr = refer_nbr_load(&mut f);
        self.def_refer_nbr = refer_nbr_load(&mut f);
        self.std_init_prep_data(env_file_name, false);
    }

    /// ChInferObj.SchemeInfer
    fn scheme_infer(&mut self, inf: &Inference) {
        self.start_refs();
        self.collect_refs(inf);
        let key = |s: &crate::schemhan::SchRef| s.key;
        if first_that(&self.ord_scheme, key, inf.sch_file_nr).is_none() {
            self.err_imm(191);
            return;
        }
        let Some(i) = object_of(&self.ord_scheme, key, inf.sch_file_nr, inf.scheme_nr) else {
            self.err_imm(196);
            return;
        };
        match self.ord_scheme[i].sch_state {
            SchemeState::Canceled => {
                self.err_imm(193);
                return;
            }
            SchemeState::MissingConstrs => {
                self.err_imm(195);
                return;
            }
            SchemeState::BeingProved => {
                self.err_imm(196);
                return;
            }
            SchemeState::ErrorOccurred => return,
            SchemeState::Quotable => {}
            SchemeState::Unquotable => panic!("RunTimeError 7008"),
        }
        if self.prem_nbr != self.ord_scheme[i].sch_props.len() as i32 - 1 {
            self.err_imm(194);
            return;
        }
        let snt = &self.propositions.get_curr_prop().sentence;
        if self.infer_ok && snt.sort != IK_ERROR {
            let mut list = vec![snt.clone()];
            list.extend(self.reference.iter().cloned());
            let sch = self.ord_scheme[i].clone();
            self.schematize(&sch, &list);
        }
        self.sch_refer_nbr.down(inf.sch_file_nr, inf.scheme_nr);
        if !self
            .sch_refer_nbr
            .has_in_dom(inf.sch_file_nr, inf.scheme_nr)
        {
            let s = &mut self.ord_scheme[i];
            s.sch_types.clear();
            s.sch_props.clear();
        }
    }
}

/// Whether `line` is in one of the pragma intervals
fn in_intervals(intervals: &[(i32, i32)], line: i32) -> bool {
    intervals.iter().any(|&(x, y)| line >= x && line <= y)
}

impl<C: PrepHooks> Prep<'_, C> {
    /// MizPItemObj.FinishSimpleJustification: Justify(nLastInference)
    pub fn miz_finish_simple_justification(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let inf = self.last_inference.take().expect("nLastInference is nil");
        C::justify(self, inf);
    }

    /// MizPItemObj.FinishIterEquality: each step is an unquotable
    /// proposition justified in turn (the step is its justification); the
    /// result is labeled by the item
    pub fn miz_finish_iter_equality(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let mut steps = self.last_iter_steps.take().expect("nLastIterSteps is nil");
        let left_side = self.block_mut().left_side.take().expect("nLeftSide is nil");
        let bvn = self.k.bound_var_nbr;
        let last_pos = steps.last().expect("no iteration steps").inference.pos;
        for z in 0..steps.len() {
            let left = if z == 0 {
                &left_side
            } else {
                &steps[z - 1].equated_trm
            };
            let right = &steps[z].equated_trm;
            let f = new_eq_frm(
                &self.k.tabs,
                copy_term(left, &mut CopyCtx::plain(bvn)),
                copy_term(right, &mut CopyCtx::plain(bvn)),
            );
            let p = PrepPropos::new(0, f, steps[z].inference.pos, PropositionKind::IterStep);
            self.k.propositions.insert_unlabeled(p);
            // the step is kept in its proposition (its equated term stays
            // for the next step and the result)
            let inf = std::mem::take(&mut steps[z].inference);
            C::justify(self, inf);
        }
        let last = steps.last().expect("no iteration steps");
        let f = new_eq_frm(
            &self.k.tabs,
            left_side,
            copy_term(&last.equated_trm, &mut CopyCtx::plain(bvn)),
        );
        let lab = self.item().item_lab;
        let p = PrepPropos::new(lab, f, last_pos, PropositionKind::IterResult);
        if lab != 0 {
            self.k.propositions.insert_labeled(p);
        } else {
            self.k.propositions.insert_unlabeled(p);
        }
    }

    /// MizPItemObj.Justify: ChInferObj.Justify, then the inference is kept
    /// in the current proposition (nSimpleJustif)
    pub fn miz_justify(&mut self, inf: Inference) {
        self.chk.justify_hook(self.k, &inf);
        self.ch_infer_justify(&inf);
        self.k.propositions.get_curr_prop_mut().simple_justif = Some(Box::new(inf));
    }

    /// ChInferObj.Justify(fBlock) with fBlock = gPrBlockPtr (the item's
    /// block)
    pub fn ch_infer_justify(&mut self, inf: &Inference) {
        let k = &mut *self.k;
        k.cur_pos = inf.pos;
        match inf.infer_sort {
            IK_INF_BY => {
                if in_intervals(&k.verify_pragma_intervals, inf.pos.line) {
                    return;
                }
                self.chk.display_line(self.k);
                let k = &mut *self.k;
                k.start_refs();
                let thesis = new_neg(k.propositions.get_curr_prop().sentence.clone());
                k.insert_ref(inf.pos, &thesis);
                if inf.linked {
                    let prev = k.propositions.get_prev_prop().sentence.clone();
                    k.insert_ref(inf.pos, &prev);
                }
                k.collect_refs(inf);
                if k.infer_ok {
                    let var_nbr = self.block().var_nbr;
                    self.chk.chk_inference(self.k, var_nbr);
                }
            }
            IK_INF_FROM => {
                if in_intervals(&k.scheme_pragma_intervals, inf.pos.line) {
                    return;
                }
                // SchemeInfer begins with DisplayLine
                self.chk.display_line(self.k);
                self.k.scheme_infer(inf);
            }
            _ => {}
        }
    }

    /// StdBlockObj.IntroducedLabel(fLabNr) of `self.blocks[b]` (a block on
    /// the stack): whether the label was introduced in the block (not the
    /// block's own label)
    pub fn introduced_label(&self, b: usize, lab_nr: i32) -> bool {
        let block = &self.blocks[b];
        if lab_nr == block.label {
            return false;
        }
        let min = if b == 0 {
            1
        } else {
            self.blocks[b - 1].lab_nbr
        };
        let max = if block.lab_nbr == -1 {
            self.k.propositions.get_last_lab()
        } else {
            block.lab_nbr - 1
        };
        lab_nr >= min && lab_nr <= max
    }
}

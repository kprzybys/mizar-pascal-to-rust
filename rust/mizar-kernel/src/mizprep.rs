//! Port of kernel/mizprep.pas: MizPBlockObj.InitPrepData (the
//! environment of the checker stage) and the justification of the
//! inferences by the preparator (MizPItemObj.FinishSimpleJustification,
//! FinishIterEquality, Justify; ChInferObj.Justify, SchemeInfer,
//! CollectRefs). The preparator calls the checker through
//! `Checker::chk_inference` (the verifier's ClassicalChecker is
//! `ffi::ClassicalChecker`).

use crate::correl::{copy_term, new_eq_frm, new_neg, CopyCtx};
use crate::inout::ParInStream;
use crate::justhan::{first_that, object_of, refer_nbr_load, Inference};
use crate::lexicon::{IK_ERROR, IK_INF_BY, IK_INF_FROM};
use crate::prephan::Prep;
use crate::propcoll::{PrepPropos, PropositionKind};
use crate::schemhan::SchemeState;
use crate::Kernel;

/// ChkInference (a Procedure0 variable of mizprep): what checks an
/// inference whose references are collected (Reference[1..PremNbr] in
/// `k.reference`, the first the negated thesis) in a block with
/// `var_nbr` fixed variables (fBlock^.nVarNbr; FixedVar, InferConstDef
/// and the rest of the kernel's state in `k`). The verifier's is
/// ClassicalChecker (`ffi::ClassicalChecker`).
pub trait Checker {
    /// ChkInference(fBlock)
    fn chk_inference(&mut self, k: &mut Kernel, var_nbr: i32);

    /// Called by MizPItemObj.Justify before ChInferObj.Justify: nothing
    /// in the verifier (the test driver chkdump records the scheme
    /// inferences here, as its DumpPItemObj.Justify does).
    fn justify_hook(&mut self, _k: &mut Kernel, _inf: &Inference) {}

    /// DisplayLine(CurPos.Line, ErrorNbr), where the preparator shows its
    /// progress (FinishLastItem, KillPBlock, each By and From): nothing
    /// by default (the verifier's bridge shows it on the console).
    fn display_line(&mut self, _k: &mut Kernel) {}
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
        if !self.sch_refer_nbr.has_in_dom(inf.sch_file_nr, inf.scheme_nr) {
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

impl Prep<'_> {
    /// MizPItemObj.FinishSimpleJustification
    pub fn finish_simple_justification(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let inf = self.last_inference.take().expect("nLastInference is nil");
        self.justify(&inf);
    }

    /// MizPItemObj.FinishIterEquality: each step is an unquotable
    /// proposition justified in turn; the result is labeled by the item
    pub fn finish_iter_equality(&mut self) {
        if self.ext.is_some() {
            return;
        }
        let steps = self.last_iter_steps.take().expect("nLastIterSteps is nil");
        let left_side = self.block_mut().left_side.take().expect("nLeftSide is nil");
        let bvn = self.k.bound_var_nbr;
        let mut left = &left_side;
        for s in &steps {
            let right = &s.equated_trm;
            let f = new_eq_frm(
                &self.k.tabs,
                copy_term(left, &mut CopyCtx::plain(bvn)),
                copy_term(right, &mut CopyCtx::plain(bvn)),
            );
            let p = PrepPropos::new(0, f, s.inference.pos, PropositionKind::IterStep);
            self.k.propositions.insert_unlabeled(p);
            self.justify(&s.inference);
            left = right;
        }
        let last = steps.last().expect("no iteration steps");
        let f = new_eq_frm(
            &self.k.tabs,
            left_side.clone(),
            copy_term(&last.equated_trm, &mut CopyCtx::plain(bvn)),
        );
        let lab = self.item().item_lab;
        let p = PrepPropos::new(lab, f, last.inference.pos, PropositionKind::IterResult);
        if lab != 0 {
            self.k.propositions.insert_labeled(p);
        } else {
            self.k.propositions.insert_unlabeled(p);
        }
    }

    /// MizPItemObj.Justify with ChInferObj.Justify
    fn justify(&mut self, inf: &Inference) {
        self.chk.justify_hook(self.k, inf);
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
                    let var_nbr = self.blocks.last().unwrap().var_nbr;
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
}

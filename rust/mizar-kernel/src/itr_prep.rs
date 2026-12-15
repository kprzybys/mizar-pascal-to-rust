// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! itr_prep.pas: the checking procedure of reliters (IterEqChecker) and
//! its item object (IterEqPItemObj): simple justifications are ignored,
//! and in an iterative equality each two subsequent steps are combined
//! (the references of both) to justify the equality without the middle
//! term; a success is error 746. The program is src/bin/reliters.rs.

use crate::correl::{copy_term, new_eq_frm, CopyCtx};
use crate::justhan::Inference;
use crate::lexicon::IK_INF_BY;
use crate::limits::MAX_PREM_NBR;
use crate::mizprep::PrepHooks;
use crate::prephan::Prep;
use crate::prepstage::Display;
use crate::propcoll::{PrepPropos, PropositionKind};
use crate::verfinit::checker_display;
use crate::Kernel;

/// The tool: gFullChecking (set true by reliters.dpr) and gIrrStepFound
/// (the previous step was irrelevant)
pub struct RelIters {
    pub full_checking: bool,
    pub irr_step_found: bool,
    pub disp: Display,
}

impl RelIters {
    pub fn new(full_checking: bool) -> Self {
        RelIters {
            full_checking,
            irr_step_found: false,
            disp: checker_display(),
        }
    }
}

impl PrepHooks for RelIters {
    /// IterEqChecker: with no checker error, Error(CurPos, 746) (the
    /// checker's errors are not reported)
    fn chk_inference(&mut self, k: &mut Kernel, var_nbr: i32) {
        let refs = std::mem::take(&mut k.reference);
        let errs = k.inference_checker(&refs, var_nbr, &mut |_, _| {}, false);
        k.reference = refs;
        if errs.is_empty() {
            let pos = k.cur_pos;
            k.error(pos, 746);
            self.irr_step_found = true;
        }
    }

    fn display_line(&mut self, k: &mut Kernel) {
        self.disp.show(k);
    }

    /// IterEqPItemObj.Justify
    fn justify(p: &mut Prep<'_, Self>, inf: Inference) {
        if p.chk.irr_step_found {
            p.chk.irr_step_found = false;
            if p.chk.full_checking {
                p.miz_justify(inf);
            }
        } else {
            p.miz_justify(inf);
        }
    }

    /// IterEqPItemObj.FinishSimpleJustification: nothing (nLastInference
    /// is neither justified nor cleared)
    fn finish_simple_justification(_p: &mut Prep<'_, Self>) {}

    /// IterEqPItemObj.FinishIterEquality: for i = 0..Count-2 the step i
    /// gets the references of step i+1 too (CopyItems), its sort becomes
    /// ikInfBy, and it justifies `lLeft = Right(i+1)` (an unquotable
    /// proposition at the step's position) if it has at most MaxPremNbr
    /// premises; lLeft is then step i's term. The last step is never
    /// justified. The result as in MizPItemObj.FinishIterEquality.
    fn finish_iter_equality(p: &mut Prep<'_, Self>) {
        p.chk.irr_step_found = false;
        let mut steps = p.last_iter_steps.take().expect("nLastIterSteps is nil");
        let left_side = p.block_mut().left_side.take().expect("nLeftSide is nil");
        let bvn = p.k.bound_var_nbr;
        // lRight and lNextStep of the last loop pass are uninitialized
        // locals in Pascal when there is one step only
        assert!(
            steps.len() >= 2,
            "reliters: iterative equality with {} step(s)",
            steps.len()
        );
        for i in 0..steps.len() - 1 {
            let next_refs = steps[i + 1].inference.references.clone();
            let cur = &mut steps[i].inference;
            cur.references.extend(next_refs);
            cur.infer_sort = IK_INF_BY; // to avoid RunTimeError for schemes
            let left = if i == 0 {
                &left_side
            } else {
                &steps[i - 1].equated_trm
            };
            let right = &steps[i + 1].equated_trm;
            let f = new_eq_frm(
                &p.k.tabs,
                copy_term(left, &mut CopyCtx::plain(bvn)),
                copy_term(right, &mut CopyCtx::plain(bvn)),
            );
            let cur = &steps[i].inference;
            let prop = PrepPropos::new(0, f, cur.pos, PropositionKind::IterStep);
            p.k.propositions.insert_unlabeled(prop);
            let prem_nbr = cur.references.len() + 1 + cur.linked as usize;
            if prem_nbr <= MAX_PREM_NBR {
                let inf = std::mem::take(&mut steps[i].inference);
                Self::justify(p, inf);
            }
        }
        let last = steps.last().expect("no iteration steps");
        let f = new_eq_frm(
            &p.k.tabs,
            left_side,
            copy_term(&last.equated_trm, &mut CopyCtx::plain(bvn)),
        );
        let lab = p.item().item_lab;
        let prop = PrepPropos::new(lab, f, last.inference.pos, PropositionKind::IterResult);
        if lab != 0 {
            p.k.propositions.insert_labeled(prop);
        } else {
            p.k.propositions.insert_unlabeled(prop);
        }
    }
}

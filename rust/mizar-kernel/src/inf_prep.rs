// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! inf_prep.pas: the item object of relinfer (InfPItemObj), whose Justify
//! is SimpleJustInferObj.Justify instead of ChInferObj.Justify: in each
//! inference the linked previous step and each private reference with a
//! simple justification are replaced by their own references, and a
//! success is reported (605 for the link, 604 for a reference). The
//! inference itself is never checked; ChkInference is nil. The program is
//! src/bin/relinfer.rs.

use crate::correl::new_neg;
use crate::justhan::{Inference, Reference};
use crate::lexicon::IK_INF_FROM;
use crate::limits::MAX_PREM_NBR;
use crate::mizprep::PrepHooks;
use crate::prephan::Prep;
use crate::prepstage::Display;
use crate::verfinit::checker_display;
use crate::Kernel;
use mizar_parser::Position;

/// gCheckLinkedRefs, gCheckNonLinkedRefs (both true in relinfer)
const CHECK_LINKED_REFS: bool = true;
const CHECK_NON_LINKED_REFS: bool = true;

/// The tool (relinfer): only the progress display
pub struct RelInfer {
    pub disp: Display,
}

impl Default for RelInfer {
    fn default() -> Self {
        Self::new()
    }
}

impl RelInfer {
    pub fn new() -> Self {
        RelInfer {
            disp: checker_display(),
        }
    }
}

/// CheckIt of SimpleJustInferObj.Justify: InferenceChecker on the
/// collected references; with no checker error Error(fPos, fError)
fn check_it(k: &mut Kernel, var_nbr: i32, pos: Position, code: i32) {
    if !k.infer_ok {
        return;
    }
    let refs = std::mem::take(&mut k.reference);
    let errs = k.inference_checker(&refs, var_nbr, &mut |_, _| {}, false);
    k.reference = refs;
    if errs.is_empty() {
        k.error(pos, code);
    }
}

/// SimpleJustInferObj.Justify(fBlock): for any inference sort, without
/// the pragma intervals and without setting CurPos (DisplayLine shows the
/// line of the last CurPos)
fn simple_justify(p: &mut Prep<'_, RelInfer>, inf: &Inference) {
    p.chk.display_line(p.k);
    let var_nbr = p.block().var_nbr;
    let k = &mut *p.k;
    let thesis = new_neg(k.propositions.get_curr_prop().sentence.clone());

    // expanding the linked reference - only if the link has a simple justification
    if CHECK_LINKED_REFS && inf.linked {
        if let Some(l) = k.propositions.get_prev_prop().simple_justif.clone() {
            let l_prem_nbr = l.references.len() + l.linked as usize;
            if inf.references.len() + l_prem_nbr < MAX_PREM_NBR {
                k.start_refs();
                k.insert_ref(inf.pos, &thesis);
                if l.linked {
                    // the link's own link
                    let s = k.propositions.get_nth_prev_quotable(2).sentence.clone();
                    k.insert_ref(inf.pos, &s);
                }
                k.collect_refs(inf);
                k.collect_refs(&l);
                check_it(k, var_nbr, inf.pos, 605);
            }
        }
    }

    // expanding normal (nonlinked) references
    if CHECK_NON_LINKED_REFS {
        let n = inf.references.len();
        let l_prem_nbr = n + inf.linked as usize;
        for i in 0..n {
            let Reference::Private {
                lab_nr,
                pos: ref_pos,
                ..
            } = inf.references[i]
            else {
                continue;
            };
            // GetLabeled is evaluated before the scheme test
            let l = k.propositions.get_labeled(lab_nr).simple_justif.clone();
            if inf.infer_sort == IK_INF_FROM {
                continue; // skipping schemes
            }
            let Some(l) = l else {
                continue; // the reference has no simple justification
            };
            let ll_prem_nbr = l_prem_nbr + l.linked as usize;
            if ll_prem_nbr + l.references.len() <= MAX_PREM_NBR {
                k.start_refs();
                k.insert_ref(inf.pos, &thesis);
                // my references without the omitted one
                if inf.linked {
                    let s = k.propositions.get_prev_prop().sentence.clone();
                    k.insert_ref(inf.pos, &s);
                }
                for (z, r) in inf.references.iter().enumerate() {
                    if z != i {
                        k.collect_ref1(r);
                    }
                }
                // the references of lInf
                if l.linked {
                    let s = k
                        .propositions
                        .first_quotable_before(lab_nr)
                        .sentence
                        .clone();
                    k.insert_ref(inf.pos, &s);
                }
                k.collect_refs(&l);
                check_it(k, var_nbr, ref_pos, 604);
            }
        }
    }
}

impl PrepHooks for RelInfer {
    /// ReviewArticle(.., nil, ..): ChkInference is nil, and it is never
    /// called (InfPItemObj.Justify does not call ChInferObj.Justify)
    fn chk_inference(&mut self, _k: &mut Kernel, _var_nbr: i32) {
        unreachable!("relinfer: ChkInference is nil")
    }

    fn display_line(&mut self, k: &mut Kernel) {
        self.disp.show(k);
    }

    /// InfPItemObj.Justify
    fn justify(p: &mut Prep<'_, Self>, inf: Inference) {
        simple_justify(p, &inf);
        p.k.propositions.get_curr_prop_mut().simple_justif = Some(Box::new(inf));
    }
}

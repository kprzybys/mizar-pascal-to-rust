// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! td_prep.pas: the block and item objects of trivdemo (TDemoPBlockObj,
//! TDemoPItemObj, TDemoInferObj). The inferences are never checked: the
//! references of each `by`/`from` inference to labels not introduced in
//! the inference's block are collected in the block (nExtLabs), and when
//! a proof or a diffuse block is finished its thesis is checked against
//! these references alone (InferenceChecker); a success is error 607
//! (trivial proof). The program is src/bin/trivdemo.rs.
//!
//! trivdemo is built without the TRIVDEMO conditional: the .edt output
//! (Edit, AddInferToEdt, FindLab), the TDArticleObj pass over the .msx and
//! Env.LoadEvl are compiled out, and so are not ported.

use crate::correl::new_neg;
use crate::justhan::{eq_refs, Inference, Reference};
use crate::lexicon::{IK_INF_BY, IK_INF_FROM};
use crate::limits::MAX_PREM_NBR;
use crate::mizprep::PrepHooks;
use crate::prephan::Prep;
use crate::prepobj::BlockKind;
use crate::prepstage::Display;
use crate::verfinit::checker_display;
use crate::Kernel;

/// gChkDiffuse (true, never changed)
const CHK_DIFFUSE: bool = true;

/// The tool (trivdemo): only the progress display
pub struct TrivDemo {
    pub disp: Display,
}

impl Default for TrivDemo {
    fn default() -> Self {
        Self::new()
    }
}

impl TrivDemo {
    pub fn new() -> Self {
        TrivDemo {
            disp: checker_display(),
        }
    }
}

/// TDemoInferObj.Justify(fBlock): CurPos := nPos, DisplayLine, and for a
/// `by` or `from` inference CollectExternalRef of each reference into the
/// item's block (fBlock = GetBlock): a reference not yet there (EqRefs)
/// that is not a private reference to a label introduced in the block is
/// appended (CopyObject)
fn tdemo_justify(p: &mut Prep<'_, TrivDemo>, inf: &Inference) {
    p.k.cur_pos = inf.pos;
    p.chk.display_line(p.k);
    if inf.infer_sort != IK_INF_BY && inf.infer_sort != IK_INF_FROM {
        return;
    }
    let b = p.blocks.len() - 1;
    for r in &inf.references {
        let occurs = p.blocks[b].ext_labs.iter().any(|x| eq_refs(r, x));
        let local = match *r {
            Reference::Private { lab_nr, .. } => p.introduced_label(b, lab_nr),
            _ => false,
        };
        if !occurs && !local {
            p.blocks[b].ext_labs.push(r.clone());
        }
    }
}

impl PrepHooks for TrivDemo {
    /// ChkInference stays ClassicalChecker in Pascal (ReviewArticle is not
    /// used, and mizprep's ChkInference is never set), but it is never
    /// called: TDemoPItemObj.Justify does not call ChInferObj.Justify
    fn chk_inference(&mut self, _k: &mut Kernel, _var_nbr: i32) {
        unreachable!("trivdemo: ChkInference is never called")
    }

    fn display_line(&mut self, k: &mut Kernel) {
        self.disp.show(k);
    }

    /// TDemoPItemObj.Justify: TDemoInferObj.Justify, then the inference is
    /// kept in the current proposition (nSimpleJustif)
    fn justify(p: &mut Prep<'_, Self>, inf: Inference) {
        tdemo_justify(p, &inf);
        p.k.propositions.get_curr_prop_mut().simple_justif = Some(Box::new(inf));
    }

    /// TDemoPBlockObj.FinishQuotableBlock: the inherited one (the thesis
    /// becomes the current proposition), then, unless the enclosing block
    /// is a public scheme: the negated thesis and, when there are fewer
    /// than MaxPremNbr of them, the collected external references
    /// (CollectRef1, with its 190/192 errors) are checked with the
    /// enclosing block's nVarNbr; no checker error gives Error(nStartPos,
    /// 607). The checker's errors are not reported.
    fn finish_quotable_block(p: &mut Prep<'_, Self>) {
        p.std_finish_quotable_block();
        let n = p.blocks.len();
        assert!(n >= 2, "GetPrevious: nil dereference");
        let (kind, start_pos) = (p.blocks[n - 1].kind, p.blocks[n - 1].start_pos);
        if (!CHK_DIFFUSE && kind == BlockKind::Diffuse)
            || p.blocks[n - 2].kind == BlockKind::PublicScheme
        {
            return;
        }
        let var_nbr = p.blocks[n - 2].var_nbr;
        let k = &mut *p.k;
        k.start_refs();
        let thesis = new_neg(k.propositions.get_curr_prop().sentence.clone());
        k.insert_ref(start_pos, &thesis);
        let ext = &p.blocks[n - 1].ext_labs;
        if ext.len() < MAX_PREM_NBR {
            for r in ext {
                k.collect_ref1(r);
            }
        }
        if k.infer_ok {
            let refs = std::mem::take(&mut k.reference);
            let errs = k.inference_checker(&refs, var_nbr, &mut |_, _| {}, false);
            k.reference = refs;
            if errs.is_empty() {
                k.error(start_pos, 607);
            }
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! A "null" review tool (step R1.1 of docs/PORTING_HISTORY.md, a test of the
//! review tools' preparator, not a Mizar program): ReviewArticle as
//! relprem (usrtools/relprem.dpr) runs it, with relprem's Justify (scheme
//! inferences are not checked) but ClassicalChecker in place of
//! RelevantPremises. Its .err is relprem's without the 602/603 lines.
//!   revnull [-options] article [environ]

use mizar_kernel::justhan::Inference;
use mizar_kernel::lexicon::IK_INF_BY;
use mizar_kernel::mizprep::PrepHooks;
use mizar_kernel::prephan::Prep;
use mizar_kernel::prepstage::ClassicalChecker;
use mizar_kernel::verfinit::{checker_display, review_article};
use mizar_kernel::Kernel;

struct Null(ClassicalChecker);

impl PrepHooks for Null {
    fn chk_inference(&mut self, k: &mut Kernel, var_nbr: i32) {
        self.0.chk_inference(k, var_nbr)
    }
    fn display_line(&mut self, k: &mut Kernel) {
        self.0.display_line(k)
    }
    /// RelPremPItemObj.Justify without gLinked
    fn justify(p: &mut Prep<'_, Self>, inf: Inference) {
        if inf.infer_sort == IK_INF_BY {
            p.miz_justify(inf)
        } else {
            p.k.propositions.get_curr_prop_mut().simple_justif = Some(Box::new(inf));
        }
    }
}

fn main() {
    let mut n = Null(ClassicalChecker {
        disp: checker_display(),
    });
    review_article("Irrelevant Premises Detector", "Checker ", &mut n)
}

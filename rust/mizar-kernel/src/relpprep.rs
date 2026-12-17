// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! relpprep.pas: the checking procedures of relprem (RelevantPremises) and
//! chkrprem (FindRelPrem), and their item object (RelPremPItemObj, whose
//! Justify checks only `by` inferences and records `gLinked`). The
//! programs are src/bin/relprem.rs and src/bin/chkrprem.rs.

use crate::justhan::Inference;
use crate::lexicon::IK_INF_BY;
use crate::mizprep::PrepHooks;
use crate::prephan::Prep;
use crate::prepstage::Display;
use crate::verfinit::checker_display;
use crate::Kernel;

/// Which checking procedure (ChkInference) the tool uses
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RelPremMode {
    /// RelevantPremises (relprem): each reference is left out alone
    Relevant,
    /// FindRelPrem (chkrprem): greedy from the right-hand side
    FindRight,
}

/// The tool: its checking procedure and the global `gLinked` (whether the
/// last `by` inference was linked; false at the start, kept across
/// blocks)
pub struct RelPrem {
    pub mode: RelPremMode,
    pub linked: bool,
    pub disp: Display,
    /// (k, n): only the inferences on lines l with l mod n = k are
    /// tried without their references; (0, 1) checks all (see
    /// `shard_from_env`)
    pub shard: (u32, u32),
}

/// The shard (k, n) given in the environment variable `var` as "k/n"
/// (0 <= k < n), or (0, 1) when it is unset; exits with code 2 on a bad
/// value. Used by relprem (RELPREM_SHARD) and chktest (CHKTEST_SHARD) to
/// split one article into n runs (tests/gate).
pub fn shard_from_env(var: &str) -> (u32, u32) {
    let Ok(s) = std::env::var(var) else {
        return (0, 1);
    };
    let parsed = s
        .split_once('/')
        .and_then(|(k, n)| Some((k.trim().parse::<u32>().ok()?, n.trim().parse::<u32>().ok()?)));
    match parsed {
        Some((k, n)) if n > 0 && k < n => (k, n),
        _ => {
            eprintln!("{var} must be k/n with 0 <= k < n, not {s:?}");
            std::process::exit(2)
        }
    }
}

/// Whether line `line` belongs to shard (k, n)
pub fn in_shard(shard: (u32, u32), line: i32) -> bool {
    (line.max(0) as u32) % shard.1 == shard.0
}

impl RelPrem {
    pub fn new(mode: RelPremMode) -> Self {
        RelPrem {
            mode,
            linked: false,
            disp: checker_display(),
            shard: (0, 1),
        }
    }

    /// RelevantPremises(fBlock)
    fn relevant_premises(&mut self, k: &mut Kernel, var_nbr: i32) {
        let refs = std::mem::take(&mut k.reference);
        let errs = k.inference_checker(&refs, var_nbr, &mut |_, _| {}, false);
        if !errs.is_empty() {
            k.reference = refs;
            for e in errs {
                k.err_imm(e);
            }
            return;
        }
        let prem_nbr = refs.len();
        // try to skip the i-th reference (1-based), the 1st is the thesis
        for i in 2..=prem_nbr {
            let l: Vec<_> = refs[..i - 1].iter().chain(&refs[i..]).cloned().collect();
            let errs = k.inference_checker(&l, var_nbr, &mut |_, _| {}, false);
            if errs.is_empty() {
                let pos = k.ref_pos[i - 1];
                k.error(pos, if i == 2 && self.linked { 603 } else { 602 });
            }
        }
        k.reference = refs;
    }

    /// FindRelPrem(fBlock) (RM's implementation)
    fn find_rel_prem(&mut self, k: &mut Kernel, var_nbr: i32) {
        let refs = std::mem::take(&mut k.reference);
        let prem_nbr = refs.len();
        let mut keep = vec![true; prem_nbr];
        for i in (2..=prem_nbr).rev() {
            keep[i - 1] = false;
            let w: Vec<_> = refs
                .iter()
                .zip(&keep)
                .filter(|(_, &b)| b)
                .map(|(r, _)| r.clone())
                .collect();
            let errs = k.inference_checker(&w, var_nbr, &mut |_, _| {}, false);
            if errs.is_empty() {
                // Error(RefPos[2],603) or Error(RefPos[i],602)
                let pos = k.ref_pos[i - 1];
                k.error(pos, if i == 2 && self.linked { 603 } else { 602 });
            } else {
                keep[i - 1] = true;
            }
        }
        k.reference = refs;
    }
}

impl PrepHooks for RelPrem {
    fn chk_inference(&mut self, k: &mut Kernel, var_nbr: i32) {
        if !in_shard(self.shard, k.cur_pos.line) {
            // outside the shard: only the check the verifier does
            let refs = std::mem::take(&mut k.reference);
            let errs = k.inference_checker(&refs, var_nbr, &mut |_, _| {}, false);
            k.reference = refs;
            for e in errs {
                k.err_imm(e);
            }
            return;
        }
        match self.mode {
            RelPremMode::Relevant => self.relevant_premises(k, var_nbr),
            RelPremMode::FindRight => self.find_rel_prem(k, var_nbr),
        }
    }

    fn display_line(&mut self, k: &mut Kernel) {
        self.disp.show(k);
    }

    /// RelPremPItemObj.Justify: scheme inferences are not checked
    fn justify(p: &mut Prep<'_, Self>, inf: Inference) {
        if inf.infer_sort == IK_INF_BY {
            p.chk.linked = inf.linked;
            p.miz_justify(inf)
        } else {
            p.k.propositions.get_curr_prop_mut().simple_justif = Some(Box::new(inf));
        }
    }
}

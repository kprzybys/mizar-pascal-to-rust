// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust counterpart of tests/chktest/chktest.dpr (with chkprep.pas),
//! the checker golden master: does what the verifier does (as `chkdump`:
//! the parser, MSM, TransferToAnalyzer, Analyze, InitPrepData and
//! Prepare) with ClassicalChecker replaced by ChkTest, which at every
//! inference runs the checker on the original inference and on mutated
//! variants, and with SchemeProbe before every scheme justification;
//! writes one line per run to article.chk:
//!   line:col kind index verdict
//! (see chkprep.pas for the kinds), article.xml and .err (the errors of
//! the original inferences are reported as by the verifier), and ends with
//! the exit code 1 if there were errors, else 0.
//!   chktest [-q] article   (in the article's directory, after makeenv)
//! With CHKTEST_SHARD=k/n in the environment (0 <= k < n), only the
//! inferences and scheme justifications whose line l has l mod n = k are
//! mutated and recorded; the others are checked once, as by the verifier,
//! so the .err does not change. The n shards of an article together give
//! the records of the unsharded run (tests/gate merges them by line).

use mizar_kernel::analyzer::Analyzer;
use mizar_kernel::correl::{new_neg, Frm};
use mizar_kernel::driver::{analyze, front_end, with_checker_kernel, write, Article};
use mizar_kernel::justhan::{first_that, object_of, Inference};
use mizar_kernel::lexicon::{IK_ERROR, IK_INF_FROM};
use mizar_kernel::mizprep::PrepHooks;
use mizar_kernel::prephan::prepare;
use mizar_kernel::relpprep::{in_shard, shard_from_env};
use mizar_kernel::schemhan::SchemeState;
use mizar_kernel::Kernel;
use mizar_parser::Position;
use std::fs::File;
use std::io::Write;
use std::process::ExitCode;

/// gOut (opened by OpenOut on the first record) and MizFileName
struct ChkTest {
    out: Option<File>,
    miz_file_name: String,
    /// CHKTEST_SHARD as (k, n); (0, 1) when unset
    shard: (u32, u32),
}

impl ChkTest {
    fn in_shard(&self, pos: Position) -> bool {
        in_shard(self.shard, pos.line)
    }
}

/// Verdict: 'ok' or the comma-separated error codes
fn verdict(errs: &[i32]) -> String {
    if errs.is_empty() {
        return "ok".to_string();
    }
    errs.iter()
        .map(|e| e.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

impl ChkTest {
    /// OpenOut
    fn open_out(&mut self) {
        if self.out.is_some() {
            return;
        }
        let name = format!("{}.chk", self.miz_file_name);
        let f = File::create(&name).unwrap_or_else(|e| {
            eprintln!("Can't write {name}: {e}");
            std::process::exit(1)
        });
        self.out = Some(f);
    }

    /// Emit: written per record (unbuffered), so that after a timeout or
    /// a run-time error the .chk ends at the last finished run
    fn emit(&mut self, pos: Position, kind: &str, i: i32, verdict: &str) {
        let line = format!("{}:{} {} {} {}\n", pos.line, pos.col, kind, i, verdict);
        let f = self.out.as_mut().expect("gOut is not open");
        f.write_all(line.as_bytes()).unwrap_or_else(|e| {
            eprintln!("Can't write {}.chk: {e}", self.miz_file_name);
            std::process::exit(1)
        });
    }
}

/// Run: InferenceChecker on `k.reference` (ChErrNr)
fn run(k: &mut Kernel, var_nbr: i32) -> Vec<i32> {
    let refs = std::mem::take(&mut k.reference);
    let errs = k.inference_checker(&refs, var_nbr, &mut |_, _| {}, false);
    k.reference = refs;
    errs
}

/// RunSch: Schematize with the errors caught (gCaught, in the order of
/// report); `ok` if none
fn run_sch(k: &mut Kernel, sch: &mizar_kernel::schemhan::SchRef, list: &[Frm]) -> String {
    let start = k.err.list.len();
    k.schematize(sch, list);
    let caught: Vec<i32> = k.err.list[start..].iter().map(|&(_, nr)| nr).collect();
    verdict(&caught)
}

impl PrepHooks for ChkTest {
    /// ChkTest (replaces ClassicalChecker). The mutated reference lists
    /// are made in `k.reference` in place (the formulas moved, not
    /// copied) and restored after each run.
    fn chk_inference(&mut self, k: &mut Kernel, var_nbr: i32) {
        if !self.in_shard(k.cur_pos) {
            for e in run(k, var_nbr) {
                k.err_imm(e);
            }
            return;
        }
        self.open_out();
        let prem_nbr = k.prem_nbr;
        assert_eq!(
            k.reference.len(),
            prem_nbr as usize,
            "ChkTest: Reference length <> PremNbr"
        );
        let orig_errs = run(k, var_nbr);
        let orig = verdict(&orig_errs);
        self.emit(k.cur_pos, "O", prem_nbr, &orig);
        let v = verdict(&run(k, var_nbr));
        if v != orig {
            self.emit(k.cur_pos, "NONIDEMP", 0, &v);
        }
        // D i: the i-th reference (1-based) dropped
        for i in 2..=prem_nbr {
            let f = k.reference.remove(i as usize - 1);
            k.prem_nbr = prem_nbr - 1;
            let v = verdict(&run(k, var_nbr));
            k.reference.insert(i as usize - 1, f);
            k.prem_nbr = prem_nbr;
            self.emit(k.cur_pos, "D", i, &v);
        }
        if prem_nbr >= 2 {
            let f = k.reference.remove(0);
            k.prem_nbr = prem_nbr - 1;
            let v = verdict(&run(k, var_nbr));
            k.reference.insert(0, f);
            k.prem_nbr = prem_nbr;
            self.emit(k.cur_pos, "NT", 0, &v);
        }
        // PT: the thesis not negated
        let thesis = k.propositions.get_curr_prop().sentence.clone();
        let f = std::mem::replace(&mut k.reference[0], thesis);
        let v = verdict(&run(k, var_nbr));
        k.reference[0] = f;
        self.emit(k.cur_pos, "PT", 0, &v);
        // The original runs last, so its verdict is reported.
        let errs = run(k, var_nbr);
        let v = verdict(&errs);
        if v != orig {
            self.emit(k.cur_pos, "STATELEAK", 0, &v);
        }
        for e in errs {
            k.err_imm(e);
        }
    }

    /// ChkPItemObj.Justify: SchemeProbe for a From (CurPos:=nPos).
    /// Mirrors the preconditions of ChInferObj.SchemeInfer; inferences the
    /// verifier would reject before Schematize are not probed. All errors
    /// raised here are caught, never reported, and ErrorNbr is restored.
    fn justify_hook(&mut self, k: &mut Kernel, inf: &Inference) {
        if inf.infer_sort != IK_INF_FROM {
            return;
        }
        k.cur_pos = inf.pos;
        let line = inf.pos.line;
        if !self.in_shard(inf.pos) {
            return;
        }
        if k.scheme_pragma_intervals
            .iter()
            .any(|&(x, y)| line >= x && line <= y)
        {
            return;
        }
        self.open_out();
        let (text_len, list_len, error_nbr) = (k.err.text.len(), k.err.list.len(), k.err.error_nbr);
        k.start_refs();
        k.collect_refs(inf);
        let key = |s: &mizar_kernel::schemhan::SchRef| s.key;
        let sch = first_that(&k.ord_scheme, key, inf.sch_file_nr)
            .and_then(|_| object_of(&k.ord_scheme, key, inf.sch_file_nr, inf.scheme_nr));
        let prem_nbr = k.prem_nbr;
        if let Some(si) = sch {
            let s = &k.ord_scheme[si];
            if s.sch_state == SchemeState::Quotable
                && prem_nbr == s.sch_props.len() as i32 - 1
                && k.infer_ok
                && k.propositions.get_curr_prop().sentence.sort != IK_ERROR
            {
                let sch = k.ord_scheme[si].clone();
                let mut list = vec![k.propositions.get_curr_prop().sentence.clone()];
                list.extend(k.reference.iter().cloned());
                let v = run_sch(k, &sch, &list);
                self.emit(k.cur_pos, "SO", prem_nbr, &v);
                for i in 0..=prem_nbr as usize {
                    let neg = new_neg(list[i].clone());
                    let save = std::mem::replace(&mut list[i], neg);
                    let v = run_sch(k, &sch, &list);
                    list[i] = save;
                    self.emit(k.cur_pos, "SN", i as i32, &v);
                }
                for i in 1..=prem_nbr as usize {
                    list.swap(0, i);
                    let v = run_sch(k, &sch, &list);
                    list.swap(0, i);
                    self.emit(k.cur_pos, "SX", i as i32, &v);
                }
                let v = run_sch(k, &sch, &list);
                self.emit(k.cur_pos, "SO2", prem_nbr, &v);
            }
        }
        k.err.text.truncate(text_len);
        k.err.list.truncate(list_len);
        k.err.error_nbr = error_nbr;
    }
}

fn main() -> ExitCode {
    let shard = shard_from_env("CHKTEST_SHARD");
    let Some(art) = Article::from_args() else {
        eprintln!("usage: chktest [-q] article");
        return ExitCode::from(2);
    };
    let axioms_allowed = art.article_ext == ".axm";
    let (err, pragmas) = match front_end(&art, axioms_allowed, false) {
        Ok(r) => r,
        Err(code) => return code,
    };
    let a = analyze(&art, err, true, axioms_allowed);
    let Analyzer { k: ak, rep, .. } = *a;
    let xml = rep.o.into_bytes();
    write(&format!("{}.xml", art.miz_file_name), &xml);

    // The checker stage, as in chkdump: a fresh kernel with the errors so
    // far; CurPos.Line:=1 after AnalyzeArticle, the column is the
    // analyzer's.
    let mut k = Box::new(Kernel::new());
    k.correct_flex_limits = true;
    k.err = ak.err;
    k.cur_pos = Position {
        line: 1,
        col: ak.cur_pos.col,
    };
    with_checker_kernel(&mut k, |k| {
        // StdBlockObj.Init of the main block: MarkTermsInTTColl
        k.mark_terms_in_tt_coll();
        k.init_prep_data(&art.env_file_name, &art.miz_file_name);
        let mut c = ChkTest {
            out: None,
            miz_file_name: art.miz_file_name.clone(),
            shard,
        };
        k.verify_pragma_intervals = pragmas.verify_pragma_intervals.items.clone();
        k.scheme_pragma_intervals = pragmas.scheme_pragma_intervals.items.clone();
        prepare(k, &mut c, xml);
    });
    write(&format!("{}.err", art.miz_file_name), &k.err.text);
    if k.err.error_nbr > 0 {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust counterpart of tests/checker/chkdump.dpr (with chkdumpp.pas)
//! in its CHKDUMP_NOCHECK=1 mode: does what the verifier does
//! (kernel/verfinit.pas ReviewArticle: the parser, MSM,
//! TransferToAnalyzer, Analyze, then the checker stage: InitPrepData and
//! Prepare) with the checker replaced by the recording of the inferences
//! (ChkDump: each By with its references, fixed variables and inference
//! constants; SchemeDump: each From before it is justified), writes
//! article.xml, .cdm (the environment as DumpEnv writes it, then the
//! inferences) and .err, and ends with the exit code 1 if there were
//! errors, else 0. The checker stage runs also when the stages before
//! reported errors. On a run-time error in the checker stage no .cdm is
//! written (the Pascal closes it in its finalization).
//!   chkdump [-q] article   (in the article's directory, after makeenv)
//! With CHKDUMP_ENVONLY=1 only the environment (the run ends after
//! DumpEnv). With CHKDUMP_CONSTS=1 (and CHKDUMP_ENVONLY=1) also
//! article.cdc: InferConstDef after InitPrepData, as the first By of the
//! full dump begins (a development check).

use mizar_kernel::analyzer::Analyzer;
use mizar_kernel::driver::{analyze, front_end, with_checker_kernel, write, Article};
use mizar_kernel::iocorrel::OutVrfFile;
use mizar_kernel::justhan::{first_that, object_of, Inference};
use mizar_kernel::lexicon::IK_INF_FROM;
use mizar_kernel::mizprep::PrepHooks;
use mizar_kernel::prephan::prepare;
use mizar_kernel::Kernel;
use mizar_parser::Position;
use std::process::ExitCode;

/// gOut with the indenting static methods of XMLOutStreamObj (the dump's
/// own elements are indented by nIndent, those of the iocorrel writer,
/// which keep nIndent balanced, are not)
struct Dump {
    out: OutVrfFile,
    indent: usize,
    /// gTrace (CHKDUMP_TRACE=1)
    trace: bool,
    /// TraceFB (CHKDUMP_TRACEFB=1): also the trace records F and B
    trace_fb: bool,
}

impl Dump {
    /// OpenOut
    fn open() -> Dump {
        let mut out = OutVrfFile::open();
        out.expand_infer_consts = false;
        let mut d = Dump {
            out,
            indent: 0,
            trace: std::env::var("CHKDUMP_TRACE").as_deref() == Ok("1"),
            trace_fb: std::env::var("CHKDUMP_TRACEFB").as_deref() == Ok("1"),
        };
        d.el_start0(b"ChkDump");
        d
    }

    /// CloseOut
    fn close(mut self) -> Vec<u8> {
        self.el_end(b"ChkDump");
        self.out.o.into_bytes()
    }

    fn out_indent(&mut self) {
        let s = vec![b' '; self.indent];
        self.out.o.out_string(&s);
    }

    /// ElStart (XMLOutStreamObj.Out_XElStart)
    fn el_start(&mut self, el: &[u8]) {
        self.out_indent();
        self.indent += 1;
        self.out.o.el_start(el);
    }

    /// ElStart0
    fn el_start0(&mut self, el: &[u8]) {
        self.el_start(el);
        self.out.o.attr_end();
    }

    /// ElEnd
    fn el_end(&mut self, el: &[u8]) {
        self.indent -= 1;
        self.out_indent();
        self.out.o.el_end(el);
    }

    /// LexemKey
    fn lexem_key(&mut self, kind: u8, nr: i32, count: usize) {
        self.el_start(b"Key");
        self.out.o.attr(b"kind", &[kind]);
        self.out.o.int_attr(b"nr", nr);
        self.out.o.int_attr(b"count", count as i32);
        self.out.o.attr_end();
    }

    /// DumpEnv
    fn dump_env(&mut self, k: &Kernel) {
        self.el_start0(b"Env");
        self.el_start0(b"EqDefinientia");
        for d in &k.eq_definientia {
            self.out.out_definiens(d, 0);
        }
        self.el_end(b"EqDefinientia");
        self.el_start0(b"ExDefinientia");
        for d in &k.ex_definientia {
            self.out.out_definiens(d, 0);
        }
        self.el_end(b"ExDefinientia");
        self.el_start0(b"Equals");
        for ((kind, nr), l) in &k.equals.items {
            self.lexem_key(*kind, *nr, l.len());
            for e in l {
                self.el_start(b"Equal");
                self.out.o.attr(b"kind", &[e.constr_kind]);
                self.out.o.int_attr(b"nr", e.constr_nr);
                self.out.o.attr_end();
                // Types('PrimaryList')
                self.el_start0(b"PrimaryList");
                for t in &e.primary_list {
                    self.out.out_type(t);
                }
                self.el_end(b"PrimaryList");
                // TermOrNil (never nil here)
                self.out.out_term(&e.pattern);
                self.out.out_term(&e.expansion);
                // IntSeq('Essentials')
                self.el_start0(b"Essentials");
                for &x in &e.essentials {
                    self.out.out_int(x);
                }
                self.el_end(b"Essentials");
                self.el_end(b"Equal");
            }
            self.el_end(b"Key");
        }
        self.el_end(b"Equals");
        self.el_start0(b"FuncIds");
        for ((kind, nr), l) in &k.func_ids.items {
            self.lexem_key(*kind, *nr, l.len());
            // gIdentifications.IndexOf
            for &i in l {
                self.out.out_int(i as i32);
            }
            self.el_end(b"Key");
        }
        self.el_end(b"FuncIds");
        self.el_start0(b"Identifications");
        for id in &k.identifications {
            self.out.out_identify(id);
        }
        self.el_end(b"Identifications");
        self.el_start0(b"Reductions");
        for r in &k.reductions {
            self.out.out_reduction(r);
        }
        self.el_end(b"Reductions");
        self.el_start0(b"Properties");
        for p in &k.properties_list {
            self.out.out_property_reg(p);
        }
        self.el_end(b"Properties");
        self.el_end(b"Env");
    }

    /// El1
    fn el1(&mut self, el: &[u8]) {
        self.el_start(el);
        self.el_end0();
    }

    /// gOut.Out_XElEnd0 (XMLOutStreamObj's: nIndent is decreased)
    fn el_end0(&mut self) {
        self.indent -= 1;
        self.out.o.el_end0();
    }

    /// EmitTrace
    fn emit_trace(&mut self, tag: u8, val: i32) {
        self.el_start(b"T");
        self.out.o.attr(b"k", &[tag]);
        self.out.o.int_attr(b"v", val);
        self.el_end0();
    }

    /// PosAttrs
    fn pos_attrs(&mut self, pos: Position) {
        self.out.o.int_attr(b"line", pos.line);
        self.out.o.int_attr(b"col", pos.col);
    }

    /// TypeOrNil
    fn type_or_nil(&mut self, t: Option<&mizar_kernel::correl::Typ>) {
        match t {
            None => self.el1(b"Nil"),
            Some(t) => self.out.out_type(t),
        }
    }

    /// DumpFixedVars (nIdent, nExp, nSkelConstNr are not set by the
    /// checker stage: 0)
    fn dump_fixed_vars(&mut self, k: &Kernel, var_nbr: i32) {
        self.el_start0(b"Fixed");
        for i in 1..=var_nbr as usize {
            let v = &k.fixed_var[i];
            self.el_start(b"V");
            self.out.o.int_attr(b"id", 0);
            self.out.o.int_attr(b"exp", v.exp as i32);
            self.out.o.int_attr(b"skel", v.skel_const_nr);
            self.out.o.attr_end();
            self.type_or_nil(v.typ.as_ref());
            match &v.def {
                None => self.el1(b"Nil"),
                Some(t) => self.out.out_term(t),
            }
            self.el_end(b"V");
        }
        self.el_end(b"Fixed");
    }

    /// DumpInferConsts
    fn dump_infer_consts(&mut self, k: &Kernel) {
        self.el_start0(b"Consts");
        for c in &k.tabs.infer_const_def.items {
            self.el_start(b"C");
            self.out.o.int_attr(b"setting", c.setting);
            if c.determined {
                let v = &c.numeric_value;
                self.out
                    .o
                    .attr(b"re", format!("{}/{}", v.re.num, v.re.den).as_bytes());
                self.out
                    .o
                    .attr(b"im", format!("{}/{}", v.im.num, v.im.den).as_bytes());
            }
            self.out.o.attr_end();
            self.out.out_term(&c.def);
            self.out.out_type(&c.typ);
            self.el_start0(b"EqConst");
            for &x in &c.eq_const.items {
                self.out.out_int(x);
            }
            self.el_end(b"EqConst");
            self.el_end(b"C");
        }
        self.el_end(b"Consts");
    }
}

impl PrepHooks for Dump {
    /// ChkDump (CHKDUMP_NOCHECK=1: no ClassicalChecker, no Verdict)
    fn chk_inference(&mut self, k: &mut Kernel, var_nbr: i32) {
        self.el_start(b"By");
        self.pos_attrs(k.cur_pos);
        self.out.o.int_attr(b"vars", var_nbr);
        self.out.o.int_attr(b"prems", k.prem_nbr);
        self.out.o.attr_end();
        self.el_start0(b"Refs");
        for f in &k.reference {
            self.out.out_formula(f);
        }
        self.el_end(b"Refs");
        self.dump_fixed_vars(k, var_nbr);
        self.dump_infer_consts(k);
        if self.trace {
            self.el_start0(b"Trace");
            let trace_fb = self.trace_fb;
            let refs = std::mem::take(&mut k.reference);
            let errs = k.inference_checker(
                &refs,
                var_nbr,
                &mut |tag, val| self.emit_trace(tag, val),
                trace_fb,
            );
            k.reference = refs;
            self.el_end(b"Trace");
            for &e in &errs {
                k.err_imm(e);
            }
            // Verdict
            self.el_start0(b"Verdict");
            for &e in &errs {
                self.out.out_int(e);
            }
            self.el_end(b"Verdict");
        }
        self.el_end(b"By");
    }

    /// DumpPItemObj.Justify: SchemeDump for a From, the steps of
    /// SchemeInfer up to Schematize without reporting errors (counted;
    /// ErrorNbr restored)
    fn justify_hook(&mut self, k: &mut Kernel, inf: &Inference) {
        if inf.infer_sort != IK_INF_FROM {
            return;
        }
        self.el_start(b"From");
        self.pos_attrs(inf.pos);
        self.out.o.int_attr(b"file", inf.sch_file_nr);
        self.out.o.int_attr(b"nr", inf.scheme_nr);
        let line = inf.pos.line;
        if k.scheme_pragma_intervals
            .iter()
            .any(|&(x, y)| line >= x && line <= y)
        {
            self.out.o.attr(b"skipped", b"1");
            self.el_end0();
            return;
        }
        let (text_len, list_len, error_nbr) = (k.err.text.len(), k.err.list.len(), k.err.error_nbr);
        k.start_refs();
        k.collect_refs(inf);
        let caught = k.err.error_nbr - error_nbr;
        k.err.text.truncate(text_len);
        k.err.list.truncate(list_len);
        k.err.error_nbr = error_nbr;
        self.out.o.int_attr(b"prems", k.prem_nbr);
        self.out.o.int_attr(b"inferok", k.infer_ok as i32);
        self.out.o.int_attr(b"errors", caught);
        let key = |s: &mizar_kernel::schemhan::SchRef| s.key;
        let sch = first_that(&k.ord_scheme, key, inf.sch_file_nr)
            .and_then(|_| object_of(&k.ord_scheme, key, inf.sch_file_nr, inf.scheme_nr));
        match sch {
            None => self.out.o.attr(b"state", b"none"),
            Some(i) => self
                .out
                .o
                .int_attr(b"state", k.ord_scheme[i].sch_state as i32),
        }
        self.out.o.attr_end();
        if let Some(i) = sch {
            self.el_start0(b"SchTypes");
            for t in &k.ord_scheme[i].sch_types {
                self.out.out_type(t);
            }
            self.el_end(b"SchTypes");
            self.el_start0(b"SchProps");
            for f in &k.ord_scheme[i].sch_props {
                self.out.out_formula(f);
            }
            self.el_end(b"SchProps");
        }
        self.el_start0(b"List");
        self.out
            .out_formula(&k.propositions.get_curr_prop().sentence);
        for (f, pos) in k.reference.iter().zip(&k.ref_pos) {
            self.el_start(b"P");
            self.pos_attrs(*pos);
            self.out.o.attr_end();
            self.out.out_formula(f);
            self.el_end(b"P");
        }
        self.el_end(b"List");
        self.el_end(b"From");
    }
}

fn main() -> ExitCode {
    let Some(art) = Article::from_args() else {
        eprintln!("usage: chkdump [-q] article");
        return ExitCode::from(2);
    };
    let env_only = std::env::var("CHKDUMP_ENVONLY").as_deref() == Ok("1");
    let axioms_allowed = art.article_ext == ".axm";
    let (err, pragmas) = match front_end(&art, axioms_allowed, false) {
        Ok(r) => r,
        Err(code) => return code,
    };
    let a = analyze(&art, err, true, axioms_allowed);
    let Analyzer { k: ak, rep, .. } = *a;
    let xml = rep.o.into_bytes();
    write(&format!("{}.xml", art.miz_file_name), &xml);

    // The checker stage. The analyzer's state is not the checker's (the
    // Pascal analyzer of the golden master is this one, through the C
    // interface): a fresh kernel with the errors so far; CurPos.Line:=1
    // after AnalyzeArticle, the column is the analyzer's.
    let mut k = Box::new(Kernel::new());
    k.correct_flex_limits = true;
    k.err = ak.err;
    k.cur_pos = Position {
        line: 1,
        col: ak.cur_pos.col,
    };
    let d = with_checker_kernel(&mut k, |k| {
        // StdBlockObj.Init of the main block (created before the parser in
        // ReviewArticle): MarkTermsInTTColl
        k.mark_terms_in_tt_coll();
        k.init_prep_data(&art.env_file_name, &art.miz_file_name);
        let mut d = Dump::open();
        d.dump_env(k);
        if !env_only {
            k.verify_pragma_intervals = pragmas.verify_pragma_intervals.items.clone();
            k.scheme_pragma_intervals = pragmas.scheme_pragma_intervals.items.clone();
            prepare(k, &mut d, xml);
        } else if std::env::var("CHKDUMP_CONSTS").as_deref() == Ok("1") {
            // A development check, not in the Pascal: InferConstDef after
            // InitPrepData, to article.cdc, as DumpInferConsts writes it in a
            // By (the first By of the full dump starts with these constants)
            let mut c = Dump {
                out: OutVrfFile::open(),
                indent: 0,
                trace: false,
                trace_fb: false,
            };
            c.out.expand_infer_consts = false;
            c.indent = 2;
            c.dump_infer_consts(k);
            write(&format!("{}.cdc", art.miz_file_name), &c.out.o.into_bytes());
        }
        d
    });
    // Halt: the finalization of chkdumpp closes the dump
    write(&format!("{}.cdm", art.miz_file_name), &d.close());
    write(&format!("{}.err", art.miz_file_name), &k.err.text);
    if k.err.error_nbr > 0 {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

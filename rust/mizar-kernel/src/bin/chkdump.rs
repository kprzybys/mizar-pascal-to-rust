//! The Rust counterpart of tests/checker/chkdump.dpr (with chkdumpp.pas)
//! in its CHKDUMP_ENVONLY=1 mode: does what the verifier does
//! (kernel/verfinit.pas ReviewArticle: the parser, MSM,
//! TransferToAnalyzer, Analyze) up to the environment of the checker
//! stage (MizPBlockObj.InitPrepData), writes it to article.cdm as DumpEnv
//! does, and ends with the exit code 1 if there were errors, else 0. The
//! checker stage runs also when the stages before reported errors.
//! Writes article.xml, .cdm and .err (on a run-time error in the checker
//! stage no .cdm, as the Pascal opens it in DumpEnv).
//!   chkdump [-q] article   (in the article's directory, after makeenv)
//! Only the environment is ported: CHKDUMP_ENVONLY must be 1. With
//! CHKDUMP_CONSTS=1 also article.cdc: InferConstDef after InitPrepData,
//! as the first By of the full dump begins (a development check).

use mizar_kernel::analyzer::Analyzer;
use mizar_kernel::driver::{analyze, clear_checker_kernel, front_end, set_checker_kernel, write, Article};
use mizar_kernel::iocorrel::OutVrfFile;
use mizar_kernel::Kernel;
use mizar_parser::Position;
use std::process::ExitCode;

/// gOut with the indenting static methods of XMLOutStreamObj (the dump's
/// own elements are indented by nIndent, those of the iocorrel writer,
/// which keep nIndent balanced, are not)
struct Dump {
    out: OutVrfFile,
    indent: usize,
}

impl Dump {
    /// OpenOut
    fn open() -> Dump {
        let mut out = OutVrfFile::open();
        out.expand_infer_consts = false;
        let mut d = Dump { out, indent: 0 };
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

    /// DumpInferConsts at the depth of a By (for CHKDUMP_CONSTS)
    fn dump_infer_consts(&mut self, k: &Kernel) {
        self.indent = 2;
        self.el_start0(b"Consts");
        for c in &k.tabs.infer_const_def.items {
            self.el_start(b"C");
            self.out.o.int_attr(b"setting", c.setting);
            if c.determined {
                let v = &c.numeric_value;
                self.out.o.attr(b"re", format!("{}/{}", v.re.num, v.re.den).as_bytes());
                self.out.o.attr(b"im", format!("{}/{}", v.im.num, v.im.den).as_bytes());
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

fn main() -> ExitCode {
    let Some(art) = Article::from_args() else {
        eprintln!("usage: chkdump [-q] article");
        return ExitCode::from(2);
    };
    if std::env::var("CHKDUMP_ENVONLY").as_deref() != Ok("1") {
        eprintln!("chkdump: only the environment of the checker stage is ported (set CHKDUMP_ENVONLY=1)");
        return ExitCode::from(2);
    }
    let axioms_allowed = art.article_ext == ".axm";
    let err = match front_end(&art, axioms_allowed, false) {
        Ok(err) => err,
        Err(code) => return code,
    };
    let a = analyze(&art, err, true, axioms_allowed);
    let Analyzer { k: ak, rep, .. } = *a;
    write(&format!("{}.xml", art.miz_file_name), &rep.o.into_bytes());

    // The checker stage. The analyzer's state is not the checker's (the
    // Pascal analyzer of the golden master is this one, through the C
    // interface): a fresh kernel with the errors so far; CurPos.Line:=1
    // after AnalyzeArticle, the column is the analyzer's.
    let mut k = Box::new(Kernel::new());
    k.err = ak.err;
    k.cur_pos = Position {
        line: 1,
        col: ak.cur_pos.col,
    };
    set_checker_kernel(&mut k);
    // StdBlockObj.Init of the main block (created before the parser in
    // ReviewArticle): MarkTermsInTTColl
    k.mark_terms_in_tt_coll();
    k.init_prep_data(&art.env_file_name, &art.miz_file_name);
    let mut d = Dump::open();
    d.dump_env(&k);
    if std::env::var("CHKDUMP_CONSTS").as_deref() == Ok("1") {
        // A development check, not in the Pascal: InferConstDef after
        // InitPrepData, to article.cdc, as DumpInferConsts writes it in a
        // By (the first By of the full dump starts with these constants)
        let mut c = Dump {
            out: OutVrfFile::open(),
            indent: 0,
        };
        c.out.expand_infer_consts = false;
        c.dump_infer_consts(&k);
        write(&format!("{}.cdc", art.miz_file_name), &c.out.o.into_bytes());
    }
    clear_checker_kernel();
    // Halt: the finalization of chkdumpp closes the dump
    write(&format!("{}.cdm", art.miz_file_name), &d.close());
    write(&format!("{}.err", art.miz_file_name), &k.err.text);
    if k.err.error_nbr > 0 {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

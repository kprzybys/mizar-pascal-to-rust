// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust counterpart of tests/analyzer/anadrv.sh: does what
//! `verifier -a -q article` does (kernel/verfinit.pas: the parser, MSM,
//! TransferToAnalyzer, Analyze) and writes article.xml and article.err
//! (the errors of all the stages); the exit code is 1 if there are
//! errors (monitor.pas). With ANADRV_EXPORTER=1, as the exporter does
//! (kernel/extunit.pas): TransferToExporter, then Analyze with
//! AxiomsAllowed and Verifying false and, without errors, the steps from
//! SaveFormats to SaveProperties (extunit), which write article.dfr, .dno,
//! .dco, .dcl, .def, .did, .drd and .dpr.
//!   anadrv article   (in the article's directory, after makeenv)

use mizar_kernel::analyzer::Analyzer;
use mizar_kernel::driver::{analyze, front_end, read, write, Article};
use mizar_parser::formats::Formats;
use std::process::ExitCode;

fn main() -> ExitCode {
    let exporter = std::env::var("ANADRV_EXPORTER").as_deref() == Ok("1");
    let Some(art) = Article::from_args() else {
        eprintln!("usage: anadrv article");
        return ExitCode::from(2);
    };
    // The exporter sets AxiomsAllowed only after the parser (extunit.pas)
    let axioms_allowed = art.article_ext == ".axm";
    let err = match front_end(&art, axioms_allowed, exporter) {
        Ok((err, _)) => err,
        Err(code) => return code,
    };
    let mut a = analyze(&art, err, !exporter, axioms_allowed || exporter);
    let env_file_name = &art.env_file_name;
    if exporter && a.k.err.error_nbr == 0 {
        // ParseArticle: gFormatsBase is the number of formats of .frm;
        // TransferToExporter: gFormatsColl is loaded from .frx
        let formats_base = Formats::load(&read(&format!("{env_file_name}.frm"))).count();
        let formats = Formats::load(&read(&format!("{env_file_name}.frx")));
        a.export_signature(
            env_file_name,
            &art.miz_file_name,
            &art.article_name,
            &formats,
            formats_base,
        );
    }
    let Analyzer { k, rep, .. } = *a;
    write(&format!("{}.xml", art.miz_file_name), &rep.o.into_bytes());
    write(&format!("{}.err", art.miz_file_name), &k.err.text);
    if k.err.error_nbr != 0 {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

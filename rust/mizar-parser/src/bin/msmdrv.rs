// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust counterpart of tests/msm/msmdrv.dpr: does what the verifier's
//! parsing and MSM phases do (kernel/verfinit.pas) and stops.
//!   msmdrv \[-options] article \[environ]   (with article.dct, .prf, .frm)
//! Writes article.wsx, .frx, .idx, .msx, .err, article.rwx (the .wsx file
//! read back and written again, as MSMAnalyzer reads it) and article.ufr
//! (the formats collection the MSM stage leaves to the next one, stored
//! like a .frx file). Options as mconsole.GetOptions; only -l (long lines)
//! and -x (axioms allowed) matter here.

use mizar_parser::errhan::Errors;
use mizar_parser::mscanner::MScanner;
use mizar_parser::parser::Parser;
use std::process::ExitCode;

fn read(name: &str) -> Vec<u8> {
    std::fs::read(name).unwrap_or_else(|e| {
        eprintln!("Can't open {name}: {e}");
        std::process::exit(1)
    })
}

fn main() -> ExitCode {
    let mut long_lines = false;
    let mut axioms_allowed = false;
    let mut names = Vec::new();
    for a in std::env::args().skip(1) {
        if let Some(opts) = a.strip_prefix('-') {
            for c in opts.chars() {
                match c {
                    'l' => long_lines = true,
                    'x' => axioms_allowed = true,
                    'q' | 'p' | 'a' | 'c' | 's' | 'u' => {}
                    _ => break,
                }
            }
        } else {
            names.push(a);
        }
    }
    let Some(arg) = names.first() else {
        eprintln!("usage: msmdrv [-options] article");
        return ExitCode::from(2);
    };
    // GetArticleName: the extension defaults to .miz
    let (miz_file_name, article_ext) = match arg.rfind('.') {
        Some(i) if !arg[i..].contains('/') => (arg[..i].to_string(), arg[i..].to_string()),
        _ => (arg.clone(), ".miz".to_string()),
    };
    if article_ext == ".axm" {
        axioms_allowed = true;
    }
    let article_name = miz_file_name
        .rsplit('/')
        .next()
        .unwrap_or(&miz_file_name)
        .to_string();
    let article_id = article_name.to_uppercase();
    let env_file_name = names
        .get(1)
        .cloned()
        .unwrap_or_else(|| miz_file_name.clone());

    let err = Errors::default();
    let scan = MScanner::init_scanning(
        read(&format!("{miz_file_name}{article_ext}")),
        read(&format!("{env_file_name}.dct")),
        &read(&format!("{env_file_name}.prf")),
        long_lines,
    );
    let mut p = Parser::new(scan, err, axioms_allowed);
    p.init_ws_mizar_article(
        article_id.as_bytes(),
        article_ext.as_bytes(),
        &read(&format!("{env_file_name}.frm")),
    );
    p.parse();
    let write = |name: String, data: &[u8]| {
        std::fs::write(&name, data).unwrap_or_else(|e| {
            eprintln!("Can't write {name}: {e}");
            std::process::exit(1)
        })
    };
    write(format!("{env_file_name}.frx"), &p.add.formats.store());
    p.add.formats.done();
    let mut mizfiles = std::env::var("MIZFILES").unwrap_or_default();
    if !mizfiles.ends_with('/') {
        mizfiles.push('/');
    }
    write(
        format!("{env_file_name}.idx"),
        &p.scan
            .finish_scanning(article_id.as_bytes(), mizfiles.as_bytes()),
    );
    if let Err(e) = mizar_parser::write_ws_miz_article(
        &p.add.ws_text_proper,
        &format!("{env_file_name}.wsx"),
        &miz_file_name,
    ) {
        eprintln!("Can't write {env_file_name}.wsx: {e}");
        return ExitCode::from(1);
    }
    // Write_WSMizArticle(Read_WSMizArticle(EnvFileName+'.wsx'),EnvFileName+'.rwx')
    let read_back = match mizar_parser::read_ws_miz_article(&format!("{env_file_name}.wsx")) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("Can't read {env_file_name}.wsx: {e}");
            return ExitCode::from(1);
        }
    };
    if let Err(e) = mizar_parser::write_ws_miz_article(
        &read_back,
        &format!("{env_file_name}.rwx"),
        &miz_file_name,
    ) {
        eprintln!("Can't write {env_file_name}.rwx: {e}");
        return ExitCode::from(1);
    }
    if let Err(e) = mizar_parser::first_identification::msm_analyzer(
        &miz_file_name,
        &mut p.err,
        &mut p.add.formats,
    ) {
        eprintln!("Can't process {miz_file_name}.wsx: {e}");
        return ExitCode::from(1);
    }
    write(format!("{env_file_name}.ufr"), &p.add.formats.store());
    write(format!("{miz_file_name}.err"), &p.err.text);
    ExitCode::SUCCESS
}

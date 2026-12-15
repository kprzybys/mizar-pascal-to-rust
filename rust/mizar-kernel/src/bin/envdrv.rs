// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust counterpart of tests/analyzer/envdrv.dpr: loads the
//! environment as the analyzer does before reading the article
//! (Load_EnvConstructors, LoadDefinitions, LoadPropertiesReg) and writes
//! the state it leaves with the iocorrel writer.
//!   envdrv article   (with article.ere, .atr, .ecl and .dfs, .epr)
//! Writes article.edm and article.err (empty: the loaders report no
//! errors; run-time errors abort).

use mizar_kernel::builtin::REQUIREMENT_COUNT;
use mizar_kernel::enums::ALL_CONSTRUCTORS_KINDS;
use mizar_kernel::iocorrel::OutVrfFile;
use mizar_kernel::xmldict::*;
use mizar_kernel::Kernel;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(arg) = std::env::args().nth(1) else {
        eprintln!("usage: envdrv article");
        return ExitCode::from(2);
    };
    // GetArticleName (the extension defaults to .miz); GetEnvironName
    // without a second argument: the environment is the article's
    let mut miz_file_name = arg.clone();
    if let Some(i) = arg.rfind('.') {
        if !arg[i..].contains('/') {
            miz_file_name = arg[..i].to_string();
        }
    }
    let env_file_name = miz_file_name.clone();
    // OpenErrors
    let err_name = format!("{miz_file_name}.err");
    if let Err(e) = std::fs::write(&err_name, b"") {
        eprintln!("Can't open {err_name}: {e}");
        return ExitCode::from(1);
    }

    let mut k = Kernel::new();
    k.load_env_constructors(&env_file_name);
    k.load_definitions(&env_file_name);
    k.load_properties_reg(&env_file_name);

    let mut out = OutVrfFile::open();
    out.o.el_start0(EL_ENVIRON);
    out.o.el_start0(EL_REQUIREMENTS);
    for r in 0..REQUIREMENT_COUNT {
        out.out_int(k.tabs.builtin[r]);
    }
    out.o.el_end(EL_REQUIREMENTS);
    out.o.el_start0(EL_CONSTRUCTORS);
    for c in ALL_CONSTRUCTORS_KINDS {
        for (i, constr) in k.tabs.constr[c.index()].iter().enumerate() {
            out.out_constructor(constr, i as i32);
        }
    }
    out.o.el_end(EL_CONSTRUCTORS);
    out.out_type(k.non_zero_typ.as_ref().expect("NonZeroTyp"));
    out.o.el_start0(EL_REGISTRATIONS);
    for c in &k.registered_cluster {
        out.out_rcluster(c);
    }
    for c in &k.functor_cluster.items {
        out.out_fcluster(c);
    }
    for c in &k.conditional_cluster.items {
        out.out_ccluster(c);
    }
    out.o.el_end(EL_REGISTRATIONS);
    out.o.el_start0(EL_DEFINIENTIA);
    for d in &k.definientia {
        out.out_definiens(d, 0);
    }
    out.o.el_end(EL_DEFINIENTIA);
    out.o.el_start0(EL_PROPERTY_REGISTRATION);
    for p in &k.properties_list {
        out.out_property_reg(p);
    }
    out.o.el_end(EL_PROPERTY_REGISTRATION);
    out.o.el_end(EL_ENVIRON);
    let edm = format!("{env_file_name}.edm");
    if let Err(e) = std::fs::write(&edm, out.o.into_bytes()) {
        eprintln!("Can't write {edm}: {e}");
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

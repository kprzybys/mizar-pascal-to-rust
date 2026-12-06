//! The Rust makeenv (kernel/makeenv.dpr), in the making: so far it reads
//! the environ section (ReadEnvironment) and does the first phases of
//! Accomodate: article.evl (StoreEvl), the vocabularies (.dct .dcx
//! .vcl), the constructors (.sgl .cho .aco .atr), the requirements (.ere),
//! the clusters (.ecl), the notations (.frm .eno .nol .ano .prf), the
//! identifications, reductions and properties (.eid .erd .epr; erased
//! without a registrations directive), the unused registrations
//! (809/831), the definientia (.dfs .dfe .dfx), the theorems (.eth) and
//! the schemes (.esh), each erased without its directive. With errors in
//! the environ it writes only article.err and exits
//! with 1, as makeenv does; with errors later it writes the files of these
//! phases, the errors so far, and exits with 1. A RunTimeError (as 825,
//! a signature name not among the imported ones) is recorded at its
//! position in article.err, and makeenv exits with 99 without the later
//! files.
//!   makeenv article
//! ACC_EVL_CHECK=1: also checks that LoadEvl of the .evl gives it back.

use mizar_kernel::accom::accconstr::{ConstrState, RunTimeError};
use mizar_kernel::accom::accdict::{process_vocabularies, DictFiles};
use mizar_kernel::accom::envhan::EnvironmentDescr;
use mizar_kernel::driver::{read, write, Article};
use mizar_parser::errhan::Errors;
use std::process::ExitCode;

fn main() -> ExitCode {
    let Some(art) = Article::from_args() else {
        eprintln!("usage: makeenv article");
        return ExitCode::from(2);
    };
    let long_lines = false;
    let insert_hidden_files = true;
    let mut err = Errors::default();
    let source = read(&format!("{}{}", art.miz_file_name, art.article_ext));
    let dct = read(&format!("{}mizar.dct", art.mizfiles));
    let env = EnvironmentDescr::read_environment(source, dct, long_lines, insert_hidden_files, &mut err);
    if err.error_nbr > 0 {
        write(&format!("{}.err", art.miz_file_name), &err.text);
        return ExitCode::from(1);
    }
    let evl = env.store_evl(art.article_id.as_bytes());
    if std::env::var("ACC_EVL_CHECK").as_deref() == Ok("1") {
        let back = EnvironmentDescr::load_evl(evl.clone());
        assert!(back.store_evl(art.article_id.as_bytes()) == evl, "LoadEvl/StoreEvl round trip");
        assert!(back.eq_evl(&env));
    }
    write(&format!("{}.evl", art.env_file_name), &evl);
    // ProcessVocabularies, PrintVocabulariesList
    let mizar_dct = read(&format!("{}mizar.dct", art.mizfiles));
    let mml_vct = read(&format!("{}mml.vct", art.mizfiles));
    let private_voc = |p: &[u8]| std::fs::read(String::from_utf8_lossy(p).as_ref()).ok();
    let files = DictFiles { mizar_dct: &mizar_dct, mml_vct: &mml_vct, private_voc: &private_voc };
    let (mut dict, out) =
        process_vocabularies(&env, &files, art.article_id.as_bytes(), art.mizfiles.as_bytes(), &mut err);
    write(&format!("{}.dct", art.env_file_name), &out.dct);
    write(&format!("{}.dcx", art.env_file_name), &out.dcx);
    write(&format!("{}.vcl", art.env_file_name), &out.vcl);
    // ProcessConstructors .. ProcessRequirements
    let ef = |ext: &str| format!("{}{}", art.env_file_name, ext);
    let aid = art.article_id.as_bytes();
    let rte = |e: RunTimeError, err: &mut Errors| {
        err.error(e.pos, e.code);
        write(&format!("{}.err", art.miz_file_name), &err.text);
        ExitCode::from(99)
    };
    let mut cs = ConstrState::new(&art.mizfiles);
    if let Err(e) = cs.process_constructors(&env, &mut err) {
        return rte(e, &mut err);
    }
    cs.choose_constructors();
    let (sgl, cho) = cs.out_constructors_list();
    write(&ef(".sgl"), &sgl);
    write(&ef(".cho"), &cho);
    write(&ef(".aco"), &cs.save_a_constructors(aid));
    write(&ef(".atr"), &cs.save_constructors(aid));
    match cs.process_requirements(&env, &mut err) {
        Ok(ere) => write(&ef(".ere"), &ere),
        Err(e) => return rte(e, &mut err),
    }
    // ProcessClusters
    let mut acc_registrations = match cs.process_clusters(&env, aid) {
        Ok(cl) => {
            write(&ef(".ecl"), &cl.ecl);
            cl.acc_registrations
        }
        Err(e) => return rte(e, &mut err),
    };
    // ProcessNotation, SaveFRM, OutNotations, PrintPRF
    match cs.process_notation(&env, &mut dict, aid, art.article_name.as_bytes(), &mut err) {
        Ok(n) => {
            write(&ef(".frm"), &n.frm);
            write(&ef(".eno"), &n.eno);
            write(&ef(".nol"), &n.nol);
            write(&ef(".ano"), &n.ano);
            write(&ef(".prf"), &n.prf);
        }
        Err(e) => return rte(e, &mut err),
    }
    // ProcessIdentify, ProcessReductions, ProcessProperties
    let out_or_erase = |ext: &str, r: Option<Vec<u8>>| match r {
        Some(b) => write(&ef(ext), &b),
        None => {
            let _ = std::fs::remove_file(ef(ext));
        }
    };
    match cs.process_identify(&env, &mut acc_registrations, aid) {
        Ok(r) => out_or_erase(".eid", r),
        Err(e) => return rte(e, &mut err),
    }
    match cs.process_reductions(&env, &mut acc_registrations, aid) {
        Ok(r) => out_or_erase(".erd", r),
        Err(e) => return rte(e, &mut err),
    }
    match cs.process_properties(&env, &mut acc_registrations, aid) {
        Ok(r) => out_or_erase(".epr", r),
        Err(e) => return rte(e, &mut err),
    }
    // 809/831: the registrations directives with nothing accessible
    cs.unused_registrations(&env, &acc_registrations, &mut err);
    // ProcessDefinitions, ProcessEqualities, ProcessExpansions
    match cs.process_definitions(&env, aid, &mut err) {
        Ok(r) => out_or_erase(".dfs", r),
        Err(e) => return rte(e, &mut err),
    }
    match cs.process_equalities(&env, aid, &mut err) {
        Ok(r) => out_or_erase(".dfe", r),
        Err(e) => return rte(e, &mut err),
    }
    match cs.process_expansions(&env, aid, &mut err) {
        Ok(r) => out_or_erase(".dfx", r),
        Err(e) => return rte(e, &mut err),
    }
    // ProcessTheorems, ProcessSchemes: LoadDct(EnvFileName) of the .dct
    // written above
    let dct = read(&ef(".dct"));
    match cs.process_theorems(&env, aid, &dct, &mut err) {
        Ok(r) => out_or_erase(".eth", r),
        Err(e) => return rte(e, &mut err),
    }
    match cs.process_schemes(&env, aid, &dct, &mut err) {
        Ok(r) => out_or_erase(".esh", r),
        Err(e) => return rte(e, &mut err),
    }
    write(&format!("{}.err", art.miz_file_name), &err.text);
    if err.error_nbr > 0 {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

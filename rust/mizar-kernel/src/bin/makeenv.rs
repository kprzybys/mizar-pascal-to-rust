//! The Rust makeenv (kernel/makeenv.dpr), in the making: so far it reads
//! the environ section (ReadEnvironment) and does the first phases of
//! Accomodate: article.evl (StoreEvl), then the vocabularies (.dct .dcx
//! .vcl). With errors in the environ it writes only article.err and exits
//! with 1, as makeenv does; with errors later it writes the files of these
//! phases, the errors so far, and exits with 1.
//!   makeenv article
//! ACC_EVL_CHECK=1: also checks that LoadEvl of the .evl gives it back.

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
    let (_dict, out) =
        process_vocabularies(&env, &files, art.article_id.as_bytes(), art.mizfiles.as_bytes(), &mut err);
    write(&format!("{}.dct", art.env_file_name), &out.dct);
    write(&format!("{}.dcx", art.env_file_name), &out.dcx);
    write(&format!("{}.vcl", art.env_file_name), &out.vcl);
    write(&format!("{}.err", art.miz_file_name), &err.text);
    if err.error_nbr > 0 {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

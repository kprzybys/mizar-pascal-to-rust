//! The Rust makeenv (kernel/makeenv.dpr), in the making: so far it reads
//! the environ section (ReadEnvironment) and writes article.evl (StoreEvl,
//! the first thing Accomodate does). With errors in the environ it writes
//! only article.err and exits with 1, as makeenv does.
//!   makeenv article
//! ACC_EVL_CHECK=1: also checks that LoadEvl of the .evl gives it back.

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
    write(&format!("{}.err", art.miz_file_name), &err.text);
    ExitCode::SUCCESS
}

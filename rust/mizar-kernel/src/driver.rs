// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The pipeline of the verifier up to the end of the analyzer
//! (kernel/verfinit.pas: the parser, MSM, TransferToAnalyzer or
//! TransferToExporter, Analyze), shared by the drivers anadrv and
//! chkdump, with the handling of run-time errors (monitor.pas).

use crate::analyzer::Analyzer;
use crate::iocorrel::OutVrfFile;
use crate::Kernel;
use mizar_parser::errhan::Errors;
use mizar_parser::mscanner::MScanner;
use mizar_parser::parser::Parser;
use mizar_parser::pragmas::PragmaTables;
use mizar_parser::trans2analyzer::{transfer2_analyzer, transfer2_exporter, TransferFiles};
use std::cell::{Cell, RefCell};
use std::process::ExitCode;
use std::sync::OnceLock;

pub fn read(name: &str) -> Vec<u8> {
    std::fs::read(name).unwrap_or_else(|e| {
        eprintln!("Can't open {name}: {e}");
        std::process::exit(1)
    })
}

pub fn write(name: &str, data: &[u8]) {
    std::fs::write(name, data).unwrap_or_else(|e| {
        eprintln!("Can't write {name}: {e}");
        std::process::exit(1)
    })
}

/// InOutFileBuffSize (the buffer of the report file)
const IN_OUT_FILE_BUFF_SIZE: usize = 0x4000;

/// The exit code and RTErrorCode of a panic "OverflowError N",
/// "MizAssert N" or "RunTimeError N" (the errhan procedures); the names
/// in any case, the number also in parentheses
pub(crate) fn run_error(msg: &str) -> Option<(i32, i32)> {
    let mut w = msg.split([' ', ':', '(', ')']);
    let code = match w.next()?.to_ascii_lowercase().as_str() {
        "overflowerror" => 97,
        "mizassert" => 98,
        "runtimeerror" => 99,
        _ => return None,
    };
    Some((code, w.next()?.parse().ok()?))
}

pub use crate::runtime::mizenv::Article;

impl Article {
    /// The first argument that is not an option (GetOptions: -q only);
    /// the extension defaults to .miz
    pub fn from_args() -> Option<Article> {
        let arg = std::env::args().skip(1).find(|a| !a.starts_with('-'))?;
        let (miz_file_name, article_ext) = match arg.rfind('.') {
            Some(i) if !arg[i..].contains('/') => (arg[..i].to_string(), arg[i..].to_string()),
            _ => (arg.clone(), ".miz".to_string()),
        };
        let article_name = miz_file_name
            .rsplit('/')
            .next()
            .unwrap_or(&miz_file_name)
            .to_string();
        let article_id = article_name.to_uppercase();
        let env_file_name = miz_file_name.clone();
        let mut mizfiles = std::env::var("MIZFILES").unwrap_or_default();
        if !mizfiles.ends_with('/') {
            mizfiles.push('/');
        }
        Some(Article {
            miz_file_name,
            article_ext,
            article_name,
            article_id,
            env_file_name,
            mizfiles,
        })
    }
}

/// ParseArticle, MSMArticle and TransferToAnalyzer (TransferToExporter
/// with `exporter`): the errors so far and the pragma tables (pragmas
/// unit; the checker stage reads the intervals), or the exit code of a
/// failure
pub fn front_end(
    art: &Article,
    axioms_allowed: bool,
    exporter: bool,
) -> Result<(Errors, PragmaTables), ExitCode> {
    let long_lines = false;
    let env = &art.env_file_name;
    let scan = MScanner::init_scanning(
        read(&format!("{}{}", art.miz_file_name, art.article_ext)),
        read(&format!("{env}.dct")),
        &read(&format!("{env}.prf")),
        long_lines,
    );
    let mut p = Parser::new(scan, Errors::default(), axioms_allowed);
    p.init_ws_mizar_article(
        art.article_id.as_bytes(),
        art.article_ext.as_bytes(),
        &read(&format!("{env}.frm")),
    );
    p.parse();
    write(&format!("{env}.frx"), &p.add.formats.store());
    p.add.formats.done();
    write(
        &format!("{env}.idx"),
        &p.scan
            .finish_scanning(art.article_id.as_bytes(), art.mizfiles.as_bytes()),
    );
    if let Err(e) = mizar_parser::write_ws_miz_article(
        &p.add.ws_text_proper,
        &format!("{env}.wsx"),
        &art.miz_file_name,
    ) {
        eprintln!("Can't write {env}.wsx: {e}");
        return Err(ExitCode::from(1));
    }
    if let Err(e) = mizar_parser::first_identification::msm_analyzer(
        &art.miz_file_name,
        &mut p.err,
        &mut p.add.formats,
    ) {
        eprintln!("Can't process {}.wsx: {e}", art.miz_file_name);
        return Err(ExitCode::from(1));
    }
    let mut pragmas = PragmaTables::default();
    let files = TransferFiles {
        env_file_name: env,
        miz_file_name: &art.miz_file_name,
        err: &mut p.err,
        formats: &mut p.add.formats,
        pragmas: &mut pragmas,
    };
    let result = if exporter {
        transfer2_exporter(files)
    } else {
        transfer2_analyzer(files)
    };
    if let Err(e) = result {
        eprintln!("Can't process {env}.msx: {e}");
        return Err(ExitCode::from(1));
    }
    Ok((std::mem::take(&mut p.err), pragmas))
}

/// The stage of the running border
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    None,
    Analyzer,
    Checker,
}

thread_local! {
    /// The stage whose border is running
    static STAGE: Cell<Stage> = const { Cell::new(Stage::None) };
    /// The panic the hook recorded: the message and the Pascal
    /// (exit code, error number), when the message names one
    static PANIC: RefCell<Option<(String, Option<(i32, i32)>)>> = const { RefCell::new(None) };
}
/// The names of the .xml and .err files, for the border that reports
static FILE_NAMES: OnceLock<(String, String)> = OnceLock::new();

fn take_panic() -> (String, Option<(i32, i32)>) {
    PANIC.with(|p| p.borrow_mut().take()).unwrap_or_default()
}

/// OverflowError, MizAssert and RunTimeError end with RunError(97, 98,
/// 99); the exit procedure (monitor.pas) reports RTErrorCode at CurPos.
/// During Analyze the report keeps what its buffer had flushed; after it
/// the report is complete (written by `analyze`). The hook only records
/// the panic while a border runs; the border reads the data it owns after
/// the unwinding.
fn install_panic_hook(art: &Article) {
    let _ = FILE_NAMES.set((
        format!("{}.xml", art.miz_file_name),
        format!("{}.err", art.miz_file_name),
    ));
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if STAGE.with(Cell::get) == Stage::None {
            return default_hook(info);
        }
        if let Some(known) = info.payload_as_str().and_then(run_error) {
            PANIC.with(|p| *p.borrow_mut() = Some((format!("{info}"), Some(known))));
        } else {
            // as before: the default hook prints it, and the border aborts
            default_hook(info)
        }
    }));
}

/// Reports the panic a border caught, as the hook did: the errors of the
/// panic (at `k`'s CurPos), `xml` when the analyzer's report is to be
/// written, then the exit `code`.
fn report(k: &mut Kernel, code: i32, nr: i32, xml: Option<&[u8]>) -> ! {
    let (xml_name, err_name) = FILE_NAMES.get().expect("file names");
    k.err_imm(nr);
    if let Some(xml) = xml {
        write(
            xml_name,
            &xml[..xml.len() / IN_OUT_FILE_BUFF_SIZE * IN_OUT_FILE_BUFF_SIZE],
        );
    }
    write(err_name, &k.err.text);
    std::process::exit(code)
}

/// AnalyzeArticle (InitPass: CurPos is 1,1), with `err` the errors of
/// the stages before; installs the panic hook. The report is not written
/// (the exporter continues with the analyzer).
pub fn analyze(art: &Article, err: Errors, verifying: bool, axioms_allowed: bool) -> Box<Analyzer> {
    let mut k = Kernel::new();
    k.correct_flex_limits = true;
    k.err = err;
    let rep = OutVrfFile::open_with_xsl(art.mizfiles.as_bytes());
    let mut a = Box::new(Analyzer::new(k, rep, verifying, axioms_allowed));
    let par = read(&format!("{}.par", art.miz_file_name));
    install_panic_hook(art);
    STAGE.with(|s| s.set(Stage::Analyzer));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        a.analyze(
            &art.env_file_name,
            art.article_id.as_bytes(),
            art.mizfiles.as_bytes(),
            par,
        );
    }));
    STAGE.with(|s| s.set(Stage::None));
    if r.is_err() {
        match take_panic().1 {
            Some((code, nr)) => {
                let xml = a.rep.o.bytes();
                report(&mut a.k, code, nr, Some(xml));
            }
            // the default hook printed it; as with panic=abort before
            None => std::process::abort(),
        }
    }
    a
}

/// Runs `f` with `k` the checker's kernel: a panic is reported by `k`
/// (after the unwinding) and ends the program
pub fn with_checker_kernel<R>(k: &mut Kernel, f: impl FnOnce(&mut Kernel) -> R) -> R {
    STAGE.with(|s| s.set(Stage::Checker));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(k)));
    STAGE.with(|s| s.set(Stage::None));
    match r {
        Ok(v) => v,
        Err(_) => match take_panic().1 {
            Some((code, nr)) => report(k, code, nr, None),
            None => std::process::abort(),
        },
    }
}

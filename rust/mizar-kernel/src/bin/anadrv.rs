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
use mizar_kernel::iocorrel::OutVrfFile;
use mizar_kernel::Kernel;
use mizar_parser::errhan::Errors;
use mizar_parser::formats::Formats;
use mizar_parser::mscanner::MScanner;
use mizar_parser::parser::Parser;
use mizar_parser::pragmas::PragmaTables;
use mizar_parser::trans2analyzer::{transfer2_analyzer, transfer2_exporter, TransferFiles};
use std::process::ExitCode;
use std::sync::atomic::{AtomicPtr, Ordering};

fn read(name: &str) -> Vec<u8> {
    std::fs::read(name).unwrap_or_else(|e| {
        eprintln!("Can't open {name}: {e}");
        std::process::exit(1)
    })
}

fn write(name: &str, data: &[u8]) {
    std::fs::write(name, data).unwrap_or_else(|e| {
        eprintln!("Can't write {name}: {e}");
        std::process::exit(1)
    })
}

/// The analyzer, for the panic hook
static ANALYZER: AtomicPtr<Analyzer> = AtomicPtr::new(std::ptr::null_mut());

/// InOutFileBuffSize (the buffer of the report file)
const IN_OUT_FILE_BUFF_SIZE: usize = 0x4000;

/// The exit code and RTErrorCode of a panic "OverflowError N",
/// "MizAssert N" or "RunTimeError N" (the errhan procedures)
fn run_error(msg: &str) -> Option<(i32, i32)> {
    let mut w = msg.split([' ', ':']);
    let code = match w.next()? {
        "OverflowError" => 97,
        "MizAssert" => 98,
        "RunTimeError" => 99,
        _ => return None,
    };
    Some((code, w.next()?.parse().ok()?))
}

fn main() -> ExitCode {
    let exporter = std::env::var("ANADRV_EXPORTER").as_deref() == Ok("1");
    // GetOptions (-q only); the exporter sets AxiomsAllowed only after
    // the parser (extunit.pas)
    let long_lines = false;
    let mut axioms_allowed = false;
    let Some(arg) = std::env::args().skip(1).find(|a| !a.starts_with('-')) else {
        eprintln!("usage: anadrv article");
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
    let article_name = miz_file_name.rsplit('/').next().unwrap_or(&miz_file_name).to_string();
    let article_id = article_name.to_uppercase();
    let env_file_name = miz_file_name.clone();
    let mut mizfiles = std::env::var("MIZFILES").unwrap_or_default();
    if !mizfiles.ends_with('/') {
        mizfiles.push('/');
    }

    // Parser
    let scan = MScanner::init_scanning(
        read(&format!("{miz_file_name}{article_ext}")),
        read(&format!("{env_file_name}.dct")),
        &read(&format!("{env_file_name}.prf")),
        long_lines,
    );
    let mut p = Parser::new(scan, Errors::default(), axioms_allowed);
    p.init_ws_mizar_article(
        article_id.as_bytes(),
        article_ext.as_bytes(),
        &read(&format!("{env_file_name}.frm")),
    );
    p.parse();
    write(&format!("{env_file_name}.frx"), &p.add.formats.store());
    p.add.formats.done();
    write(
        &format!("{env_file_name}.idx"),
        &p.scan.finish_scanning(article_id.as_bytes(), mizfiles.as_bytes()),
    );
    if let Err(e) =
        mizar_parser::write_ws_miz_article(&p.add.ws_text_proper, &format!("{env_file_name}.wsx"), &miz_file_name)
    {
        eprintln!("Can't write {env_file_name}.wsx: {e}");
        return ExitCode::from(1);
    }
    // MSM
    if let Err(e) = mizar_parser::first_identification::msm_analyzer(&miz_file_name, &mut p.err, &mut p.add.formats) {
        eprintln!("Can't process {miz_file_name}.wsx: {e}");
        return ExitCode::from(1);
    }
    let mut pragmas = PragmaTables::default();
    let files = TransferFiles {
        env_file_name: &env_file_name,
        miz_file_name: &miz_file_name,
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
        eprintln!("Can't process {env_file_name}.msx: {e}");
        return ExitCode::from(1);
    }

    // Analyzer (InitPass: CurPos is 1,1)
    let mut k = Kernel::new();
    k.err = std::mem::take(&mut p.err);
    let rep = OutVrfFile::open_with_xsl(mizfiles.as_bytes());
    let mut a = Analyzer::new(k, rep, !exporter, axioms_allowed || exporter);
    let par = read(&format!("{miz_file_name}.par"));
    // OverflowError, MizAssert and RunTimeError end with RunError(97, 98,
    // 99); the exit procedure (monitor.pas) reports RTErrorCode at CurPos,
    // and the report keeps what its buffer had flushed. The release
    // profile aborts on panics, so this is done in the panic hook.
    ANALYZER.store(&mut a, Ordering::SeqCst);
    let default_hook = std::panic::take_hook();
    let err_name = format!("{miz_file_name}.err");
    let xml_name = format!("{miz_file_name}.xml");
    std::panic::set_hook(Box::new(move |info| {
        let p = ANALYZER.swap(std::ptr::null_mut(), Ordering::SeqCst);
        if let (Some((code, nr)), false) = (info.payload_as_str().and_then(run_error), p.is_null()) {
            // SAFETY: the analyzer lives in main's frame until the process
            // ends here; the panicking code does not run again.
            let a = unsafe { &mut *p };
            a.k.err_imm(nr);
            let xml = a.rep.o.bytes();
            write(&xml_name, &xml[..xml.len() / IN_OUT_FILE_BUFF_SIZE * IN_OUT_FILE_BUFF_SIZE]);
            write(&err_name, &a.k.err.text);
            std::process::exit(code);
        }
        default_hook(info)
    }));
    a.analyze(&env_file_name, article_id.as_bytes(), mizfiles.as_bytes(), par);
    ANALYZER.store(std::ptr::null_mut(), Ordering::SeqCst);
    if exporter && a.k.err.error_nbr == 0 {
        // ParseArticle: gFormatsBase is the number of formats of .frm;
        // TransferToExporter: gFormatsColl is loaded from .frx
        let formats_base = Formats::load(&read(&format!("{env_file_name}.frm"))).count();
        let formats = Formats::load(&read(&format!("{env_file_name}.frx")));
        a.export_signature(&env_file_name, &miz_file_name, &article_name, &formats, formats_base);
    }
    let Analyzer { k, rep, .. } = a;
    write(&format!("{miz_file_name}.xml"), &rep.o.into_bytes());
    write(&format!("{miz_file_name}.err"), &k.err.text);
    if k.err.error_nbr != 0 {
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

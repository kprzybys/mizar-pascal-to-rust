//! The programs of the accommodator: makeenv (kernel/makeenv.dpr), accom
//! (kernel/accom.dpr) and naccom (kernel/naccom.dpr), with the parts of
//! base/ they use: the start of librenv (InitLibrEnv, CheckCompatibility),
//! mizenv (GetArticleName, GetEnvironName, FileExam), mconsole (the
//! options), monitor (the exit code of a halt), librenv (LibraryPath's
//! LocFilesCollection, StoreFIL, LoadFIL) and acc_han.Accomodate.
//!
//! Errors go to article.err as they come (OpenErrors .. CloseErrors), the
//! log to article.log (OpenLogFile .. CloseLogFile), the console to
//! stdout. A halt (`halt`) writes both files and exits: with 1 after
//! DrawMessage, DrawErrorsMsg or StopOnError, with 99 after a
//! RunTimeError (the error at CurPos and 'Library Corrupted' for 800 and
//! 804, 'Connection Fault' for 857, 'Internal Error' otherwise).

use super::accconstr::{ConstrState, RunTimeError};
use super::accdict::{process_vocabularies, DictFiles};
use super::envhan::{DirectiveKind, EnvironmentDescr};
use super::mconsole::*;
use crate::driver::Article;
use mizar_parser::errhan::Errors;
use mizar_parser::Position;
use std::sync::Mutex;

/// The options of the accommodator (mconsole: InitAccOptions,
/// GetAccOptions; makeenv keeps InitAccOptions)
#[derive(Clone, Copy, Debug)]
pub struct AccOptions {
    pub insert_hidden_files: bool,
    pub vocabularies: bool,
    pub formats: bool,
    pub notations: bool,
    pub signature: bool,
    pub constructors: bool,
    pub clusters: bool,
    pub identify: bool,
    pub reduction: bool,
    pub properties: bool,
    pub definitions: bool,
    pub equalities: bool,
    pub expansions: bool,
    pub theorems: bool,
    pub schemes: bool,
    pub theorem_lists: bool,
    pub scheme_lists: bool,
}

impl AccOptions {
    /// InitAccOptions
    pub fn init() -> Self {
        AccOptions {
            insert_hidden_files: true,
            vocabularies: true,
            formats: true,
            notations: true,
            signature: true,
            constructors: true,
            clusters: true,
            identify: true,
            reduction: true,
            properties: true,
            definitions: true,
            equalities: true,
            expansions: true,
            theorems: true,
            schemes: true,
            theorem_lists: false,
            scheme_lists: false,
        }
    }

    /// ResetAccOptions
    fn reset() -> Self {
        AccOptions {
            insert_hidden_files: true,
            vocabularies: false,
            formats: false,
            notations: false,
            signature: false,
            constructors: false,
            clusters: false,
            identify: false,
            reduction: false,
            properties: false,
            definitions: false,
            equalities: false,
            expansions: false,
            theorems: false,
            schemes: false,
            theorem_lists: false,
            scheme_lists: false,
        }
    }
}

/// The global switches set by the options of both programs
#[derive(Default, Clone, Copy, Debug)]
pub struct Switches {
    pub long_lines: bool,
    pub quiet: bool,
    pub stop_on_error: bool,
    /// makeenv -n
    pub new_accom: bool,
    /// makeenv -a
    pub accomodation: bool,
}

/// The characters of the arguments starting with '-' (ParamStr(j)[1]='-',
/// from the second character on)
fn option_chars() -> Vec<char> {
    std::env::args()
        .skip(1)
        .filter(|a| a.starts_with('-'))
        .flat_map(|a| a.chars().skip(1).collect::<Vec<_>>())
        .collect()
}

/// GetAccOptions (after InitAccOptions)
pub fn get_acc_options(sw: &mut Switches) -> AccOptions {
    let mut o = AccOptions::init();
    for c in option_chars() {
        match c {
            'v' => {
                o = AccOptions::reset();
                o.vocabularies = true;
            }
            'f' | 'p' => {
                o = AccOptions::reset();
                o.vocabularies = true;
                o.formats = true;
            }
            'P' => {
                o = AccOptions::reset();
                o.vocabularies = true;
                o.formats = true;
                o.theorem_lists = true;
                o.scheme_lists = true;
            }
            'e' => {
                o = AccOptions::reset();
                o.vocabularies = true;
                o.formats = true;
                o.constructors = true;
                o.signature = true;
                o.clusters = true;
                o.notations = true;
            }
            'h' => o.insert_hidden_files = false,
            'l' => sw.long_lines = true,
            'q' => sw.quiet = true,
            's' => sw.stop_on_error = true,
            _ => {}
        }
    }
    o
}

/// GetMEOptions
pub fn get_me_options(sw: &mut Switches) {
    for c in option_chars() {
        match c {
            'n' => sw.new_accom = true,
            'a' => sw.accomodation = true,
            'l' => sw.long_lines = true,
            'q' => sw.quiet = true,
            's' => sw.stop_on_error = true,
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------
// The halt

/// The name of the opened .err (OpenErrors) and of the .err text at a
/// halt by StopOnError
static ERR_FILE: Mutex<Option<String>> = Mutex::new(None);

/// OpenErrors: rewrite(article.err)
fn open_errors(path: &str) {
    let _ = std::fs::write(path, b"");
    *ERR_FILE.lock().unwrap() = Some(path.to_string());
}

/// Halt(code) with the exit procedures: the errors so far into the .err
/// (CloseErrors), CloseLogFile
pub fn halt(err: Option<&Errors>, code: i32) -> ! {
    if let (Some(e), Some(p)) = (err, ERR_FILE.lock().unwrap().as_ref()) {
        let _ = std::fs::write(p, &e.text);
    }
    close_log();
    std::process::exit(code)
}

/// Error with StopOnError
fn stop_on_error(err: &Errors) {
    draw_message("Stopped on first error", "");
    halt(Some(err), 1);
}

/// The halt of a RunTimeError (monitor._Halt_ for 97..99): ErrImm at
/// CurPos, the message, exit 99
fn run_time_error(e: RunTimeError, err: &mut Errors) -> ! {
    // With StopOnError the ErrImm of the exit procedure halts again: the
    // message is 'Stopped on first error', the exit code 1, and the
    // error line, written to the text buffer inside the exit chain, never
    // reaches the .err (left empty by OpenErrors: with -s no earlier error
    // can be there)
    if err.stop_on_error.is_some() {
        draw_message("Stopped on first error", "");
        halt(None, 1);
    }
    err.error(e.pos, e.code);
    match e.code {
        800 | 804 => draw_message("Library Corrupted", ""),
        857 => draw_message("Connection Fault", ""),
        _ => draw_message("Internal Error", ""),
    }
    halt(Some(err), 99)
}

/// DrawIOResult(name, 2) (file not found) and Halt(1)
fn file_not_found(name: &str, err: Option<&Errors>) -> ! {
    draw_message("File not found", &format!("Can't open ' {name} '"));
    halt(err, 1)
}

/// FileExam: halt when the file cannot be opened
fn file_exam(name: &str, err: Option<&Errors>) {
    if name.is_empty() {
        draw_message("Can't open ' .miz '", "");
        halt(err, 1);
    }
    if std::fs::File::open(name).is_err() {
        file_not_found(name, err);
    }
}

/// read after FileExam
fn read_exam(name: &str, err: Option<&Errors>) -> Vec<u8> {
    std::fs::read(name).unwrap_or_else(|_| file_not_found(name, err))
}

// ---------------------------------------------------------------------
// The start

/// InitLibrEnv: MizFiles from $MIZFILES, else the directory of the
/// program, with a final '/'
fn mizfiles() -> String {
    let mut m = std::env::var("MIZFILES").unwrap_or_default();
    if m.is_empty() {
        m = std::env::args()
            .next()
            .and_then(|p| std::path::Path::new(&p).parent().map(|d| d.to_string_lossy().into_owned()))
            .unwrap_or_default();
    }
    if !m.is_empty() && !m.ends_with('/') {
        m.push('/');
    }
    if m.is_empty() {
        m.push('/');
    }
    m
}

/// Val(s, n, code) of FPC for an integer: n, or 0 when s is not a number
fn val(s: &str) -> i32 {
    let t = s.trim_start();
    t.parse().unwrap_or(0)
}

/// CheckCompatibility (the initialization of librenv, before anything is
/// drawn)
fn check_compatibility(mizfiles: &str) {
    let ini = format!("{mizfiles}mml.ini");
    file_exam(&ini, None);
    let text = std::fs::read(&ini).unwrap_or_default();
    let (mut rel, mut ver, mut var) = (-1, -1, -1);
    for line in String::from_utf8_lossy(&text).lines() {
        let mut l = line.to_string();
        for (key, v) in [
            ("MizarReleaseNbr=", &mut rel),
            ("MizarVersionNbr=", &mut ver),
            ("MizarVariantNbr=", &mut var),
        ] {
            if let Some(p) = l.find(key) {
                l = l[p + key.len()..].to_string();
                *v = val(&l);
            }
        }
    }
    if !(rel == 8 && ver == 2) {
        draw_message(
            &format!("Mizar System ver. 8.2.1 is incompatible with the MML version imported ({rel}.{ver}.{var})"),
            &format!("Please check {mizfiles}mml.ini"),
        );
        halt(None, 1);
    }
}

/// IsMMLIdentifier
fn is_mml_identifier(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// GetArticleName, GetEnvironName: the first argument not starting with
/// '-' is the article (the extension defaults to .miz), the second one,
/// if any, the environment file name
fn get_article_name(mizfiles: String) -> Article {
    let names: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with('-')).collect();
    let Some(arg) = names.first() else {
        return Article {
            miz_file_name: String::new(),
            article_ext: String::new(),
            article_name: String::new(),
            article_id: String::new(),
            env_file_name: String::new(),
            mizfiles,
        };
    };
    // ExtractFileExt: from the last '.' after the last '/'
    let (miz_file_name, article_ext) = match arg.rfind('.') {
        Some(i) if !arg[i..].contains('/') => (arg[..i].to_string(), arg[i..].to_string()),
        _ => (arg.clone(), ".miz".to_string()),
    };
    let article_name = miz_file_name.rsplit('/').next().unwrap_or(&miz_file_name).to_string();
    if !is_mml_identifier(&article_name) {
        draw_message("Only letters, numbers and _ allowed in Mizar file names", "");
        halt(None, 1);
    }
    let env_file_name = names.get(1).cloned().unwrap_or_else(|| miz_file_name.clone());
    Article {
        article_id: article_name.to_uppercase(),
        article_name,
        miz_file_name,
        article_ext,
        env_file_name,
        mizfiles,
    }
}

// ---------------------------------------------------------------------
// The .fil

/// GetFileTime (FileAge: -1 when there is no such file)
fn file_time(name: &str) -> i64 {
    match std::fs::metadata(name) {
        Ok(m) if m.is_file() => {
            use std::os::unix::fs::MetadataExt;
            m.mtime()
        }
        _ => -1,
    }
}

/// LocFilesCollection: sorted (bytewise) without duplicates
fn loc_files(mizfiles: &str, cs: &ConstrState, dict_files: &[Vec<u8>]) -> Vec<String> {
    let mut v: Vec<String> = vec![format!("{mizfiles}mml.vct")];
    v.extend(cs.loc_files.iter().cloned());
    v.extend(dict_files.iter().map(|p| String::from_utf8_lossy(p).into_owned()));
    v.sort();
    v.dedup();
    v
}

/// StoreFIL
fn store_fil(path: &str, files: &[String]) {
    let mut s = String::new();
    for f in files {
        s.push_str(&format!("{f}\n{}\n", file_time(f)));
    }
    let _ = std::fs::remove_file(path);
    crate::driver::write(path, s.as_bytes());
}

/// CheckEvl of makeenv: whether the environment must be accommodated
/// again
fn check_evl(art: &Article, old: &EnvironmentDescr, env: &EnvironmentDescr) -> bool {
    if !old.eq_evl(env) {
        return true;
    }
    let fil = format!("{}.fil", art.miz_file_name);
    let Ok(text) = std::fs::read(&fil) else {
        return true;
    };
    // LoadFIL: pairs of lines name, time (sorted, without duplicates)
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text.lines().collect();
    let mut entries: Vec<(String, i64)> = Vec::new();
    for p in lines.chunks(2) {
        let name = p[0].to_string();
        let time = p.get(1).map_or(0, |t| t.trim().parse().unwrap_or(0));
        if let Err(i) = entries.binary_search_by(|e| e.0.as_str().cmp(&name)) {
            entries.insert(i, (name, time));
        }
    }
    let fil_time = file_time(&fil);
    let evl_time = file_time(&format!("{}.evl", art.env_file_name));
    if evl_time > fil_time {
        return true;
    }
    if entries.is_empty() {
        return true;
    }
    let mml_vct = format!("{}mml.vct", art.mizfiles);
    for (name, time) in &entries {
        if name.ends_with(".vct") && *name != mml_vct {
            return true;
        }
        let t = file_time(name);
        if *time != t || t > fil_time {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------
// Accomodate

/// The phases of Accomodate after ReadEnvironment, the .fil included;
/// a RunTimeError halts
fn accomodate(art: &Article, env: &EnvironmentDescr, o: &AccOptions, localization: bool, err: &mut Errors) -> Vec<String> {
    let ef = |ext: &str| format!("{}{}", art.env_file_name, ext);
    let write = |ext: &str, b: &[u8]| crate::driver::write(&ef(ext), b);
    let out_or_erase = |ext: &str, r: Option<Vec<u8>>| match r {
        Some(b) => write(ext, &b),
        None => {
            let _ = std::fs::remove_file(ef(ext));
        }
    };
    let aid = art.article_id.as_bytes();
    let line1 = Position { line: 1, col: 1 };
    write(".evl", &env.store_evl(aid));
    let mut cs = ConstrState::new(&art.mizfiles);
    cs.localization = localization;
    macro_rules! rte {
        ($e:expr) => {
            match $e {
                Ok(x) => x,
                Err(e) => run_time_error(e, err),
            }
        };
    }
    // ProcessVocabularies, PrintVocabulariesList (always: every option
    // keeps VocabulariesProcessing)
    init_display_line("-Vocabularies ");
    let mizar_dct = read_exam(&format!("{}mizar.dct", art.mizfiles), Some(err));
    let mml_vct = read_exam(&format!("{}mml.vct", art.mizfiles), Some(err));
    let private_voc = |p: &[u8]| std::fs::read(String::from_utf8_lossy(p).as_ref()).ok();
    let files = DictFiles { mizar_dct: &mizar_dct, mml_vct: &mml_vct, private_voc: &private_voc };
    let (mut dict, dout) = process_vocabularies(env, &files, aid, art.mizfiles.as_bytes(), err);
    let voc_line = env.dir(DirectiveKind::Vocabularies).last().map_or(1, |d| d.pos.line);
    display_line(voc_line, err.error_nbr);
    write(".dct", &dout.dct);
    write(".dcx", &dout.dcx);
    write(".vcl", &dout.vcl);
    if o.constructors {
        cs.cur_pos = line1;
        init_display_line("-Constructors ");
        rte!(cs.process_constructors(env, err));
        cs.choose_constructors(env);
        let (sgl, cho) = cs.out_constructors_list(env);
        write(".sgl", &sgl);
        write(".cho", &cho);
        write(".aco", &cs.save_a_constructors(aid));
        write(".atr", &cs.save_constructors(aid));
        display_line(cs.cur_pos.line, err.error_nbr);
        cs.cur_pos = line1;
        init_display_line("-Requirements ");
        let ere = rte!(cs.process_requirements(env, err));
        write(".ere", &ere);
        display_line(cs.cur_pos.line, err.error_nbr);
    }
    let regs = env.dir(DirectiveKind::Registrations).len();
    let mut acc_registrations = vec![false; regs];
    if o.clusters {
        cs.cur_pos = line1;
        init_display_line("-Registrations");
        let cl = rte!(cs.process_clusters(env, aid));
        write(".ecl", &cl.ecl);
        acc_registrations = cl.acc_registrations;
        display_line(cs.cur_pos.line, err.error_nbr);
    }
    if o.notations {
        cs.cur_pos = line1;
        init_display_line("-Notations    ");
        let n = rte!(cs.process_notation(env, &mut dict, aid, art.article_name.as_bytes(), err));
        write(".frm", &n.frm);
        write(".eno", &n.eno);
        write(".nol", &n.nol);
        write(".ano", &n.ano);
        if o.vocabularies {
            write(".prf", &n.prf);
        }
        display_line(cs.cur_pos.line, err.error_nbr);
    } else if o.formats {
        cs.cur_pos = line1;
        init_display_line("-Formats      ");
        let (frm, prf) = rte!(cs.process_formats_from(env, &mut dict, err));
        write(".frm", &frm);
        if o.vocabularies {
            write(".prf", &prf);
        }
        display_line(cs.cur_pos.line, err.error_nbr);
    } else if o.vocabularies {
        write(".prf", b"0 0 0 \n");
    }
    // ProcessIdentify, ProcessReductions, ProcessProperties: drawn only
    // with a registrations directive
    type RegFn = fn(&mut ConstrState, &EnvironmentDescr, &mut [bool], &[u8]) -> Result<Option<Vec<u8>>, RunTimeError>;
    let reg_phases: [(bool, &str, &str, RegFn); 3] = [
        (o.identify, "-Identify     ", ".eid", ConstrState::process_identify),
        (o.reduction, "-Reductions   ", ".erd", ConstrState::process_reductions),
        (o.properties, "-Properties   ", ".epr", ConstrState::process_properties),
    ];
    for (on, comment, ext, f) in reg_phases {
        if on {
            if regs > 0 {
                cs.cur_pos = line1;
                init_display_line(comment);
            }
            let r = rte!(f(&mut cs, env, &mut acc_registrations, aid));
            out_or_erase(ext, r);
            if regs > 0 {
                display_line(cs.cur_pos.line, err.error_nbr);
            }
        }
    }
    if o.clusters && o.identify && o.reduction && o.properties {
        cs.unused_registrations(env, &acc_registrations, err);
    }
    // ProcessDefinitions .. ProcessSchemes: drawn only with their
    // directive
    type DefFn = fn(&mut ConstrState, &EnvironmentDescr, &[u8], &mut Errors) -> Result<Option<Vec<u8>>, RunTimeError>;
    let def_phases: [(bool, DirectiveKind, &str, &str, DefFn); 3] = [
        (o.definitions, DirectiveKind::Definitions, "-Definitions  ", ".dfs", ConstrState::process_definitions),
        (o.equalities, DirectiveKind::Equalities, "-Equalities   ", ".dfe", ConstrState::process_equalities),
        (o.expansions, DirectiveKind::Expansions, "-Expansions   ", ".dfx", ConstrState::process_expansions),
    ];
    for (on, kind, comment, ext, f) in def_phases {
        if on {
            let n = env.dir(kind).len();
            if n > 0 {
                cs.cur_pos = line1;
                init_display_line(comment);
            }
            let r = rte!(f(&mut cs, env, aid, err));
            out_or_erase(ext, r);
            if n > 0 {
                display_line(cs.cur_pos.line, err.error_nbr);
            }
        }
    }
    // ProcessTheorems, ProcessSchemes: LoadDct(EnvFileName) of the .dct
    // written above
    type ThFn = fn(&mut ConstrState, &EnvironmentDescr, &[u8], &[u8], &mut Errors) -> Result<Option<Vec<u8>>, RunTimeError>;
    let th_phases: [(bool, DirectiveKind, &str, &str, ThFn); 2] = [
        (o.theorems, DirectiveKind::Theorems, "-Theorems     ", ".eth", ConstrState::process_theorems),
        (o.schemes, DirectiveKind::Schemes, "-Schemes      ", ".esh", ConstrState::process_schemes),
    ];
    for (on, kind, comment, ext, f) in th_phases {
        if on {
            let n = env.dir(kind).len();
            if n > 0 {
                cs.cur_pos = line1;
                init_display_line(comment);
            }
            let dct = crate::driver::read(&ef(".dct"));
            let r = rte!(f(&mut cs, env, aid, &dct, err));
            out_or_erase(ext, r);
            if n > 0 {
                display_line(cs.cur_pos.line, err.error_nbr);
            }
        }
    }
    out("\n");
    loc_files(&art.mizfiles, &cs, &dict.loc_files)
}

/// The start common to the programs: InitLibrEnv, CheckCompatibility,
/// DrawMizarScreen, GetArticleName, GetEnvironName, FileExam of the
/// article
fn start(title: &str) -> Article {
    let mizfiles = mizfiles();
    check_compatibility(&mizfiles);
    draw_mizar_screen(title);
    let art = get_article_name(mizfiles);
    file_exam(&format!("{}{}", art.miz_file_name, art.article_ext), None);
    art
}

fn read_env(art: &Article, sw: &Switches, insert_hidden_files: bool, err: &mut Errors) -> EnvironmentDescr {
    let dct = read_exam(&format!("{}mizar.dct", art.mizfiles), Some(err));
    let source = read_exam(&format!("{}{}", art.miz_file_name, art.article_ext), Some(err));
    EnvironmentDescr::read_environment(source, dct, sw.long_lines, insert_hidden_files, err)
}

/// makeenv
pub fn makeenv() -> ! {
    let art = start("Make Environment");
    open_errors(&format!("{}.err", art.miz_file_name));
    let mut err = Errors::default();
    let o = AccOptions::init();
    let mut sw = Switches::default();
    get_me_options(&mut sw);
    set_quiet(sw.quiet);
    if sw.stop_on_error {
        err.stop_on_error = Some(stop_on_error);
    }
    file_exam(&format!("{}mml.vct", art.mizfiles), Some(&err));
    let env = read_env(&art, &sw, o.insert_hidden_files, &mut err);
    if err.error_nbr > 0 {
        draw_errors_msg(err.error_nbr);
        halt(Some(&err), 1);
    }
    let mut accomodation = sw.accomodation;
    if !accomodation {
        match std::fs::read(format!("{}.evl", art.env_file_name)) {
            Ok(evl) => {
                let old = EnvironmentDescr::load_evl(evl);
                accomodation = check_evl(&art, &old, &env);
            }
            Err(_) => accomodation = true,
        }
    }
    if accomodation {
        open_log(&format!("{}.log", art.miz_file_name));
        let files = accomodate(&art, &env, &o, sw.new_accom, &mut err);
        if err.error_nbr > 0 {
            draw_errors_msg(err.error_nbr);
            halt(Some(&err), 1);
        }
        store_fil(&format!("{}.fil", art.miz_file_name), &files);
    }
    out("\n");
    halt(Some(&err), 0)
}

/// accom (`localization` false) and naccom (true)
pub fn accom(naccom: bool) -> ! {
    let art = start(if naccom { "New Accomodator" } else { "Accommodator" });
    out(&format!("Processing: {}{}\n", art.miz_file_name, art.article_ext));
    open_errors(&format!("{}.err", art.miz_file_name));
    let mut err = Errors::default();
    open_log(&format!("{}.log", art.miz_file_name));
    let mut sw = Switches::default();
    let o = get_acc_options(&mut sw);
    set_quiet(sw.quiet);
    if sw.stop_on_error {
        err.stop_on_error = Some(stop_on_error);
    }
    file_exam(&format!("{}mml.vct", art.mizfiles), Some(&err));
    out("\n-Parsing");
    let env = read_env(&art, &sw, o.insert_hidden_files, &mut err);
    if err.error_nbr == 0 {
        let files = accomodate(&art, &env, &o, naccom, &mut err);
        store_fil(&format!("{}.fil", art.miz_file_name), &files);
    }
    draw_errors_msg(err.error_nbr);
    out("\n");
    // _Halt_(0): Halt(1) when there were errors
    let code = if err.error_nbr > 0 { 1 } else { 0 };
    halt(Some(&err), code)
}

//! The Rust irrvoc (usrtools/irrvoc.dpr): reports the vocabularies of the
//! environment that the article text does not use (error 709) and writes
//! name.irv, the symbols used per vocabulary.
//!   irrvoc [-q -l -s ...] article [environ]
//! ReadVCL builds the cumulative symbol ranges of the vocabularies of
//! name.vcl, ProcessText scans the article (with name.dct and name.prf) and
//! counts each identifier under the vocabulary whose range holds its
//! number. ChkEVL then checks the vocabularies of name.evl against those
//! counts; when some are unused they are dropped from the .$ev.

use mizar_kernel::accom::dicthan::SymbolCounters;
use mizar_kernel::accom::envhan::{DirectiveKind, EnvironmentDescr};
use mizar_kernel::inout::MizXInStream;
use mizar_kernel::iocorrel::Vocabulary;
use mizar_kernel::xmldict::{AT_KIND, AT_NAME, AT_NR, EL_SYMBOL_COUNT, EL_VOCABULARY};
use mizar_kernel::runtime::console::{
    display_line, draw_errors_msg, draw_mizar_screen, finish_drawing, init_display_line, set_quiet,
};
use mizar_kernel::runtime::librenv::init_libr_env;
use mizar_kernel::runtime::monitor::{self, halt};
use mizar_kernel::runtime::options::Options;
use mizar_parser::errhan::Errors;
use mizar_parser::mscanner::{MScanner, EOT};
use mizar_parser::Position;
use mizar_tools::fpc::{self, TextIn};
use mizar_tools::names::{cat, file_exam, get_environ_name, get_miz_file_name};
use std::collections::BTreeMap;

/// TIrrVocabulary: a vocabulary of the .vcl with its cumulative symbol
/// base and the lexems of the article that fall in its range
struct IrrVocabulary {
    name: Vec<u8>,
    base: SymbolCounters,
    /// TLexemCollection sorted by (Kind, Nr): the count of each lexem
    lexems: BTreeMap<(u8, i32), i32>,
}

impl IrrVocabulary {
    /// AddLexem: Search, then inc the count or insert it with 1
    fn add_lexem(&mut self, kind: u8, nr: i32) {
        *self.lexems.entry((kind, nr)).or_insert(0) += 1;
    }
}

/// ReadVCL up to VecCollection: lVocs from MizFileName.vcl (FileExam, then
/// the XML reader) and the cumulative bases, starting with the empty
/// vocabulary ('' with a zero base)
fn read_vcl(miz_file_name: &[u8]) -> Vec<IrrVocabulary> {
    let vcl = cat(miz_file_name, b".vcl");
    file_exam(&vcl);
    let data = match std::fs::read(fpc::path(&vcl)) {
        Ok(d) => d,
        Err(e) => fpc::io_crash(fpc::errno_code(&e), 1),
    };
    // ReadVCL's loop (not In_Vocs' assert of the root element: an empty
    // .vcl is just no vocabulary)
    let mut s = MizXInStream::open(data);
    s.next_element_state();
    s.next_element_state();
    let mut vocs: Vec<Vocabulary> = Vec::new();
    while !s.at_end() && s.el_is(EL_VOCABULARY) {
        s.next_element_state();
        let name = s.get_attr(AT_NAME);
        s.accept_end_state();
        s.next_element_state();
        let mut symbol_cnt = [0u16; 26];
        while !s.at_end() && s.el_is(EL_SYMBOL_COUNT) {
            let (mut kind, mut nr) = (0u8, 0i32);
            s.get_lexem_attrs(AT_KIND, AT_NR, &mut kind, &mut nr);
            assert!(kind.is_ascii_uppercase(), "SymbolCounters index {kind} out of range");
            let c = &mut symbol_cnt[(kind - b'A') as usize];
            *c = c.wrapping_add(nr as u16);
            s.accept_end_state();
            s.next_element_state();
        }
        vocs.push(Vocabulary { name, symbol_cnt });
        s.next_element_state();
    }
    s.next_element_state();
    let mut collection = vec![IrrVocabulary {
        name: Vec::new(),
        base: [0; 26],
        lexems: BTreeMap::new(),
    }];
    let mut tok_base: SymbolCounters = [0; 26];
    for v in vocs {
        for c in 0..26 {
            tok_base[c] = tok_base[c].wrapping_add(v.symbol_cnt[c]);
        }
        collection.push(IrrVocabulary {
            name: v.name,
            base: tok_base,
            lexems: BTreeMap::new(),
        });
    }
    collection
}

/// LoadPrf with FPC's text file: the three sizes, then the values, each
/// read as an integer (a missing .prf: EInOutError File not found at
/// CurPos 1 0; garbage: Invalid input)
fn read_prf(name: &[u8]) -> (Vec<i32>, Vec<i32>, Vec<i32>) {
    let prf_name = cat(name, b".prf");
    let mut prf = match TextIn::reset(&prf_name) {
        Ok(f) => f,
        Err(code) => {
            monitor::set_cur_pos(Position { line: 1, col: 0 });
            fpc::io_crash(code, 3)
        }
    };
    let m = prf.read_int();
    fpc::iocheck(3);
    let s = prf.read_int();
    fpc::iocheck(3);
    let p = prf.read_int();
    fpc::iocheck(3);
    let mut read = |n: i32| {
        let mut v = vec![0];
        for _ in 0..n {
            v.push(prf.read_int());
            fpc::iocheck(3);
        }
        v
    };
    (read(m), read(s), read(p))
}

/// ProcessText: scans MizFileName+ArticleExt with EnvFileName.dct and
/// counts the identifiers per vocabulary
fn process_text(
    miz_file_name: &[u8],
    article_ext: &[u8],
    env_file_name: &[u8],
    opt: &Options,
    collection: &mut [IrrVocabulary],
    err: &mut Errors,
) {
    let miz = cat(miz_file_name, article_ext);
    let dct_name = cat(env_file_name, b".dct");
    fn read_or_run_error(p: &[u8], err: &mut Errors) -> Vec<u8> {
        match std::fs::read(fpc::path(p)) {
            Ok(v) => v,
            // InitSourceFile's reset failure: RunError(2) at CurPos
            Err(_) => monitor::run_error(2, 0, monitor::cur_pos(), Some(err)),
        }
    }
    let source = read_or_run_error(&miz, err);
    let dct = read_or_run_error(&dct_name, err);
    // InitScanning(MizFileName+ArticleExt, EnvFileName): StartScaner
    let mut scan = MScanner::init_scanning(source, dct, b"0 0 0", opt.long_lines);
    // LoadPrf(EnvFileName) at CurPos 1 0 (StartScaner)
    monitor::set_cur_pos(scan.cur_pos);
    let (m, s, p) = read_prf(env_file_name);
    scan.mode_max_args = m;
    scan.struct_mode_max_args = s;
    scan.pred_max_args = p;
    scan.read_token(err);
    while scan.cur_word.kind != EOT {
        monitor::set_cur_pos(scan.cur_pos);
        if scan.cur_pos.line % 4 == 0 {
            display_line(scan.cur_pos.line, err.error_nbr);
        }
        let kind = scan.cur_word.kind;
        if kind.is_ascii_uppercase() {
            let k = (kind - b'A') as usize;
            let nr = scan.cur_word.nr;
            for i in 1..collection.len() {
                if (collection[i - 1].base[k] as i32) < nr && nr <= collection[i].base[k] as i32 {
                    collection[i].add_lexem(kind, nr - collection[i - 1].base[k] as i32);
                    break;
                }
            }
        }
        scan.read_token(err);
    }
    monitor::set_cur_pos(scan.cur_pos);
}

/// PrintProf: MizFileName.irv, one line block per vocabulary with lexems
fn print_prof(miz_file_name: &[u8], collection: &[IrrVocabulary]) {
    let mut out = Vec::new();
    for v in &collection[1..] {
        if v.lexems.is_empty() {
            continue;
        }
        out.extend_from_slice(&v.name);
        out.push(b'\n');
        for (&(kind, nr), &cnt) in &v.lexems {
            out.push(kind);
            out.extend_from_slice(nr.to_string().as_bytes());
            out.push(b' ');
            out.extend_from_slice(cnt.to_string().as_bytes());
            out.push(b' ');
        }
        out.extend_from_slice(b";\n");
    }
    let name = cat(miz_file_name, b".irv");
    if let Err(e) = std::fs::write(fpc::path(&name), out) {
        fpc::io_crash(fpc::errno_code(&e), 1);
    }
}

/// ChkEVL: the vocabularies of EnvFileName.evl against the lexems used;
/// an unused one is error 709 at its position and is dropped from the
/// stored EnvFileName.$ev (StoreEvl's Pack removes the nil items,
/// keeping the order)
fn chk_evl(
    env_file_name: &[u8],
    article_id: &[u8],
    collection: &[IrrVocabulary],
    err: &mut Errors,
) {
    let evl_name = cat(env_file_name, b".evl");
    file_exam(&evl_name);
    let data = match std::fs::read(fpc::path(&evl_name)) {
        Ok(d) => d,
        Err(e) => fpc::io_crash(fpc::errno_code(&e), 1),
    };
    let mut env = EnvironmentDescr::load_evl(data);
    let d = DirectiveKind::Vocabularies as usize;
    let mut keep = vec![true; env.directive[d].len()];
    for i in 1..env.directive[d].len() {
        let item = &env.directive[d][i];
        let used = collection
            .iter()
            .find(|v| v.name == item.name)
            .is_some_and(|v| !v.lexems.is_empty());
        if !used {
            err.error(item.pos, 709);
            keep[i] = false;
        }
    }
    if err.error_nbr > 0 {
        let mut i = 0;
        env.directive[d].retain(|_| {
            i += 1;
            keep[i - 1]
        });
        let ev = cat(env_file_name, b".$ev");
        let stored = env.store_evl(article_id);
        if let Err(e) = std::fs::write(fpc::path(&ev), stored) {
            fpc::io_crash(fpc::errno_code(&e), 1);
        }
    }
}

fn main() {
    // The unit initializations: librenv (CheckCompatibility of mml.ini)
    let _mizfiles = init_libr_env();
    monitor::init_ctrl();
    draw_mizar_screen("Irrelevant 'vocabulary' Detector");
    // InitExitProc before GetArticleName (unlike envget): a crash is
    // reported by _Halt_ ('Segmentation fault') from here on
    monitor::init_exit_proc();
    let name = get_miz_file_name(b".miz", 3);
    let env_file_name = get_environ_name(&name.miz_file_name, 2);
    let article_id = name.article_name.to_ascii_uppercase();
    let article_ext = String::from_utf8_lossy(&name.article_ext).into_owned();
    let opt = Options::get(&article_ext);
    set_quiet(opt.quiet);
    let mut err = Errors::default();
    if opt.stop_on_error {
        err.stop_on_error = Some(monitor::stop_on_error);
    }
    monitor::register_errors(&mut err);
    monitor::install_panic_hook();
    // FileExam(MizFileName+ArticleExt); OpenErrors(MizFileName)
    let miz = cat(&name.miz_file_name, &name.article_ext);
    file_exam(&miz);
    let err_name = cat(&name.miz_file_name, b".err");
    monitor::open_errors_or_halt(&String::from_utf8_lossy(&err_name));
    // InitDisplayLine('Scanning'); ReadVCL; ProcessText; PrintProf
    init_display_line("Scanning");
    let mut collection = read_vcl(&name.miz_file_name);
    process_text(
        &name.miz_file_name,
        &name.article_ext,
        &env_file_name,
        &opt,
        &mut collection,
        &mut err,
    );
    print_prof(&name.miz_file_name, &collection);
    if err.error_nbr != 0 {
        draw_errors_msg(err.error_nbr);
        halt(Some(&err), 1);
    }
    // ChkEVL; DrawErrorsMsg; FinishDrawing; the exit procedure
    chk_evl(&env_file_name, &article_id, &collection, &mut err);
    draw_errors_msg(err.error_nbr);
    finish_drawing();
    halt(Some(&err), 0)
}

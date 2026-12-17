// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The checker stage as plain Rust: the verifier's ClassicalChecker
//! (mizprep.pas), the exporter's checker, and the runs of the preparator
//! they make (`check`: the verifier's and the review tools'
//! InitPrepData and Prepare; `export_prep`: the exporter's "- Theorems"
//! stage).
//!
//! The errors found are handed to `error_cb` in the order found: where the
//! preparator shows its progress (then `display_cb` gets CurPos), at the
//! end, and before a crash. A run-time error (a panic) ends the program
//! through `crash_cb`, after the errors found so far were
//! handed to `error_cb`.

use crate::e_prep::{prepare_ext, ExtPrep};
use crate::mizprep::PrepHooks;
use crate::prephan::prepare;
use crate::Kernel;
use mizar_parser::Position;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Reports one error: line, column, number.
pub type ErrorCb = fn(i32, i32, i32);
/// Ends the program: exit code, error number, line, column.
pub type CrashCb = fn(i32, i32, i32, i32);
/// Shows the progress: CurPos (line, column).
pub type DisplayCb = fn(i32, i32);

/// How many of its errors were handed to `error_cb`
static CHECKER_REPORTED: AtomicUsize = AtomicUsize::new(0);

/// The errors of `k` not yet handed to `error_cb`, in order
fn report_new_errors(k: &Kernel, error_cb: ErrorCb) {
    let from = CHECKER_REPORTED.load(Ordering::SeqCst);
    for (pos, e) in &k.err.list[from..] {
        error_cb(pos.line, pos.col, *e);
    }
    CHECKER_REPORTED.store(k.err.list.len(), Ordering::SeqCst);
}

/// The progress display of the preparator (DisplayLine): the errors found
/// since go to `error_cb` and CurPos to `display_cb`
#[derive(Clone, Copy)]
pub struct Display {
    pub error_cb: ErrorCb,
    pub display_cb: DisplayCb,
}

impl Display {
    pub fn show(&self, k: &Kernel) {
        report_new_errors(k, self.error_cb);
        (self.display_cb)(k.cur_pos.line, k.cur_pos.col);
    }
}

/// ClassicalChecker (mizprep.pas): InferenceChecker on Reference[1..PremNbr],
/// then ErrImm of each ChErrNr
pub struct ClassicalChecker {
    pub disp: Display,
}

impl PrepHooks for ClassicalChecker {
    fn chk_inference(&mut self, k: &mut Kernel, var_nbr: i32) {
        let refs = std::mem::take(&mut k.reference);
        let errs = k.inference_checker(&refs, var_nbr, &mut |_, _| {}, false);
        k.reference = refs;
        for e in errs {
            k.err_imm(e);
        }
    }

    fn display_line(&mut self, k: &mut Kernel) {
        self.disp.show(k);
    }
}

/// The exporter's checker: no inferences are checked
struct ExportChecker {
    disp: Display,
}

impl PrepHooks for ExportChecker {
    fn chk_inference(&mut self, _k: &mut Kernel, _var_nbr: i32) {}
    fn display_line(&mut self, k: &mut Kernel) {
        self.disp.show(k);
    }
}

/// The options of the checker stage: mconsole's StopOnError and
/// SwitchOffUnifier, and the pragma tables of the transfer stage
/// (VerifyPragmaIntervals, SchemePragmaIntervals)
#[derive(Default, Clone)]
pub struct CheckOptions {
    pub stop_on_error: bool,
    pub switch_off_unifier: bool,
    pub verify: Vec<(i32, i32)>,
    pub scheme: Vec<(i32, i32)>,
}

/// Runs `f` on `k` with the panic hook of the checker stage: a panic hands
/// the errors not yet reported to `error_cb` and ends the program through
/// `crash_cb`. The default hook is back on return.
fn with_crash_hook<R>(
    k: &mut Kernel,
    error_cb: ErrorCb,
    crash_cb: CrashCb,
    f: impl FnOnce(&mut Kernel) -> R,
) -> R {
    // A panic is caught here, where `k` is still owned: the hook only
    // records the message, and the errors are read after the unwinding.
    std::thread_local! {
        static PANIC_MSG: std::cell::RefCell<Option<(String, String)>> =
            const { std::cell::RefCell::new(None) };
    }
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|info| {
        let payload = info.payload_as_str().unwrap_or_default().to_string();
        PANIC_MSG.with(|m| *m.borrow_mut() = Some((payload, format!("{info}"))));
    }));
    CHECKER_REPORTED.store(0, Ordering::SeqCst);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(k)));
    let _ = std::panic::take_hook();
    std::panic::set_hook(hook);
    match r {
        Ok(r) => {
            report_new_errors(k, error_cb);
            r
        }
        Err(_) => {
            let (payload, info) = PANIC_MSG
                .with(|m| m.borrow_mut().take())
                .unwrap_or_default();
            let known = crate::driver::run_error(&payload);
            if known.is_none() && payload != "StopOnError" {
                // as the old hook: the line, but a stderr that cannot be
                // written is no panic here
                let _ = std::io::Write::write_fmt(
                    &mut std::io::stderr(),
                    format_args!("\nRust panic: {info}\n"),
                );
            }
            let (code, nr) = known.unwrap_or((216, 0));
            report_new_errors(k, error_cb);
            crash_cb(code, nr, k.cur_pos.line, k.cur_pos.col);
            // crash_cb ends the program (analysis.rs documents it must not
            // return); keep the old abort semantics if it ever does.
            std::process::abort()
        }
    }
}

/// The checker stage: `gPrBlockPtr:=new(MizPBlockPtr, Init(blMain))` (or
/// the block of a review tool), `InitPrepData` and `Prepare` with the
/// program's `hooks` (the verifier's ClassicalChecker). Reads
/// MizFileName.ref, the environment (EnvFileName.*, which the caller
/// examined) and MizFileName.xml. CurPos starts at `pos`; CurPos at the end
/// is returned, None if .ref or .xml cannot be read (nothing done).
pub fn check<H: PrepHooks>(
    env_file_name: &str,
    miz_file_name: &str,
    pos: Position,
    opt: &CheckOptions,
    hooks: &mut H,
    error_cb: ErrorCb,
    crash_cb: CrashCb,
) -> Option<Position> {
    let xml = std::fs::read(format!("{miz_file_name}.xml")).ok()?;
    std::fs::File::open(format!("{miz_file_name}.ref")).ok()?;
    let mut k = Box::new(Kernel::new());
    k.correct_flex_limits = true;
    k.stop_on_error = opt.stop_on_error;
    k.switch_off_unifier = opt.switch_off_unifier;
    k.cur_pos = pos;
    k.verify_pragma_intervals = opt.verify.clone();
    k.scheme_pragma_intervals = opt.scheme.clone();
    with_crash_hook(&mut k, error_cb, crash_cb, |k| {
        // StdBlockObj.Init of the main block: MarkTermsInTTColl
        k.mark_terms_in_tt_coll();
        k.init_prep_data(env_file_name, miz_file_name);
        prepare(k, hooks, xml);
    });
    Some(k.cur_pos)
}

/// The "- Theorems" stage of the exporter: `gPrBlockPtr:=new(ExtPBlockPtr,
/// Init(blMain))`, `InitPrepData`, `Prepare` and ReadSignatureList's
/// gImpSgnNames (EnvFileName.sgl, which the caller examined). Reads the
/// environment and MizFileName.xml (None if it cannot be read). CurPos
/// starts at `pos`; the kernel (with CurPos at the end) and the collected
/// theorems and schemes are returned. Errors and crashes as in `check`.
pub fn export_prep(
    env_file_name: &str,
    miz_file_name: &str,
    pos: Position,
    stop_on_error: bool,
    error_cb: ErrorCb,
    display_cb: DisplayCb,
    crash_cb: CrashCb,
) -> Option<(Box<Kernel>, ExtPrep)> {
    let xml = std::fs::read(format!("{miz_file_name}.xml")).ok()?;
    let mut k = Box::new(Kernel::new());
    k.stop_on_error = stop_on_error;
    k.cur_pos = pos;
    let ext = with_crash_hook(&mut k, error_cb, crash_cb, |k| {
        k.read_signature_list(env_file_name);
        k.ext_init_prep_data(env_file_name);
        let mut chk = ExportChecker {
            disp: Display {
                error_cb,
                display_cb,
            },
        };
        prepare_ext(k, &mut chk, xml)
    });
    Some((k, ext))
}

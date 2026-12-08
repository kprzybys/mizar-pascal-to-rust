# Manifests of the oracle kit and of the golden masters

`work/` is not tracked (git-excluded, about 9 GB). These files pin its content, so that
a later run, or a copy of `work/` on another machine, can be checked with
`cd work/<dir> && sha256sum -c --quiet ../../tests/manifests/<dir>.sha256`.

## Oracle kit: `work/oracle/` (`oracle.sha256`, `oracle_smoke.tsv`)

Copies (not links) of the Pascal programs used to make goldens, made in step S0.2
of `work/rest_plan.md` (2026-12-07). The last commit that builds with fpc is the tag
`pascal-last` (= main b44bd70). Compiler: Free Pascal 3.2.2+dfsg-51 (x86_64 Linux).
Paths in `oracle.sha256` are relative to `work/oracle`.

| Path | What | Built from |
|------|------|------------|
| `newbuild14/bin/*` (41) | the last main chain with FPC `makeenv`, `accom`, `naccom`, `verifier`, `exporter`, `transfer` (Pascal programs; the parser, analyzer, preparator and checker inside them are the Rust ones, linked from `libmizar_ffi.a` through the bridges `rsparser`/`rsanalyzer`/`rschecker.pas`), plus all 35 other tools | commit 6934188 (checker stage closed), `make` into work/newbuild14 |
| `newbuild17/bin/*` (41) | 35 Pascal tools + the six Rust programs (`makeenv accom naccom verifier exporter transfer`, Rust ELF, no Pascal) | main b44bd70 = `pascal-last` |
| `chktest/chktest` | checker golden-master driver (`tests/chktest/chktest.dpr`), all Pascal, before numbers.pas went to Rust; made `work/chk_golden` | working tree of 2026-12-04 05:44, committed as c9d4cac (log: `logs/chkbuild.build.log`) |
| `drivers/chkdump` | `tests/checker/chkdump.dpr` + `chkdumpp.pas` + `tracechk.pas`: Rust front end, Pascal preparator and checker, dump `.cdm` (`CHKDUMP_NOCHECK`, `CHKDUMP_ENVONLY`, `CHKDUMP_TRACE`, `CHKDUMP_TRACEFB`) | c73be11 (2026-12-06 04:42); was work/chkdump/chkdump (= work/chkdump2/chkdump) |
| `drivers/envdrv` | `tests/analyzer/envdrv.dpr`, environment dump (made `work/env_golden`) | 2644106 (2026-12-05) |
| `drivers/parsdrv_pascal` | `tests/parser/parsdrv.dpr` on the Pascal parser (made `work/parse_golden`) | f3c58c4 (2026-12-05) |
| `drivers/scandrv_pascal` | `tests/scanner/scandrv.dpr` on the Pascal scanner (`work/scan_golden`) | f34ce8a (2026-12-05) |
| `drivers/msmdrv_pascal` | `tests/msm/msmdrv.dpr` on the Pascal MSM (`work/msm_golden`) | 596ebb8 (2026-12-05) |
| `drivers/transdrv_pascal` | `tests/trans/transdrv.dpr` on the Pascal trans2analyzer (`work/trans_golden*`) | 891372b (2026-12-05) |
| `logs/*` | build logs of newbuild14, newbuild17 and chkbuild | |

The driver commits are those of the last change of the driver source before the binary's
time stamp; the binaries were built from the working tree, not from a tag.

How to run: the programs are dynamically linked against libc only (the FPC tools
`addfmsg chkerr commextr errflag mglue prune remflags` are static). Set `MIZFILES`
to the library the goldens were made with, `/home/karol/mizar-refactor/work/mizfiles`
(symlinks into `work/share`; the sums replace that spelling by `MIZFILES/`), then run
the program in the article's directory, e.g.
`MIZFILES=... work/oracle/newbuild14/bin/verifier -q aff_1`. The harness scripts take
the directory as `BIN=`/`MIZBIN=`/`BUILD=` (see `tests/harness/`).

`oracle_smoke.tsv`: each binary run once with no arguments in an empty directory
(stdin `/dev/null`, timeout 10 s): path and exit code. All start; the usage exits
are 0-2, `scandrv_pascal` ends in RTE 217 (no input file), as expected.

Off-machine copy of `work/oracle`, `work/share` (the MML) and the golden directories:
USER ACTION (see `work/rest_plan.md`, "Waiting for the user").

## Golden masters: `<dir>.sha256`

One manifest per golden directory `work/<dir>` (every file, paths relative to it).
Most goldens are already sums (one `.sha256` per article, of the normalised output
files and the exit code, plus `counts.tsv`); the others are small text files.

| Manifest | Made by |
|----------|---------|
| `parse_golden`, `msm_golden`, `scan_golden`, `trans_golden`, `trans_golden_exp` | Pascal drivers above via `tests/parser/run_mml.sh parse` |
| `env_golden`, `ana_golden`, `ana_golden_exp`, `ana_golden_expxml`, `ana_golden_expfull` | `tests/analyzer/anadrv.sh`, `envdrv` |
| `chk_golden` | `chktest` over the MML (`tests/mml/run_chktest.sh`; `.chk`/`.err` kept) |
| `chk_golden_dump`, `chk_golden_env`, `chk_golden_trace`, `chk_golden_err` | `tests/checker/chkdrv.sh` (commands in its header) |
| `chk_golden_err_files` | step S0.4: the `.err` files (not normalised) and `counts.tsv` (article, RC, `.err` lines) of the newbuild14 verifier on the 1862 inputs of `chk_golden_err` (`tests/harness/chk_err_files.sh`) |
| `verifier_golden` | `tests/mml/run_verifier.sh` (full MML, Pascal) |
| `vrf_golden_opts`, `exp_golden_opts` | `tests/harness/vrf_opts.sh`, `exp_opts.sh` (Pascal newbuild16) |
| `exp_golden_full` | `tests/exporter/run_mml.sh` |
| `transfer_golden` | `tests/harness/transfer_golden.sh` (Pascal newbuild16) |
| `acc_golden`, `acc_golden2`, `acc_golden_err`, `acc_golden_opts` | `tests/harness/acc_golden.sh`, `acc_golden_err.sh`, `acc_opts.sh` (Pascal newbuild14) |
| `addtools_golden` | step R2.0: `BIN=work/oracle/newbuild17/bin OUT=work/addtools_golden tests/addtools/run_cases.sh` (errflag, addfmsg, remflags, chkerr, edtfile, prune; 2831 cases; see `tests/addtools/INTERFACE.md`) |
| `rev_golden_opts` | step R1.0: `BIN=work/oracle/newbuild17/bin OUT=work/rev_golden_opts SET=golden tests/review/run_cases.sh` (relprem, chkrprem, relinfer, reliters, trivdemo: option matrix, mutants of `work/rev_inputs` from `tests/review/prepare_inputs.sh`, edge cases, `-q` on the 150 sample; see `tests/review/INTERFACE.md`) |
| `rev_golden_full` | step R1.0: same with `OUT=work/rev_golden_full SET=full` (`-q` on `tests/review/rev_full_list.txt`) |
| `pt_golden` | step R3.0: `BIN=work/oracle/newbuild17/bin OUT=work/pt_golden SET=golden tests/parsertools/run_cases.sh` (absedt, chklab, inacc, refrem, renthlab, dellink, unhereby: option matrix, mutants of `work/pt_inputs`, edge cases, the 150 sample; see `tests/parsertools/INTERFACE.md`; `times.tsv` not listed) |
| `pt_inputs` | step R3.0: `tests/parsertools/prepare_inputs.sh` (copy of `work/rev_inputs`, label mutants `lb_*`, refrem inputs `.rpe`/`.cpe` from Pascal relprem/chkrprem) |
| `wsm_golden` | step R5.0: `BIN=work/oracle/newbuild17/bin OUT=work/wsm_golden SET=golden tests/wsm/run_cases.sh` (wsmparser, msmprocessor, esmprocessor: chain makeenv, verifier -p, the three with -q on every MML article and on the parse_golden mutants of `work/parse_inputs`, option matrix, edge cases; see `tests/wsm/INTERFACE.md`; `times.tsv` not listed) |

## Soundness tests: `tests/soundness_golden/`

`tests/test_*_soundness.dpr` print one line per case with the observed value
(`PASS: <case> (got=...)`, `(Contr=...)`, `(ErrorNbr=..., LastErrNr=...)`) and a summary.
Their output, built with fpc as `test.sh` does (`fpc -Mdelphi -Fubase -Fukernel
-Flrust/target/release`, `MIZFILES` = a directory with only `mml.ini`), is stored in
`tests/soundness_golden/<test>.txt`; `test.sh` fails a test whose output differs.
A Rust rewrite of these tests (F6) is accepted only if it prints the same lines.
Note: `numbers.pas` itself calls the Rust numbers (`libmizar_ffi`), so
`test_numbers_soundness` already exercises Rust code.

## Harness scripts: `tests/harness/`

The scripts that made or checked the goldens, moved from `work/harness/` in step S0.3
(`work/harness/*.sh` and the article lists are now symlinks to them, so old command
lines still work). Each script starts with its usage. The repository root is `REPO`:
scripts that used `/home/karol/mizar-refactor` keep it as the default (their sums
contain `MIZFILES` spelled `$REPO/work/mizfiles`), the others default to the
repository the script lives in. Fixed builds are `BUILD=` (default: the build the
script was written for), the run lists `MUT_LIST=` (chain.sh). `run_each.sh` takes
`PUEUE_GROUP=`, `tests/parser/run_mml.sh` takes `KEEPDIR=` (keep the raw output files).
Re-run after the move (identical to the goldens): `transfer_golden.sh PART=edge`
(newbuild17, BIN through the mizar-refactor symlink), `exp_opts.sh SKIP_RUN=1`
(edge cases, newbuild16); `acc_sig.sh` gives the same output before and after the
move, but in the agent's sandbox the signal cases differ from `work/acc_sig_pascal.txt`
(signals are delivered differently there), so it is not a proof.

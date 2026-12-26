# Verification of the Rust port

Status (2026-12-26, tag `v1.1.4`): every program of the Mizar 8.2.1 system that this fork builds
is in Rust. The default build (`make`) needs only `cargo` and `make`.

Rule of the port: the Rust binaries must leave **the same bytes** as the Pascal
binaries: exit code, `.err`, every output file and the console text. Where this does
not hold, the case is listed below under "Deviations" or "Errors of Pascal corrected in Rust".

## The Pascal reference

The reference is the official Pascal Mizar 8.2.1 at upstream commit **ed8e3ea**, the
commit this fork started from: no Pascal source changed between ed8e3ea and the first
Rust commit (467ecba). Build it with the upstream Makefile (`fpc -Sdg`, no `-O`).

Two kinds of binaries in this repository's history are **not** pure Pascal, and must
not be used as the reference:

- `work/oracle/newbuild14`, `work/oracle/newbuild17` and the harness copy
  `pascal-bin`. The port replaced one module at a time and linked each Rust module
  into the Pascal programs (`mizar_ffi`), so these programs already run parts of the
  Rust code: the scanner, the parser and later stages.
- The tag `pascal-last` (b44bd70), and `make pascal-ref`, which builds it. It is the
  last commit that still builds Pascal programs, but they link the same Rust modules.

Test: `strings <binary> | grep -c library/core/src` is 0 for pure Pascal.

## Evidence

### Recorded golden masters

| Check | Scope | Result | Recorded with |
|---|---|---|---|
| Verifier, full MML (`tests/mml/run_verifier.sh`) | 1522 articles, 50 770 files | 0 differences | pure Pascal (2026-12-04, before any Rust was linked) |
| chktest, full MML (`tests/mml/run_chktest.sh`) | 1521 articles, 7 103 640 records | 0 differences (fail→ok 0, ok→fail 0, codes 0, missing 0) | pure Pascal (`work/oracle/chktest`, 2026-12-04) |
| Articles with errors (F3) | 1862 inputs, sums, counts, `.err` files | 0 differences (335 non-zero exit codes) | pure Pascal (`chk_golden_err`) |
| Environment and vocabulary tools (R4) | envget 1931, irrvoc 1937, irrths 1952, tokenizer 1931, findvoc 1689, listvoc 1283, checkvoc 1282 cases | all equal | hybrid `newbuild17` |
| R6 tools (`tests/r6tools`) | 9928 cases, 27 744 files | all equal except `lisppars` `edge.empty_prf` | hybrid `pascal-bin` |
| Fast subsets in `./test.sh` | addtools 449, envtools 190, parsertools 268, r6tools 213, review 285, wsm 147 cases; numbers 15 641 calls; scanner 17 | all pass | hybrids, except numbers and scanner (pure Pascal drivers) |
| Clean clone in an image without `fpc` | `make`, `./test.sh` | builds, tests pass | |

All these checks were first passed by the direct port (tag `rust-faithful-1.0`). They were
repeated on 2026-12-15 with the optimized code that is now `main`, with the same results:

| Check on the optimized code | Result |
|---|---|
| Verifier, full MML: 1522 articles, 50 770 files | 0 differences |
| chktest, full MML: 1521 articles, 7 103 640 records | 0 differences |
| chktest on commit `77118a1`, after the four corrections: 1521 articles, 7 103 640 records | 0 differences: fail→ok 0, ok→fail 0, other error codes 0, missing records 0 |
| Articles with errors: 1862 inputs | 0 differences |
| Full golden sets of addtools, envtools, parsertools, review | 0 differences |
| Full golden set of wsm | only elapsed times differ, in 5 cases |
| Full golden set of r6tools | 2 of 9928 cases differ: deviations 5 and 6 |
| `tests/minimml` (recorded with pure Pascal): chain of `makeenv`, `verifier`, `exporter`, `transfer` on 56 articles, and 164 damaged articles | 0 differences; the 310 rebuilt library files equal the official ones |
| Clean clone, inputs made by `tests/prepare_all.sh`, `./test.sh` | all tests pass, none skipped |

**What the hybrid-recorded goldens prove.** Each module was first checked against
pure Pascal goldens and only then linked in. The goldens recorded later with hybrid
binaries therefore pin the behaviour that the earlier checks covered, but not the
behaviour of the linked Rust modules on inputs those checks did not cover.

### The fast subsets run against pure Pascal (2026-12-14)

The fast subsets were also run with the pure Pascal binaries in place of Rust:

- addtools, parsertools, r6tools: equal.
- envtools 1 case, review 49 cases, wsm 139 cases differ. The differences are of two
  kinds only, both described under "Deviations": progress lines on the console
  (most cases), and the error code for a missing or unreadable input file (17 cases).

### Direct comparison with pure Pascal (2026-12-14)

`tests/pascal/compare.sh` runs `makeenv` and `verifier` of both systems on the same
article and the same `MIZFILES` and compares every output file, the exit codes and
the console. Two runs, 24 cases:

- 17 MML articles: xboole_1, zfmisc_1, relat_1, funct_1, ordinal1, nat_1, xreal_1,
  card_1, pre_topc, vectsp_1, lattices, and the heavier jordan13, hilbasis, glib_016,
  c0sp2, number12, fomodel1 (10–20 s each in Pascal).
- 7 broken articles: false theorems; every 17th line of relat_1 deleted (1459
  errors and an internal error, exit code 99); all references of relat_1 renumbered
  (73 errors); syntax errors; an unknown vocabulary and article in `environ`; type
  errors; funct_1 cut in half.

Result: all output files (32–34 per article, `.err` included) and all exit codes are
identical. The console text is identical except for the progress lines of Parser,
MSM and Analyzer and the elapsed times.

### Speed and memory (2026-12-15)

Measured with `tests/pascal/bench.sh`: 16 MML articles, one process per physical core, best of
two runs, the same `MIZFILES`. The `.err` files and exit codes of all builds were equal.

| | Pascal (official build, no `-O`) | `rust-faithful-1.0` | `main` |
|---|---:|---:|---:|
| `verifier`, sum of 16 articles | 142.8 s | 54.4 s | 25.2 s |
| Faster than Pascal (range over the articles) | | 2.6x (2.2-3.5x) | 5.7x (3.2-7.8x) |
| Highest peak memory | 229 MB | 24 MB | 24 MB |

Pascal compiled with `-O3` was measured once, on 13 articles: it was about 1.2 times faster
than the official build.

The full chktest takes about 30 000 s of CPU with `main` (26 minutes in 24 processes on 16
cores), against about 258 000 s in Pascal.

Comparisons with `newbuild14` or `newbuild17` show no speed-up, because those
binaries already run the Rust modules.

The golden masters are not in the repository (several GB). The SHA-256 manifests in
`tests/manifests/` pin them.

## Deviations from Pascal

`PASCAL_QUIRKS.md` lists the Pascal bugs and quirks found during the port:

1. **Reproduced** (about 270 entries). Pascal behaviour that looks wrong but is
   observable on real input, e.g. lost messages, off-by-one indices or FPC output
   buffering. Rust does the same, unless it is a real error (see the next section).
2. **Not reproduced, unreachable on MML** (about 60 entries). Run-time errors,
   assertion failures, nil dereferences and missing range checks. In Pascal these end
   in `RunError`, a crash or silent garbage. In Rust they end in a panic, or the
   value is 0 or `None`. A panic is reported in the `.err` file as error 1216.
   No MML article reaches them, but an article with errors can.

Found by the comparison with pure Pascal, not reproduced:

3. **Progress lines on the console.** The Pascal Parser, MSM and Analyzer print the
   current line number while they work. In funct_1 that is about 10 000 lines. Rust
   prints only the stage names. The Checker progress and all other console text are
   the same. No file and no exit code depends on it. This will not be changed.
4. **A missing or unreadable input file** in the edge cases of the review tools,
   `wsmparser`, `irrvoc` and others: no `.prf`, the environment in another directory,
   a directory or a read-only directory in place of a file. Pascal writes error 1217
   to the `.err` (apparently FPC run-time error 217, an unhandled exception), with a
   different position in some cases. Rust writes 1002 (I/O error, file not found).
   The goldens of these cases were recorded with the hybrid binaries and contain 1002.
5. **`lisppars` with an empty `.prf`** (golden case `lisppars/edge.empty_prf`).
   - Cause: with an empty `.prf` the arrays of maximal argument counts get one element
     each. The Pascal parser (`parser.pas`, `IntSequence.fList^[i]`) still reads and
     writes past their end, with no bounds check, so it reads FPC heap memory.
   - Effect: Pascal's output depends on what happens to be in that memory, i.e. on
     the process environment. The same input gives 91 errors in a plain shell and
     54 under the test harness. Rust reads 0 there and drops the writes, so it always
     gives the same output.
   - Proof that only the out-of-bounds part differs: when the `.prf` has enough
     entries (sizes 15 6 18, or 32 32 32, filled with zeros), Pascal and Rust both
     give 91 errors. With sizes 1 1 1 the result depends on what lies past the end:
     filled with zeros, Pascal gives 82 errors and Rust 91; filled with nines,
     Pascal gives 54 and Rust 63. Rust takes every value past the end as 0, while
     Pascal reads whatever memory follows.
   - How the tests treat it: the case stays in the golden master. A full
     `tests/r6tools/check.sh golden` therefore reports this case as different, and
     that result is expected. The fast subset (`./test.sh`) does not
     contain it.
   - To fix it: make Pascal deterministic (a bounds check, or arrays as large as the
     maximum), then record the golden case again.

6. **`msplit` with a damaged `mizar.dct`.** If the dictionary of the installation contains
   garbage, Pascal `msplit` ends with an unhandled exception (exit code 217). Rust prints
   `2 error(s) detected` and ends with exit code 1. Neither writes output files. The golden
   case `msplit/garb_mizar_dct` was recorded with a read-only library, so its setup failed
   and it tested a good dictionary. A full r6tools run on a writable library therefore
   reports this case as different.

7. **An environment file cut inside a formula or a term** (just after `<Not>`, `<FlexFrm>`,
   `<PrivPred>`, `<PrivFunc>` or `<Fraenkel>`). At the end of the file the reader keeps the name of
   the last element, so in Pascal `In_Formula` and `In_Term` (`kernel/iocorrel.pas`) call themselves
   until the stack overflows, and the verifier dies with a segmentation fault and an empty `.err`.
   Rust reports error 7501 (`errElMissing`) and ends with exit code 98. Tests:
   `tests/pascal_errors/damaged/*.dfs`.
8. **An `.eth`, `.esh` or `.xml` file cut in a part that is skipped.** `StdInitPrepData`
   (`kernel/stdprep.pas`, 733, 747 and 800) looks for the next `<Theorem>` or `<Scheme>` without a check
   of the end of the file, and three loops of `kernel/prephan.pas` do the same on a cut `.xml`. Pascal
   does not end; Rust reports error 7501 and ends with exit code 98.
9. **An `.xml` file cut anywhere** (`verifier -c`). Pascal takes the end of the file for the end of the
   element: some cut files are accepted without an error, others give error 1217. Rust reports error 7501.
10. **A damaged `.ere` file with a wrong number for the mode `object`.** `TypObj.Widening` returns the
   same type again and again and Pascal does not end; Rust reports error 2223 (exit code 99).

Each "Not reproduced" section of `PASCAL_QUIRKS.md` names its cases one by one.

## Errors of Pascal corrected in Rust

Since 15 December 2026 the port no longer follows Pascal where Pascal is known to be wrong.
Thirteen errors are corrected; nine of them let false proofs pass. [PASCAL_ERRORS.md](PASCAL_ERRORS.md)
describes them, with the corrections for the Pascal sources. In the code they have the comment
`PASCAL-ERROR`. Articles that use these errors get a different result than in Pascal. The
results for the MML stay the same: after the first four corrections the verifier was run again on all 1522
articles, and all 50 770 files were identical to those of Pascal (2026-12-15). The run was
repeated after the fifth (2026-12-16, commit `e00a9a0`), again with 0 differences in 50 770 files,
and after errors 6 to 11 (2026-12-17), with the same result: no proof in the MML uses these errors.
It was repeated after error 12 (2026-12-21, commit `dad8c59`) and after error 13 (2026-12-22), again with 0 differences.
[CORRECTIONS.md](CORRECTIONS.md) lists the corrected errors of the port itself.

## Tests of the checker on bare formulas (2026-12-16)

`rust/mizar-kernel/tests/inference/` has 151 small inferences, correct and incorrect. The checker,
pure Pascal and a search for countermodels (which shares no code with the checker) agree on the
verdicts; a correct inference that Mizar is too weak to accept is marked `gap`. The search also finds
no countermodel to the inferences that the checker accepts among 4000 random ones.

To see how much these tests notice, errors were put into the code on purpose with
[cargo-mutants](https://mutants.rs), in a sample of places, and only these tests were run:

| Module | Errors noticed |
|---|---:|
| `prechecker` | 23 of 31 |
| `checker` | 19 of 33 |
| `equalizer` | 14 of 33 |
| `unifier` | 8 of 31 |

So these tests alone miss many errors, above all in the unifier. Some of the changes make no
difference to any result. The main evidence for the checker is the comparison on the full MML.

## Code checkers (2026-12-15)

| Checker | Scope | Result |
|---|---|---|
| `cargo fmt`, `cargo clippy`, `cargo doc` | all code | no warnings; CI keeps it so |
| `unsafe` code | 19 places | each has a comment that says why it is sound (checked by Clippy) |
| [Miri](https://github.com/rust-lang/miri), Stacked and Tree Borrows | the whole `verifier` on an article of 5 lines, only the installation of signal handlers left out | no undefined behaviour |
| Miri | unit tests | no undefined behaviour; the long tests of `mizar-numbers` and `mizar-kernel` were stopped after 5 minutes |
| AddressSanitizer | `tests/minimml` and the verifier on 7 larger MML articles | no errors. Leaks are not counted: some data is kept on purpose until the program ends |
| Overflow checks and debug assertions | `./test.sh` without the sets that need prepared inputs | all pass |
| cargo-deny | dependencies | there are no third-party crates |

## What is not checked yet

- The full R4, R6, review and wsm case sets against pure Pascal. They were compared
  only with the hybrid-recorded goldens, apart from the fast subsets above.
- The whole MML through `tests/pascal/compare.sh`. The recorded verifier golden is
  pure Pascal, but it does not cover the console.
- Other platforms than Linux x86-64, other MML versions and articles from outside MML.

## What the tests skip

- `run_chktest.sh` skips `xprimet1` (`tests/mml/chktest_exclude.txt`). Its theses
  are disjunctions of more than 100 equalities, so the chktest mutation needs more than
  2 h. The verifier golden still covers the article file by file.
- `./test.sh` skips a golden subset whose inputs are missing and lists it under `NOT RUN`.
  `tests/prepare_all.sh` makes all inputs from a public Mizar package.
- `tests/envtools/expected/` was recorded on 2026-12-14 with the hybrid
  `work/oracle/newbuild17/bin` (`check.sh --update`). Against pure Pascal one of its
  190 cases differs (deviation 4).

## Acceptance gate for changes after v1.0.0

Two tags are called faithful: `rust-faithful-1.0` (2026-12-14) is the direct port, before any
change, and `v1.0.0` (2026-12-17) is the first release, the same port with the corrections of
`PASCAL_ERRORS.md`. The gate uses `v1.0.0` as its baseline. After it, `main` may deviate from Pascal
when a change makes the programs faster and stays correct. `tests/gate/gate.sh`
answers both questions for a candidate, always against v1.0.0, not against Pascal:

```
tests/gate/gate.sh CANDIDATE_BINDIR --quick              # < 5 min
tests/gate/gate.sh CANDIDATE_BINDIR --full --budget 280  # call again until it stops returning 75
tests/gate/gate.sh CANDIDATE_BINDIR --quick --retry-timeouts  # after exit 3: rerun what timed out
```

`CANDIDATE_BINDIR` holds `makeenv`, `verifier`, `relprem` and `chktest` built from
this tree, with `make pgo` (`OUT=<dir> tools/pgo.sh`, then copy
`rust/target/pgo/use/release/chktest` there), because the speed baseline is the
PGO build of v1.0.0. The settings (library, baselines) are in
`tests/gate/local.env`, see `tests/gate/local.env.example`.

| Class | What runs | Passes when |
|---|---|---|
| 1 | `./test.sh` in this tree, one step per test (`TEST_ONLY=<name>`), and `tests/minimml/check.sh` with the candidate; one after the other, before classes 2-5 | all exit 0, no test skipped |
| 2 | `makeenv` + `verifier` on all 1522 articles (quick: 40) | every article: exit codes 0, empty `.err`. Output files that differ from the v1.0.0 golden are listed, they do not block |
| 3 | `chktest` on 1520 articles (quick: 14; `leibniz1` is left out of the run because it is longer than the limit per item, see below), compared record by record with the v1.0.0 records | no strengthening, i.e. no mutant that v1.0.0 rejects and the candidate accepts, unless listed in `tests/gate/reviewed.tsv`; same `.err` and exit codes; no record missing; no self-check record |
| 4 | `relprem` on all articles (quick: 16), compared with a v1.0.0 run | no new "unnecessary reference" report (602/603) unless listed in `reviewed.tsv` |
| 5 | user cycles (`perf stat -e cycles:u`, pinned with `taskset`) of `makeenv` + `verifier`, minimum of 3 rounds, v1.0.0 PGO and candidate alternating, on 26 articles (`speed.txt`; quick: 6) | geometric mean of candidate/v1.0.0 at most 0.98 and no article above 1.10 |

The receipt `OUT/receipt.json` has the commit, whether the tree is clean, the SHA-256
of the candidate and baseline programs, every step's command, exit code and time,
the counts of each class, and the SHA-256 of the result files. `OUT/report.txt`
lists every finding; `OUT/*_strengthening.tsv` and `OUT/*_weakening.tsv` list the
changed verdicts.

**Why relprem.** relprem checks every `by` inference again with each reference left
out, so it runs the checker on millions of inferences that are just short of the
proof. A weaker checker fails class 2 (MML articles get errors); a stronger checker
accepts some of these near misses, and relprem then reports more references as
unnecessary. New reports (and in chktest: mutants accepted) are therefore the
strengthenings. They block the gate until a person has checked that the accepted
inference is really valid and listed it in `reviewed.tsv`. A weakening (a report or
an accepted mutant that disappears) is allowed and reported: the checker became
weaker, but the MML still passes.

**Speed threshold.** Wall-clock time on the loaded build host says nothing, so the
gate counts user cycles, pinned to one core, and keeps the minimum of 3 rounds. Two
PGO builds of the same source (v1.0.0 against this branch with the sharding code,
whose user instructions are equal to the last digit) still differ per article by up
to 5% in cycles on a quiet host, and once by 15% (`field_2`) while the host was busy;
the geometric mean over the 26 articles stayed within 0.993-0.997. Hence: the
geometric mean must improve by at least 2% (`GATE_SPEED_MIN_GAIN=0.02`), and an
article above 1.10 (`GATE_SPEED_MAX_REGRESS=0.10`) blocks. `speed.tsv` also lists
the instruction ratio; a cycle regression that the instructions do not show is
probably noise, so measure that article again before reasoning about it. The quick
set (6 articles) is only a hint; decide speed with `--full`.

**Splitting.** No step runs longer than 5 minutes (`timeout 295`). Articles are
packed into parts by the time estimates of `tests/gate/weights.tsv`; long articles
are split by line number: `CHKTEST_SHARD=k/n` and `RELPREM_SHARD=k/n` make chktest
and relprem mutate only the inferences on lines `l` with `l mod n = k`, and the
other inferences are checked once as by the verifier, so the `.err` does not change.
The gate merges the shards before it compares them. `GATE_SCALE` scales the
estimates on a more or less loaded host. Long articles are split into shards of
about 60 estimated seconds, because a loaded host (load 60-80 on 32 threads) takes
3-4 times the estimate.

**Timeouts.** A timeout says nothing about the candidate, so it does not fail the
gate: the class is `INCONCLUSIVE`, and when nothing failed for real the verdict is
`INCONCLUSIVE (timeout)` (exit 3). `--retry-timeouts` (same `OUT`) runs again only
what timed out or has no result: a class-1 step whole, of the other steps the single
items, with `GATE_RETRY_JOBS` (4) in parallel; then it writes the report and the
receipt again. The step's first `.rc` is kept as `.rc.timeout`. A real failure
(wrong verdict, error, exit code) is `FAIL` even when other items timed out.

**Baselines.**
- chktest: the full-MML records of pure Pascal (`work/chk_golden`), which v1.0.0
  reproduces exactly (see above). `xprimet1` is skipped as in `run_chktest.sh`.
- verifier: `work/verifier_golden`, the same way.
- relprem: a `run_relprem.sh` run of the v1.0.0 programs (`GATE_REL_BASE`). For
  articles that run lacks, the gate runs v1.0.0's relprem itself and keeps the result
  in `GATE_CACHE`. v1.0.0 cannot split an article, so articles whose v1.0.0 relprem
  needs more than about 4 minutes stay without a baseline; they are run, listed as
  `REL NO BASELINE` and not compared.

Self-test (2026-12-17, host load about 80 on 32 threads): the PGO build of this
branch (v1.0.0 plus the sharding switches) as the candidate, `--quick` in 231 s. Classes
1-4 pass with no change (chktest: 62543 records equal; relprem: 15 articles, no
report on either side); speed: geometric mean 0.996, instructions 1.000, so the
verdict is "FAIL: correct but not faster", as it should be. On the 26 articles of
`speed.txt` two such runs gave geometric means 0.993 and 0.997.

## Verification of v1.1.0 (2026-12-18)

Candidate: commit 1fd9e97 built with `make pgo`; baseline: the PGO build of v1.0.0.

**Full gate** (`tests/gate/gate.sh --full`, receipt with SHA-256 of all programs and
results kept on the build host):

| Class | Result |
|---|---|
| 1 | 13 steps of `./test.sh` and `tests/minimml/check.sh`: all exit 0, none skipped |
| 2 | verifier: 1522 of 1522 articles pass; digest of the 1522 `.sha256` files equal to v1.0.0 |
| 3 | chktest: 7 101 061 records, equal to the 7 101 061 records of the baseline; no strengthening, no weakening |
| 4 | relprem: 1517 articles compared, no new and no lost report |
| 5 | speed: geometric mean 0.576 of the cycles and 0.543 of the instructions of v1.0.0; worst article `quatern2` 0.759 |

The verdict was formally `INCONCLUSIVE (timeout)` because of two gaps, closed by hand:

- chktest `leibniz1` exceeds the 280 s limit per item (Rust about 294 s, Pascal about
  2026 s). Run without a limit, its `.chk` and `.err` are byte for byte equal to
  `work/chk_golden`.
- relprem has no v1.0.0 baseline for 5 articles (`aofa_l00`, `brouwer3`, `hilb10_7`,
  `polynom9`, `wallace1`), because v1.0.0 needs more than 295 s for each. Run without
  a limit, the candidate's reports equal those of v1.0.0 (5 of 5), and v1.0.0 equals
  Pascal on all 177 long articles run without a limit, these 5 included.

**Review tools** (`tests/review/check.sh` with the candidate, compared with the Pascal
goldens): `fast` 285 cases, `golden` 6996 files, `full` 9721 files, no difference.
Three `full` cases are excluded because Pascal times out on them while Rust
finishes (`chkrprem` and `relprem` on `geomtrap`, `trivdemo` on `zf_fund2`), as in
the earlier runs. Note: the inputs in `work/rev_inputs` contain the absolute library
path they were made with, so `MIZFILES` must be spelled that way, or the setup files
of the cases `edge.subdir` and `edge.env_other` differ.

## Verification of v1.1.4 (2026-12-26)

The release corrects the compatibility condition of a redefinition that follows a redefinition without
a definiens in the same block (Pascal error 16). Checks:

- The acceptance gate (`tests/gate/gate.sh --full`) with the profile-guided build of 6c71341 (the code
  of the release), against the records of v1.0.0: PASS in every class. `makeenv` + `verifier` on 1522
  articles, `chktest` (7 103 640 records) and `relprem` (1517 articles compared): no difference. The 5
  articles without a record within the time limit have no report, as in a run of v1.0.0 without the limit.
  Speed: 0.54 of the cycles of v1.0.0.
- `makeenv` + `verifier` on the MML before and after the correction: every output file is the same.
- Eleven small articles with redefinitions, and the tests `redef29` and `redef30`: the same errors as the
  Pascal verifier with the correction of its authors (2d06ae7).
- `./test.sh`, `cargo clippy`, `cargo fmt --check`.

## Verification of v1.1.3 (2026-12-25)

The release keeps `does not` inside a chain of predicates (Pascal error 15) and makes fewer copies in the
comparison of numbers, the search of attributes and the rounding up of clusters. Checks:

- The acceptance gate (`tests/gate/gate.sh --full`) with the profile-guided build of c9f3dc1 (the code of
  the release), against the records of v1.0.0: PASS in every class. `makeenv` + `verifier` on 1522
  articles, `chktest` (7 103 640 records) and `relprem` (1517 articles compared): no difference. The 5
  articles without a record within the time limit have no report, as in a run of v1.0.0 without the limit.
  Speed: 0.55 of the cycles of v1.0.0.
- `makeenv` + `verifier` on the MML before and after the change of speed: every output file is the same.
- `./test.sh`, `cargo clippy`, `cargo fmt --check`.

## Verification of v1.1.2 (2026-12-24)

The release changes the expansion of flex formulas (Pascal error 14), remembers results in the unifier
after 100 000 comparisons in one unification, and computes short numbers in machine integers. Checks:

- The acceptance gate (`tests/gate/gate.sh --full`) with the profile-guided build, against the records
  of v1.0.0: `makeenv` + `verifier` on 1522 articles, `chktest` (7 103 640 records) and `relprem`
  (1517 articles compared; 5 have no record within the time limit): no difference. Speed: 0.61 of the
  cycles of v1.0.0.
- The unifier with the memory always on (threshold 0): `makeenv` + `verifier` on the MML, no difference.
- Arithmetic: a unit test against the old code, and 17.6 million calls compared with the version before
  the change (all pairs from -400 to 400, values at the limits, random numbers of up to 20 digits):
  no difference.
- `tests/falseproofs/gen.py`: 5000 generated articles (seed `s1`) with the release programs, no false
  statement accepted (with v1.1.1: about 230 findings in 200 articles).
- `./test.sh`, `cargo clippy`, `cargo fmt --check`.

## Verification of v1.1.1 (2026-12-22)

The release corrects errors that a fuzzer found; it changes only what happens on wrong articles and
damaged files. Checks with the release build (`make`):

- `makeenv` + `verifier` on all 1522 articles: every output file equal to the Pascal results.
- `makeenv` + `verifier` + `relprem` on the MML, compared with the build of 20 December: no difference in
  1522 articles.
- 2006 cases kept from the fuzzer were run again: none runs for ever.
- `./test.sh`, `cargo clippy`, `cargo fmt --check`.

`chktest` was not repeated in full: the checker changed only in the readers of its files and in an added check in
`widening`. `./test.sh` runs its fast part.

## relprem on the whole MML (2026-12-18)

`relprem` is a Mizar tool that checks every `by` inference again with each of its references left
out and reports (errors 602 and 603) the references that the checker did not need. It matters here because
it runs the checker on millions of inferences that are just short of the proof: a checker that became weaker
or stronger changes these reports even when the verifier finds no error. The Mizar developers accept a change
by verifying the whole MML with the verifier and with relprem; this is the same procedure for the port.

What was run (each program call limited to 295 s, host loaded):

| Run | Programs | Result |
|---|---|---|
| Rust port (`m35`, the code of v1.0.0) and Pascal (without the pull-request fixes), `makeenv` + `verifier` + `relprem` on 1522 articles | `~/p2r-relprem-runs/port/rel`, `pr-main/rel` | 1345 articles completed on both sides: same exit codes, same number of reports, and 0 reports in all of them. The other 177 timed out on the Pascal side |
| The 177 long articles, same programs, no time limit | `port/rel-long`, `pr-main/rel-long` | 177 of 177 identical: all checksums, exit codes and reports (0 reports) |
| v1.1.0 candidate (1fd9e97, PGO) against v1.0.0, class 4 of `gate.sh --full` | `1fd9e97f2256-full` | 1517 articles compared, no new and no lost report; 5 articles had no baseline (below) |
| The 5 articles without a v1.0.0 baseline (`aofa_l00 brouwer3 hilb10_7 polynom9 wallace1`), no limit | `int-pgo-5`, `m35-5` | checksums of all result files equal, 5 of 5; both runs report 0 |

Both baselines were measured on 2026-12-18; the long articles took between 240 and 1050 s each. Together
the runs say: the checker of the port makes the same decisions as Pascal's on every inference of the MML
that relprem tries, with and without limit, and v1.1.0 makes the same decisions as v1.0.0.

Open:
- Of 1522 articles six (`borsuk_5 cat_2 scmfsa_3 xprimes1 xprimes2 yellow16`) have a different checksum of
  the relprem `.xml`, with 0 reports, equal exit codes and equal other files. For three of them
  (`borsuk_5`, `cat_2`, `yellow16`) a rerun showed the whole difference: the position of a synthetic
  theorem (proposition `Verum`, skipped proof) is the last line of the file in Pascal and 1:1 in Rust.
  It does not affect any verdict. The other three were not rerun and have the same signature; this is
  not yet listed under "Deviations from Pascal".
- No article of the MML has a relprem report, so the comparison tests "still no report" and equal exit codes
  and files. A checker that accepts more near misses would show up as a new report; this is what the gate
  class 4 watches. Weakening is covered by chktest (class 3).
- The Pascal branches with the fixes (`pr-fix-*`) were run through the verifier and relprem with the
  same limit; their differences from the unfixed Pascal are timeouts only, no changed verdict, but
  15-30 articles per branch have no verdict because of the limit.

## Reproducing

```
make                                   # Rust binaries into bin/
./test.sh                              # fast checks; look for NOT RUN
PAS=<pure Pascal bin> MIZFILES=<mizfiles> tests/pascal/compare.sh xboole_1 funct_1
tests/mml/run_verifier.sh              # full MML, file-level golden
tests/mml/run_chktest.sh               # full MML, record-level golden (about 26 min on 16 cores)
BIN=bin tests/envtools/check.sh golden
BIN=bin tests/r6tools/check.sh golden  # expect 2 differences: deviations 5 and 6
```

A pure Pascal build: check out ed8e3ea into a separate directory and run `make`
there (needs `fpc`).

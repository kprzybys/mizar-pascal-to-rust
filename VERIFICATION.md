# Verification of the Rust port

Status (2026-12-14): every program of the Mizar 8.2.1 system that this fork builds
is in Rust. The default build (`make`) needs only `cargo` and `make`.

Rule of the port: the Rust binaries must leave **the same bytes** as the Pascal
binaries: exit code, `.err`, every output file and the console text. Where this does
not hold, the case is listed below under "Deviations".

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

The full MML runs were made on 54bb49b. `main` differs from it only in `test.sh`,
documentation and one file that was not compiled.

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

### Speed and memory (pure Pascal vs Rust, 2026-12-14)

Same `MIZFILES`, one process per physical core, best of two runs, 13 MML articles:

| | Pascal (official build, no `-O`) | Pascal with `-O3` | Rust |
|---|---:|---:|---:|
| `verifier`, sum | 140.6 s | 119.5 s | 54.4 s |
| Rust faster by | 2.6× (2.2–3.4×) | 2.2× (1.8–2.9×) | |
| `makeenv`, sum | 2.75 s | | 0.82 s (3.3×) |
| Peak memory | 70–229 MB | 70–229 MB | 12–24 MB |

The full chktest takes about 65 000 s of CPU in Rust (about 70 min on 16 jobs),
against about 258 000 s in Pascal (3.8×, measured against the pure Pascal chktest).

Comparisons with `newbuild14` or `newbuild17` show no speed-up, because those
binaries already run the Rust modules.

The golden masters are not in the repository (several GB). The SHA-256 manifests in
`tests/manifests/` pin them.

## Deviations from Pascal

`PASCAL_QUIRKS.md` lists the Pascal bugs and quirks found during the port:

1. **Reproduced** (about 270 entries). Pascal behaviour that looks wrong but is
   observable on real input, e.g. lost messages, off-by-one indices or FPC output
   buffering. Rust does the same. Fixing one must be done in both implementations.
2. **Not reproduced, unreachable on MML** (about 60 entries). Run-time errors,
   assertion failures, nil dereferences and missing range checks. In Pascal these end
   in `RunError`, a crash or silent garbage. In Rust they end in a panic, or the
   value is 0 or `None`. No MML article reaches them.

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
     `tests/r6tools/check.sh golden` therefore reports exactly one difference, this
     case, and that result is expected. The fast subset (`./test.sh`) does not
     contain it.
   - To fix it: make Pascal deterministic (a bounds check, or arrays as large as the
     maximum), then record the golden case again.

Each "Not reproduced" section of `PASCAL_QUIRKS.md` names its cases one by one.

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
- `./test.sh` skips a golden subset whose inputs are missing. It then prints
  `SKIPPED (...)` and the run still passes, so read the summary lines. The inputs
  are made by `tests/envtools/prepare_inputs.sh` and `tests/r6tools/prepare_inputs.sh`.
  Both scripts expect the harness layout (`/harness/...`). On another machine pass
  the paths through `ART_INPUTS`, `MIZFILES` and `PT_INPUTS`, or link
  `work/env_inputs` and `work/r6_inputs` to ready copies.
- `tests/envtools/expected/` was recorded on 2026-12-14 with the hybrid
  `work/oracle/newbuild17/bin` (`check.sh --update`). Against pure Pascal one of its
  190 cases differs (deviation 4).

## Reproducing

```
make                                   # Rust binaries into bin/
./test.sh                              # fast checks; look for SKIPPED lines
PAS=<pure Pascal bin> MIZFILES=<mizfiles> tests/pascal/compare.sh xboole_1 funct_1
tests/mml/run_verifier.sh              # full MML, file-level golden
tests/mml/run_chktest.sh               # full MML, record-level golden (about 70 min on 16 jobs)
BIN=bin tests/envtools/check.sh golden
BIN=bin tests/r6tools/check.sh golden  # expect 1 difference: lisppars/edge.empty_prf
```

A pure Pascal build: check out ed8e3ea into a separate directory and run `make`
there (needs `fpc`).

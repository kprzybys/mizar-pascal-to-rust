# Verification of the Rust port

Status (2026-12-14): every program of the Mizar 8.2.1 system that this fork builds
is in Rust. The default build (`make`) needs only `cargo` and `make`. The Pascal
sources stay in the history; the tag `pascal-last` (b44bd70) is the last commit with
the Pascal build. `make pascal-ref` rebuilds the Pascal oracle from that tag, and
`fpc` is needed only for that.

Rule of the port: the Rust binaries must leave **the same bytes** as the Pascal
binaries (exit code, `.err`, every output file, console text) on the whole MML and on
the edge cases. Where this does not hold, the case is listed below under
"Deviations".

## Evidence

All runs compare the Rust binaries with the golden masters recorded from the Pascal
oracle (FPC 3.2.2 builds of `pascal-last`). The full runs were made on commit 54bb49b
(the first fpc-free build). 60774c5 (the merge into `main`) differs from it only in
`test.sh` and the documentation.

| Check | Scope | Result | Commit |
|---|---|---|---|
| Verifier, full MML (`tests/mml/run_verifier.sh`) | 1522 articles, 50 770 files | 0 differences | 54bb49b |
| chktest, full MML (`tests/mml/run_chktest.sh`) | 1521 articles, 7 103 640 records | 0 differences (fail→ok 0, ok→fail 0, codes 0, missing 0) | 54bb49b |
| Articles with errors (F3) | 1862 inputs, sums, counts, `.err` files | 0 differences (335 non-zero exit codes, same as Pascal) | 54bb49b |
| Environment and vocabulary tools (R4 golden) | envget 1931, irrvoc 1937, irrths 1952, tokenizer 1931, findvoc 1689, listvoc 1283, checkvoc 1282 cases | all equal | r4 branch |
| R6 tools (R6 golden, `tests/r6tools`) | 9928 cases, 27 744 files | all equal except `lisppars` `edge.empty_prf` (see below) | r4 branch |
| `./test.sh` (unit, characterization and fast golden subsets) | addtools 449, envtools 190, numbers 15 641 calls, parsertools 268, r6tools 213, review 285, scanner 17, wsm 147 | all pass | 60774c5 |
| Pascal oracle rebuilt by `make pascal-ref` | 41 binaries | byte-identical to the recorded oracle | 54bb49b |
| Clean clone in an image without `fpc` | `make`, `./test.sh` | builds, tests pass | 60774c5 |

Speed: the full chktest takes about 65 000 s of CPU in Rust (about 70 min on 16 jobs), against about 258 000 s in Pascal.

The golden masters themselves are not in the repository (several GB). They are pinned by
the SHA-256 manifests in `tests/manifests/` and can be recorded again with
`make pascal-ref` and the `--update`/`golden` modes of the `check.sh` scripts.

## Deviations from Pascal

`PASCAL_QUIRKS.md` lists every Pascal bug or quirk found during the port. There are three kinds:

1. **Reproduced** (about 270 entries). Pascal behaviour that looks wrong but is
   observable on real input, e.g. lost messages, off-by-one indices or FPC output
   buffering. Rust does the same so that the golden masters stay byte-equal. Fixing
   one changes the goldens, so it must be fixed in both implementations together.
2. **Not reproduced, unreachable on MML** (about 60 entries). Run-time errors,
   assertion failures, nil dereferences and missing range checks. In Pascal these end
   in `RunError`, a crash or silent garbage. In Rust they end in a panic, or the value
   is 0 or `None`. No MML article and no golden case reaches them.
3. **Not reproduced, reachable: `lisppars` with an empty `.prf`** (golden case
   `lisppars/edge.empty_prf`). It is the only case in all the golden masters where
   Rust and Pascal differ.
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
- Until 2026-12-14 the fast envtools subset had no `tests/envtools/expected/`. In
  clean clones the subset was skipped, because its inputs were missing. The expected
  files are now recorded from the Pascal oracle (`work/oracle/newbuild17/bin`,
  FPC 3.2.2) with `check.sh --update`, and Rust matches all 190 cases.

## Reproducing

```
make                      # Rust binaries into bin/
./test.sh                 # fast checks; look for SKIPPED lines
make pascal-ref           # Pascal oracle from the tag pascal-last (needs fpc)
tests/mml/run_verifier.sh # full MML, file-level golden
tests/mml/run_chktest.sh  # full MML, record-level golden (about 70 min on 16 jobs)
BIN=bin tests/envtools/check.sh golden
BIN=bin tests/r6tools/check.sh golden   # expect 1 difference: lisppars/edge.empty_prf
```

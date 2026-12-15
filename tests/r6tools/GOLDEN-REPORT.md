# R6.0 - golden master for the last 7 Pascal programs

Branch `r6-tests`. Harness `tests/r6tools/` (INTERFACE.md, gen_cases.py,
prepare_inputs.sh, run_cases.sh, check.sh, README.md); runner
`tests/review/runner.py` extended with the input source kind `r6` and a
`write` setup step. Oracle: `work/oracle/newbuild17/bin`, `MIZFILES=work/mizfiles`.

## Result

- Golden: `work/r6_golden` (not committed; pinned by
  `tests/manifests/r6_golden.sha256`, 27745 files). 9928 cases.
- Determinism: the golden was run twice (`work/r6_golden`,
  `work/r6_golden2`) and
  `python3 -I tests/review/compare.py work/r6_golden work/r6_golden2`
  reports `compared 27744 files: 0 cases/files differ, 0 timeouts excluded`.
- Time: 50 s wall for the whole golden with 10 parallel shards; 213.6 s of
  tool wall time in total (15610 tool steps), the slowest single step 0.27 s.
  No timeouts.
- Tracked fast subset: `tests/r6tools/expected` (213 cases, 3.6 MB);
  `check.sh fast` OK against the oracle.
- `check.sh golden` (a third full run through the documented path) also
  reports 0 differences.

Case sets: `art` 9410 (each of the 1882 articles: msplit, createvd,
lisppars, replthls and the clrenv chain msplit -> commextr -> createvd ->
mglue), `opts` 195 (option/placement/extension/environment-argument
matrix), `edge` 150 (argument, environment and input-file errors), `lib` 173
(constr library references, `-f`, argument errors).

## Per tool

`rc<>0` = cases with a non-zero exit code; `.err` = cases with a non-empty
`.err`; `out` = cases with a created/changed non-empty output file of any
kind (from `files.txt`); `stdout` = cases whose last step printed more than
the banner. Wall time is the sum over the tool's steps.

| tool | cases | rc<>0 | .err | out | stdout | wall s |
|---|---:|---:|---:|---:|---:|---:|
| constr | 173 | 41 | 0 | 14 | 172 | 1.9 |
| replthls | 1972 | 331 | 313 | 1955 | 56 | 48.2 |
| lisppars | 1969 | 334 | 315 | 1950 | 358 | 48.9 |
| msplit | 1941 | 20 | 0 | 1921 | 10 | 19.4 |
| commextr | 31 | 14 | 0 | 16 | 12 | 0.5 |
| mglue | 33 | 17 | 0 | 20 | 12 | 0.5 |
| createvd | 1927 | 21 | 0 | 1906 | 1926 | 19.3 |
| chain (4 tools) | 1882 | 0 | 0 | 1882 | 0 | 74.9 |

Every tool has a counted number of non-vacuous cases: no tool depends on the
banner alone. The `art` sweep replthls cases keep only `.err` (the `.edt` is
hash-compared and its line count is in `summary.tsv`); the fast subset keeps
the `.edt` content.

Notable recorded behaviour:

- lisppars and replthls fail on the same 301 articles of the sample
  (parse/check errors, codes 321, 395, 396, 330, 391, 308, 340, 370, 200,
  300, ...), replthls additionally has RC 20 (missing `replthls.doc`, 11
  cases) and 217 (missing `.prf`, read-only `.evl`, empty argument).
- constr: RC 2 (bad parameters, 17), 1 (mml.ini/IO, 10), 98 (garbage local
  `prel` file, 6), 99 (short `.sgl`, 5), 217 (empty article name segfault,
  3).
- msplit: RC 2 (`x.miz` is a directory / `mizar.dct` is a directory), 217
  (empty argument), 1 otherwise.
- commextr/mglue/createvd: RC 1 for missing inputs, 217 for I/O exceptions
  (`.evd`/`.tpr`/`.cmm` a directory or read-only, empty argument), 98 for an
  empty/garbage `.evl`.
- The chain reconstruction of `.miz` is exact for most articles, but
  `createvd` re-wraps the environment directives at 79 columns, so 171 of
  1882 reconstructed `.miz` differ from the input (recorded as changed
  files).

## What is NOT covered and why

- replthls documents that do not end with a `;` line, and empty documents:
  `ReadInputFile` loops forever at EOF. Not usable as golden cases (they
  would only be timeouts); documented in INTERFACE.md.
- pueue-based distribution: pueue is not available in this container;
  `run_cases.sh` shards with at most 10 parallel `runner.py` processes
  instead.
- constr: 10 sampled articles x kinds, not every MML library reference
  (1525 articles x kinds would add no new code paths, only volume); `.sgl`
  input: one real file (`work/pt_inputs/ae_bciideal.sgl`) plus synthetic
  ones, not all 150 pt_inputs `.sgl` files.
- Only `MIZFILES=work/mizfiles` (MML 5.106, Mizar 8.2.1) is used; other
  MML versions are not covered. The mml.ini incompatibility path is covered
  with a synthetic bad mml.ini.
- Windows-only behaviour and the WINDOWS scripts are out of scope
  (docs/PORTING_HISTORY.md); `remflags` is not one of the seven programs.
- The `.lsp`, `.cmm`, `.evd`, `.tpr` contents of the art sweep are compared
  by sha256 in `files.txt`, not stored (only in the fast subset for `.edt`);
  this keeps the golden at ~200 MB while still checking them byte for byte.

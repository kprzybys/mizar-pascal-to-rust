# XML processors: interface (step R5.0 of docs/PORTING_HISTORY.md)

Tools: `wsmparser` (base/wsmparser.dpr), `msmprocessor` and `esmprocessor` (base/msmprocessor.dpr,
esmprocessor = the same program with `mstate`). Pascal reference: work/oracle/newbuild17/bin.
Goldens: work/wsm_golden (manifest tests/manifests/wsm_golden.sha256), quick subset
tests/wsm/expected (`check.sh`, run by ./test.sh). Rust: rust/mizar-parser/src/wsm_printer.rs
(Print_WSMizArticle, Print_MSMizArticle), bins in rust/mizar-kernel/src/bin.

## What they do

| Tool | Reads | Passes (console) | Writes |
|------|-------|------------------|--------|
| wsmparser | `<art>.miz`, `<env>.dct`, `<env>.prf` | `Parser` (ParseArticle as in the verifier, no `.frx`/`.par`/`.ref`) | `<art>.wsx`, `<art>.idx`, `<art>.wsm` (Print_WSMizArticle of the `.wsx`, also after syntax errors), `.err` |
| msmprocessor | `<art>.wsx` (FileExam), `<env>.frx` (FileExam, LoadFormats without Done), `<art>.idx`, `<env>.dct` | `First Identyfication` (the verifier's MSM pass), `Printing` | `<art>.msx`, `<art>.msm` (Print_MSMizArticle), `.err` |
| esmprocessor | as msmprocessor, but FileExam/`Processing:` on `<art>.msm` (must exist, content unused) | as msmprocessor | as msmprocessor |

`.wsm`/`.msm` are Mizar-like text: one statement per line, every token followed by a space,
`(`…`)` around every binary formula/infix term, blocks indented by 2. In `.msm` labels are
`L<serial>:`, local references `L<nr>`, variables and private symbols `<letter><serial>`
(X R B C D F H P S by kind: free, reserved, bound, constant, defconstant, schematic functor,
private functor, schematic predicate, private predicate); the linkage `then` is dropped.

## Command line

`tool [-options] article [environ]` (GetArticleName/GetEnvironName/GetOptions as in the
verifier). No arguments: banner + `****  Empty Parameter List ? ****`, RC 2. Only options:
`Processing: .wsx` (`.miz`, `.msm`), `Can't open`, RC 1. Empty argument: access violation, RC 217.
`-q`: no progress lines, `[line]` printed by FinishPass. `-s`: `Stopped on first error`, RC 1.

## Exit codes and failures (edge set)

- RC 1: any error in `.err` (parser errors for wsmparser; MSM errors for msm/esmprocessor),
  missing `.miz`/`.dct` (wsmparser), `.wsx`/`.frx` (msmprocessor), `.msm` (esmprocessor).
- RC 98 (`Internal Error`): empty or garbage `.frx`/`.wsx`, truncated `.wsx`.
- RC 101 (`Disk write error`): wsmparser when `.wsx`/`.idx` cannot be written.
- RC 2 (`I/O error / File not found`): wsmparser without `.prf`.
- RC 217 (`Segmentation fault` + FPC backtrace on stderr): missing `.idx`/`.dct` for msm/esm,
  missing `.wsx` for esmprocessor, `.msx`/`.msm`/`.wsm` a directory, read-only directory
  without an existing output file.

## Harness

`gen_cases.py` (sets chain, mutants, opts, edge, golden, fast), `run_cases.sh` (pueue group r5,
≤11 shards), runner tests/review/runner.py (src `parse` = work/parse_inputs, `arthash`, `keep`),
`check.sh [fast|golden]`, comparison tests/review/compare.py. Every step's new/changed files are
recorded by sha256 in `files.txt`; `.err` (and in the fast set `.wsm`/`.msm`) kept as files.

# Parser-based tools: interface (step R3.0 of docs/PORTING_HISTORY.md)

Tools: `absedt`, `chklab`, `inacc` (usrtools/*.dpr with absact, irlabact, inaccact.pas),
`refrem`, `renthlab`, `dellink`, `unhereby` (libtools/*.dpr; refrem with rpremact.pas,
renthlab with edt_han.pas and labelact.pas). `replthls` is out of scope. Pascal reference:
work/oracle/newbuild17/bin. Goldens: work/pt_golden (manifest tests/manifests/pt_golden.sha256),
quick subset tests/parsertools/expected (`check.sh`, run by ./test.sh).

All of them except unhereby run only the parser (no MSM, analyser or checker) with their own
BlockObj/ItemObj descendants (no parseraddition). The virtuals they override are the hooks of
rust/mizar-parser/src/hooks.rs. unhereby runs only the scanner.

## Command line

`tool [-options] article [environ]`, parsed by `GetArticleName`, `GetEnvironName`,
`GetOptions` as for the review tools (tests/review/INTERFACE.md): `.miz` added if there is
no extension, letters/digits/`_` only (else message box, RC 1), options `-q p a c l s u x`
anywhere, an unknown letter ends the parsing of that argument (`-zq`: q ignored).
Only `-l` (long lines) and `-x` (axioms) change the parse; `-q` drops the `[line]` progress
counters; `-s` stops at the first error.

- No arguments: banner + `****  Empty Parameter List ? ****`. RC 2 for dellink (explicit
  `if paramcount<1 then EmptyParameterList`), RC 1 for the others (`Can't open ' .miz '`).
- `environ`: base name of `.dct` (`.prf` for absedt); `.idx` is written under the article name.

## Inputs

| Tool | Read | Notes |
|------|------|-------|
| all | `<art>.miz`, `<env>.dct` | missing `.dct`: `Can't open`, RC 1; missing `.miz`: RC 1 |
| all but absedt, unhereby | `<env>.prf` (scanner) | not checked by FileExam: missing → unhandled I/O error, RC 217, `.err` line with 1217 |
| absedt | `<env>.prf` | `FileExam`: missing → `Can't open`, RC 1 |
| refrem | `<art>.$er` (the `.err` of relprem/chkrprem copied by the user, codes 602/603) | read before anything else; empty or missing: silent `halt` (RC 0, only `.err` written, no `.edt`); non-numeric content: Segmentation fault, RC 217; a 603 at a justification without link: `**** Wrong error numer **** / Linkage expected` (sic), `.edt` stored so far, RC 1; a 602 where 603 is expected: `**** Wrong error number, **** / Error #602 expected`, RC 1; an extra error after the last justification (`99999 1 602`): silently ignored, RC 0 (the `There are some unused errors` message did not appear in any case) |
| renthlab | (`auxlabs.doc`) | labelact's InitAuxiliaryLabels/SaveAuxiliaryLabels/GenAuxiliaryLabel are never called: `auxlabs.doc` is neither read nor written; output identical with and without it (cases `*.aux`, `edge.aux_bad`, `edge.aux_dir`) |
| all | `MIZFILES` | not needed to parse; unset: still RC 1 at the start (mml.ini lookup in InitExitProc/banner) |

## Outputs (files in the current directory = the article's directory)

| Tool | Writes | `.err` codes |
|------|--------|--------------|
| absedt | `<art>.edt` always (abstract edit script), `<art>.ali` always, `.err`, `<env>.idx` | parser errors only |
| chklab | `.edt` only if irrelevant labels (gEDT), `.err`, `.idx`; console `**** One Irrelevant Label Found ****` / `**** n Irrelevant Labels Found ****`; `ErrorNbr` reduced by their number (RC 0 if only 601) | 601 (irrelevant label), 144 |
| inacc | `.edt` only if inaccessible items (SaveEdtFile), `.err`, `.idx`; an empty `writeln` then `**** One/n Inaccessible Item(s) Found ****`, `... Linkage(s) ...`; `ErrorNbr` reduced by `2*items+links` | 610/611 (item start/end), 612/613 (`consider ... such that` with unused labels), 603 (link) |
| refrem | `.edt` (StoreEDT) when it gets past the `.$er` check, `.err`; FinishDrawing twice | parser errors only |
| renthlab | `.edt` only if a `Th/Def/Lm/A` label is renumbered (gEDT.Count>0), `.err`, `.idx` | 144 |
| dellink | `.edt` always (opened in the main block's Init: `d…`/`i by R<n>`, `hence` → `thus`), `.err`, `.idx`; no DrawErrorsMsg | parser errors only |
| unhereby | `.edt` always (`d L C-5 L C` / `ithus now` per `hereby`), `.err`, `.idx`; banner `hereby -> thus now, Mizar Ver. …`; RC 1 when it found a `hereby` (error 705 counts) | 705 (one per hereby) |

No tool changes `<art>.miz` (the harness records its sha256 after the run). The `.edt` files
are applied later by `edtfile` (scripts revedt). An old `.err`/`.edt` is overwritten when the
tool gets to write it (unhereby/refrem may leave a stale `.edt` if they stop before).
Read-only directory or `.err` a directory: `Can't open errors file`, RC 1.

## Harness

`prepare_inputs.sh` (work/pt_inputs: copy of work/rev_inputs + label mutants `lb_*` of
`gen_mutants.py` + `.rpe`/`.cpe` = Pascal relprem/chkrprem `.err`), `gen_cases.py` (sets opts,
mutants, edge, sample, golden, fast), `run_cases.sh` (pueue group r3, ≤11 shards), runner
tests/review/runner.py (src `pt`, `arthash`), `check.sh [fast|golden]`, comparison
tests/review/compare.py.

Non-empty outputs in work/pt_golden (cases with .err / .edt, sets opts+mutants+edge+sample):
absedt 342: 32/328, chklab 342: 153/138, inacc 342: 59/27, refrem 357: 53/77,
renthlab 671: 180/641, dellink 342: 34/330, unhereby 342: 134/127.

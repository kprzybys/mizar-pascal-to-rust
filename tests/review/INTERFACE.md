# Review tools: interface (step R1.0 of docs/PORTING_HISTORY.md)

Tools: `relprem` (usrtools/relprem.dpr), `chkrprem`, `relinfer`, `reliters`, `trivdemo`
(libtools/*.dpr). Pascal reference: work/oracle/newbuild17/bin. Everything below was observed
on that build (goldens: work/rev_golden_opts, work/rev_golden_full, tests/review/expected).

## Command line

`tool [-options] article [environ]`. Parsed by `GetArticleName`, `GetEnvironName` and
`GetOptions` (base/mconsole.pas) in this order:

- `article`: the first non-option argument; `.miz` is added if no extension (`ART.miz` works).
  Only letters, digits and `_` allowed. Otherwise the message box
  `Only letters, numbers and _ allowed in Mizar file names` with RC 1 (`a-b`, `x.y.z`). The name
  may have a directory part (`sub/ART`). The files go to that directory and the case is
  respected (`XBOOLE_0` gives `Can't open ' XBOOLE_0.miz '`, RC 1).
- `environ`: the second non-option argument, the base name of the environment files. Default:
  the article. Quirk: the parser writes `<environ>.frx/.idx` but the later passes still open
  the article's names. The ReviewArticle tools then stop with `I/O error / Disk write error`,
  RC 101, `.err` = `1 1 1101`. trivdemo raises an unhandled `EInOutError` (stderr dump),
  prints `Segmentation fault`, RC 217, `.err` line with 1217.
- options: `-` followed by letters q p a c l s u x. Options may come before or after the name
  (`ART -q` = `-q ART`). Quirk: an unknown letter ends the parsing of that argument, so in
  `-zq` the `q` is ignored (`-qz` still sets q).
  - `-q` quiet: only the pass names (`Parser`, `MSM`, `Analyser`, `Checker`) and the
    summary are printed, without the `[line]` progress counters.
  - `-s` stop on the first error: the `.err` has one line, and the console prints
    `**** Stopped on first error ****`.
  - `-l` (long lines), `-u`, `-x`: accepted with no visible effect on these tools in the matrix.
  - `-p`, `-a`, `-c`: parsed, but ReviewArticle ignores them (output = no option).
- No arguments: banner plus `****  Empty Parameter List ? ****`, RC 2. Only options (`-q`):
  `Can't open ' .miz '`, RC 1, no files written.

## Environment and inputs

- `MIZFILES`: needed for `mml.ini` and `prel/`. Unset or empty: the tool looks in its own
  binary directory (`Can't open ' $BIN/mml.ini '`); a missing directory: `Can't open
  ' <dir>/mml.ini '`; `File not found` box, RC 1, and no banner (mml.ini is read first).
- Inputs: `<art>.miz` plus the environment made by makeenv (accom): .dct .frm .prf .atr .cho .dfs
  .dfe .dfx .ecl .eid .eno .epr .erd .ere .sgl .vcl .eth .esh.
  - A missing .dct/.frm/.atr/.ecl/.eno/.ere gives `Can't open ' <art>.<ext> '` in the
    parser or analyser, RC 1, and an empty .err.
  - A missing .prf gives `I/O error / File not found`, RC 2 (trivdemo: RC 217), `.err`
    `1 1 1002`.
  - A missing .dfs gives error 55.
  - A missing .eth gives error 190 (reliters: none).
  - A missing .cho/.dfe/.dfx/.eid/.epr/.erd/.esh/.sgl/.vcl: the run is normal (except
    relprem without .dfx: error 4).
- A missing `.miz` gives `Can't open ' <art>.miz '`, RC 1, no files written.
- An empty `.miz` gives error 213, RC 1.

## Outputs

- Files written (same set for all five tools): `.err .frx .idx .msx .par .ref .wsx .xml`.
  `.frx/.wsx` come from the parser bridge, `.msx` from MSM, `.par/.ref/.xml` from the
  analyser. All of them are identical across the five tools on one input. Only `.err` differs.
  An old `.err` is overwritten. If `.err` cannot be created (read-only directory, `.err` is a
  directory), the console shows `Can't open errors file '<art>.err' for writing`, RC 1.
- `.err` lines are `line col code`, in source order (not sorted). Tool codes:
  - relprem, chkrprem: 602 (irrelevant reference) / 603 (irrelevant `then` link).
    chkrprem checks from the right-hand side.
  - relinfer: 604 (irrelevant inference) / 605 (`then` could be removed).
  - reliters: 746 (an iterative step is unnecessary).
  - trivdemo: 607 (trivial proof).

  Parser and analyser errors (e.g. 140/144/330) go to the same `.err`. The checker phase
  then still runs, and the tools report on the rest of the text.
- `.edt`: never written. trivdemo is built without `TRIVDEMO`, so 0 `.edt` in all goldens.
- Console (stdout only, stderr is empty except for FPC exception dumps):
  - banner (tool name, `Mizar Ver. 8.2.01 (Linux/FPC)`, copyright);
  - `Processing: <art>.miz`;
  - one line per pass; without `-q` followed by `\r`-separated `Pass [ line]` counters
    (trivdemo: `Proofs   [ line *errors]`);
  - `**** N errors detected` / `**** 1 error detected`, or nothing when there are no errors.
- No pass times are printed, and there is no verifier exit procedure.
- RC: 0 if there are no errors, 1 if ErrorNbr > 0 or on a start-up error, 2 when there are no
  parameters, FPC run-time codes on I/O errors (101, 2), 217 on an unhandled exception
  (trivdemo). SIGINT/SIGTERM is caught by Mizar's handler (error 1255). The harness kills
  timeouts with SIGKILL.

## Harness

`gen_mutants.py` / `prepare_inputs.sh` make the inputs (work/rev_inputs).
`gen_cases.py` (case sets), `runner.py` (one directory per case; records console, RC and
file changes with sha256), `run_cases.sh` (pueue), `compare.py`, and `check.sh`
(fast / golden / full). Manifests: tests/manifests/rev_golden_{opts,full}.sha256.

## Golden facts (Pascal newbuild17)

- `-q` on the 150 sample (anproj_2 left out: relinfer and trivdemo > 1800 s, see
  `sample_excluded.txt`): relprem and chkrprem report nothing on any MML article.
  relinfer reports on 129 of them, reliters on 77, trivdemo on 10.
- Cost: the five tools together take 2-130x the verifier time (median about 7x). The
  reduced list `rev_full_list.txt` is the 648 cheapest MML articles (verifier time
  < 4.51 s), an estimated 6.0 CPU-h (`choose_n.py`, work/rev_timing.tsv).
- In the `File not found` box the padding depends on the path length; compare.py masks it.

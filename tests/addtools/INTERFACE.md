# Interface of the addtools (step R2.0 of `docs/PORTING_HISTORY.md`)

What a port of `errflag`, `addfmsg`, `remflags`, `chkerr`, `edtfile` (with the unit
`libtools/edt_han.pas`) and `prune` must reproduce, as observed on the Pascal programs
in `work/oracle/newbuild17/bin` (FPC 3.2.2, `-Sdg`, so `string` is AnsiString). Every
statement below is pinned by a case of the golden master (`gen_cases.py`); when this
text and the golden disagree, the golden wins.

## Common behaviour

- **Article name**: `GetMizFileName(ext)` (base/mizenv.pas) takes the first argument
  that does not start with `-`, splits off its extension (default `ext`), and checks
  the base name with `IsMMLIdentifier`; a bad name prints
  `Only letters, numbers and _ allowed` and exits with RC 1. `errflag` uses
  `GetFileExtName(1, '.miz')` instead: argument 1, any extension, and no identifier check.
- **Empty argument** (`''`): `errflag`/`addfmsg` treat it as the name `` and work on
  `.miz`/`.err`. `chkerr ''` and `prune a ''` index an empty string, which is an access
  violation (RC 217). If every argument starts with `-`, `chkerr` uses `.err`.
- **FPC run-time errors** go to stderr as
  `An unhandled exception occurred at $<16 hex>:` + exception class and message +
  a back trace, with RC 217. The addresses are specific to the binary; compare.py masks them.
  Seen: `EInOutError: Invalid input` (an `.err` that is not numeric), `Access denied`
  (a read-only directory), `EAccessViolation`, and `**** Segmentation fault ****` (edtfile).
- **Unflushed output**: FPC does not flush user text files at `halt` or on a crash, so a
  tool that stops early leaves an empty target (`.$-$`).
- **Line ends**: input is read with FPC `readln`, so LF, CRLF and CR all end a line.
  Output is LF. A missing final newline gets added. A `^Z` byte is ordinary data.
  The CR, CRLF and `^Z` cases are in the golden; the exact behaviour was not analysed further.
- **Console**: `DrawMizarScreen`/`DrawMessage` (base/mconsole.pas) write to stdout.
  `Noise` is `^G^G^G`. A message box is padded to its longest line, so its width
  depends on path lengths: compare.py masks the padding and the byte counts of any log
  that has a box.
- No tool reads stdin. Only `edtfile` reads the environment: `MIZFILES`.

## Per tool

| Tool | Arguments | Reads | Writes / renames / deletes | RC and console |
|------|-----------|-------|----------------------------|----------------|
| `errflag` | `errflag name[.ext]` (default `.miz`) | `name.ext`, `name.err` (`line col code` triples, read with `readln` of integers, so numbers may span lines; at most 5000) | always rewrites `name.$$$`. If the `.err` had errors or the source had `::>` lines, it deletes `name.ext` and renames `.$$$` to it; otherwise it deletes `.$$$` | 0 silent. No argument: Noise, screen, `Syntax:  errflag  filename`, RC 1. Missing source: `^GCan't open name.ext`, RC 2. Missing `.err`: RC 2, silent |
| `addfmsg` | exactly 2: `addfmsg name msgfile` (it reads `msgfile.msg`, mizf passes `$MIZFILES/mizar`) | `name.err` (the first 3000 entries; codes 1..9999 count), `msgfile.msg` | appends to `name.miz` (if the `.err` has at least one entry) | 0 (silent when the `.err` is empty). Wrong arg count: Noise, screen, `Syntax:  addfmsg ArticleName ErrorsExplanationFileName`, RC 1. `^GCan't open name.err` / `name.miz` / `msgfile.msg`: RC 1 |
| `remflags` | `remflags file` (`GetMizFileName('')`: no default extension, so `remflags a` opens `a`) | `file` | writes `base.$$$` without the lines that start with `::>`; if any were dropped it deletes `file` and renames `.$$$` to it, otherwise it deletes `.$$$` | 0. No argument: Noise, screen, `Syntax:  remflags  articlename`, RC 1. `^GCan't open base` (without the extension): RC 2 |
| `chkerr` | `chkerr name` | `name.err` | nothing | RC 0 if `.err` is empty or whitespace only, 1 if it has content, 1 with no argument, 2 with `^G^GCan't open name.err` |
| `edtfile` | `edtfile name [-c] [-79]` (each option is recognised as argument 2 or 3 only, exact spelling) | `$MIZFILES/mml.ini` (librenv version check; without MIZFILES the exe directory), `name.miz`, `name.edt` | `name.$-$` (the edited article) and an empty `name.ptr`. With `-c` and an empty `.edt`, nothing is written | screen `Editor`, `name.miz => name.$-$`, RC 0. No argument: syntax line, RC 1. `Bug Instruction: N` box: RC 1, `.$-$` left empty. Missing files: `File not found` box (`_Halt_`). MML version mismatch: `incompatible` box |
| `prune` | `prune name [-[lc]]` (the options are argument 2, or 3 if 2 does not start with `-`; `l` = drop empty lines, `c` = drop `::` comments) | `name.miz` | always writes `name.$-$` | header `Pruner,  Version 2.0`, `name.miz => name.$-$`. RC 0 if anything was pruned, 1 if not (the `.$-$` is still written). No argument: syntax, RC 2 |

### edtfile commands (`.edt`, one per line)

`g L C` copy up to position L,C; `G n` copy n lines; `s L C` skip to L,C; `D n` skip
n lines; `i text` insert text; `l text` insert text and end the line; `L n` end the
line, then write n-1 blank lines **to stdout** (not to the target; a Pascal bug that
the port must keep); `d L1 C1 L2 C2 [buf]` copy to L1,C1, then delete up to L2,C2
(into buffer `buf` if given); `b L1 C1 L2 C2 buf` copy the range into a buffer; `x buf`
insert a buffer. Any other letter, a position before the current one, a count <= 0 or
unreadable numbers: `Bug Instruction: N`. After the commands, the rest of the source
is copied. Without `-79` (the default `gForceShortLines`), a line is broken before an
insertion that would reach `MaxLineLength`; `-79` turns that off. Lines written by
`PrintLine` are trimmed on the right, but the copied tail lines are not.

## Quirks found (keep them in the port, and list them in PASCAL_QUIRKS.md)

- **prune**
  - A line of only spaces, or (with `-c`) a line that is only a comment, empties `Line`.
    `Line[length(Line)]` is then read at index 0: access violation, RC 217, empty `.$-$`.
    5 MML articles hit this.
  - It trims only spaces, not tabs.
  - Trailing blank lines are dropped even without `-l`.
- **errflag**
  - Line numbers count the existing `::>` lines, which are dropped on output. Running
    it twice on the same `.err` therefore shifts the flags.
  - An `.err` line with 2 numbers (`1 2`) gives code 0, because `readln` of integers
    reads across newlines.
  - With more than 5000 errors, `Error[5000].Code := 499` is set after sorting.
  - A read-only directory gives `Access denied` (RC 217) even with no errors, because
    `.$$$` is always rewritten.
- **addfmsg**: an absent code gives `::> N:   ???`; an empty message gives `::> N:   ?`.
- **edtfile**
  - It needs `MIZFILES/mml.ini`.
  - A read-only directory gives a segmentation fault message plus `EInOutError`, RC 217.
- **remflags**: a read-only directory gives RC 217.

## Harness

- `gen_cases.py fast|full`: writes the cases as JSONL; the format is in its header.
- `runner.py`: runs the cases. Each case gets a fresh directory and a fixed environment
  (`PATH=/usr/bin:/bin`, `LC_ALL=C`, `MIZFILES`), with a 60 s timeout.
  - It writes `OUT/<tool>/<case>/log`: per step the argv, stdout, stderr (paths
    replaced by `$BIN`/`$MIZFILES`/`$CASE`/`$REPO`) and RC.
  - It writes `files.txt`: the files before, the `+`/`~`/`-` changes per step (sha256
    and size) and the final listing.
  - It copies the changed files into `files/<step>/`.
- `run_cases.sh` (`BIN`, `OUT`, `SET`): runs the cases as pueue tasks, in group
  `addtools` with at most 11 in parallel, and writes `OUT/summary.tsv`
  (tool, case, RCs, effect).
- `check.sh`: the fast set against `expected/`, or `check.sh full` against
  `work/addtools_golden`. `compare.py` does the comparison.
- `mizf` cases: the 1862 inputs of `chk_golden_err` (the `.err` files of
  `work/chk_golden_err_files`). Each runs `errflag; addfmsg $MIZFILES/mizar; errflag;
  addfmsg; remflags name.miz`, i.e. mizf's order, run twice, then the cleanup.

Case counts (full; "effect" = the article changed, or a target different from the
input was written, or the file was touched in the chain; for chkerr, RC 1):

| Tool | Cases | With effect |
|------|-------|-------------|
| errflag | 59 | 37 |
| addfmsg | 50 | 34 |
| remflags | 25 | 14 |
| chkerr | 23 | 12 |
| edtfile | 627 | 583 |
| prune | 185 | 151 |
| mizf chain | 1862 | 335 |
| total | 2831 | |

The fast set (449 cases, tracked output in `expected/`) is the synthetic cases without
the 1862 chain and without the MML articles.

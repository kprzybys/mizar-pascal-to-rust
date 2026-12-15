# R6 tools: interface (step R6.0 of docs/PORTING_HISTORY.md)

The last seven programs without a golden master, all Pascal in the oracle
`work/oracle/newbuild17/bin`:

| tool | source | units that matter here |
|---|---|---|
| `constr` | usrtools/constr.dpr | correl, inlibr, iocorrel, impobjs, schemhan, ref_han, envhan, librenv |
| `replthls` | libtools/replthls.dpr | ref_han, ref_unit, envhan, edt_han, parser, syntax, mscanner |
| `lisppars` | usrtools/lisppars.dpr | lispscan, parser, syntax, mscanner |
| `msplit` | addtools/msplit.dpr | mscanner |
| `commextr` | addtools/commextr.dpr | - |
| `mglue` | addtools/mglue.dpr | - |
| `createvd` | libtools/createvd.dpr | envhan, mscanner, mconsole |

Everything below was read from the `.dpr`/units and observed on the oracle
binaries (golden: `work/r6_golden`, tracked subset: `expected/`). The MML
version of the material is 8.2.1 (`MIZFILES=work/mizfiles`).

## Command line and environment (all tools)

All of them use `mizenv`/`librenv`, whose unit initialization runs before
`main`:

- `MIZFILES` (environment) is the MML directory, with a `/` appended. Unset or
  empty: the directory of the executable (`ParamStr(0)`) is used.
- `MIZFILES/mml.ini` is read and its `MizarReleaseNbr`/`MizarVersionNbr` are
  compared with the binary's 8/2. Missing file: `File not found` box and
  `Can't open '<dir>/mml.ini'`, RC 1, no banner. Different numbers (or garbage,
  which reads as -1): `Mizar System ver. 8.2.1 is incompatible with the MML
  version imported (x.y.z)` and `Please check <dir>/mml.ini`, RC 1, no banner.
  So every case needs a valid `MIZFILES`.
- Names are parsed by `GetMizFileName` (`GetArticleName` = `.miz`,
  `GetEnvironName` = the second non-option argument): the first argument not
  starting with `-`; an extension is split off (default given by the tool);
  only letters, digits and `_` are allowed, else
  `Only letters, numbers and _ allowed in Mizar file names`, RC 1. The name may
  contain a directory part. `FileExam('')` prints the hard-coded
  `Can't open ' .miz '` whatever extension the tool actually looks for.
- `GetOptions` (base/mconsole.pas) is called only by `msplit`, `lisppars` and
  `replthls`; it accepts `-` followed by letters q p a c l s u x, anywhere
  among the arguments; an unknown letter ends the parsing of that argument
  (`-zq`: q ignored; `-qz`: q set). `constr`, `commextr`, `mglue` and
  `createvd` do not parse options: a `-x` argument is skipped by the name
  search only.
- `OpenErrors` (msplit, lisppars, replthls: `<art>.err`; constr: `$err.err`)
  creates the error file; a read-only directory or a directory of that name
  gives `Can't open errors file '<name>' for writing`, RC 1.
- Console output goes to stdout; stderr is empty except for FPC exception
  dumps (unhandled EInOutError/EAccessViolation) followed by
  `**** Segmentation fault ****` and Mizar's internal-error handler.
- RC conventions: 0 success, 1 start-up/parse/IO error, 2 bad parameters,
  20/98/217/... tool specific (below).

## Per tool

### constr - FindTheConstr

`constr [-f CheckingArticleFileName] <LibrRef>`

- `<LibrRef>` = `Article[:[th|def|sch|exreg|funcreg|condreg] number]`. Without
  a kind the default is `th`; with a kind but no valid number it is
  `BadParameters`. Number 0 means "all of that kind" (`PrintAllConstructors`).
- Inputs: `MIZFILES/prel/<l>/<article>.{dco,the,sch,dcl}` chosen by the kind
  (`th`/`def`: `.the`; `sch`: `.sch`; clusters: `.dcl`; `.dco` always).
  `LibraryPath` first looks for `prel/<name><ext>` in the current directory,
  then `MIZFILES/prel/<first letter>/...`.
- `-f CheckingArticle`: reads `<CheckingArticle>.sgl` (MizInStream text: a
  count, then one article name per line). It filters the constructor lists
  printed ("with respect to <name>") and is attached or separate (`-fX`).
- Writes `$err.err` (erased on success) and `constr.log` (erased on success,
  left behind when the tool exits early).
- Quirks: empty article name (`:`, `:th 1`) is an `EAccessViolation`
  (segfault, RC 217) after `$err.err`/`constr.log` are created; a garbage
  local `prel/<a>.the` gives `**** Internal Error ****`, RC 98; `Can't find
  <a>.the,` exits with RC 0 (no error code); a number > 255 gives
  `Too big number` and `BadParameters` (RC 2); the article name is lowercased
  for the library path but uppercased in the output.

### replthls - It_changes_one_library_reference_by_a_list

`replthls [-options] article [environ]`

- Inputs: the article `.miz`, `.dct`, `.prf`; `replthls.doc` in the current
  directory (required - not a command-line argument, so it is easy to miss).
- `replthls.doc`: first line an option `add` or `replace` (any other word
  behaves like `add`); then any number of blocks: one old reference line, the
  new reference lines, and a line containing exactly `;`.
- Outputs: `<art>.edt` (for every simple justification: a `d<line> <c1> <line>
  <c2>` delete range, then `iby ` and the reference list when it is non-empty;
  written for all `by` justifications, matching or not), `<art>.err`,
  `<art>.idx` (parser), and the environment `<art>.evl` rewritten (new
  references are added to the theorems directive).
- Missing `replthls.doc`: two blank lines, `!!!  File replthls.doc does not
  exist  !!!`, empty `.edt` + `.err` `1 1 20`, RC 20.
- A document that does not end with a `;` line (or is empty) loops forever in
  `ReadInputFile`; such cases are not in the golden (documented here only).

### lisppars - LispPars

`lisppars [-options] article [environ]`

- Inputs: `.miz`, `.dct`, `.prf`.
- Outputs: `<art>.lsp` (one Lisp list per sentence), `<art>.err`, `<art>.idx`.
- Options `-q -l -s -p -a -c -u -x` are accepted; `-p/-a/-c` are ignored by
  this tool. `-s` stops on the first error.
- A parse error gives RC 1 and the usual `line col code` lines in `.err` (the
  MML sample has many such articles, e.g. the `mut_*` ones).

### msplit - MSplit

`msplit [-l] ArticleName`

- Inputs: `<art>.miz`, `MIZFILES/mizar.dct`.
- Outputs: `<art>.evd` (everything before the `begin` line), `<art>.tpr`
  (from `begin` to EOF), `<art>.err`.
- The first token must be `environ` (error 212) and a `begin` must follow
  (error 213). With errors: messages on stdout, `.err` created but empty, no
  `.evd`/`.tpr`, RC 1.

### commextr - CommentsExtract

`commextr ArticleName`

- Input: `<art>.evd`. Output: `<art>.cmm`, the lines that contain `::`
  starting at the first `::` (nothing else is written; no `.err`).
- Missing/unreadable `.evd`: `File not found` box, RC 1. A garbage `.evd`
  just gives an empty `.cmm`, RC 0.

### mglue - MGlue

`mglue ArticleName`

- Inputs: `<art>.evd`, `<art>.tpr`. Output: `<art>.miz` = the `.evd` up to the
  first `^Z` (per 57344-byte block) followed by the whole `.tpr` (the `^Z`
  truncation applies only to the `.evd`).
- No arguments: syntax, `Halt(1)`. Missing input: `File not found` box, RC 1.
- In the chain `msplit -> commextr -> createvd -> mglue` the reconstructed
  `.miz` is byte-identical to the input for most articles, but differs for
  171 of the 1882: `createvd` re-wraps the environment directives at 79
  columns (the original may be wrapped differently), and the `^Z`
  truncation of the `.evd` also applies. The runner records those `.miz`
  as changed, so the chain's whitespace behaviour is part of the golden.

### createvd - CreateEvd

`createvd article [environ]`

- Inputs: `<environ>.evl` (default: the article) and, if present,
  `<art>.cmm`. Output: `<art>.evd`: the `.cmm` lines, a blank line,
  `environ`, then the directives of the environment (each line wrapped at 79
  columns), and a blank line.
- No options are parsed (`-q` is just skipped by the name search).
- Missing `.evl`: `Can't open ' .miz '` (empty name) or the `File not found`
  box, RC 1. An empty or garbage `.evl` is accepted silently (the directives
  are simply empty), RC 0.

## Harness

- `prepare_inputs.sh`: `work/r6_inputs` = `.miz .dct .prf .evl` of all 1882
  articles of `work/env_inputs/art`, `articles.txt`, `lib_cases.txt`
  (which articles have `.the/.sch/.dcl` in `MIZFILES/prel`) and the
  `sgl_*.sgl` constructor lists (`work/pt_inputs/ae_bciideal.sgl` plus
  synthetic ones).
- `gen_cases.py` sets: `art` (each article and tool, plus the clrenv chain),
  `opts` (option/placement/extension/environment-argument matrix),
  `edge` (argument, environment and input-file errors), `lib` (constr library
  references and `-f`), `golden` = art+opts+edge+lib, `fast` (the tracked
  subset used by `check.sh fast`).
- `run_cases.sh`: `BIN=work/oracle/newbuild17/bin OUT=work/r6_golden SET=golden
  PAR=10` (10 parallel `runner.py` shards; `PAR=1` is one process).
- `runner.py` (tests/review) gets the input source kind `r6` (`R6_INPUTS`)
  and a `write` setup step (literal files, e.g. `replthls.doc`).
- `check.sh`: `golden` compares `BIN` against `GOLDEN` with `compare.py`;
  `fast` compares against `expected/`.

## Golden facts (oracle)

- 9928 cases: art 9410 (1882 x 5), opts 195, edge 150, lib 173; no timeouts.
- Non-vacuous: every tool has cases with a non-empty `.err`, written output
  file or non-banner stdout (see the summary printed by `run_cases.sh`).
- Run twice (`work/r6_golden`, `work/r6_golden2`); `compare.py` reports 0
  differences (determinism).
- The golden is not committed; `tests/manifests/r6_golden.sha256` pins it.

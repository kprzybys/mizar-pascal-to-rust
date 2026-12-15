# Addtools port: notes (step R2 of docs/PORTING_HISTORY.md)

Build and checks: `make` (or `cargo build --release` in `rust/`) needs only
cargo and make, no fpc. The Pascal oracle is built with `make pascal-ref`
(tag `pascal-last`, needs fpc). `./test.sh` runs the unit and
characterization tests; the golden masters are `tests/envtools/check.sh`,
`tests/r6tools/check.sh` and `tests/mml/` (`run_verifier.sh`,
`run_chktest.sh`). Recorded Pascal quirks and exemptions: `PASCAL_QUIRKS.md`.

The Rust errflag, addfmsg, remflags, chkerr (R2.1), edtfile and prune with
edt_han as the library module `edt_han` (R2.2). Literal ports of
addtools/*.dpr and libtools/edt_han.pas; the Pascal sources stay as the
reference. Not ported (dropped from the plan): msplit, commextr, createvd,
mglue. Built by the Makefile (`RUST_TOOLS`, copied by `rust_bin`; excluded
from the Pascal `ADD_EXE`).

## Layout

- `src/fpc.rs` — the FPC 3.2.2 text-file semantics the tools depend on:
  global InOutRes and `{$I+}` checks (`iocheck`), errno -> InOutRes mapping,
  EInOutError / EAccessViolation dumps on stderr (addresses printed as
  zeros, masked by compare.py; the frame count is given per call site so
  the dump's byte count matches), RC 217; `Val` (Int64, then truncated to
  Integer); reads (`readln`, string, integer, `eof`, `eoln`, `seekeof`)
  and buffered writes (whole buffers only before `close`).
- `src/names.rs` — GetFileExtName, GetMizFileName, FileExam/DrawIOResult
  and the FPC Unix file-name functions (ExtractFileExt, ChangeFileExt,
  ExtractFileName; '/' and '\' are separators, a leading dot is not an
  extension).
- `src/edt_han.rs` — EditFile with its buffer collection (sorted map, the
  first definition of a name wins).
- `src/bin/*.rs` — one bin per tool.
- `mizar-kernel` runtime is reused: console (DrawMizarScreen,
  DrawMessage; new `draw_message_bytes` for non-UTF-8 names), monitor
  (halt, InitExitProc for edtfile's "Segmentation fault" box, init_ctrl),
  librenv (edtfile's mml.ini check), version (Copyright for prune).

## Behaviour to keep (all reproduced; list in PASCAL_QUIRKS.md, "Addtools")

- Crashes are reproduced, not fixed: empty argument, prune's Line[0],
  read-only directories, non-numeric .err, and the truncated targets they
  leave (whole buffers only).
- `SeekEof` skips ^Z (#26) as a blank even though CtrlZMarksEOF is false
  on Linux; everything else treats ^Z as data.
- Integers: Int64 Val truncated to 32 bits, with `$`/`x`/`0x`/`%`/`&`
  prefixes; a bad number is InOutRes 106.

## Tests

- `BIN=work/r2bin tests/addtools/check.sh` — the 449 fast cases (0 diffs).
- `BIN=work/r2bin PUEUE_GROUP=r2tools OUT=work/addtools_r2 tests/addtools/check.sh full`
  — all 2831 cases against work/addtools_golden (0 diffs, 8810 files).
- work/r2bin = work/oracle/newbuild17/bin with the six Rust tools copied in.
- Unit tests in fpc.rs (Val, line ends, integers, ^Z in SeekEof, Copy/Pos)
  and names.rs (extensions).

## Parser-based tools (step R3 of docs/PORTING_HISTORY.md)

absedt, chklab, inacc (usrtools), refrem, renthlab, dellink, unhereby
(libtools): literal ports on the Rust parser (`mizar_parser`), built by
the Makefile (`RUST_PARSERTOOLS`, excluded from `LIB_EXE`/`USR_EXE`).

- `src/ptools.rs` — the shared start-up and end (banner, InitExitProc,
  names/options with StopOnError, FileExam, OpenErrors, the parser or the
  bare scanner with the missing-.prf crash, FinishScanning, Halt), the
  errors registered with the monitor (moved into the parser once it
  exists; CurPos is then the scanner's), the edit-command collection
  (`EdtCollection`, StoreEdt) and refrem's `.$er` reader.
- Each tool is a `Hooks` implementation (ADDITION = false); the Pascal
  gBlockPtr/gItemPtr objects are stacks in the hook state. Item hooks are
  skipped when no item is open (Pascal calls them on the item object).
  Pop's DisplayLine calls are done by `item_pop`/`block_pop` with the
  counts of each tool's Pop. The Hooks trait was not changed.
- Crashes kept: dellink's arrLab overflow (access violation at label
  10001), chklab's OverflowError 913, refrem's nil JustDes access, the
  missing .prf (EInOutError), with the golden frame counts.
- Tests: `BIN=$PWD/bin tests/parsertools/check.sh golden` — 2738 cases,
  0 diffs (10462 files); `tests/parsertools/check.sh` (268 fast cases).

## Environment tools (step R4 of docs/PORTING_HISTORY.md)

envget (libtools/envget.dpr) and irrvoc (usrtools/irrvoc.dpr):
literal ports, built by the Makefile (`RUST_ENVTOOLS`, excluded from
`LIB_EXE`/`USR_EXE`).

- `src/bin/envget.rs` — the start of the Pascal program (librenv's
  init first: CheckCompatibility of mml.ini before the screen),
  GetArticleName/GetEnvironName (`names::get_miz_file_name` with 3
  backtrace frames for an empty argument, `names::get_environ_name` with
  2), FileExam, OpenErrors, FileExam of mml.vct, ReadEnvironment
  (`accom::envhan`, InsertHiddenFiles false, LongLines false), StoreEvl,
  DrawErrorsMsg, FinishDrawing, and the exit procedure's
  `_Halt_(ExitCode)` (`halt(Some(&err), 0)`: exit 1 when errors).
- The scanner's read of the article is `std::fs::read` as mz_scan_open
  does it: a failure (a directory) is `RunError(2)`, not `Can't open`.
- `src/names.rs` gains `get_environ_name` (the second non-option
  parameter, raw) next to `get_miz_file_name`.
- `src/bin/irrvoc.rs` — ReadVCL (the `.vcl` reader of iocorrel's
  In_Vocs, in the Pascal loop so that an empty `.vcl` is no vocabulary),
  the cumulative `SymbolCounters` bases, ProcessText (MScanner with
  EnvFileName.dct, LoadPrf read as FPC's text file, the identifier
  counting), PrintProf (`.irv`) and ChkEVL (`load_evl`, error 709, the
  `.$ev` with the unused vocabularies removed).
- `src/bin/irrths.rs` — InitArticle (-a from ParamStr(2)/(3),
  LoadEvl), ProcessText (scanner from `begin`, ImpTheorems/ImpSchemes
  NatSets, FinishScanning's `.idx`) and FinishArticle (LoadDct as FPC's
  text file, errors 706/707, `.$ev`).
- `src/bin/tokenizer.rs` — ProcessArticle (AddToken = ReadToken then
  `gScanner^.fLexem`, so the first token is skipped and EOT stored),
  WriteTOCfile (`.tok`, the XML writer) and FinishScanning (`.idx`); no
  screen and no `.err`, the exit code 1 when errors were counted.
- `src/env.rs` — LoadPrf with FPC's text-file semantics (shared by
  irrvoc, irrths and tokenizer, which differ in the backtrace frames of
  the unhandled EInOutError).
- Tests: the frozen runner.py/compare.py on the recorded goldens — envget 1931 cases, 0 diffs (7674 files);
  irrvoc 1937 cases, 0 diffs (7830 files); irrths 1952 cases, 0 diffs
  (6247 files); tokenizer 1931 cases, 0 diffs (3863 files).
## Vocabulary tools (step R4 of docs/PORTING_HISTORY.md)

findvoc, listvoc (usrtools) and checkvoc (libtools): literal ports of
`usrtools/findvoc.dpr`, `usrtools/listvoc.dpr`, `libtools/checkvoc.dpr`,
built by the Makefile (`RUST_VOCTOOLS`, excluded from `LIB_EXE`/`USR_EXE`).

- `src/voc.rs` — mml.vct (`LoadMmlVcb`: `TVocabulary.LoadVoc` reading the
  counts with Pascal `Read`, `TSymbol.Load`; the sorted `MStringList` of
  names with `AddObject`/`ObjectOf`), the sorted `MStringCollection` of
  the name lists, `TSymbol.SymbolStr`, `GetPrivateVoc` and `MFileExists`.
  The text is read with `fpc::TextIn`, so the Pascal quirks below come out
  of the same primitives as in the addtools.
- `src/bin/findvoc.rs` — InitParams (options, `\b`/`\l`/`\g` unescaping,
  `GetFileName`), PrintAllVocs, PrintToken. mml.vct is loaded once and the
  vocabularies are looked up by name.
- `src/bin/listvoc.rs` — `-f`/`-a` (the file name split with
  ExtractFileDir/ExtractFileName/ExtractFileExt, joined without a
  separator, as mizenv's own functions do), `@file` name lists (SeekEof and
  TrimString), PrintVocs.
- `src/bin/checkvoc.rs` — the private dictionary lookup (name, name.voc,
  dict/name.voc, dict/name), CheckWithMMLVocs (Equal symbols against
  mml.vct), CheckSymbols (against mizar.dct through
  `accdict::Tokens::load_dct`, then the malformed private symbols).

The frame counts of the crash dumps (fpc `av_frames` / `iocheck`) are the
golden ones of each call site: 2 for `lPattern[1]` and for the vct read
after `eof`, 3 for `ParamStr(i)[1]`, 4 for a count that is not a number,
6 for a nil `PString` in the sorted lists.

## Tests

- `python3 work/chk/check.py findvoc|listvoc|checkvoc` (scratch helper:
  the frozen runner on all golden cases of the tool, then compare.py):
  1689, 1283 and 1282 cases, 0 diffs.
- Unit tests in voc.rs (UpperCase, SymbolStr, sorted names).

## R6 tools (docs/PORTING_HISTORY.md, the optional group)

Golden master: tests/r6tools (9928 cases, tests/r6tools/GOLDEN-REPORT.md);
self-check with `tests/r6tools/check.sh golden`. Ported here: replthls
(1972/1972 cases) and lisppars (1968/1969; `edge.empty_prf` is
uninitialized-memory behaviour, see PASCAL_QUIRKS.md).

- `src/bin/replthls.rs` (libtools/replthls.dpr with ref_han.pas,
  ref_unit.pas): the reference lists of replthls.doc, the sorted
  `LibrRefCollection` (deduplicating), `AllReferences` (AllLocal and
  LibRef), the hooks (CreateBlock, Start/FinishSimpleJustification,
  ProcessDef, ProcessPrivateReference, StartLibraryReferences,
  ProcessTheoremNumber, the main block's Pop = close the .edt and store
  the .evl). The environment is read with
  `accom::envhan::EnvironmentDescr::read_environment` (mizar.dct, the
  article), and its theorems directive gets the new articles.
  `edt_han::edt_delete_text` is the `EdtDeleteText` of the .edt.
  Compared: 7 articles, replace/add docs, -q/-l, missing doc, empty doc
  (both hang), malformed doc lines, unreadable .evl (217), a .evl
  directory (217), missing .dct, missing .miz, no argument, no MIZFILES.
- `src/bin/lisppars.rs` (usrtools/lisppars.dpr with lispscan.pas): the
  sentence printer to `<art>.lsp` (`((pos L C) ...)`, tokens spaced from
  their positions), the quoting/parenthesis state machine of the
  SubexpObj virtuals it overrides, and the token hook (LispReadToken).
  mizar-parser's `Hooks` gained `read_token_proc` and the SubexpObj
  virtuals a tool overrides (parentheses, sentences, quantified
  formulas, qualified segments, atomic/private formulas); the call sites
  are the ones of base/parser.pas.
  Compared: 7 articles, -q, a syntax-error article, missing .miz/.dct/
  .prf, an .lsp that is a directory (217), no MIZFILES.
  The `.prf` is read with FPC text-file semantics (mizar-parser's
  `fpcnum` moved from `mizar_tools::fpc`): EOF gives 0, an invalid number
  is the EInOutError of the `{$I+}` check. `ptools::names` reproduces the
  `ParamStr(i)[1]` access violation of an empty argument and
  `ptools::finish_scanning_checked` the "File not open" crash of an
  unwritable `.idx`.

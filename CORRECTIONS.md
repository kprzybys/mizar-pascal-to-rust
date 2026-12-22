# Corrections of the port

Errors of the Rust port, of the scripts and of the tests that were found and corrected. Errors of
the Pascal system are in [PASCAL_ERRORS.md](PASCAL_ERRORS.md).

## 16 December 2026 (found by the final review)

### Programs

| Error | Correction |
|---|---|
| **A crash in the parser looked like success.** A panic of the parser stage left the `.err` file empty, and `mizf` then showed no error. Example: `tests/pascal_errors/crash14.miz`, with a property outside its place. | Every panic is now reported in the `.err` file at the current position, after the errors found before it, as run-time error 216 (1216 in the file). Pascal reports 217 (1217) in the same place. The text of the panic goes to stderr. `runtime/monitor.rs`, `install_panic_hook`. |
| A damaged `.frm` file ended in an abort without a message. | Error 7502, 7503 or 3300 and exit code 98, the same as Pascal (a cut `.frm` can still give 7502 where Pascal gives 7506, see the row on `.eth` and `.frm` files below). |
| `Mizassert N` and `Mizassert(N)` in a message were not recognized as `MizAssert N`. | Recognized in any spelling (`driver.rs`, `run_error`). |
| An attribute formula without arguments ended with 1216 instead of 2513. | The check is made before the list is used (`equalizer.rs`). |
| `exporter` without `.dct` and `.prf` named the `.prf` file; Pascal names the `.dct`. | The `.dct` file is checked first. |
| `listvoc` did not cut names to 255 characters, as Pascal does. | It does now. |

### Scripts and tests

| Error | Correction |
|---|---|
| **`./test.sh` could test old programs.** It built the sources but ran the programs in `bin/`, so an error put into the checker was not noticed. | `./test.sh` runs `make` first. |
| `mizf`, `miz2abs`, `miz2prel`, `revf` and `revedt` (original scripts) failed when the path of the library or of the article had a space. | The variables are quoted. |
| `make install` and `make uninstall` with an empty `DESTDIR` worked in the current directory. | They stop with a message. |
| The help of `scripts/link_mml.sh` ended with a line of code. | Removed. |
| `check.sh --update` in six test sets did not check that the programs are the Pascal ones. | It refuses the Rust programs. |
| The quick tests had no case for `& ... &` in the unifier. | `flex12.miz` (a false proof) and `flex13.miz` (correct steps). |

### How this was checked

- All 983 articles of the MML with such a formula in the text or in the environment (of 1525 files
  in `mml/`) were verified again: no errors. The other articles do not reach the changed code of the
  checker.
- For 134 of the 135 articles with such a formula in the text (all but `aofa_l00`) every output file is
  identical to that of the version before.
- `chktest` on 129 of the 135 articles with `& ... &` or `or ... or` in the text, compared with the
  version before: 798 915 altered inferences, none is accepted that was rejected before. Six long
  articles (`aofa_l00`, `number04`, `number05`, `number11`, `polynom9`, `sprect_2`) were left out.
- `./test.sh`, `cargo test`, `cargo clippy`.
- The verifier on the full MML, commit `e00a9a0`: 1522 articles, all 50 770 output files identical to
  those of the Pascal system.

## 17 December 2026

Found by an independent review of the corrections of 16 December and by tests with Miri.

| Error | Correction |
|---|---|
| When stderr could not be written (`2>/dev/full`), a crash still left the `.err` file empty. | The error is written in any case (`runtime/monitor.rs`). |
| Integer overflow was checked only in test builds. | The release build checks it too and stops with an error. Cost: 0.1-0.4% more instructions (10 articles). |
| In the comparison of two expansions an outer index was not marked as bound for a moment. No article reaches this. | It stays marked (`unifier.rs`, `uni_shifted`). |
| After a crash the errors were read through raw pointers while the interrupted code still held the data (undefined behaviour, reported by Miri). | The crash is caught at the border of a stage and reported after unwinding. Cost: 1-5% more instructions (10 articles); with the overflow checks about 6% more time (16 articles). The signal handler and three rare places (the error lists of the verifier and of the tools, the output of a phase of the accommodator) still use raw pointers. |
| A damaged `.eth` or `.frm` file could crash the verifier (error 1216). Found by fuzzing. | Error 7500 or 7503, the same as Pascal. A cut `.frm` can still give 7502 where Pascal gives 7506. |
| After error 109 in a redefinition the checker crashed. | The incorrect definition is skipped (`stdprep.rs`, `finish_definiens`). |

Six more errors of Pascal were corrected on the same day, see errors 6 to 11 in
[PASCAL_ERRORS.md](PASCAL_ERRORS.md).

## 21 December 2026 (found by fuzzing)

| Error | Correction |
|---|---|
| A chain of predicates such as `A c= B = {x where x is Element of A : x in A & x = x}` ended the parser with error 1216, also in a correct article. Pascal reads an object of the wrong type there (error 12 in [PASCAL_ERRORS.md](PASCAL_ERRORS.md)). | The number of arguments is taken from the previous predicate of the chain (`parseraddition.rs`). Tests: `tests/pascal_errors/chain12.miz`, `chain12b.miz`. |
| A `.dfs`, `.dfe`, `.dfx`, `.eth` or `.esh` file cut inside a formula or a term overflowed the stack of the verifier: it was aborted and the `.err` file stayed empty. Pascal does the same (segmentation fault). | Error 7501 and exit code 98 (`inout.rs`, `enter_element`). Tests: five `.dfs` files in `tests/pascal_errors/damaged/`. |
| An `.eth` or `.esh` file cut inside a theorem or a scheme that the article does not use, and an `.xml` file cut in a reservation, in the thesis of a block or after `<Let>` in a registration (read by `verifier -c`), made the verifier run for ever. Pascal does the same: the check of the end of the file is commented out in `stdprep.pas` and missing in `prephan.pas`. | Error 7501 and exit code 98 (`inout.rs`, `skip_to`, `enter_element`, `assert_not_cut`). Tests: `xfamily.eth`, `ordinal1.esh` and three `.xml` files in `tests/pascal_errors/damaged/`. |

## 22 December 2026 (found by fuzzing)

| Error | Correction |
|---|---|
| `reserve p,q for Element of q;` made the verifier run for ever or stop with error 1216, in Pascal too (error 13 in [PASCAL_ERRORS.md](PASCAL_ERRORS.md)). | Error 160 (`first_identification.rs`). Test: `tests/pascal_errors/reserve13.miz`. |
| With a damaged `.ere` file (a wrong number for the mode `object`) the verifier ran for ever, because `object` widens to itself. | Error 2223 and exit code 99 (`correl.rs`, `widening`). Test: `tests/pascal_errors/damaged/funct_1.ere`. |
| `verifier -c` took the end of a cut `.xml` file for the end of the element. Some cut files were accepted without an error, others gave error 1216. | Error 7501 and exit code 98 wherever the file is cut (`inout.rs`, `next_element_state`). Tests: `xtuple_0.xml` and `subset_1.xml` in `tests/pascal_errors/damaged/`. |

## Known and left as they are

- `remflags -q` without a name: Pascal reads the standard input, Rust says `Can't open`.
- `findvoc` with a phrase of 255 characters or more: Pascal does not end, Rust does.
- `mizf` ends with exit code 0 also when the article has errors, as the original script does. Look at
  the `.err` file or at the exit code of `verifier`.

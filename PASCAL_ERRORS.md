# Errors of the Pascal system found during the port

This list is for the authors of Mizar. It names errors of the official Mizar 8.2.1
(MizarProject/system, commit ed8e3ea) and how to correct them. Line numbers are those of that
commit. `PASCAL_QUIRKS.md` is the complete register, with harmless peculiarities as well.

## Corrected in the Rust programs

Here the Rust programs on `main` **no longer behave like Pascal**. Every such place in the code
has the comment `PASCAL-ERROR <number>`. The articles are in `tests/pascal_errors/`, and
`tests/minimml/check.sh` checks them. None of the corrections changes the result of any article
of the MML. The direct port (tag `rust-faithful-1.0`) still behaves like Pascal.

### 1. Schemes: formulas with `& ... &` are not compared completely (accepts false proofs)

- Where: `kernel/schemes.pas`, `SchEqFrm`, case of the flexary conjunction (lines 304-306).
- Error: only the first and the last formula are compared, not the expansion. So
  `2*0 <> 1 & ... & 2*1 <> 1`, which speaks of 0 and 2, passes for a statement about 0, 1 and 2.
- Example: `flex10.miz` proves `contradiction`. Pascal accepts it, Rust gives error 25.
- Correction: compare `nExpansion` too, as in
  [pull request #10](https://github.com/MizarProject/system/pull/10).
- Official system: corrected on 16 December 2026, when the pull request was merged (commit
  47d10d0). It is the same correction as in Rust.
- Rust: `rust/mizar-kernel/src/schemes.rs`, `eq_frm`.

### 2. Schemes: a structure with the wrong parameters is accepted (accepts false proofs)

- Where: `kernel/schemes.pas`, `SchWidennings`, case of structures (line 407).
- Error: the result is set to `true` as soon as the structure has the needed fields. The
  comparison of the parameters that follows cannot set it back to `false`.
- Example: `struct11.miz` proves `contradiction`. Pascal accepts it, Rust gives error 23.
- Correction: remove that assignment, as in
  [pull request #11](https://github.com/MizarProject/system/pull/11)
  (still open on 16 December 2026).
- Rust: `rust/mizar-kernel/src/schemes.rs`, `widennings`.

### 3. Unifier: a jump into another loop (undefined behaviour)

- Where: `kernel/unifier.pas`, `EqClassNr`, case `ikTrmPrivFunc`, lines 262 and 265.
- Error: `goto 3` jumps to the end of the loop of the case `ikTrmSchFunc`. The label that was
  meant is `5` (line 269), which nothing uses.
- Example: none. No article is known that reaches the jump, and the whole MML does not.
- Correction: `goto 5` in both lines.
- Rust: `rust/mizar-kernel/src/unifier.rs`, `eq_class_nr`.

### 4. Schemes with more than 10 functors crash the verifier

- Where: `MaxSchFuncNbr = 10` in `kernel/limits.pas` (line 165), used for the arrays of
  `kernel/schemes.pas` (line 649 and others). The analyzer allows `MaxFuncVarNbr = 50`.
- Error: the index is not checked. A correct article that uses the 11th functor ends with a
  crash (exit code 217, error 1217).
- Example: `functors11.miz`, a correct article. Pascal crashes, Rust accepts it.
- Correction: `MaxSchFuncNbr = MaxFuncVarNbr`, or an error message in the analyzer.
- Rust: `rust/mizar-kernel/src/limits.rs`.

## Found, but not changed in Rust

These look like errors as well. They do not make a false proof pass as far as we know, so the Rust
programs still do the same as Pascal. They were found by reading or with the recorded tests;
details are in `PASCAL_QUIRKS.md` under the given heading.

| Where | Error | Heading |
|---|---|---|
| `unifier.pas`, `UniEqClassAndFreeVar` (line 988) | The place in the sorted cache `FreeVarUnifs` is found before recursive calls that may insert other items. The cache can become unsorted, and later searches miss. | Unifier |
| `equalizer.pas`, `YEqClass` | After 4000 terms the slot 4000 is overwritten and the inference is given up without a special message. | Equalizer |
| `equalizer.pas`, `gANInstantiation` | A global pointer is read after it was disposed. | Equalizer |
| `stdprep.pas`, `FreeConstDef` | Some kept constants hold numbers that were not renumbered. | Checker preparator |
| `ProcessNegative` (parser) | `does not P` with several predicates: the list keeps the formula without the negation. | Parser |
| `Out_Link` (MSM) | Reads a field of an object that was never created: `.msx` always has `labelnr="0"`. | MSM |
| `StoreAdjective` (transfer stage) | `non non A` is written as a negative adjective. | trans2analyzer |
| `TheFormula` (properties) | For functors without a definiens in a redefinition, a formula is built from the last predicate pattern. | Definitional blocks |
| `ProcessTheorems`/`ProcessSchemes` | After error 815 the number of an earlier article is written. | Accommodator |
| `ReportTime` | Seconds are rounded without a carry: 59.5 s is printed as `0:60`. | Accommodator |
| `prune` | A line of spaces only reads `Line[0]` and crashes (5 articles of the MML). | Addtools |
| `errflag` | An incomplete line of the `.err` file takes its code from the next line. | Addtools |
| `dellink` | No check of the limit of 10000 labels: crash on `xprimes2`. | Parser-based tools |
| `replthls` | The result of `UpperCase(fIdent)` is thrown away (`libtools/ref_han.pas`, line 150), so names match only in upper case. An empty `replthls.doc` makes it run forever. | R6 tools |
| `lisppars` and other parser tools | With an empty `.prf` the parser reads and writes past the end of its arrays. | R6 tools |
| `GetMizFileName` (all programs) | An empty argument reads the first character of an empty string and crashes. | Addtools |

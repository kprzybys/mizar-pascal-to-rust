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
- Official system: corrected on 23 December 2026 (pull request #11).

### 3. Unifier: a jump into another loop (undefined behaviour)

- Where: `kernel/unifier.pas`, `EqClassNr`, case `ikTrmPrivFunc`, lines 262 and 265.
- Error: `goto 3` jumps to the end of the loop of the case `ikTrmSchFunc`. The label that was
  meant is `5` (line 269), which nothing uses.
- Example: none. No article is known that reaches the jump, and the whole MML does not.
- Correction: `goto 5` in both lines.
- Rust: `rust/mizar-kernel/src/unifier.rs`, `eq_class_nr`.
- Official system: corrected on 21 December 2026 (pull request #15, commit f239f29).

### 4. Schemes with more than 10 functors crash the verifier

- Where: `MaxSchFuncNbr = 10` in `kernel/limits.pas` (line 165), used for the arrays of
  `kernel/schemes.pas` (line 649 and others). The analyzer allows `MaxFuncVarNbr = 50`.
- Error: the index is not checked. A correct article that uses the 11th functor ends with a
  crash (exit code 217, error 1217).
- Example: `functors11.miz`, a correct article. Pascal crashes, Rust accepts it.
- Correction: `MaxSchFuncNbr = MaxFuncVarNbr`, or an error message in the analyzer.
- Rust: `rust/mizar-kernel/src/limits.rs`.
- Official system: corrected on 19 December 2026 (pull request #14, commit c3adf9a).

### 5. Unifier: formulas with `& ... &` are not compared completely (accepts false proofs)

- Where: `kernel/unifier.pas`, `UNIFrm`, case `ikFrmFlexConj` (lines 952-960), and
  `kernel/equalizer.pas`, `YFormula`, where the line `YFormula(nExpansion)` is commented out
  (lines 569-574).
- Error: the same as error 1, in another place. When a theorem is used, only the first and the
  last formula are compared, not the expansion. After the substitution the ends can be equal while
  the formulas between them are not: for `a <> 1 & ... & b <> 1` with a = 2*0 and b = 2*1 the
  theorem speaks of 0, 1 and 2, but the fact `2*0 <> 1 & ... & 2*1 <> 1` only of 0 and 2.
- Example: `flex12.miz` proves `contradiction`. Pascal accepts it, Rust gives error 4.
- Official system: corrected on 23 December 2026 by its authors with the plain comparison of the
  expansions (commit 52eed70; pull request #20 was closed). With it 15 articles of MML 5.106
  have error 4 (29 errors, mostly steps like `k = 1+0 or ... or k = 1+1 by NAT_1:62`).
- Correction: compare the expansions too. The plain comparison is **too strict**: it rejects
  correct steps of `flexary1`, `number02` and `eulrpart`. Rust accepts two expansions, with the
  index i = L1..R1 and j = L2..R2, when their bodies are equal apart from terms with the index, and
  for every such pair of terms one of these holds:
  - the terms are `i + a` and `j + b` (or `a + i`, or the index alone), and L1 + a = L2 + b and
    R1 + a = R2 + b, so the terms are equal for the corresponding i and j;
  - the limits are numbers, at most 101 of them, and all instances of the bodies are equal one
    after the other.
- `flex13.miz` has correct uses of all these kinds; both systems accept it.
- **Correct steps that are rejected.** A correct step that fits neither rule now gives error 4. Known
  kinds (Pascal accepts them all):
  - the index under another operation than `+`: `x-'1 <> g & ... & y-'1 <> g` as `a <> g & ... & b <> g`;
  - the index only in a type, and shifted: `g is Element of x+1 & ...`.

  Write such a statement with `for i being Nat st ... holds`. The MML has no such step.
  The steps of `flex15.miz` (the index under a private functor, one `& ... &` inside another) were
  rejected too, because the expansions were wrong (error 14). They are accepted since that correction.
- Rust: `rust/mizar-kernel/src/unifier.rs`, `uni_flex_expansion`.

### 6. Schemes: a constant under a quantifier (accepts false proofs)

- Where: `kernel/schemes.pas`, `SchEqTrm`, scheme functor without arguments (lines 444-457), with
  `SchRenBound` (30-37).
- Error: the bound variables of the term are renumbered, so that a variable of an outer quantifier
  can get the number of an inner one: under `for x`, the term `{y : y = x}` becomes equal to
  `{y : y = y}`. That the term has such an outer variable (`ThereAreBound`) is checked only when the
  scheme constant has no value yet.
- Example: `schemes16.miz`.
- Correction: check `ThereAreBound` first; such a term is never the value of a constant (error 27).
- Rust: `schemes.rs`, `eq_trm`.

### 7. Schemes: the type of a functor is checked only once (accepts false proofs)

- Where: `kernel/schemes.pas`, `SchEqTrm`, scheme functor with arguments (about lines 481-501).
- Error: for a scheme functor `F(set) -> Element of A()` the type of the actual functor is compared
  only where F gets its value. At other places the type can depend on other arguments and be wrong.
- Example: `schemes17.miz`, with `deffunc G(set) = the Element of $1`.
- Correction: compare the type at every place (error 30).
- Rust: `schemes.rs`, `eq_trm`.

### 8. The numbers of `defpred` and `deffunc` are used again (accepts false proofs)

- Where: `kernel/analyzer.pas`, end of a block (lines 3453-3454); `kernel/schemes.pas`, `SchEqFrm` and
  `SchEqTrm`; `kernel/correl.pas`, `CompFrms` (2452-2458) and `CompTrms` (2534-2540).
- Error: after the end of a block the next `defpred` gets the number of one in the block. The thesis
  of a `now` block still has the old number. Schemes and the list of constants compare only numbers
  and arguments, so a fact about the old predicate is taken for one about the new predicate.
- Examples: `private18.miz` (scheme), `private19.miz` (simple `by`), `private22.miz` (the `defpred` in
  a `suppose` block inside the `now` block).
- Correction: when the thesis of a `now` is read, at its end, replace the private predicates and
  functors of this block and of the blocks in it by their expansions, before the types of terms are
  looked up by these numbers. Do the same in the constants that stay. Also compare the expansions in
  `CompFrms` and `CompTrms`. `private23.miz` is a correct article that must still pass.
- Rust: `stdprep.rs`, `expand_ended_privates` and `finish_block`; `correl.rs`, `comp_frms`, `comp_trms`.

### 9. `& ... &` in a `defpred` loses its limits (accepts false proofs)

- Where: `kernel/ellipses.pas`, `LociToBoundVar` (452-458), used in lines 630 and 637.
- Error: the place of the index is marked with a locus, and then **every** locus becomes the index,
  also the arguments `$1`, `$2` of a `defpred`. So `P[$1] & ... & P[$2]` says `i <= i & i <= i implies
  P[i]`, that is, for every i.
- Example: `loci20.miz`.
- Correction: mark the place with a number that no argument can have, and change only that locus.
  The unused `LociToBoundVarNew` (463) seems to be meant for this.
- Rust: `ellipses.rs`, `PLACE`.
- Official system: corrected on 19 December 2026 by its authors in another way (commit 2129418; pull
  request #19 is closed).

### 10. Definitions by cases without `otherwise` in `assume`, `given` and `take` (accepts false proofs)

- Where: `kernel/identify.pas`, `MakeDefiniens` (218-254); used in `kernel/analyzer.pas` (3438, 3272,
  3580, 3610).
- Error: `P means D if G` says nothing about P when G is false. `MakeDefiniens` gives `G & D`. P follows
  from it, so it is right for `thus`. But `assume`, `given` and `take` need a formula that follows from P.
- Example: `cases21.miz` proves that {{}} has an attribute and that it does not have it.
- Correction: for these steps use `G implies D` (for all cases together).
- Rust: `analyzer.rs`, `make_definiens`.

### 11. A commutative functor gets into the class of another term (accepts false proofs)

- Where: `kernel/equalizer.pas`, `YTerm`, lines 722-726 (`lCommTrm1^.TrmInfo:=TrmNbr`).
- Error: for a commutative functor the term with swapped arguments is added to the class of the term.
  Its class number is set to `TrmNbr`, the last class. `InsertType` just before can create new classes,
  for the terms in the result type, so the number is that of another term. When the classes are joined
  later, that other term is joined too and the two become equal.
- Example: `comm24.miz`, with a structure type that has `ff(a,b)` as an argument of its prefix.
- Correction: `lCommTrm1^.TrmInfo:=fTrm^.TrmInfo`.
- Rust: `equalizer.rs`, `y_term`.
- Official system: corrected on 20 December 2026 (pull request #13, commit 3c4c856).

### 12. A chain of predicates counts the arguments of the wrong formula (rejects correct text)

- Where: `base/parseraddition.pas`, `FinishRightSideOfPredicativeFormula` (2511-2525).
- Error: in `A c= B = C` the format of `=` needs the number of the right arguments of `c=`. It is taken
  from `gLastFormula`, which was `c=` before `C` was read. When `C` contains a formula, as in
  `{x where x is Element of A : x in A & x = x}`, `gLastFormula` is that formula. It is cast to
  `RightSideOfPredicativeFormulaPtr` unchecked, so for a conjunction or another formula that is not a
  predicate the count is read from an object of another type. Then a wrong error 153 is reported, or a
  right one is missing, by chance. A syntax error after `does not` in the chain has the same effect.
  The same happens without any undefined read when that formula is a predicate with another number of
  right arguments, as in `A c= A = {x where x is Element of A : A,A are_c=-comparable}`.
- Examples: `chain12.miz` and `chain12b.miz`. Theorem T1 of each is correct; Pascal gives error 153,
  Rust accepts it. In T2 of `chain12b.miz` error 153 is right and Pascal misses it.
- Official system: corrected on 26 December 2026 (pull request #23, commit 17670d1).
- Correction: take the formula from `nMultiPredicateList` (the last item), not from `gLastFormula`.
- Rust: `rust/mizar-parser/src/parseraddition.rs`, `sub_finish_right_side_of_predicative_formula`.

### 13. A reserved variable whose type needs itself (runs for ever or crashes)

- Where: `base/first_identification.pas`, the look-up of a reserved variable in a simple term and
  `MatchingImplicitlyQualifiedVariable`; the endless loop is in `Complete_FreeVars` (739-759).
- Error: in `reserve p,q for Element of q` the variable `q` is not reserved yet. Error 160 is
  reported, but the term keeps the number of `q`, so the type of `q` needs `q`. For a later
  `theorem p = p` the loop in `Complete_FreeVars` inserts `q` and deletes it again without end;
  `theorem q = q` crashes the analyzer (error 1217). For `for q holds ...` inside the type error 160
  is not even reported.
- Example: `reserve13.miz`. Pascal ends with error 1217, Rust reports error 160 four times. With
  `reserve p,q for Element of q; theorem p = p;` alone Pascal does not end.
- Official system: corrected on 26 December 2026 (pull request #24, commit f8b9979).
- Correction: after error 160 use the number 0, as after error 140 (an unknown variable), and
  check for a variable that is not reserved yet in `MatchingImplicitlyQualifiedVariable` too.
- Rust: `rust/mizar-parser/src/first_identification.rs`, `analyze_simple_term` and
  `matching_implicitly_qualified_variable`.

### 14. `& ... &`: the expansion has the index only in some places (accepts false proofs)

- Where: `kernel/ellipses.pas`, `ProcessEllipses` with `CollectTermsFromFormulas` (line 89) and
  `PrepareSubtermsCollection` (line 147).
- Error: the expansion of `A(L) & ... & A(R)` is the left formula with the index written into the
  places where the two formulas differ. Only some places are looked at. Not looked at are: the
  stored expansion of a private functor (`deffunc`; line 174 pairs only its arguments), an inner
  `& ... &` with its own expansion and limits (line 117 pairs only its two ends), the adjectives of
  a choice term (line 160, "klastry opracowac"), and a private predicate at one end against its
  text at the other. There the expansion keeps the text of the left formula. So for
  `deffunc F(Nat) = $1+1` the expansion of `F(0) <> 2 & ... & F(1) <> 2` says `0+1 <> 2` for every
  index, and is proved by that. The schemes compare private functors by their arguments, so they
  read the statement as it is written and give `1+1 <> 2`.
- Example: `flex26.miz` proves `contradiction` four times; Pascal accepts all of it (also after the
  commit 52eed70 of 23 December 2026, apart from the last step of the fourth proof). Rust gives
  error 51 or 4 in each proof. `flex27.miz` has the correct proofs: Pascal rejects them with error
  51, Rust accepts them.
- Official system: not corrected yet; [pull request #21](https://github.com/MizarProject/system/pull/21)
  is open since 24 December 2026.
- Correction: after the index is written, compare the whole body with the right formula, with the
  parts listed above. Every difference left must be the pair of the limits and gets the index; any
  other difference is error 285. Rust rejects more than needed in one case: the index in an
  adjective of a choice term whose other adjectives depend on it (`the 0-element set` is empty,
  `the 2-element set` is not) gives error 285.
- Rust: `rust/mizar-kernel/src/ellipses.rs`, `Generalize`.

### 15. `does not` inside a chain of predicates is lost (reads another sentence than the text)

- Where: `base/parser.pas`, `CompleteMultiPredicativeFormula` (line 777) with
  `extSubexpObj.ProcessNegative` (`base/parseraddition.pas`, line 2581); `kernel/generato.pas`,
  `MultiPredicateFormula.Analyze` (lines 919-923 and 947-951).
- Error: `A c= B does not c= A` means `A c= B & not B c= A`. The right side `c= A` is put into the
  list of the chain, and only then `ProcessNegative` wraps `gLastFormula` in a negation. The list
  keeps the predicate without the negation, and the chain is built from the list. So the sentence
  is read as `A c= B c= A`: the `.wsx` file and the verifier have no negation. A false sentence can
  be accepted and a true one rejected. No contradiction follows, because every later step sees the
  sentence without the negation too; but the text says something else than what was proved.
  The code after the parser (printer, transfer, analyzer) expects a negation in the list. The
  analyzer disposes of the negation and leaves it in the collection, which disposes of it again:
  `A does not c= B c= A`, the only form that reached this code, ends with error 1217 or 2041
  (it depends on the place of the sentence).
- Example: `chain15.miz`. T2 and T4 (`for A being set holds A c= A does not c= A`) are false and
  Pascal accepts them; T1, T3, T5 and T7 are true and Pascal rejects them with error 4. Rust
  accepts the true ones and rejects the false ones. No article of the MML has such a chain: the
  results on the whole MML are the same with and without the correction.
- Official system: not corrected yet; [pull request #22](https://github.com/MizarProject/system/pull/22)
  is open since 24 December 2026.
- Correction: put the negation into the list in place of the predicate; in the analyzer do not
  dispose of the negation by hand.
- Rust: `rust/mizar-parser/src/parseraddition.rs`, `sub_process_negative_scrap`. The analyzer of
  the port had no double disposal.

### 16. Redefinitions: the compatibility speaks of another argument (accepts false proofs)

- Where: `kernel/analyzer.pas`, `CompatibleArgs` (it adds to `gDefiniendumArgs`) and
  `Compatibility`.
- Error: the arguments of the redefined constructor are kept until a redefinition with a definiens
  uses them. A redefinition without a definiens leaves them, and the next one in the same block puts
  its own arguments before them. `ReNewArgs` then drops the first ones, so the old ones are used.
  After `redefine func ff a -> set` the redefinition `redefine func ff b equals a` (with `b` of the
  type `Element of a`) has the compatibility condition of `ff a`, not of `ff b`, and is proved by
  that. For predicates and modes `ReNewArgs` is not called, so the condition has too many
  arguments, also for a synonym with more loci than the original.
- Example: `redef29.miz` has three wrong redefinitions and proves `contradiction` from each. Pascal
  accepts those of the functor and of the attribute, and ends with error 2553 on the predicate;
  Rust gives error 4 in each. `redef30.miz` has correct redefinitions: Pascal rejects them with
  error 4 or ends with error 2553, Rust accepts them.
- Official system: corrected on 23 December 2026 by its authors (commit 2d06ae7).
- Correction: the same as in Pascal: empty the list before the new arguments are put in, and call
  `ReNewArgs` for predicates and modes too.
- Rust: `rust/mizar-kernel/src/analyzer/defs.rs`, `compatible_args` and `compatibility`.

## Files of the library

The distributed `prel/f/flexary1.the` and `prel/e/eulrpart.the` (MML 5.106) have 7 formulas with
`& ... &` whose upper limit has wrong numbers of bound variables, so it names other variables than
the text. For example the theorem of `FLEXARY1:def 9` has the limit `len (x.i)` instead of
`len (o.n)`. The exporter of 8.2.1 writes `flexary1.the` correctly, so the files seem to come
from an older one.

- Correction: make the two files again with the current `exporter` and `transfer`.
- Rust: the verifier takes the limits from the first and the last formula when it reads a formula
  (`rust/mizar-kernel/src/ellipses.rs`, `correct_limits`), so it works with both versions of the
  files. The accommodator still copies them unchanged, as Pascal does.

## No errors reported, but not a proof

Two things work as intended, in Pascal and in Rust, but matter if the exit code 0 is taken as a
proof, for example of an article written by a program:

- The pragmas `::$V-` and `::$S-` in an article turn the checking off.
- Files in a local `prel/` directory are used before those of the library. A local `xboole_0` can
  give `{}` or `empty` another meaning.
- In the same way a local `dict/xboole_0.voc` is used before the vocabulary of the library. With
  `meets` and `misses` exchanged in it, `{x} misses {x}` passes.

So check such an article for pragmas, and run it in a directory without `prel/` and `dict/`.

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

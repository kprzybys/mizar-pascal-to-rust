# mizar-kernel: porting notes

This crate ports what the analyzer does to load its environment
(`Load_EnvConstructors`, `LoadDefinitions`, `LoadPropertiesReg`), and the
iocorrel XML writer (`OutVRFFileObj`). The binary `envdrv` writes the same
`article.edm` as `tests/analyzer/envdrv.dpr`, and an empty `article.err`.
The check is `tests/parser/run_mml.sh parse` over `work/ana_inputs`,
compared with `work/env_golden` using `diff -r`.

## Modules (one per Pascal unit)

| Rust | Pascal | Contents |
|---|---|---|
| `lexicon` | lexicon.pas | the `ik*` sort letters |
| `limits` | limits.pas | `MaxArgNbr` and the other limits |
| `enums` | enums.pas | `ConstructorsKind`, `PropertyKind`, `ConstructorKind`/`ConstructorRepr` |
| `builtin` | builtin.pas | the requirement indices, `gBuiltIn` initial values, `InitReverseRequirements` |
| `xmldict` | xmldict.pas | the element and attribute names, `Prop2XmlElem`/`XmlElem2Prop` |
| `inout` | inout.pas | `MizXInStream` (on `mizar_parser::xml_parser`), `MizXOutStream`, `MizInStream.InInt` |
| `correl` | correl.pas | terms, types, formulas, attributes, clusters, constructors, copy/compare/eq/es/adjust/widening, `gTermCollection`, `CheckLociTypes`, the functor-cluster rounding up, `ConstrTypObj.RoundUp` |
| `roundcl` | roundcl.pas | `MCondClList`, `RoundUpCluster`, `TryRounding` |
| `identify` | identify.pas | the data only: `DefiniensObj`/`DefObj`/`PartDefObj`, `PropertyObj` |
| `iocorrel` | iocorrel.pas | the readers (`InVRFFileObj` with the `InMMLFileObj`/`InEnvFileObj` overrides), the three loaders and `LoadSGN` (`In_Pattern`), the writer |
| `generato` | generato.pas, express.pas | the `Exp` tree (`LoadTerm`/`LoadType`/`LoadFormula`/`LoadIPNColl`), the `Analyze` methods, `AnalyzeAttribute(s)`, `LevelRec`/`RSNREC`, `FrOpVarTypeOK`/`is_SethoodType` (identify) |
| `ellipses` | ellipses.pas | `ProcessEllipses` |
| `justhan` | justhan.pas | `InferenceObj`, the references, `IterStepObj` (data only) |
| `analyzer` | analyzer.pas | `Analyze` and the non-definitional items (see below) |

The Pascal globals are the fields of `Kernel` (lib.rs). Procedures that only
read the constructor tables and `gBuiltIn` take `&Tables`. The `Es*`
procedures also take `&mut Subst` (that is `gSubstTrm`).

## Ported / not ported

Ported: the data structures, plus every procedure the three loaders and the
writer reach.

Step 2b-1 adds the analyzer (`Analyze`, the driver `anadrv`) for everything
outside definitional blocks: reservations, sections, schemes, theorems,
canceled items, all statements and their proofs (`Reasoning`,
`PerCasesReasoning`, `Demonstration`, the diffuse reasoning `now`/`hereby`
with `ReasResult`, iterative equalities, private functors/predicates,
`set`/`reconsider`/`consider`), with `SpreadAtomicFormula`, `Matches`,
`SpreadFrm`/`MakeDefiniens` of identify. `Definition`, `Registration` and
`Notation` panic with "not ported yet: step 2b-2"; everything only they
reach (`DefStruct`, `DefPredTail`, `DefFuncTail`, patterns, redefinitions,
clusters, properties, `gCorrCond`, `CloseDef`, `AppendLocus`, `ParamDecl`,
`GetConstQualifiedList` as `get_qualified_list(-1)`) is not ported.
`ANADRV_EXPORTER=1` runs `Transfer2Exporter` and `Analyze` with
`Verifying` false and `AxiomsAllowed`; the exporter's `Save*` are not
ported.

Not ported:
- identification and reductions.
- the checker paths. `ItIsChecker` is false, and the strict `gStrictCompare`
  path is the only one used.
- `CompRdTrms`.
- the readers' `InitP`. Because it is missing, `nPattNr` and `nVarId` are
  always 0, so `pid`/`vid` are never written.
- `Out_*` for objects that do not occur in an environment.
- `BinFrmObj` reading.
- `mizar-numbers` is not needed: the loaders do no numeric arithmetic.

Things the analyzer never sets are panics, not ports. If any of them is
reached, the program stops with a message:
- `InferConstDef` (InfConst)
- `ItTyp` (set only in definitions)
- `ErrorCluster`. This produces a nil cluster in Pascal; it is checked to be
  absent in the inputs.

`RunTimeError`, `MizAssert` and nil dereferences become panics with the
Pascal error number.

## Aliasing and pointer identity

1. **FunctorCluster rounding in place.** `Load_EnvConstructors` rounds
   `nConsequent.Upper` of each functor cluster in place. The rounding up
   (`RoundUpTrmTypeWithType`) reads the uppers of all functor clusters,
   including the one being rounded and its intermediate state.
   - Ported as `Rc<FCluster>` with `upper: RefCell<AttrCollection>`.
   - No borrow is held across nested calls: `RoundUpWith` borrows the
     consequent only for `EnlargeBy`.
   - `round_up_cluster` takes a `&RefCell<AttrCollection>`. Local clusters
     are wrapped in a temporary RefCell.
2. **gTermCollection pair types.** `InsertTermInTTColl` inserts the pair
   first, then rounds up its `nTyp` in place. Nested `GetTrmType` calls for
   the same term see the intermediate type.
   - Ported as `Vec<Rc<TTPair>>` with `typ: RefCell<Typ>`.
   - A local `Typ` is authoritative. After each change, its `upper` is
     written back to the pair (`round_up_trm_type_with_type` with
     `pair: Some(..)`).
   - Nested calls never change an existing pair, so the two stay equal.
3. **CheckLociTypes pointer comparison.** It compares `gSubstTrm[i]` with
   the snapshot `lSubstTrm[locus][i]` by pointer.
   - Substitution entries are `Option<Rc<Trm>>` and are compared with
     `Rc::ptr_eq`. Snapshots clone the `Rc`s, so the identity is preserved.
4. **IsSubsetOf with Es.** It saves `gSubstTrm` and restores it after each
   failed comparison. Ported as a clone of the vector of `Rc`s.
5. **LocArgTyp and BoundVar** hold pointers to types in Pascal. Here they
   hold copies. This is safe because the pointees are not changed while
   they are referenced.
   - Exception: `Load_EnvConstructors`'s RCluster loop rounds the
     primaries one at a time. Pascal's `LocArgTyp` points to the same
     objects, so a later primary sees the already-rounded earlier ones. The
     port reproduces this by copying the primaries into `LocArgTyp` again
     before each one.
6. **gAttrCollection.** In Pascal, attributes without arguments are shared
   through `gAttrCollection` (`fCollected`). This has no observable effect
   on the output and is not reproduced: every `Attr` is owned.

## Quirks reproduced (not fixed)

- `In_ConjFormula` is the InMMLFileObj version: it does no flattening, and
  produces a `ConjFrm` even with 0 or 1 conjuncts.
- Cluster readers set `upper := CopyCluster(lower)`. `InEnvFileObj.In_Type`
  rounds up the upper only once `AfterClusters` is true, using the type
  whose upper is still the lower.
- `In_PropertyReg` reads its argument types with `In_ArgList`, which does
  not set `LocArgTyp`. Its types are therefore rounded up with stale
  `LocArgTyp` entries left by earlier loading (the last definiens etc.).
- `In_EnvDefiniens` sets `LocArgTyp[k]` after reading each primary, so
  later primaries see the earlier ones.
- `CheckLociTypes` backtracking: the loop is
  `until (ll >= Count) or (gSubstTrm[ll] <> nil)`, followed by
  `fail if ll >= Count`. As a result, the last locus can never be
  backtracked to.
- `CompareFrms` applies `SkipLocPred` to the first formula only.
  `CompareTrmLists` and `CompTrmLists` assume the second list is not
  shorter; if it is, they panic (a nil dereference in Pascal).
- `EqFrm` on conjunctions of different lengths flattens one level.
- `EqFrm` on the equality predicate (`rqEqualsTo`) is symmetric.
- `WithinTrmList` (`RenBound`) is a run-time error 2018 for lists of
  `MaxElemNbr` (20) or more terms, even though it processes the first 20.
  `WithinTrm` panics on `qua` terms (error 2053).
- `NewNegDis` removes double negations while reading.
  `NewUniv`/`NewQualFrm` give an incorrect formula when a part is
  incorrect. `NewStandardTyp` with mode 0 and `NewFuncTrm(0)` give
  incorrect objects.
- `SwapArguments` swaps the positions min/max of `fFirstArg`/`fSecondArg`.
  It asserts 2578 and panics when the two are equal or 0.
- `fSuperfluous` is a byte; the `superfluous` attribute is truncated to a
  `u8`.
- `Out_Constructor` for item 0 (`relnr` 0) writes `aid=""` and no `relnr`.
  Struct types are written with kind `G` (`ikTypStruct`).
- `gTermCollection` is cleared (`FreeAll`) after each cluster, each
  constructor, each definiens and each property registration, and once
  more at the end of `Load_EnvConstructors` (`Done`).

## Not reproduced (documented differences, unreachable on the MML)

- **Stale Instantiation entries.** `InstTyp`/`InstCluster` set
  `Instantiation[1..Count]` and leave older entries beyond `Count`
  untouched. A locus beyond the list would read a stale term in Pascal.
  Here those entries are `None`, and reading one panics.
- Pascal has no range checks on the arrays (`LocArgTyp`, `BoundVar`,
  `nAttrClusters` up to `MaxAttrNbr`, `Instantiation`). The port panics on
  an overflow.
- `In_Constructor1` leaves `structmodeaggrnr`/`aggregbase` uninitialized
  when the attribute is absent. The port uses 0. Every StructMode and
  Aggregate in the inputs has the attribute.

## Analyzer (step 2b-1)

State. The globals of correl/generato (`FixedVar`, `LocFuncDef`,
`LocPredDef`, `CurSchFuncTyp`, `g`, `Notat`, `SchFuncArity`, `ReservedVar`,
`gTermScope`, `gExactly`, errhan's error file and `CurPos`, inout's
`InFile`) are fields of `Kernel`; the globals of analyzer.pas are fields
of `Analyzer`. `FixedVar[i].nIdent` lives in `OutVrfFile::fixed_var_ident`,
because `Out_VarTerm` writes it as `vid`. Every `InFile.InPos` sets `CurPos`
(`Kernel::in_pos`), as in Pascal: the positions written with `CurPos`
depend on that.

Saving `g`. Pascal copies `LevelRec` by value (`L:=g`) and restores it in
`DisposeLevel` (`g:=f`). The port saves the scalars (`SavedLevel`), takes
the `LastEntry` chain out of `g` while it is saved (nothing reads the
outer chain in between; the diffuse reasoning sets `g.LastEntry:=nil`
anyway) and handles the thesis per caller: `Demonstration` takes the outer
thesis and puts it back; `PerCasesReasoning` keeps a copy of `C.Thesis`
(never mutated: each case assigns a new `g.Thesis` before mutating it) and
restores it after each case; the diffuse reasoning leaves `g.Thesis` as it
is. `DisposeLevel` keeps the `FixedVar` values it disposes in Pascal (the
memory stays readable there too).

Quirks reproduced:
- `Decompose` reads `Items^[1]` after `AtDelete(0)`; `AtDelete` does not
  clear the slot, so it is the remaining conjunct (correct by accident).
  The tail of a longer conjunction keeps its pattern number.
- `DiffPerCasesReasoning` calls `MarkTermsInTTColl` once but
  `DisposeLevel` (`RemoveTermsFromTTColl`) once per case or suppose block,
  so `gTermScope` drops below its level with more than one block.
- `Matches` (`InitEssentialsArgs`) clears `gSubstTrm` but not `gExactly`.
- In `ChopVars` with `fWidenable`, a nil `Widening` is dereferenced (panic);
  without it the loop exits.
- `ChopVars` increments `gFixedBase` per chopped variable; the loop bounds
  are fixed at the start.
- `SpreadAtomicFormula` leaves `lWord.Nr` and `lArgs` undefined for formulas
  other than predicates, attributes and qualifications by a mode without
  lower attributes; no definiens has such a kind, so they are not read.
- `Justify` and `RegularStatement` treat only `"` as an inference marker; the
  inference kind (`'` by, `"` from) is the next word.
- `reconsider` reads its terms with `FixedVar[i].nTyp` not yet set; the
  identifiers are resolved by the parser, so the new constants cannot occur
  in the type.
- `PerCasesReasoning` writes the thesis after the per cases with
  `lThesis` (marked broken in the Pascal comment); `itisCase` is undefined if
  there is no block (the parser always gives one).
- `DiffPerCasesReasoning` writes `NewInCorFrm` when its result is nil; the
  result cannot be nil (every `repeat` runs once), but a nil result read by
  `ReasResult` or a case would be a nil dereference (panic here).
- `SkelList`/`SkelSnt` on an error leave the entry unlinked (leaked).
- `WithinTrmList` processes at most `MaxElemNbr` terms and fails with
  RunTimeError 2018 for lists of 20 or more.
- Numerals and `it` have no position; Pascal leaves `ExpPos` undefined and
  never reads it.

Ellipses (`ProcessEllipses`, ellipses.rs). Pascal keeps pointers to term
slots; here a slot is a path from the root, followed in both formulas
in parallel; pairs live in a `Vec` with the parent as an index. `ExpandFlex*`
(checker) is not ported. rqNatural and rqLessOrEqual are local constants.
Quirks reproduced:
- `CollectTermsFromFormulas` does not skip private predicates (the
  equality tests do) and does not compare predicate numbers.
- Conjuncts and cluster attributes are paired by position with the count
  of the first formula; a shorter second list is read past its end in
  Pascal (panic here), also for argument lists (a nil pointer).
- Choice terms pair only the mode arguments, not the clusters.
- Private functors are paired through their arguments, while `StrictEqTrm`
  compares their expansions.
- `EllipsesEqFrm` compares shapes only (no terms, no attribute arguments,
  flexary formulas without expansions); for `=` it takes two arguments of
  each side.
- `StrictEqTyp` compares mode arguments with the non-strict `EqTrmList`;
  choice and Fraenkel terms in `StrictEqTrm` use `EqTyp`/`EqFrm`.
- `FindDifference` goes up from the first path only; a single path is
  returned without the natural-number check (errors 286/287 come later).
  `HasNaturalAdjective` calls `GetTrmType` (it can add to
  `gTermCollection`), so the short-circuit order is kept.
- A replaced slot inside an already-replaced term is written into the
  discarded term in Pascal (no effect); the port skips the write, and the
  writes into the unused second copy.
- `LociToBoundVar` turns every locus of the expansion into the new bound
  variable.
- The result is built from the original arguments; the guard terms go into
  the flexary formula and the expansion gets copies of the guards; the
  guard predicates and the flexary formula have pattern number 0.

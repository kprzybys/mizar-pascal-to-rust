# mizar-kernel: porting notes

Build and checks: `make` (or `cargo build --release` in `rust/`) needs only
cargo and make, no fpc. The Pascal oracle is built with `make pascal-ref`
(tag `pascal-last`, needs fpc). `./test.sh` runs the unit and
characterization tests; the golden masters are `tests/envtools/check.sh`,
`tests/r6tools/check.sh` and `tests/mml/` (`run_verifier.sh`,
`run_chktest.sh`). Recorded Pascal quirks and exemptions: `PASCAL_QUIRKS.md`.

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
| `identify` | identify.pas | the data (`DefiniensObj`/`DefObj`/`PartDefObj`, `PropertyObj`, `IdentifyObj`, `ReductionObj`, `EqualsDefObj`), `EqualsExpansion`, `ExpandTrmIfEqual`, the `CollectConstIn*` family |
| `iocorrel` | iocorrel.pas | the readers (`InVRFFileObj` with the `InMMLFileObj`/`InEnvFileObj` overrides), the three loaders and `LoadSGN` (`In_Pattern`), the writer |
| `generato` | generato.pas, express.pas | the `Exp` tree (`LoadTerm`/`LoadType`/`LoadFormula`/`LoadIPNColl`), the `Analyze` methods, `AnalyzeAttribute(s)`, `LevelRec`/`RSNREC`, `FrOpVarTypeOK`/`is_SethoodType` (identify) |
| `ellipses` | ellipses.pas | `ProcessEllipses` |
| `justhan` | justhan.pas | `InferenceObj`, the references, `IterStepObj`; `StartRefs`, `InsertRef`, `CollectRef1`, `CollectRefs` (the checker stage) |
| `analyzer` | analyzer.pas | `Analyze` and the non-definitional items (see below) |
| `extunit` | extunit.pas | the exporter after `Analyze`: `SaveFormats` .. `SaveProperties`, `AddArticleConstr` |
| `inlibr` | inlibr.pas | `InConstrNum` |
| `outlibr` | outlibr.pas | `ReadSignatureList` |
| `formats` | formats.pas | `Out_Format` (on `MizXOutStream`) |
| `schemhan` | schemhan.pas | `SchRefItem`, `SchemeStateKind` (data only) |
| `stdprep` | stdprep.pas | `StdBlockObj.InitPrepData`, `InLibraries`, `CollectFuncInTrm`, `CollectConstInEnvConstructors`; the `StdBlockObj`/`StdItemObj` handlers (methods of `Prep`), `FreeConstDef`, `RoundUpFurther` |
| `mizprep` | mizprep.pas | `MizPBlockObj.InitPrepData` (.ref); the `PrepHooks` trait (`ChkInference`, `DisplayLine`, the virtual methods the review tools override); `FinishSimpleJustification`, `FinishIterEquality`, `Justify`, `SchemeInfer`; `StdBlockObj.IntroducedLabel` |
| `prepstage` | mizprep.pas, rschecker.pas, extunit.pas | `ClassicalChecker`, the exporter's checker, the checker stage `check` (generic over `PrepHooks`) and `export_prep` |
| `prephan` | prephan.pas | `MPrepParser` and `Prepare` (the `Prep` state: block stack, `nLast*`) |
| `prepobj` | prepobj.pas | `BlockKind`, `ItemKind`, the block and item records |
| `propcoll` | propcoll.pas | `PropositionKind`, `PrepProposObj`, `MPropList` |
| `schemes` | schemes.pas | `Schematize` (`SchEqFrm`, `SchEqTrm`, `SchEqTyp`, `SchWidennings`, ...) |
| `prechecker` | prechecker.pas, ellipses.pas (the checker part) | `PreInstCollection` (`PreInst`, the evaluations as `Eval`), `PreCheck` and what it calls, `ExpandFlexAsTrue/False`, `ExpandFlex` |
| `checker` | checker.pas | `InferenceChecker` up to the equalizer (the trace of the test driver) |
| `driver` | verfinit.pas, monitor.pas | the pipeline up to `Analyze` and the run-time error exit, shared by `anadrv` and `chkdump` |
| `analysis` | (kernel/rsanalyzer.pas, kernel/rschecker.pas) | the plain Rust API the verifier and the exporter call: `analyze` (the analyzer stage), `check` (a wrapper of `prepstage::check` with `ClassicalChecker`), `export`; see "The verifier's checker stage in Rust (step 3)" |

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
`SpreadFrm`/`MakeDefiniens` of identify. Step 2b-2 adds `Definition`,
`Registration` and `Notation` with all they reach (analyzer/defs.rs, see
"Definitional blocks" below).
`ANADRV_EXPORTER=1` runs `Transfer2Exporter` and `Analyze` with
`Verifying` false and `AxiomsAllowed`, then (step 2c, see "Exporter"
below) the exporter's steps up to `SaveProperties`.

Not ported:
- the checker's use of identifications and reductions (the analyzer only
  registers and writes them).
- the checker paths. `ItIsChecker` is false, and the strict `gStrictCompare`
  path is the only one used.
- `CompRdTrms`.
- the readers' `InitP`. Because it is missing, `nPattNr` and `nVarId` are
  always 0, so `pid`/`vid` are never written.
- `Out_*` for objects that do not occur in an environment.
- `BinFrmObj` reading.

Things the analyzer never sets are panics, not ports. If any of them is
reached, the program stops with a message:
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
  untouched (`InstSubstTrm`: beyond the first nil of `gSubstTrm`). A locus beyond the list would read a stale term in Pascal.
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
  variable. (Pascal only: corrected in Rust, error 9 of PASCAL_ERRORS.md;
  the Rust code marks the place with `PLACE` and changes only that locus.)
- The result is built from the original arguments; the guard terms go into
  the flexary formula and the expansion gets copies of the guards; the
  guard predicates and the flexary formula have pattern number 0.

## Definitional blocks (step 2b-2)

`analyzer/defs.rs` ports `Definition`, `Registration`, `Notation` and what
only they reach: `OpenDef`/`CloseDef`, `Parametrization`, `ParamDecl`,
`AppendLocus`, the patterns (`GetPattern`, `CheckAccess`, the `Def*`,
`Redef*` and `Notat*` pattern procedures, `DefExpandableMode`), the
constructors made from them (`Insert*`, `InitForPattern`), the correctness
conditions (`gCorrCond`, `Correctness`), `ReadDefiniens`, the properties
(`ProcessProperties`), `CreateDefinientia`, `DefinitionalTheorems`,
`DefStruct`, the clusters (`DefExistentialCluster`,
`DefConditionalCluster`, `DefFunctorCluster`, `RegisterCluster` of correl,
`RoundUpItem`), `DefIdentify`/`FindPattern`, `DefReduction`
(`ReductionAllowed` of correl) and `DefProperty`. The globals of this part
of analyzer.pas are the fields of `DefState` (`Analyzer::d`); the
extension parts of the `MExtList`s (`Notat[..].fExtCount`, the clusters
inserted with `InsertExt`) are the `*_ext` fields of `Kernel`: lookups see
only the main lists, `CloseDef` appends them (`AddExtItems`).

The incorrect expressions and `verum` (`InitExp`) keep `CurPos` as their
position, which the errors of an attributed type with such a subject
use. `anadrv` parses with `AxiomsAllowed` false also for the exporter,
which sets it only after the parser (extunit.pas).

`anadrv` reproduces the crashes: a panic "OverflowError N", "MizAssert N"
or "RunTimeError N" ends as `RunError(97/98/99)` does in Pascal: error N at
`CurPos` in the .err file (the exit procedure of monitor.pas), the .xml
cut to the part its 16 KB buffer (InOutFileBuffSize) had flushed, and the
exit code 97/98/99. The release profile aborts on panics, so this is
done in the panic hook, through a pointer to the analyzer.

State kept as in Pascal:
- `DefNode.nPrefix` (the `g.LastEntry` when the definiens was read) is kept
  as the chain length then; the chain of the block only grows, so the
  entry is found by skipping the newer ones.
- `gDefiniens` is reset only by `ReadDefiniens`, so `ProcessProperties`
  of an item without a definiens (an expandable mode, a structure) sees
  the definiens of an earlier item.
- `gDefiniendumArgs` grew over the block (`CompatibleArgs` prepends);
  `ReNewArgs` drops the first ones. Corrected later (Pascal error 16).
- `gPrimaries` beyond `gPrimNbr`, `LocusAsConst`, `ConstNr`, `gSelectorNr`
  are left as they were (disposed or stale in Pascal); `gPropertyCond` too
  (a property registration other than sethood justifies the previous one).
- `ItTyp` is set to nil at the start of each item and not after it (Pascal
  disposes it, the pointer dangles): `NotatFuncPattern` passes nil.
- `RedefAntonym`, `gRedef` and the correctness conditions are not reset in
  `Notation`.
- `Registration` calls `RemoveTermsFromTTColl` twice (in `DisposeLevel`
  and at its end) after one `MarkTermsInTTColl`.

Quirks reproduced:
- The redefinition searches (`Redef*Pattern`, `Notat*Pattern`) take the
  loop variable after the loop as `fRedefNr - 1`: the index found; 0
  after a loop that ran out (-1 for an empty list, FPC leaves the last
  value); without a loop (format 0) it is undefined in Pascal, 0 here.
- `TheFormula` (properties) without a definiens in a redefinition builds a
  predicate formula from the last predicate pattern, also for functors.
- `Associativity` and `Transitivity` are error 77.
- `Correctness` with `correctness`: `NewConj(cFrm, gCorrCond[k])` may
  change or dispose `gCorrCond[k]`, which is written afterwards: when it is
  a conjunction and `cFrm` is not, `cFrm` is inserted into it first; when
  both are conjunctions, it is written as an empty conjunction (its
  conjuncts were moved); a disposed verum is still written as verum.
- `CheckAccess` calls `InitAccess`, so the loci `DefStruct` marks just
  before it for the aggregate are cleared.
- `DefStruct` sets `FixedVar[g.VarNbr].nTyp` to a copy of each prefix (to
  analyze the selector) and disposes it; the dangling pointer is not read.
- `FindPattern` mixes the numbers of fixed variables (the visible
  arguments) with locus numbers (`CollectLoci` over
  `gPrimaries[v-gDefBase]`) in one set; `DefIdentify` uses them as locus
  numbers (`LociOcc`). They agree when `gDefBase` is 0.
- `not rdSet.ElemNr(rNr) >= 0` is `(not ElemNr) >= 0` (bitwise not), which
  is true exactly when the element is absent: correct by accident.
- `AnalyzeCluster` checks `fConsistent` of the copied type, which the
  attributes are never added to; the attribute sign is flipped unless
  the attribute node is negated.
- `ProcessProperties` reports the property element before checking it;
  status 0 (no property of that kind for the item) justifies an incorrect
  formula without an error.
- `DefinitionalTheorems` writes `constrkind`/`constrnr` only for K, M, R, V.

Not reproduced (unreachable on the MML):
- After `NewNegDis` of an antonymic identify pattern Pascal copies a
  freed formula.
- An uninitialized `lPattNr` in `FindPattern` (pattern not found) is 0
  here; the pattern is then only used in an incorrect condition.
- Index ranges of `LociOcc`/`gPrimaries` with numbers out of
  `1..2*MaxArgNbr` (no range check in Pascal) are panics here.

## Exporter (step 2c)

`extunit` ports what `MSMExportArticle` does after `Analyze` when
`ErrorNbr = 0`, up to `SaveProperties`: `SaveFormats` (.dfr),
`InConstrNum`, `ReadSignatureList`, `AddArticleConstr`, `SaveSignature`
(.dno, .dco, .dcl), `SaveDefinitions` (.def), `SaveIdentify` (.did),
`SaveReductions` (.drd), `SaveProperties` (.dpr). `OutMMLFileObj` is
`OutVrfFile` with `mml` set (its overrides of `Out_Type(WithId)` and the
cluster writers, plus `OutSgn`, `OutConstrCounts`, `Out_Vocs`,
`Out_PatternWithFormat`); `InMMLFileObj.In_Vocs` is `iocorrel::in_vocs`.
The globals it sets are `Kernel::trans` (gTrans), `constr_nbr`
(gConstrNbr) and `imp_sgn_names` (gImpSgnNames). `DisposeAnalyze`,
`Prepare` and `SaveTheoremsAndSchemes` (.the, .sch) are not ported.

State as in Pascal:
- `gFormatsColl` is what `TransferToExporter` leaves: .frx loaded again
  (formats the transfer collects are not in it); `gFormatsBase` is the
  number of formats of .frm (`ParseArticle`). `anadrv` loads both.
- `Definientia` is written whole; the exporter does not load the
  environment's (`Verifying` is false).
- Only the main parts of `Notat` and the cluster lists are written (the
  extension parts are empty after `Analyze` anyway).

Quirks reproduced:
- `Transf` and `STrans` are the identity: analyzer.pas (with
  `ANALYZER_REPORT`) sets `DoCtrans` and `DoStrans` to false in `Analyze`
  and the exporter never sets them back. So the gTrans that
  `InConstrNum`/`AddArticleConstr` build is not read by the writers, and
  the symbol numbers of the `L`/`J` formats (`STrans('G', ..)`) are
  written as they are.
- `OutMMLFileObj.Out_TypeWithId` writes no upper cluster and has no case
  for the incorrect type (`ConstructorKind` fails on its kind); its
  `Out_RCluster`/`Out_CCluster`/`Out_FCluster` write no upper cluster of
  the consequent.
- `OutSgn` with an empty imported signature writes an empty `Signature`,
  without the current article even when the article has constructors;
  .dco is written with `WriteCurArticle` false.
- .dfr is written with the indenting `XMLOutStreamObj` (and
  `MFormatObj.Out_Format`), the other files with the kernel's
  non-indenting `MizXOutStream` (and formats.pas's `Out_Format`).
- `Out_PatternWithFormat` writes neither `formatnr` nor `relnr`, and is
  called also for a pattern with the format 0 (Pascal reads
  `gFormatsColl.Items^[-1]`; a panic here, as for a number beyond the
  list).
- `Out_Constructor` in .dco gets the index in `Constr[c]` as `relnr`.
- `In_Vocs` adds up the counts of a symbol kind in a `word` (wrapping).

Not reproduced: a run-time error during these steps. Pascal would report
it at `CurPos` in the .err file with the complete .xml (closed by
`Analyze`); `anadrv` does not catch panics there (the analyzer's panic
hook is reset after `Analyze`).

## Checker environment (step 2a-1)

`MizPBlockObj.InitPrepData` (mizprep) is `Kernel::init_prep_data`: the
three `ReferNbrLoad` of .ref (`sch_refer_nbr`, `theo_refer_nbr`,
`def_refer_nbr`), then `StdBlockObj.InitPrepData(false)` (stdprep,
`std_init_prep_data`): `InferConstDef`/`InferConsts` reset,
`Load_EnvConstructors`, `LoadEqualities` (.dfe), `LoadExpansions` (.dfx),
`LoadPropertiesReg`, `LoadIdentify` (.eid), `LoadReductions` (.erd),
`gEquals` (`EqualsExpansion`, kept when `CollectFuncInTrm` of the
expansion has not the pattern's functor), `gFuncIds` (by `AdjustedNr`),
the round up of the identifications' primaries, then
`CollectConstInEnvConstructors` and `InLibraries` (.eth into
`ord_theorem`/`def_theorem` with their inference constants collected;
.esh into `ord_scheme`). `CollectConstIn*` reach `CollectInferConst`
(with the numeric values, by `mizar-numbers`) and `CollectEqualsComst`,
and these `ExpPrivFuncInTrm`, `CopyExp*`, `InstSubstTrm`,
`ExpandTrmIfEqual`.

The binary `chkdump` is `tests/checker/chkdump.dpr` with
`CHKDUMP_ENVONLY=1` (other modes are refused): the pipeline of `anadrv`
(the shared `driver` module), then `InitPrepData` and `DumpEnv` to
article.cdm. The check is `tests/parser/run_mml.sh parse` over
`work/chk_inputs` with `PARSDRV=work/chkdump_rs.sh OUTEXTS="cdm err"`,
compared with `work/chk_golden_env` by `diff -r`.

Design, for the rest of the preparator (step 2a-2):
- The checker stage gets a fresh `Kernel` (the Pascal analyzer of the
  golden master is the Rust one behind the C interface, so the Pascal
  globals are fresh too), with the errors of the analyzer and `CurPos`
  (1, the analyzer's column), as `ReviewArticle` leaves it.
- The new globals are `Kernel` fields named after them: `eq_definientia`,
  `ex_definientia`, `identifications` (`Rc`, shared with `gFuncIds`
  lookups), `reductions`, `equals`, `func_ids`, `equals_expansion_level`,
  `infer_consts`, `only_constants`, the three `*_refer_nbr`,
  `ord_theorem`, `def_theorem`, `ord_scheme`. `InferConstDef` is
  `Tables::infer_const_def`, because `EqTrm`, `EsTrm` and `CopyTrmType`
  (which take `&Tables`) read it.
- `InferConstDef` (an `MSortedExtList`): `items` in insertion order (an
  InfConst's `VarNr` indexes it), `index` sorted by `CompTrms` of the
  definitions; `infer_const_find` gives the leftmost match,
  `infer_const_insert` places a new one after the equal ones.
- `MLexemAndListList` is `LexemAndListList<T>`: the lists in the order the
  lexems were inserted, found by lexem. `gFuncIds` holds indices into
  `identifications` (pointers in Pascal; `DumpEnv` writes `IndexOf`).
- `OrdTheorem`, `DefTheorem`, `Ord_Scheme` are vectors sorted by key with
  the (0,0) item first; `insert_by_key` drops an item whose key is
  present (`Duplicates` false).
- The main block's `MarkTermsInTTColl` (`StdBlockObj.Init`) is done by
  `chkdump` before `init_prep_data`; the block objects of 2a-2 take it
  over. `Propositions` is not created (it is empty and unread here).
- `OutVrfFile` has `expand_infer_consts` (nExpandInferConsts, true by
  default) and `infer_const_def` (the definitions, kept by the caller as
  `fixed_var_ident` is): `Out_Term` writes an InfConst as its definition
  or, when false (as the dump), as `Out_VarTerm` does.
- `gCollConstLevel` is not kept (only counted, never read).
- `driver`'s panic hook reports a run-time error during `Analyze` as
  before (the .xml cut to the flushed buffers) and, once
  `set_checker_kernel` is called, at the checker kernel's `CurPos` (no
  .cdm: the Pascal opens it in `DumpEnv`).

Quirks reproduced:
- `EqualsDefObj.Init` does not set `nConstr.Nr`: `Equal nr="0"` in the
  dump.
- `In_Identify`/`In_Reduction` read the primaries with `In_TypeColl`,
  which does not set `LocArgTyp`.
- The round up of an identification's primaries sees the earlier ones
  rounded up (`LocArgTyp` points to the list's types).
- `CollectConstInCluster` builds a new cluster by `Insert`, so an
  inconsistent cluster becomes an empty consistent one.
- `In_ArgColl(CurSchFuncTyp)` fills `CurSchFuncTyp` as it reads, and
  `SchTypes.MoveCollection` leaves it empty.
- A theorem or scheme that is not referenced is skipped by `NextTag`
  (attributes skipped, end tags set the element name).
- An already present theorem key is not inserted, after its constants
  were collected (they stay in `InferConstDef`).

Not reproduced (unreachable on the MML): `ErrorIdentify` and
`ErrorReduction` give nil in Pascal (dereferenced later); here a panic.
An `Identify` with another `constrkind` leaves the patterns uninitialized
in Pascal; here a panic. Collected types are collected on a copy and
written back (Pascal does it in place; the same unless a type reaches
itself).

## Checker-stage preparator (step 2a-2)

Ported: `Prepare` with the whole `MPrepParser` (prephan), the `StdBlockObj`
and `StdItemObj` handlers (stdprep), the `MizPItemObj` justification
(mizprep: `FinishSimpleJustification`, `FinishIterEquality`, `Justify`,
`ChInferObj.Justify`, `SchemeInfer`), propcoll, `Schematize` (schemes),
the references of justhan (`StartRefs`, `InsertRef`, `CollectRef1`,
`CollectRefs`, `PremNbr`/`Reference`/`RefPos`/`InferOK` as `Kernel`
fields), the `In_Vrf*` readers of iocorrel the parser calls (`vrf` flag of
`MizXInStream`: `In_VrfType`, `In_VrfConjFormula`, the clusters,
identify, reduction, property, constructor, pattern, definiens),
`InferConstDef.FreeItemsFrom`, `BinIntFunc.Down`/`Value`.

Design:
- `Prep` (prephan) is the parser with the state of the preparator: the
  block stack (`gPrBlockPtr` with its `Previous`), each block with its
  item stack (`nCurrItm`), and the `nLast*` objects. The virtual methods
  of `PrepBlockObj`/`StdBlockObj`/`MizPBlockObj` (and the items') are
  flattened into methods of `Prep` dispatched by kind (only MizP objects
  exist in the checker stage).
- The checker is behind one seam, `mizprep::Checker` (since R1.1
  `mizprep::PrepHooks`, see "The review tools' preparator"):
  `chk_inference(&mut Kernel, var_nbr)` is `ChkInference(fBlock)`
  (references in `k.reference`, `k.ref_pos`, `k.prem_nbr`; FixedVar and
  InferConstDef in `k`), and `justify_hook` is the test driver's
  `DumpPItemObj.Justify` (a no-op by default). `chkdump` implements it
  with the dump of `chkdumpp.pas` in the `CHKDUMP_NOCHECK=1` mode
  (`By` without `Verdict`, `From` with the errors of `CollectRefs`
  counted and taken back).
- `nDefined` holds indices (`Defined`) into the global lists where the
  constructors and clusters are put (constructors when parsed, clusters
  when their item finishes), renumbered in place at the block end (the
  clusters through `Rc::get_mut`: nothing else holds them then).
- `front_end` returns the pragma tables too; the intervals become
  `k.verify_pragma_intervals`/`k.scheme_pragma_intervals`.
- `Schematize` state (`gFConstSubst`, `gFFuncSubst`, `gFPredSubst`,
  `gCurSchTypes`, `gSchErrorNr`) is a local struct; the snapshots of
  `SchIsSubsetOf`/`SchIsSupersetOf`/`SchWidennings` are clones.

Quirks reproduced:
- `FreeConstDef` inserts the kept constants into the sorted index by
  their definitions before the renumbering; their `fEqConst` keep the
  numbers below the new count that are not renumbered (also numbers of
  disposed constants).
- `RoundUpFurther` never extends the set of rounded-up constants.
- `FunctorCluster` is not re-sorted after the renumbering at a block end.
- `Schematize` leaves `BoundVarNbr` 0; `SchEqFrm` of universal formulas
  leaves `BoundVarNbr` increased when the types differ; `SchWidennings`
  of structures is true once the fields are a subset, whatever the
  widening path gives.
- `SchemeInfer`: the scheme's types and propositions are cleared once
  its reference count (`SchReferNbr.Down`) reaches 0.

Aliasing: `SchTypes` shares the types of `CurSchFuncTyp` in Pascal
(`move`); here a clone (nothing changes them before the block ends).
`In_Pattern` sets `LocArgTyp` to the primaries it then disposes (dangling
in Pascal); here a clone (not read afterwards in the checker stage).

Not reproduced / unverified: the position of an `ErrorInf` inference is
garbage in Pascal (`CurPos` is set from it); here (0,0) — nothing reads
it before the next inference. A run-time error inside the preparator
writes no .cdm (the Pascal closes it in finalization); none occurs on
the golden corpus. `SchProps.Insert(nil)` is an incorrect-formula
placeholder until the thesis replaces it.

## Checker: prechecker and InferenceChecker up to the equalizer (step 2b-1, partial)

State: `prechecker.pas` (with the checker part of `ellipses.pas`) and
`InferenceChecker` of `checker.pas` up to the loop over the disjuncts
are ported; the equalizer and the unifier are in the next sections.

Test mode: `chkdump` with `CHKDUMP_TRACE=1` (as the Pascal driver,
`tests/checker/chkdrv.sh CHKDRV=trace` runs it) runs
`inference_checker` in each `By` and writes `<Trace>` with the records
(`<T k="N" v=".."/>`, `EmitTrace`) and then `<Verdict>` with ChErrNr,
which are reported as errors (ErrImm). N, E, C, T (and F) are written,
see the next section.

- The globals of prechecker (ConstOvfl, LatOvfl, TrivialError, gVarNbr,
  ConstBase, Basic) and gZeroFunctor of ellipses are `k.pre`
  (`PreGlobals`). gZeroFunctor is kept from one ExpandFlex to the next,
  as in Pascal (a flex-conjunction from the numeral 0 uses the last one).
- The procedure variables InitVarBase/SetVarInTrm/NewVariable (and
  gBasicPtr) are `pre.free_vars`: false, the constant versions PreCheck
  sets; true, the free versions of the unifier (see "the unifier").
- `PreInst` keeps Limit and Delta: an insertion into a full collection
  with Delta 0 is the overflow (ListError: Done, LatOvfl, Count 0,
  nOverflow); only JoinWith past MaxInstNbr (6000) can reach it.
  `status` is LatStatus (Top < Generator < Regular): Done frees only a
  Regular collection, so `Done; Count:=0` of a Top leaves a Top with
  Count 0 (`top_count`; `done_count0`), and the paths of UnionWith/
  JoinWith depend on the status as in Pascal. Generator is set by the
  unifier's FreeVarUnifs. TrivialError is a Top normal form.
- `NatFunc.CompareWith` keeps its asymmetry (when Count <= the other's
  Count only the first inclusion is tried).
- The FixedVar entries the prechecker adds (aVarNbr+1..gVarNbr) are
  disposed at the end (Pascal leaves dangling pointers): `typ` None.
- Matches against ExDefinientia (`matches_ex`) is the identify version
  with `init_essentials_args`; `inst_subst_frm` (InstSubstFrm) is new in
  correl's style (in prechecker.rs).

Verified (N only): the .cdx of the Pascal and Rust trace with the E/C/T
records removed are equal on 168 articles (tests/harness/chk_sample_step3.txt
plus every 15th mut_* mutant of work/chk_inputs; work/chk_inputs_s3,
outputs work/chk_n_pas_s3 and work/chk_n_rs_s3). Not yet compared on the
whole corpus.

## Checker: the equalizer (step 2b, Equate)

State: `equalizer.pas` is ported in `equalizer.rs` (Equate and all it
reaches, DispEquations, DispEqClassInTrms) with the reached part of
`polynom.pas` in `polynom.rs`. The CH_REPORT, MDEBUG, MINI_PROFILER and
DEBUGSUPERCLUSTERS blocks are not ported. `inference_checker` runs, for
each disjunct: `BoundVarNbr:=0`, `equate`, the trace records E (Contr),
C (EqClassNbr), T (TrmNbr) and, with `CHKDUMP_TRACEFB=1` and Contr = 0,
F (`eq_fingerprint`, EqFingerprint of tests/checker/tracechk.pas); then
`disp_eq_class_in_trms` if Contr > 0, else the place of the unifier
(PreUnification ... ChError(4), see the next section); then
`disp_equations`. After the loop: LatOvfl
ChError(9), TrmOvfl ChError(14); then ConstOvfl ChError(11), the
Pascal order. ItIsChecker is never read anywhere (only written), so it
is not ported.

Entry points for the unifier (step 2b-2): `k.eq` (`EqState`): `trm_s`
(TrmS[1..TrmNbr]: `term` the slot's EqConst, `num_value`, `eq_class`
the head of the member list, `x_typ_class`, `super_cluster`), `occs`
(the members: `trm_info`, `trm`, `next`), `pos_bas`, `neg_bas`,
`trm_nbr`, `trm_ovfl`, `contr`, `eq_class_nbr`; `equalizer::MAX_TRM_NBR`;
`Kernel::y_term`, `union_trms`, `disp_equations`,
`disp_eq_class_in_trms`, `eq_fingerprint`.

Representation:
- EqConst is `TrmKind::EqConst(Rc<EqConstCell>)`, `EqConstCell {var_nr:
  Cell<i32>, trm_info: Cell<i32>}` (`new_eq_const`, `trm_info(t)`: the
  cell's TrmInfo, 0 for any other term). `Clone` shares the cell, as
  CopyTerm/CopyExpTrm return the same pointer for an EqConst: UnionTrms
  (TrmInfo := the new root, for every slot of the merged class) and
  RenumEqClasses (VarNr := the class number) are seen by every holder
  (PosBas, NegBas, types, clusters, occurrence args, DTrm). `var_nr()`
  reads the cell, so the existing compare/eq code works unchanged.
  Invariant: the cell TrmInfo of `trm_s[k].term` is the root of k.
- The members of the classes (the "occurrence" terms: Functor, Selector,
  Aggreg, SchFunc, PrivFunc, Choice, Fraenkel, InfConst) live in the
  arena `occs`. Their TrmInfo (their slot) is fixed at creation; Pascal
  keeps it in the term object, only EqTrms would read it there, and it
  is never called with an occurrence as its first argument.
  FuncTrmList, FrOper and ChoiceTerm hold arena indices.
- DEVIATION from the design (an EqClass `Vec`): `TrmS[k].EqClass` is a
  linked list (`eq_class` the head, `Occ::next`), as in Pascal, because
  (a) UnionTrms appends a class to another while other code walks the
  list (Involutiveness/Projectivity in Identities, the InfConst loop of
  Equate: the walk goes on into the appended members); (b) the commuted
  copy made by YTerm is put as the *second* node of the class with
  `EqClass^.NextTrm:=NewTrmList(lCommTrm1,nil)` (replacing the tail).
- FuncTrmList[kind] is a Vec of `ConItem {key, terms}` sorted by the key
  (TIntKeyCollection); loops over it go by index with the count fixed at
  the start of the loop (FPC `for`), so an insertion by a YTerm reached
  from UnionTrms (InsertType) shifts what an index means, as in Pascal.
  FrOper/ChoiceTerm are MSortedList (`SortedOccs`: items in insertion
  order, a sorted index; CompRdTrms, `comp_rd_trms`). DTrm is an MList
  (AtInsert sets, extending with nil).
- `correl.rs`: the compare functions take gStrictCompare (`s: bool`);
  `comp_rd_trms` is CompRdTrms (non-strict: AdjustTrm/AdjustFrm, the
  PrivFunc expansion skipped).
- Polynomials are values (`polynom.rs`): every Pascal operation returns
  a fresh polynomial; `Polynomial::insert` is PolynomialObj.Insert (the
  merge of equal power products, the zero coefficient deleted, and the
  MCollection.AtInsert index error when the index passes the end after
  deleting a zero first item). MSortedCollection.Insert drops duplicates
  (`sorted_insert`). ProcessPolynomialValues/AddPolynomialValues are not
  called (the call is commented out in Equate), so RecodeVariables is not
  ported.
- ANInstCollection is `ANInst {top, items}` (Top: Count 1, no items;
  Bottom: regular and empty); InsertAndAbsorb/UnionWith/JoinWith as in
  Pascal, with the NatFunc helpers of prechecker.

Quirks reproduced:
- lCommTrm1^.TrmInfo:=TrmNbr (Pascal only: corrected in Rust, error 11 of
  PASCAL_ERRORS.md, which uses fTrm^.TrmInfo): the commuted copy gets the *current*
  TrmNbr, which differs from its class's slot when InsertType made new
  classes in between (`y_term`, Functor).
- gANInstantiation (`eq.an_instantiation`) is a unit global never reset:
  RoundUpSuperCluster/ProcessReductionsAN set it only for Regular
  instantiations, and dispose the collection, so for a Top one
  LocateTerm reads a dangling pointer (the last one set, possibly in an
  earlier Equate). The Rust keeps the last value (a clone); `value()`
  panics if the locus is missing. Not observed to matter on the sample.
- RenumEqClasses changes the keys of sorted collections (SuperClusters
  of non-root slots, the clusters of the types, FrOper/ChoiceTerm)
  without re-sorting; the binary searches read the live keys, as
  MSortedList.Find does.
- After TrmOvfl (TrmNbr = MaxTrmNbr = 4000) YEqClass overwrites slot
  4000 (a new EqConst; the old Rcs keep their values), EqClassNbr goes
  on growing, and Equate exits with Contr 0 after
  InitStructuresInEqClass.
- The loops read the arguments only where the Pascal does (an Identities
  case of a functor without arguments, the PosBas/NegBas predicate
  loops for predicates other than LessOrEqual/BelongsTo/Inclusion/
  Divides).
- GetArgs1/GetArgs2 (RunTimeError 3122), MizAssert 2000, 2027, 2999,
  3292, 3453, 7321, RunTimeError 2018, 2020-2026, 2625 are panics with
  the Pascal message; a nil dereference of the Pascal (e.g. FuncArgs^ of
  a missing argument, Trms[0] in InstantiateTerm) is a panic.

Not reached (by reading): the second round of Equate (`if
lEqPendings.Count > 0` after ContradictionVerify: the list was emptied
before), the Fraenkel tail of YTerm after MizAssert 2027.

Verified (2026-12-06):
- With `CHKDUMP_TRACEFB=1` (F included, B/P/U and the verdicts removed),
  the .cdx of the Pascal and the Rust trace are equal on the 168
  articles of work/chk_inputs_s3 (wrappers work/chktrace_n_pas.sh,
  work/chktrace_n_rs.sh; outputs work/eq_a_pas, work/eq_a_rs; about
  300k disjuncts, 203k F records).
- Without F, the Rust .cdx equals work/chk_golden_trace/cdx on all 1862
  articles of work/chk_inputs (`EXTRA_HASHES=cdx`, wrapper
  work/chktrace_rs_full.sh, which exits with the Pascal exit code;
  output work/eq_b_rs). The real Rust exit codes (work/eq_b_rc) differ
  from the Pascal ones on 4 articles (0 instead of 1, mut_006_borsuk_2,
  mut_153_fintopo4, mut_205_sin_cos5, mut_249_cqc_the2: presumably
  errors only the unifier reports, ChError(4); with the unifier they
  equal the Pascal ones, see the next section); the two RC 98 mutants are RC 98 in both.
- TrmOvfl is not reached anywhere in the corpus (no `T` record 4000), so
  the O6 behaviour and ChError(14) are unverified by a trace.

## Checker: PreUnification, InitUnifier and the unifier (step 2b)

State: the rest of `checker.pas` (ContradictoryAttrs, AllocInequality,
OneDiffInTrmLists, PreUnification, InitUnifier, DispUnifier, ChError(4))
is in `checker.rs`; `unifier.pas` is in `unifier.rs` (Unification and
all it reaches). The CH_REPORT, CHSTAT, MDEBUG blocks are not ported;
SwitchOffUnifier (option -u) is false. For each disjunct with Contr = 0
after Equate: `pre_unification`, the trace records P (Contr) and, with
`CHKDUMP_TRACEFB=1`, B (NegBas.Count); if Contr > 0
`disp_eq_class_in_trms`, else `init_unifier`, `unification`, U (Contr),
`disp_unifier`, and ChError(4) if Contr = 0.

Representation:
- The unifier's globals of InitUnifier are `k.uni` (`UniTables`):
  `e_trm` (ETrm[1..EqClassNbr], fresh EqConsts with VarNr = TrmInfo =
  k), `eq_class_val`, `eq_class_type` (TrmS[k].XTypClass is moved out,
  `mem::take`, as the Pascal moves the collection), `eq_class_sc` (the
  slot of TrmS whose SuperCluster it is), `d_const_eq_class` (a NatFunc
  as an `Eval`), `eq_list[kind][class]` (arena indices of `eq.occs`).
  The Pascal arrays [1..MaxTrmNbr] keep earlier values where InitUnifier
  does not write; here those are None (a panic if read; every class
  1..EqClassNbr has a root after RenumEqClasses). EqClassNbr > MaxTrmNbr
  is an assert (no range checks in Pascal).
- The UNI*/Unify*/COMP* constructors are methods of `Uni<'a>`, which
  borrows the tables, `eq`, `uni` and FreeVarType and owns the mutable
  state: FreeVarUnifs, UnifBase, BoundVarNbr and LatOvfl (copied in and
  written back). The standardization (PositivelyStandarized,
  NegativelyStandarized, ChReconQualFrm, StandarizeType), CreateClauses,
  RemoveExtQuantifier and NormalizeAsFalse run as `Kernel` methods before
  a `Uni` is made (Verify, Unifiable).
- The free versions of the procedure variables: `pre.free_vars` (set by
  Verify/Unifiable, reset only by PreCheck, as in Pascal);
  `pre.free_var_type` (FreeVarType), `pre.free_var_base`
  (InitFreeVarBase), `pre.free_basic` (FreeBasic, gBasicPtr).
  SetFreeVarInTrm: a bound variable above BoundVarNbr becomes
  ikTrmFreeVar with VarNr + FreeVarBase, the others are renumbered down.
- FreeVarUnifs (TIntKeyCollection, key VarNr * MaxTrmNbr + class) is a
  Vec of (key, PreInst). A hit returns a copy with Status Generator. On a
  miss the place is found *before* UNIEqClassTyps, whose recursive calls
  can insert, and the result is inserted at that stale place (AtInsert),
  so the collection can become unsorted and later searches (the exact
  MSortedCollection.Search, `sorted_search`) can miss: reproduced.
  COMPInstAsTrue drops the entries of the free variables beyond
  FreeVarType.Count on every exit (label 1).
- The BoundVar[BoundVarNbr]:=Quantified assignments of UNIFrm (Univ) are
  collected in `Uni::bound_var_writes` and done on `k.bound_var` when
  Verify/Unifiable return (nothing reads BoundVar inside the `Uni`
  phase: CopyTrmType is used only by the standardization).
- AllocInequality's duplicate test is pointer identity: two EqConsts are
  the same object when they share the cell (`Rc::ptr_eq`); other terms
  are never the same object (they are fresh copies in Pascal too).

Quirks reproduced:
- PreUnification: the reflexivity and irreflexivity loops take the count
  at the start; the "one difference" loop over NegBas uses the live
  count, so it sees the inequalities it adds. The Contr checks follow
  each of the first three loops only. ContradictoryAttrs's `continue`
  goes to the until test.
- OneDiffInTrmLists: MizAssert 2577 when the lists do not differ.
- UnifyTypsWithConsts unions the substitutions of the clusters even
  when the mode numbers differ.
- COMPInstAsTrue of a predicate falls through to the NegBas loop of
  UNIFrm after the builtin cases; COMPInstAsFalse's BelongsTo case jumps
  (goto 55) to the PosBas loop.
- Unification: a contradiction exits without restoring LatOvfl (goto
  10); otherwise LatOvfl is the OR of the stages, as in Pascal.

Not reproduced / unreached:
- EqClassNr of a PrivFunc term: a member with another functor or
  argument classes jumps (`goto 3`) into the SchFunc case's loop, whose
  bound is not set (undefined); only the match is ported, the mismatch
  is a panic. Not reached on the corpus (see the verification below).
- NatFunc.Assign of another value (refuting the NatFunc) is a panic in
  `nat_func_assign` (InitUnifier, UniEqClassAndFreeVar); by reading it
  cannot happen (each inference constant is in one class; the free
  variable is new in the substitution).
- An overflow of FreeVarUnifs.AtInsert past the end is an assert (the
  Pascal index error).

Verified (2026-12-06):
- With `CHKDUMP_TRACEFB=1` the whole .cdm (N E C T F P B U, the
  verdicts), the .err and the exit code of the Rust chkdump equal the
  Pascal ones on the 168 articles of work/chk_inputs_s3 (wrappers
  work/chk_uni_pas.sh, work/chk_uni_rs.sh, run by work/run_uni_a.sh;
  outputs work/uni_a_pas, work/uni_a_rs: `diff -r` empty, counts.tsv
  included; 300356 disjuncts, 203182 P records, 203096 U records with
  Contr 45/47/48/49 and 10 with 0; P Contr 22, 23, 50 occur, 51 does
  not).
- With `CHKDUMP_TRACE=1` (no F/B) the Rust results equal
  work/chk_golden_trace on all 1862 articles of work/chk_inputs (.cdm,
  .err, exit code, the .cdx hashes, counts.tsv; wrapper
  work/chktrace_rs_uni_full.sh, run by work/run_uni_b.sh, output
  work/uni_b_rs). So the panics of the "not reproduced" points above are
  not reached on the corpus.

## chktest (the checker golden master)

The binary `chktest` (src/bin/chktest.rs) is tests/chktest/chktest.dpr
with chkprep.pas: the pipeline of `chkdump` with the `Checker` impl
`ChkTest` (ChkTest for each By: O, NONIDEMP, D i, NT, PT, STATELEAK, the
last run's errors reported; `justify_hook` = SchemeProbe for each From:
SO, SN i, SX i, SO2, errors caught from `k.err.list` and the error state
restored). The mutated reference lists are made in `k.reference` in
place and restored after each run. Each .chk record is written at once
(unbuffered), as the Pascal flushes per record.

Verified (2026-12-06), with tests/mml/run_chktest.sh (RUNNER=pueue,
PUEUE_WINDOW=8, REFRUN=work/chk_golden) through
tests/harness/verify_chk_sample_rs.sh: .chk and .err byte-identical and
the exit codes equal to work/chk_golden on the 150 articles of
tests/harness/chk_sample_checker.txt and on all 1521 articles of the
golden (7103640 records; wall time 1 h 48 min, sum of the article times
13.6 h against 71.8 h of the Pascal golden run).

## The verifier's checker stage in Rust (step 3)

The verifier (kernel/verifier.dpr, `MSMVerifyArticle` of verfinit.pas)
runs the checker stage in Rust: `CheckArticle` of kernel/rschecker.pas
replaces `ChkInference:=ClassicalChecker`, the main `MizPBlockObj`, its
`InitPrepData` and `Prepare`. It calls `analysis::check`, which does what
`chktest`/`chkdump` do after the analyzer: a fresh `Kernel` (with
StopOnError, SwitchOffUnifier, CurPos and the two pragma tables from the
Pascal), `MarkTermsInTTColl` of the main block, `init_prep_data`,
`prepare` with `ClassicalChecker` (`inference_checker`, then ErrImm
of each ChErrNr). The other programs with their own ChkInference and block
objects (`ReviewArticle`: relprem, chkrprem, relinfer, reliters, and the
test drivers chkdump/chktest of tests/) are separate characterization
drivers (tests/checker, tests/analyzer), not part of the default build.

As kernel/rsanalyzer.pas:
- Errors go to `errhan.Error` in the order found. They are handed over
  (`error_cb`) where the Pascal preparator called `DisplayLine` (the
  `Checker::display_line` hook: FinishLastItem, KillPBlock, each By and
  From after the pragma test), then `display_cb` sets CurPos and calls
  `DisplayLine(CurPos.Line, ErrorNbr)`, so the console shows the same
  progress as the Pascal; the rest at the end, where CurPos is set as
  Prepare left it (the "Checker [line *n]" of FinishPass).
- A run-time error (panic "OverflowError N", "MizAssert N",
  "RunTimeError N"; any other panic as RunError(216)) ends the program
  through the panic hook of `check`: the errors not yet handed over go
  to `error_cb`, then `crash_cb` sets CurPos and calls errhan's procedure
  (the exit procedure reports N at CurPos and halts with 97/98/99). With
  StopOnError, `Kernel::error` panics "StopOnError" and `error_cb` (errhan's
  Error) halts at the first error.
- FileExam of .ere, .atr, .ecl (Load_EnvConstructors) is done by the
  Pascal before the call; `check` returns 1 (the Pascal then does
  RunError(2), as reset did) when MizFileName.ref or .xml cannot be read.

`UnexpectedElem` (iocorrel), `UnexpectedKind`/`UnexpectedNumber` (prephan)
panic "RunTimeError N: ...", so that the Rust port ends with RunTimeError N
as the Pascal does (they are reached only on a broken .xml or environment).

Differences (not on a correct input):
- A missing .ref with a missing .ere: the Pascal ends with RunError(2) at
  the reset of .ref, the Rust port with FileExam of .ere. A missing .xml: both
  RunError(2), the Rust port before reading the environment.
- Pascal run-time errors without a Mizar number (an index out of range,
  a nil pointer, 216 or 217) are all RunError(216) here; the panic's
  message and location go to stderr. A panic naming "RunError N"
  (polynom's NatFunc.Add 215, propcoll's MList.At 213) ends with
  RunError(N), as the Pascal.
- Limits where the Pascal reads past an array and crashes (found by the
  step 3 review, both with 216 here and 217 in the Pascal): more than
  MaxTrmNbr (4000) terms in one inference (the InitUnifier assert of
  checker.rs), and a constant number beyond MaxVarNbr in `fixed_var`
  (identify.rs, ~500-640 universally quantified variables; from 660 both
  stop with MizAssert 2543).
- Some numbered Pascal assertions on internal invariants are plain panics
  (216 instead of 98/99): equalizer 2136, 4623, 3271; unifier 3891, 2550;
  prepobj 2142; schemes 2452 (its sort case folds the else into the
  last branch). No input is known to reach them.
- A missing .xml or .ref with -c: the Pascal crashes (217), the Rust port
  ends with RunError(2) (error 1002, file not found).
- Ctrl+C (SIGINT, RunTimeError(1255) from monitor.pas's handler) reports
  1255 at the CurPos of the last progress point and keeps the errors
  handed over until then; the errors found since are lost (the Pascal
  reports each error at once, and its CurPos moves with every element).

Not read from the Pascal: the Rust crates declare no external Pascal
symbols, so the checker stage cannot see the correl globals (`gSubstTrm`,
`Instantiation`, `gExactly`, ...) the analyzer leaves; it starts from
`Kernel::new()`, as `chkdump` and `chktest` did when they were compared
with the golden masters of the Pascal verifier.

Verified (2026-12-06), build work/newbuild13: `tests/harness/regress_2a1.sh`
(analyzer, exporter, and pattern B: the verifier's .err and exit code on
the 1862 articles of work/chk_inputs against work/chk_golden_err), and the
whole MML with tests/mml/run_verifier.sh against work/verifier_golden
(tests/harness/verify_chk3.sh: 1522 articles, 50770 output files, 0
differences, 19 min wall in pueue with 8 jobs). The console output (also without
-q, the carriage-return progress included, times removed), the options
-s, -u, -c and the crash path (a broken .xml with -c: MizAssert 7506,
RunTimeError 2037 after two checker errors) equal the Pascal build
work/newbuild12 on the articles tried.

## The accommodator (makeenv/accom), sub-step by sub-step

A standalone Rust program `makeenv` (src/bin/makeenv.rs, modules in
src/accom/) that grows with each sub-step; until the driver sub-step it
writes only the files of the finished sub-steps. The Pascal makeenv is not
bridged: it is replaced whole at the end. Sub-steps follow Accomodate's
order, since its phases never abort and the errors reach .err in that
order: environ (.evl), vocabularies, constructors + requirements,
clusters, notations/formats, identify/reductions/properties, definitions
.. schemes, driver.

Test: `tests/accom/run_mml.sh run work/acc_inputs OUT` with BIN = a
directory holding the Rust makeenv and RERUN=0, then
`tests/accom/compare.sh work/acc_golden OUT "<extensions>"` against the
Pascal golden master (1828 inputs: the MML, 300 mutated environs, hand
cases).

### Sub-step 1: the environ (envhan)

`accom::envhan`: ReadEnvironment (the scanner is the Rust MScanner on
mizar.dct with an empty .prf; AccScannObj's IsIdentifierLetter is
MScannObj's), StoreEvl, LoadEvl and EqEvl (the directive test of
makeenv's CheckEvl; the file-time tests come with the driver). A directive
is an MSortedStrList, whose items keep the order of insertion: the .evl
lists the articles in source order after the HIDDEN of InitEvl.
Result: .evl equal on the 1567 inputs where makeenv gets past the
environ, .err and RC equal on the 261 where it stops there (compare.sh
work/acc_golden OUT evl; ACC_EVL_CHECK=1 also checked the LoadEvl round
trip on every .evl).

### Sub-step 2: the vocabularies (accdict, dicthan)

`accom::dicthan` (TSymbol, IsValidSymbol, GetPrivateVoc, GetPublicVoc)
and `accom::accdict` (ProcessVocabularies, PrintVocabulariesList, and
TokensCollection's LoadDct/CollectToken/SaveDct/SaveXDct): .dct, .dcx,
.vcl; the state left for later phases is `DictState` (DictBase,
gSymBase, the gPriority.Assign calls, the private vocabularies for .fil).
TokensCollection is an MSortedStrList: .dct lists the tokens in the order
of insertion (mizar.dct first), a spelling met again (of any kind) is not
added and gives 815. Quirks kept: a theorems name always takes an 'A'
number, even when it gives 815; a schemes name already present is
skipped silently. A private dict/<name>.voc keeps only the lines
IsValidSymbol accepts (in mml.vct every line is taken; an empty or
invalid one would leave an uninitialized symbol in Pascal - skipped
here). Val reads decimal only (Pascal also takes $hex, %bin, &oct).
From this sub-step on the .err is compared as a prefix of the Pascal
.err: `KEEP=err` in run_mml.sh keeps the normalized files, the Pascal
texts of the 284 inputs with RC != 0 are in work/acc_golden_err
(tests/harness/acc_golden_err.sh), and `ERR_GOLDEN=work/acc_golden_err
compare.sh ...` checks the prefix (tests/harness/acc_rs.sh runs both).

### Sub-step 3: the constructors and the requirements (accconstr)

`accom::accconstr::ConstrState`: ProcessConstructors (GetSignature,
ReadConstructors with the TransMML walkers), ChooseConstrutors (with
ChooseConstr1/ChooseAggregate/ChooseStructMode and the Chosen*
functions), OutConstructorsList (.sgl, .cho; the .log is not written),
SaveAConstructors (.aco), SaveConstructors (.atr), ProcessRequirements
(InitDCOBases, ReadDCOBases, RestoreDCOBases; .ere). The .dco/.dre are
read with the kernel readers on a `MizXInStream::open_mml` stream: the
`mml` flag makes In_AttrColl keep the file order (InMMLFileObj's
AtInsert) instead of the sorted insertion of InEnvFileObj. The .aco/.atr
writer is OutVrfFile with `mml` and `transf` (OutEnvFileObj.Transf: the
rank in gChosen + 1, 0 when not chosen), applied at the Transf sites of
Out_Attr, Out_TypeWithId, Out_PredFormula, Out_FuncTerm and
Out_Constructor (the struct-loci and definiens sites are left for the
later sub-steps). gMarked is "1..gConstrNbr" (Localization is false in
makeenv, and the ranges of the signatures are contiguous). A
RunTimeError (ConnectionFault 804/808/825) is returned as
`RunTimeError {code, pos}`: makeenv records it at CurPos (the directive)
in the .err and exits with 99, without the later files (golden:
env_178_funct_3, 825 in ReadDCOBases, has .sgl .cho .aco .atr and no
.ere). Quirks kept:
- Out_TypeWithId translates a structure type ('G') by
  ConstructorKind('G') = coAggregate, though TransMMLType and
  ChosenType take it as coStructMode;
- Out_Constructor translates fStructModeAggrNr by coStructMode (the
  constructor's kind), though TransMML took it as coAggregate;
- ChooseAggregate refuses in coAttribute when the primaries or the
  second test of the type fail;
- TransMMLFormula takes ikFrmFlexConj only (FlexDisj is RunTimeError
  1808); TransMMLType does not re-sort the cluster;
- RestoreDCOBases leaves ImpConstr[ConstructorsBase+1] as it is: when
  the .dre added signatures, it is the first of them (with its name),
  its nBase the restored gConstrNbr.

### Sub-step 4: the clusters (accclusters)

`accom::accclusters`: ProcessClusters as more methods of ConstrState
(TransMMLCluster, TransMMLTypeColl, the Accessible* functions, the .dcl
reader ImpClustersObj.GetClusters with the InMMLFileObj In_?Cluster
readers of the kernel, now `pub(crate)`). Per registrations directive
with a non-empty .dcl: CurPos, InitDCOBases on the .dcl signature (its
RunTimeError 804/825 gives the .err and exit 99, without the .ecl),
TransMML of every cluster, then the accessibility tests on gChosen, and
RestoreDCOBases. The .ecl is OutEnvFileObj (`env_file` with
elRegistrations): the existential, then the functor, then the
conditional clusters, each in the order of insertion. FunctorCluster is
an MSortedExtList (CmpFuncCluster) and ConditionalCluster an MCondClList
in Pascal, but their sort index and attribute index are never read
here, so the port keeps plain vectors. gAccRegistrations is returned
(`Clusters::acc_registrations`) for the 809/831 of sub-step 6.
Quirks kept:
- the number (nAbsNr) of an existential cluster counts every cluster of
  its .dcl (lRegNr is incremented for each kind), a functor or
  conditional cluster only those of its kind; the .dcl's own atAid/atNr
  are dropped (the article is the directive name);
- a cluster whose primaries and type are accessible counts for
  gAccRegistrations even when its consequent (or antecedent) is not, so
  the cluster is dropped; a functor cluster with an inaccessible explicit
  type does not count;
- AccessibleFormula of a flex conjunction tests only the two original
  formulas; TransMMLCluster does not re-sort the cluster (as
  TransMMLType);
- a .dcl without clusters is skipped whole (its signature is not
  checked), and a missing .dcl gives no error here (809 is commented out
  in Pascal).

### Sub-step 5: the notations and formats (accnotation)

`accom::accnotation`: InitFormats, ProcessNotation, SaveFRM, OutNotations
and PrintPRF as `ConstrState::process_notation`, with the .dno reader
ImpNotationObj.GetNotation (`read_dno`, the kernel's
In_PatternWithFormat and In_Format added as
`Kernel::in_pattern_with_format` and `formats::in_format`). It needs the
DictState of sub-step 2 (DictBase, gSymBase, gPriority). Per notations
directive with a non-empty .dno: CurPos, a .nol entry (gNotat before
it), InitDCOBases (RunTimeError 804/825), the vocabulary mapping
SymbolNr (RunTimeError 802 when a vocabulary of the article has other
counts in the .dno), TransMML of the types, then per pattern
CollectFormat, the constructor through gTrans, the next gNotat number and
AccessiblePattern; 830 when none is accessible. The .frm is
`Formats::store` of the parser; the .eno is OutEnvFileObj with
elNotations, its constrnr now through Transf (`out_pattern` uses `tr`,
the identity without a transf). The `-f` branch (ProcessFormatsFrom,
accom only) and PrintStrictPRF are left for the driver sub-step.
Quirks kept:
- CollectFormat runs for every pattern before the accessibility test, so
  the formats of dropped patterns are still in the .frm (and raise the
  PRF max args), and dropped patterns still take a gNotat number;
- a .dno vocabulary that the article lacks is appended to DictBase (its
  symbols beyond gSymBase, so their formats give 0) and stays there for
  the later directives;
- RestoreDCOBases runs after every directive, also after 803 (no
  InitDCOBases before it); harmless, it is idempotent;
- AccessiblePattern does not test the chosen modes for a mode pattern
  with constructor number 0 (the 'set' expansion);
- a structure-mode ('L') or aggregate ('J') format takes its symbol from
  the 'G' symbols.
Not reproduced: the IncIndex overflow of gNotat (OverflowError, RunError
97) is a panic; no input comes near the limits (MaxFuncPattNbr 1000 etc.).

### Sub-step 6: identify, reductions, properties (accidentify)

`accom::accidentify`: ProcessIdentify, ProcessReductions and
ProcessProperties as `ConstrState::process_identify/_reductions/
_properties` (one generic body: the three procedures differ only in the
extension, the root element and the TransMML/Accesible/Out functions),
with the readers GetIdentify/GetReductions/GetProperties (`read_lib`, the
kernel's In_Identify, In_Reduction and In_PropertyReg on a
`MizXInStream::open_mml` stream, now `pub(crate)`), and the 809/831 loop
of Accomodate (`unused_registrations`). Per registrations directive with
a non-empty library file: CurPos, InitDCOBases (RunTimeError 804/825),
TransMML of every item, the accessibility test on gChosen, then
RestoreDCOBases; an accessible item sets the directive's flag in
gAccRegistrations (started by ProcessClusters). The items keep the .did's
own atAid/atNr (unlike the clusters). The env files are OutEnvFileObj
(`env_file`, Transf). Without a registrations directive the file is
erased (OpenFileWithXSL + EraseFile): the port writes nothing and
removes an old file. Then a directive with no flag gives 809 when none of
.dcl .did .drd .dpr is found by LibraryPath (in this order, short-circuit:
the lookups stop at the first found file), else 831, at the directive.
The inputs exercise both: 809 in env_186_real and env_210_osalg_2, 831
in env_023_altcat_2.
Quirks kept:
- TransMMLProperty and AccesibleProperty look at the object type only
  for sethood, but Out_PropertyReg writes it always (through Transf): the
  object of another property kind would be written untranslated (the
  library has only sethood);
- the per-phase "empty directive" 831 and the per-phase 809 are
  commented out in Pascal; only the final loop raises them.
Not reproduced: a RunTimeError inside these phases leaves in Pascal the
file already opened by OpenFileWithXSL (its contents depend on the
buffering at Halt); the port writes no file. No input reaches it. An
ErrorIdentify/ErrorReduction item (nil in Pascal, then a crash in
TransMML) is an assertion in the reader, as for the verifier.

### Sub-step 7: definitions .. schemes (acctheorems)

`accom::acctheorems`: ProcessDefinitions, ProcessEqualities and
ProcessExpansions (one body `process_definientia`: the three Pascal
procedures differ only in the directive and the env file, all three read
the .def), ProcessTheorems and ProcessSchemes as `ConstrState` methods,
with TransMMLDefiniens/AccesibleDefiniens and the readers GetDefinientia
(`InVRFFileObj.In_Definiens`, the kernel's `in_vrf_definiens`),
GetTheorems and GetSchemes on a `MizXInStream::open_mml` stream. They run
after the 809/831 loop. Per directive with a non-empty library file:
CurPos, InitDCOBases (RunTimeError 804/825: .err and exit 99), TransMML of
every item, the accessibility test on gChosen, RestoreDCOBases; errors 805
/ 806 / 807 (no item in .def / .the / .sch, or no file) at the directive,
832 / 833 / 834 (nothing accessible). Without the directive the env file
is erased. Out_Definiens now writes atConstrNr through Transf (the
identity for the verifier's writers), the RelNr is the rank in the env
file. ProcessTheorems and ProcessSchemes reload the article's .dct
(LoadDct(EnvFileName)) and take the articlenr and aid of a theorem or
scheme from the token spelled as the directive.
With this sub-step every file of Accomodate exists; the RC agrees with the
golden on all 1828 inputs (exit 1 when the .err is not empty, 99 for a
RunTimeError).
Quirks kept:
- ProcessTheorems translates the defined constructor of a 'D' theorem
  but tests only its formula for accessibility; the constructor is
  written through Transf (0 when it is not chosen);
- the theorem's articlenr/aid come from the .dct token of the directive's
  spelling: when the theorems name gave 815 (the spelling taken by an
  earlier symbol) they are that symbol's number;
- a theorems directive whose .the has no theorem (or is missing) runs
  RestoreDCOBases without InitDCOBases before 806 (idempotent);
- GetSchemes turns a Canceled element into a scheme with no types and no
  formulas: it is always accessible and is written to the .esh as a
  scheme with empty ArgTypes and no formulas (the verifier reads it as
  canceled; no .sch of the library has a Canceled element);
- AccesibleDefiniens tests the defined constructor only for a predicate,
  mode, functor or attribute (not for a structure, aggregate or
  selector); .dfs, .dfe and .dfx are made by the same body, so
  equalities and expansions take every accessible definiens of the .def
  (not only the 'equals'/mode ones).
Not reproduced: a RunTimeError inside these phases leaves in Pascal the
env file already opened (and, for .eth/.esh, partly written); the port
writes no file. MizAssert 2382/2383 (no .dct token for a theorems or
schemes name; unreachable, ProcessVocabularies always adds one) is RunError
98 in Pascal, a RunTimeError (exit 99) in the port.

### Sub-step 8: the driver

`accom::accdriver` with `accom::mconsole` (now `runtime::console`) and `accom::accaccess`: the
programs makeenv (src/bin/makeenv.rs), accom and naccom (src/bin/accom.rs,
src/bin/naccom.rs; naccom is accom with Localization). The start of librenv
(MizFiles from $MIZFILES else the program's directory, CheckCompatibility
of mml.ini before the banner), GetArticleName/GetEnvironName (the second
name argument is the environ file), FileExam, GetMEOptions (-n -a -l -q
-s), GetAccOptions (-v -f/-p -P -e -h -l -q -s), CheckEvl with LoadFIL,
StoreFIL with LocFilesCollection, and Accomodate itself: every phase resets
CurPos, draws its line only when Pascal does (identify/reductions/
properties with a registrations directive, definitions .. schemes with
their own directive, theorems once per directive), the 809/831 loop only
with clusters, identify, reductions and properties all on, the formats
branch (ProcessFormatsFrom) when notations are off. The log (OpenLogFile,
the per-phase headers, "**** Empty directive ****", the list of imported
and inaccessible constructors, the inaccessible clusters with the
Accessibility walkers and OunInaccessibility) is kept in memory and written
at the halt. StopOnError is a hook in `mizar_parser::errhan::Errors`
(`stop_on_error`), since release builds abort on panic and cannot unwind.
Halts: 1 after DrawMessage/DrawErrorsMsg/StopOnError, 97/98/99 after an
OverflowError/MizAssert/RunTimeError ('Library Corrupted' for 800/804,
'Connection Fault' 857, 'Mizar parameter overflow: N' for 97, 'Internal
Error' otherwise; see below for the panic hook); accom/naccom end with
_Halt_(0), which is 1 when ErrorNbr > 0.
Test: `tests/harness/acc_rs_full.sh` (run_mml.sh with RERUN=1, every line of
the golden: files, console, RC, .fil, .log, the rerun) gives equal 1828 of
1828; `tests/harness/acc_opts.sh` builds a small extra golden from the
Pascal binaries (work/acc_golden_opts: 26 inputs under accom with no
option, -v -f -P -e -h -l -q -s -ehq, naccom, makeenv -n -a -q -s -l, and
42 start-up edge cases: no argument, a bad name, a missing article, an
explicit extension, an environ name, a MIZFILES without mml.vct /
mizar.dct / mml.ini or with an incompatible mml.ini); `diff -r` with the
Rust run is empty.
Quirks kept:
- OutConstructorsList heads the structure modes "Structural Modes: G" and
  the aggregates "Aggregates: L", while their items are written with
  ConstructorRepr ('L' for structure modes, 'G' for aggregates);
- the log line of a rejected cluster ("Existential/Functor/Conditional
  Cluster: n") gives the count of clusters of that kind accepted so far,
  not the number of the rejected one;
- ImpConstrNr gives 0 for a constructor outside every signature range and
  OunInaccessibility then dereferences ImpConstr[0] (nil); the port panics;
- a RunTimeError with -s: ErrImm in the exit procedure hits StopOnError,
  so the console says 'Stopped on first error', the exit code is 1 and the
  error line never reaches the .err (it stays empty);
- -q suppresses DisplayLine only: InitDisplayLine still writes each
  phase's name;
- a phase switched off by -v/-f/-P/-e is not called at all, so its env
  files from an earlier run are neither rewritten nor erased (with -f/-P
  the .frm comes from ProcessFormatsFrom, the .eno/.nol/.ano stay stale).
Fixed after an AI-assisted code review (checked side
by side with the Pascal binaries on its cases, not by a golden):
- D1: in mml.vct, mizar.dct, a private .voc, mml.ini and the .fil a line
  ends at LF, CR LF or a lone CR (FPC ReadLn); a private .voc is read with
  SeekEof (blanks and line ends skipped before each line);
- D2: with MIZFILES unset, MizFiles is the directory of the program with
  symbolic links resolved (`current_exe().canonicalize()`, FPC ParamStr(0));
- D3: the priority of a private .voc and the counts of mml.vct are FPC Val
  (`dicthan::val_signed`/`val_unsigned`: $hex, 0x, &oct, %bin, overflow to
  Int64/QWord), stored into a byte (300 -> 44, 0 -> 64 as before);
- D4: file times are LongInt (mtime truncated to i32) in the .fil and when
  compared with it;
- D9: LoadFIL reads the time with Readln of a LongInt, so blank lines
  before it are skipped;
- D5, E1, E3: the run-time errors halt from a panic hook
  (`runtime::monitor::install_panic_hook`): "OverflowError N" exit 97 ('Mizar
  parameter overflow: N'), "MizAssert N" 98, "RunTimeError N" 99 (message as
  for a RunTimeError), and a panic naming "RunError N" (mobjects' list
  errors: gTrans.Value out of range 213 'Collection Index out of range',
  NatFunc.Value of SymbolNr 217 'Segmentation fault') exit N with the error
  1000 + N; the error goes to the .err at CurPos (the phase's, or the end of
  ReadEnvironment before Accomodate), the .log is written. ReadConstructors
  checks IndexLimit[ConstrIndex] (924..934) and AddConstructorsName
  MaxImpSgnNbr (922). The phases that open their file at their start
  (.eid, .erd, .epr, .dfs, .dfe, .dfx, .eth, .esh, when their directive is
  there) leave it with what its 16 KB buffer had flushed, also at a halt by
  StopOnError.
- D6 (driver stage step 1, `runtime::monitor`): SIGINT, SIGQUIT and
  SIGTERM halt as monitor.pas CatchSignal does (see "The run-time of the
  stand-alone programs" below);
Not reproduced (documented differences):
- D7: FileExam of an unreadable article or a directory says 'File not
  found' (Pascal 'Disk read error' and others);
- D8: unwritable files (read-only directory, .log, output files,
  unreadable prel files): Pascal ends with its I/O messages or 217, Rust
  with stderr or exit 1, or ignores the write error (U5: `let _ =` on the
  .err, .log and phase files);
- D9 (c5a): a time that is not a number ("abc") in the .fil: Pascal halts
  with 217, Rust reads 0 (and accommodates again);
- D10: "makeenv .miz" (Rust runs with an empty name), an empty argument
  (Pascal 217), a non-UTF-8 argument (Rust panics in std::env::args);
- D11: DrawMessage of more than 255 characters (Pascal's byte length
  wraps the padding);
- D12: mml.ini numbers are decimal (Pascal's Val also takes $8, 0x2);
- E2: a requirement kind outside K G U M L R V in a .dre: Pascal carries
  the previous constructor number over, Rust takes the rank of the kind;
- U2 (fixed in driver stage step 1): GetFileTime and MFileExists take
  anything but a directory, as FPC's FileAge and FileExists (a FIFO in
  prel/ is opened, and blocks, as in Pascal);
- U3: other signed/tab forms of a .voc priority beyond those checked
  (v1: decimal, sign, blank, tab, $hex, 0x, overflow);
- U4: limits other than the constructor counts, ImpSgn and the notation
  counts are not checked;
- U6: -f/-P with a local prel/ or with errors are not covered;
- panics with no errhan number (Accessibility's Constr[c].Items^[nr] out
  of range, ImpConstr[0] nil in ImpConstrNr, "MizAssert errElRedundant",
  unwrap of a malformed file) abort (exit 134) where Pascal reads past an
  array or dereferences nil.
Not covered by a golden: -p (the same branch of GetAccOptions as -f),
I/O errors other than a missing file, unwritable .err ('Can't open errors
file').

### Closing the stage: the Rust programs in bin/

The Makefile builds bin/makeenv, bin/accom and bin/naccom from Rust
(`RUST_EXE`, target `rust_bin` copies them from rust/target/release); the
kernel/{makeenv,accom,naccom}.dpr are no longer compiled but stay as the
reference for the accommodator golden (tests/harness/acc_golden.sh).
Check: a build with them (work/newbuild15) on the full MML (makeenv +
verifier, tests/mml/run_verifier.sh) against work/verifier_golden (all
Pascal makeenv): 1522 articles, 50770 files, 0 differences; test.sh passes.

## The run-time of the stand-alone programs (driver stage step 1)

`runtime/` holds what every stand-alone program (makeenv, accom, naccom;
next verifier, exporter, transfer) takes from base/: pcmizver
(`version`), mtime (`mtime`: TimeMark, ReportTime in hundredths), the
console and the log of mconsole/inlibr (`console`), GetOptions and
GetTransfOptions (`options`), mizenv (`mizenv`: Article, GetArticleName,
FileExam, EnvFileExam, MFileExists, GetFileTime), librenv's start
(`librenv`: MizFiles, CheckCompatibility) and monitor/errhan's halts
(`monitor`). The accommodator keeps its options (GetAccOptions,
GetMEOptions), the .fil and the phase files in accom/accdriver.

The start follows the Pascal order: librenv's initialization
(`init_libr_env`, mml.ini) before monitor's (`init_ctrl`, the signal
handlers), then the banner, the name, FileExam of the article,
`init_exit_proc` (InitExitProc), `open_errors`. A program registers its
Errors (`register_errors`), its CurPos when it keeps one itself
(`set_cur_pos_fn`; else the global `set_cur_pos`) and its work at a halt
(`set_at_halt`: accom writes the flushed part of the phase file).
`halt(err, code)` is Halt with the exit procedure: code > 1 is reported by
_Halt_ (ErrImm at CurPos and the message), code 0 with errors exits 1;
`run_error`/`run_time_error` and the panic hook are RunError.

Signals (CatchSignal, RunTimeError(1255)): the handler runs on the
interrupted thread and ends the process there without allocating and
without waiting for a lock: "line col 1255" appended to the .err text
(written whole), "User break" on the console (written with write(2)),
the log written, exit 99; with -s "Stopped on first error", an empty
.err, exit 1 (as Pascal's ErrImm in the exit procedure hits
StopOnError); before InitExitProc FPC's "Runtime error 99 at $..."
(Rust prints address 0 and no backtrace), exit 99; before init_ctrl (the
mml.ini read) the signal kills the process (exit 128+n), as in Pascal.
What a lock held by the interrupted code guards (the log being appended
to, the phase file being switched) is not written then. Checked with
tests/harness/acc_sig.sh (FIFOs block the programs at mml.ini, mml.vct, a
private .voc, a prel .dno, the article; SIGINT/QUIT/TERM, -s, -q) against
the Pascal binaries (work/acc_sig_pascal.txt): equal except the FPC
address and backtrace of the article case.

For the verifier, exporter and transfer ports: `options::Options::get`
reproduces GetOptions with `else break`, .axm sets AxiomsAllowed;
`runtime::empty_parameter_list` is mconsole's (Halt(2): exit 2 before
InitExitProc; after it _Halt_(2) would add 'I/O error / File not found'
and ErrImm 1002);
`console::draw_verifier_exit` and `mtime::report_time` give "Time of
mizaring"; ReportTime rounds the seconds without a carry (59.5 s gives
" 0:60"), kept.

## The verifier (driver stage step 2)

`bin/verifier.rs` calls `verfinit::msm_verify_article`: kernel/verfinit.pas
(InitVerifier, InitPass/FinishPass/FollowingPass, VerifierError,
VerifierExitProc, MSMVerifyArticle) with the stages as the Pascal called
them (base/rsparser.pas ParseArticle/MSMArticle/Transfer,
kernel/rsanalyzer.pas AnalyzeArticle, kernel/rschecker.pas CheckArticle):
the same FileExam's (.dct .frm; .frx; .ere .atr .ecl, the empty .xml, .eno;
.ere .atr .ecl), RunError(2) when a stage cannot read its input,
RunError(101) when the parser cannot write, the errors reported in the
order found with the display after each (PutError = VerifierError), and
the crash callback (CurPos, then OverflowError/Mizassert/RunTimeError or
RunError). The parser stages are called through
`mizar_parser::front::{parse, parse_write, msm_with, transfer}`; the analyzer and
the checker through `mizar_kernel::analysis::{analyze, check}`;
`verfinit` reinstalls the monitor panic hook after them (they leave the
default one).

Run-time additions: `monitor::set_exit_proc` (an exit procedure run once
before _Halt_ at any halt, run-time error or signal; the verifier's is
VerifierExitProc: DisplayLine unless -s, PutError := WriteError, "Time of
mizaring"), `monitor::set_stop_on_error` (StopOnError for a program whose
Error is its own, so _Halt_'s ErrImm and the signal handler stop as
errhan.Error would), `monitor::open_errors_or_halt` (errhan's OpenErrors:
"Can't open errors file '...' for writing" and Halt(1) through the exit
procedure), `console::set_fpc_buffering` and `flush_out`. FPC writes
Output, when it is not a terminal, in blocks of TextRecBufSize = 256
bytes and the rest at the end; a message on stderr (the "Rust panic: ..."
of a non-numbered panic in the analyzer or the checker) therefore falls
at a 256-byte boundary of the console (vrf_golden_opts a_c/
mut_032_robbins5). The verifier emulates it (opt-in: makeenv/accom write
through as before); every exit flushes it (monitor's finish, the
unarmed RunError, the signal handler, the panic hook before an abort).
The empty-argument crash of GetMizFileName/GetEnvironName prints FPC's
"EAccessViolation" report (addresses 0, 5 frames) and exits 217.

Deviations: in the signal handler VerifierExitProc's DisplayLine and the
buffer flush are skipped when the interrupted code holds the console's
lock; a non-numbered panic in the parser, MSM or transfer stage aborts
(as the Pascal did) after flushing the console.

## The transfer (driver stage step 4)

`transfer.rs` (bin/transfer) is transfer.dpr, prelhan's PRELTransfer and
the impobjs objects it uses (ImpFormatsMarkingObj, ImpMultConstrObj,
ImpNotationMarkingObj and the Imp*Obj of the other files) with
inoutmml's ConstrCounterObj (`Counter`). The items are read with the
existing readers (Kernel::in_*, formats::in_format, iocorrel::in_vocs)
and written with OutVrfFile in MML mode; GetConstrNames, In_ConstrCounts,
the .the and .sch loops are local copies (accom's are private).

Shared change in iocorrel: `OutVrfFile.gtrans` (default None) is
OutMMLFileObj.Transf with DoCtrans: `tr` reads gTrans[kind].Value(nr)
(RunError 213 out of 0..14999). `out_pattern_with_format` now writes the
constructor number through `tr` (Pascal's Out_PatternWithFormat does);
without gtrans `tr` is the identity, so the accommodator's output is
unchanged. SymbolTrans (DoStrans) stays in transfer.rs: the format is
cloned with the translated numbers before formats::out_format.

Deviations, not seen by the golden: the output of a file is built in
memory and written at the end, so a panic while marking or writing leaves
no file (Pascal flushes its buffer when full, leaving a partial file); an
unset gTrans/SymbolTrans entry is 0 (in Pascal whatever the IntSequence
holds; the goldens, missing_dco and the truncated cases included, agree). The
crashes are imitated: an empty argument before the name prints FPC's
EAccessViolation dump (RC 217), an output file that cannot be written
"Segmentation fault" and the EInOutError dump (RC 217).

Check: tests/harness/transfer_golden.sh against work/transfer_golden:
PART=edge 52 cases identical (the no_mizfiles case prints the program
directory, so BIN must be as long as work/newbuild16/bin: the console
dump is laid out by the message length); PART=chain (1525 articles,
pueue) chain_prel.sums identical.

## The exporter (driver stage step 3)

`bin/exporter.rs` calls `verfinit::msm_export_article`: extunit's
MSMExportArticle with the passes "- Parsing" (FileExam .prf, the
verifier's parse_article), "- MSM" (msm_article, transfer(true)),
"- Signature" (rsanalyzer's AnalyzeExportArticle: Analyze(false) with
AxiomsAllowed set after the parser, FileExam .vcl when gFormatsBase <
gFormatsColl.Count, `analysis::export` with FileExam .cho/.sgl and
RunError(2) on failure, FileExam .sgl of ReadSignatureList) and, with no
errors, "- Theorems". The start is `init_program(.., exporter)`: no
EmptyParameterList, FileExam of the article before DrawArticleName, no
exit procedure, PutError = WriteError (errors are not displayed); the
EAccessViolation dump has 4 frames (the verifier's 5).

"- Theorems" is `analysis::export_prep` (as `check`: own kernel, panic hook,
errors and displays through the callbacks): ReadSignatureList,
ExtPBlockObj.InitPrepData (`Kernel::ext_init_prep_data`) and Prepare with
e_prep's objects (`e_prep::prepare_ext`). The preparator gained
`Prep::new`, a field `ext: Option<ExtPrep>` and the call of
FinishTheoremBody after the quotable proposition of a theorem and a
definitional theorem; with `ext` set, the StdBlockObj/MizPBlockObj
handlers of stdprep.rs/mizprep.rs return at once (PrepBlockObj's do
nothing) and CreateItem, FinishLastItem, CreateBlock, KillPBlock,
ProcessSchemeLabel, FinishSchemePremise/Thesis go to e_prep.rs (gTheorem,
gScheme, SchTypes, SchProps). `e_prep::save_theorems_and_schemes` writes
.the/.sch: OutSgn with Constr of the preparator's kernel against the
analyzer's ConstrBase, Transf the identity, FixedVar idents 0.

Check: the exporter on 148 articles (tests/harness/chk_sample_step3.txt
from work/ana_inputs, tests/exporter/run_mml.sh) identical to
work/exp_golden_full (files, console, counts); tests/harness/exp_opts.sh
diff -r against work/exp_golden_opts empty. The RC 98 mutants' truncated
.xml and the mf_* message boxes depend on the length of MIZFILES, so run
exp_opts.sh with the MIZFILES path the golden was made with.

## The review tools' preparator (step R1.1 of docs/PORTING_HISTORY.md)

The review tools (relprem, chkrprem: libtools/relpprep.pas; relinfer:
inf_prep.pas; reliters: itr_prep.pas; trivdemo: td_prep.pas) are
ReviewArticle (verfinit.pas) with their own ChkInference and subclasses of
MizPBlockObj/MizPItemObj. In Rust:

- `mizprep::PrepHooks` replaces the `Checker` trait. Besides
  `chk_inference`, `justify_hook` (chkdump) and `display_line` it has the
  virtual methods the tools override, as associated functions on
  `&mut Prep<'_, Self>`: `justify` (MizPItemObj.Justify),
  `finish_simple_justification`, `finish_iter_equality`,
  `finish_quotable_block` (StdBlockObj's, called by FinishProof and
  FinishDiffuse). The defaults call the inherited method, kept public for
  an override's `inherited`: `Prep::miz_justify`,
  `miz_finish_simple_justification`, `miz_finish_iter_equality`,
  `std_finish_quotable_block`; `Prep::ch_infer_justify` is
  ChInferObj.Justify. The tool's own state is `p.chk`.
- `Prep<'a, C: PrepHooks>` is generic (prephan.rs, stdprep.rs, mizprep.rs,
  e_prep.rs): the hooks are static calls, the verifier is monomorphised
  with ClassicalChecker as before. The exporter's `ext` switch stays.
- CreateItem/CreateBlock of the tools only instantiate their subclasses;
  the one per-block field a tool adds (TDemoPBlockObj.nExtLabs) is
  `Block::ext_labs` (empty for the others), so there is no hook for them.
- The proposition keeps its inference: `PrepPropos::simple_justif`
  (nSimpleJustif), set by `miz_justify` for every inference (as the Pascal,
  which takes GetCurrProp for any sort: with an empty list that is MList.At's
  RunError 213 here too). propcoll got `get_nth_prev_quotable`,
  `first_quotable_before`, `get_curr_prop_mut`; justhan `eq_refs`
  (EqRefs); `Kernel::collect_ref1` was there.
- `Kernel::inference_checker(inference: &[Frm], var_nbr, ..)` takes the
  reference list explicitly (the tools pass their own arrays, e.g.
  RelevantPremises' lReference). ClassicalChecker, chkdump and chktest
  pass `k.reference` (taken out and put back around the call).
- `prepstage.rs`: ClassicalChecker, the exporter's checker, `check` (the
  former body of the `check` wrapper: InitPrepData and Prepare with any hooks, with
  the crash hook) and `export_prep`.
- `verfinit::review_article(title, checker_pass, hooks)`: the start as
  the exporter's (no verifier exit procedure, PutError = WriteError, so
  errors are not displayed; FileExam then DrawArticleName) but with
  EmptyParameterList; the passes only with InitDisplayLine (`Parser  `,
  `MSM     `, `Analyser`, then DisplayLine, CurPos.Line := 1, the
  checker pass: `Checker `, trivdemo `Proofs  `); the checker stage runs
  after errors of the earlier passes; -p/-a/-c ignored; DisplayLine,
  DrawErrorsMsg, FinishDrawing, Halt(0). `verfinit::checker_display()`
  gives the progress display for a tool's hooks.

Check: `examples/revnull.rs`, a null tool (relprem's ReviewArticle and
Justify, ClassicalChecker instead of RelevantPremises): on the 57 relprem
cases of tests/review/expected and the 470 of work/rev_golden_opts its .err is relprem's without the 602/603
lines, all other files equal, and the console equal wherever relprem
reports no 602/603. Verifier on full MML: 1522 articles, 50770 files, 0
diffs; vrf/exp option matrices empty diffs; exporter sample 150 articles
equal; 1862 chk_golden_err inputs equal (.err and RC); peak RSS on the 5
largest sample articles within -2.7%..+1.0% of newbuild17.

## relprem and chkrprem (step R1.2 of docs/PORTING_HISTORY.md)

`src/relpprep.rs` is relpprep.pas: `RelPrem` (PrepHooks) with the mode
RelevantPremises (relprem) or FindRelPrem (chkrprem), and the global
gLinked as `RelPrem::linked`. The programs are `src/bin/relprem.rs` and
`src/bin/chkrprem.rs` in mizar-kernel (they need the kernel's preparator;
the Makefile's RUST_REVIEW copies them to bin/ and drops the .dpr from
LIB_EXE/USR_EXE).

- RelPremPItemObj.Justify: a `by` sets gLinked and calls the inherited
  Justify; any other inference (`from`, errors, ...) is only kept in the
  current proposition (nSimpleJustif), so scheme inferences are not checked.
- RelevantPremises: InferenceChecker on all references; its errors are
  ErrImm'd as in ClassicalChecker; with none, each reference i = 2..PremNbr
  (1 is the negated thesis) is left out alone and a success gives
  Error(RefPos[i], 602), or 603 for i = 2 of a linked inference.
- FindRelPrem (RM's version, not the commented-out one): from i = PremNbr
  down to 2 a reference is left out of the current set and stays out when
  the rest still justifies; the same 602/603 at RefPos[i]. A failing
  inference gives no error at all (the checker's errors are not reported).
- ChErrNr: a fresh vector per InferenceChecker call (the Pascal DeleteAll
  before each call; the first call of RelevantPremises follows the
  ChErrNr.Init of ChInferObj.Justify).

## relinfer and reliters (step R1.3 of docs/PORTING_HISTORY.md)

`src/inf_prep.rs` is inf_prep.pas (relinfer), `src/itr_prep.rs` is
itr_prep.pas (reliters); the programs are `src/bin/relinfer.rs` and
`src/bin/reliters.rs`, in RUST_REVIEW of the Makefile.

- relinfer (`RelInfer`): InfPItemObj.Justify calls
  SimpleJustInferObj.Justify instead of ChInferObj.Justify, for every
  inference sort: DisplayLine without setting CurPos, no pragma intervals,
  no SchemeInfer, the inference itself never checked (ChkInference is nil:
  `chk_inference` is unreachable). Then the inference is kept in the
  current proposition (nSimpleJustif), as MizPItemObj.Justify.
  - Linked (gCheckLinkedRefs): when the previous proposition has an
    nSimpleJustif lInf and refs + |lInf| (+1 if lInf is linked) < MaxPremNbr:
    thesis, lInf's link (GetNthPrevQuotable(2)), own references, lInf's
    references; success = Error(nPos, 605). Also for `then ... from`.
  - Non-linked (gCheckNonLinkedRefs): each private reference i whose
    labeled proposition has an nSimpleJustif (GetLabeled is evaluated
    first; `from` inferences skipped) and with llPremNbr + |lInf| <=
    MaxPremNbr: thesis, own link, own references except i (CollectRef1, so
    library references are collected again with their 190/192 errors),
    lInf's link (FirstQuotableBefore(label)), lInf's references; success =
    Error(RefPos of i, 604).
  - CheckIt: nothing when InferOK is false; one InferenceChecker call,
    only its error count is used.
- reliters (`RelIters`, gFullChecking true): ChkInference is IterEqChecker
  (no checker error: Error(CurPos, 746), gIrrStepFound; checker errors not
  reported). FinishSimpleJustification does nothing (simple
  justifications are never checked; nLastInference is overwritten by the
  next Parse_Inference). Justify only resets gIrrStepFound, and with
  gFullChecking always calls the inherited Justify. FinishIterEquality:
  for i = 0..Count-2 step i gets copies of step i+1's references
  appended (CopyItems), sort ikInfBy (a `from` step is checked as `by`),
  the unquotable proposition `lLeft = Right(i+1)` at step i's position,
  Justify if refs + 1 (+1 linked) <= MaxPremNbr; lLeft := step i's term.
  The last step is never justified alone; the result proposition as in
  MizPItemObj.FinishIterEquality. One step only would read uninitialized
  locals in Pascal (an assert in Rust; the parser always gives >= 2).

## trivdemo (step R1.4 of docs/PORTING_HISTORY.md)

`src/td_prep.rs` is td_prep.pas, the program `src/bin/trivdemo.rs`
(trivdemo.dpr), in RUST_REVIEW of the Makefile. Built, as the Pascal,
without TRIVDEMO: no .edt, no TDArticleObj pass, no LoadEvl.

- TDemoPItemObj.Justify: CurPos := nPos, DisplayLine, and for `by`/`from`
  the references not yet in the block's nExtLabs (EqRefs) that are not
  private references to labels introduced in the block are appended; the
  inference is kept in nSimpleJustif. Inferences are never checked
  (`chk_inference` is unreachable). nExtLabs of a nested block are not
  passed to the enclosing one.
- TDemoPBlockObj.FinishQuotableBlock: the inherited one, then (unless the
  enclosing block is a public scheme) the negated thesis and, when
  nExtLabs.Count < MaxPremNbr, the collected references (CollectRef1, with
  190/192) go to InferenceChecker with the enclosing block's nVarNbr;
  no checker error = Error(nStartPos, 607).
- The front end: trivdemo.dpr does not use ReviewArticle but the in-memory
  Parse, MSMAnalyzer, Transfer2Analyzer and Analyze, which show their
  progress. `verfinit::review_article_in_memory` sets
  `mizar_parser::errhan::set_progress` (unset in every other program, so
  the calls cost one OnceLock read): the parser's KillItem (ItemObj.Pop,
  Done, KillItem: three lines) and KillBlock (one line), MSM's
  Process_Item of FirstIdentArticleObj (`display_item_line`, at the item's
  start), and the analyzer's item loops (Reasoning, PerCasesReasoning
  before each case, DiffReasoning, Definition, Registration, Notation, the
  main loop). The counter is ErrorNbr of the earlier passes plus the
  running pass's errors; with -s nothing is shown after the pass's first
  error (Pascal halts there; Rust reports the errors at the pass's end).
  rsanalyzer's own final DisplayLine is skipped (the main loop's last one
  stays; trivdemo's DisplayLine repeats it).
- The global CurPos carries over between the in-memory passes: Analyze
  starts where the transfer left it (the last item's end, `Transfer::
  cur_pos`, given to `analysis::analyze` by `analysis::set_analyze_start_pos`), seen in
  the position of a canceled theorem (::$CT) that is the first item.
  With -s MSMAnalyzer stops at its first error (`front::msm_with` with
  errhan's StopOnError), so no .msx is written.
- The in-memory front end's file errors are unhandled EInOutError "File
  not found" (FPC dump with three frames, ErrorCode 217, 1217 in the .err):
  a missing .prf/.frm at CurPos (1,0) (LoadPrf after StartScaner), and
  InitScannerNames of Write_WSMizArticle resetting MizFileName.dct/.idx
  (with another environment name) at the parser's last position.

## The XML processors (R5)

wsmparser, msmprocessor, esmprocessor (base/*.dpr) are `wsmproc` (bins in
src/bin) on verfinit's start (`init_xml_processor`): InitParsing,
InitAnalyzing and mstate's InitProcessing differ from InitVerifier only in
the extension of the examined article (ArticleExt, `.wsx`, `.msm`) and in
FPC's access-violation dump for an empty argument (stderr, 4 frames in
GetArticleName, 3 in GetEnvironName). WSMizarExitProc, MizarExitProc and
ParserError/MError are VerifierExitProc and VerifierError.
- wsmparser: the Parser pass is `parse_article("", MizFileName.wsx)`
  (no .frx), then Read_WSMizArticle and Print_WSMizArticle
  (mizar_parser::wsm_printer, `ms` false).
- msm/esmprocessor: LoadFormats is checked with the Pascal reader's
  structure (`load_formats`: 7503 for an empty file, 7506 garbage, 7502 a
  missing attribute) before `Formats::load`, which is lenient. The .wsx
  reader's and First Identification's CurPos are the program's while they
  run (`monitor::set_cur_pos_fn` on a pointer into the running stage), so
  a MizAssert of the reader is at its position (`30 12 7506` for a
  truncated .wsx) and the errors display the item's line.
- First Identification reports into its own `Errors`
  (`verfinit::forwarding_errors`), whose StopOnError hook forwards each
  error at once to the program's `error` (display, -s stop). The
  program's errors themselves get no hook: monitor treats an `Errors`
  with a hook as StopOnError in _Halt_.
- The printers' output files are created before printing; a failure is
  `io_crash("File not open")` at the CurPos before printing (4 frames
  for the .wsm, 6 for the .msm, 8 for the .msx; `File not found`, 4, for
  InitScannerNames).

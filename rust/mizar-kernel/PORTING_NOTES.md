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
| `iocorrel` | iocorrel.pas | the readers (`InVRFFileObj` with the `InMMLFileObj`/`InEnvFileObj` overrides), the three loaders, the writer |

The Pascal globals are the fields of `Kernel` (lib.rs). Procedures that only
read the constructor tables and `gBuiltIn` take `&Tables`. The `Es*`
procedures also take `&mut Subst` (that is `gSubstTrm`).

## Ported / not ported

Ported: the data structures, plus every procedure the three loaders and the
writer reach.

Not ported:
- identification, reductions and `SpreadFrm`.
- the checker paths. `ItIsChecker` is false, and the strict `gStrictCompare`
  path is the only one used.
- `CompRdTrms`.
- the readers' `InitP`. Because it is missing, `nPattNr` and `nVarId` are
  always 0, so `pid`/`vid` are never written.
- `Out_*` for objects that do not occur in an environment.
- `BinFrmObj` reading.
- `mizar-numbers` is not needed: the loaders do no numeric arithmetic.

Things the environment never sets are panics, not ports. If any of them is
reached, the program stops with a message:
- `FixedVar` (Constant terms)
- `InferConstDef` (InfConst)
- `CurSchFuncTyp`, `LocFuncDef`, `ItTyp`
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

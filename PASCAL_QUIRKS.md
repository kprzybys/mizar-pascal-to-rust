# Pascal quirks register

Register of the Pascal bugs and quirks that the Rust port deliberately reproduces ("Reproduced") or deliberately does not ("Not reproduced").
Purpose: to know which odd behaviour is intended. A quirk stays as it is in Rust unless it is a real error. Then Rust is
corrected, also when Pascal is not, and the error is described in [PASCAL_ERRORS.md](PASCAL_ERRORS.md). If a correction
changes a golden master, record in VERIFICATION.md which cases differ and why. Every new Pascal quirk found during porting gets an entry here,
with the details in the PORTING_NOTES section named under each stage. "(crash)" = Pascal crashes/asserts/panics, "(silent wrong output)" = wrong data without any error.

Real errors that are corrected in Rust since 15 December 2026 are in [PASCAL_ERRORS.md](PASCAL_ERRORS.md);
the entries below about them (`SchWidennings`, `EqClassNr`, `UNIFrm`, `LociToBoundVar`, and `YTerm` with `TrmInfo:=TrmNbr`) describe Pascal and the tag `rust-faithful-1.0`.

## Parser

Details: rust/mizar-parser/PORTING_NOTES.md, section "Quirks preserved (do not "fix")" (under "# Parser-stage port: notes"; "Not ported" for the rest).

Reproduced:
- `extItemObj.Pop` — sets nItemEndPos from PrevPos of the global gLastWSItem; for let/reserve/set/take it overwrites the previous item's end position (silent wrong output).
- `wsTextProper.NewItem`/`NewBlock` — ignore aPos, CurPos is used.
- `CreateArgs` — aBase > TermNbr+1 raises TermNbr, so stale Term slots are read again (silent wrong output).
- `FinishBracketedTerm` — does nothing when not StillCorrect; gLastTerm keeps the previous term.
- `ProcessAttribute` — no 'V' format matches: symbol 0, preceding `non` dropped, error 175 at CurPos.
- `ProcessNegative` (multi-predicative `does not P`) — wraps gLastFormula after the right side went into the scraps list, so the list keeps the unnegated scrap (silent wrong output).
- `FinishRightSideOfPredicativeFormula` — takes the number of left arguments from gLastFormula, which can be a predicate inside a Fraenkel term of the right side (wrong format looked up). When gLastFormula is not a predicate at all Pascal reads an object of another type; that case is corrected, see error 12 in PASCAL_ERRORS.md.
- `FinishQualifyingFormula` — clusters with nAttrCollection without emptying it.
- `StartEquals` — not overridden, so it_Allowed is not set for an `equals` definiens (only for `means`).
- `GetStructPatterns` — compares StructModeMaxArgs with gVisibleNbr even without `over` (stale count of an earlier pattern).
- `FinishSchemeSegment` — adds no segment when the qualification is neither `(` nor `[` (after error 364).
- `ProcessSchemeNumber`/`FinishType`/`FinishSimpleJustification` — use PrevPos; error 185 is SemErr at CurPos; justification becomes infError when not StillCorrect or not followed by `;`/`.=`.
- `extBlockObj.Init(blProof)` — leaves nInDiffuse false; blCase/blSuppose copy it from the enclosing block.
- Functorial cluster's term — is gLastTerm (last term built), not the top of the term stack; with `qua` the qualification is missing (read from code, not exercised).
- `StartSchemeDemonstration` — without the proof pragma a scheme gets a synthetic `thus thesis` item with a skipped proof.

Not reproduced (port differs, unreachable on MML):
- Run-time errors (`RunTimeError`, `Mizassert`, nil dereferences, .prf index out of range) are panics instead of RunError exit codes or reads of garbage (crash); the program reports them in the .err as 1216 (numbered ones with their number).

## WSX reader

Details: rust/mizar-parser/PORTING_NOTES.md, section "Quirks preserved (do not "fix")" (under "# The .wsx reader: notes").

Reproduced:
- XML scanner (`GetToken`) — works per line; skips blanks after the opening `"` of a value, so leading spaces/tabs of attribute values are lost; entities not decoded (only `XMLToStr`).
- Attribute list (sorted, no duplicates) — a repeated attribute is not inserted again and `SetAttributeValue` writes into the attribute inserted last (silent wrong output).
- End tags — change neither nElName nor nAttrVals; `Read_StraightforwardJustification` (Link), itChoice (Proposition) test nElName alone; itCorrectness reads the condition of an empty element after its end.
- `GetAttrPos` — gives 1,1 unless both line and col are present; values `Val` rejects give 0.
- `Read_Proposition` — never assigns lPos; nSntPos is an uninitialized local (0,0 in Rust; not written).
- `Read_Justification` — takes any other element (a Block) as a proof at the global CurPos, without consuming it.
- itReduction — first term read becomes nNewTerm, second nOriginTerm, so .rwx has the two reduction terms swapped against .wsx (silent wrong output).
- itPragma — spelling goes through `XMLToStr`: decodes `&#xHH;` and trims characters <= ' ' at both ends.
- itChoice without Proposition — conditions list is nil (Pascal writer would dereference it; empty list here).
- itCorrCond/itCorrectness — content read in `Read_ItemContentsAttr` with a nil justification, filled by `Read_ItemContents`; stays nil for an empty item element; itCorrectness stores it via a harmless cast to CorrectnessConditionPtr.
- Definitions, notations, property, reduction, identify, existential assumption — created at CurPos (item position); `IdentifyRegistrationObj` is created before the loci equalities, whose loop reuses lPos.
- `Read_ItemContents` — leaves nContent nil when no branch matches; `Read_Item` then skips elements up to a Block or the item end.
- `Read_References` — never consumes an element of another name (endless loop on such input).
- `Read_Pattern` — gives nil for Structure-Pattern and unknown names.
- Conditional definiens — the shape attribute decides term or formula for all partial definientia and the otherwise part.
- `Read_Term` — reads the position of the right circumflex symbol and drops it.
- `DisposeWSLookupTables` — does not dispose PatternKindLookupTable (leak, no effect).

Not reproduced (port differs, unreachable on MML):
- `Read_VariableSegment`, `Read_FunctorPattern`, `Read_RegularStatement`, `Read_Justification` at an end tag, `Str2PropertyKind`, `Str2CorrectnessKind` (unknown names) — result undefined in Pascal, panic in Rust.
- Nil pattern dereferenced later; bad XML; missing required attribute — run-time errors in Pascal (crash), panics in Rust.
- `Val` — FPC Val's hexadecimal/octal/binary prefixes are not ported.

## MSM

Details: rust/mizar-parser/PORTING_NOTES.md, section "Quirks preserved (do not "fix")" (under "# The MSM stage (first identification): notes").

Reproduced:
- `MSSchemeJustificationObj.Init` — sets nSchemeInfPos to nInfPos: scheme name position from .wsx is lost in .msx.
- `Out_Link` — reads nLabelNr of an MSStraightforwardJustificationObj that is never created (past the object): .msx has labelnr="0" (silent wrong output).
- `Out_Locus` — writes VariableKindName[nOrigin] as the kind.
- `AppVar` — sets no nSerialNr for the origin ReservedVar; gVariable entry keeps the serial of its previous occupant.
- `Complete_FreeVars`, EnlargeBy loop of `Process_FinishReservedVariables` — delete the last element after inserting, which is not the processed one if a larger one was inserted.
- `Process_Label` of a nil label — makes an MSLabelObj with id 0 at CurPos.
- Local scheme not found — gets gCanceledSch; error 191 only when that is 0; errors 146/191 at CurPos (ErrImm).
- gBoundVarNbr — reset to 0 by `AddFreeVarInScopeObj.Init` and `SetVarInExpressionObj.Init`; quantifier/Fraenkel levels of FirstIdentArticleObj restore gVarNbr only.
- `Process_ConstantDefinition`, `Process_RedefinedVariable`, `Process_ExemplifyingVariable` — append the pending constant before the term is processed (reference to it gives error 160); no term: variable analysed as a term first.
- `AdjustFreeVarScopeObj`, `AddFreeVarInScopeObj` in `Process_SimpleFraenkelTerm` — stop when the postqualification binds the free variable, but the Fraenkel formula is still walked.
- Error 374 — compares the locus' variable number with gVarNbr.
- `Process_TermWithFVScope` — reports unscoped free variables (143) also inside a reservation; `Process_TypeWithFVScope` does not.
- `Process_FormulaWithFVScope` — leaves nLastFreeVars unchanged when no free variable remains.
- `Process_FinishReservedVariables` — error 163 at the position of the free argument's reserved variable; a free argument not in gVariable reads gVariable[0] (also `SetVarInExpressionObj`, `Process_Locus`).
- Proof block after a statement with free reserved variables — gets itGeneralization items at the block position before the block's own items.

Not reproduced (port differs, unreachable on MML):
- Nil block / definiens label dereferenced, `Int2PairOfIntFunc.Assign` of a duplicate with other values — panics (crash in Pascal).
- `WithinExprObj` stack overflow at nesting depth 50 is not reproduced (crash in Pascal).

## trans2analyzer

Details: rust/mizar-parser/PORTING_NOTES.md, sections "The .msx reader and BlockAndItemObj" and "The stage" (under "# The transfer stage (trans2analyzer): notes"), paragraphs "Quirks preserved".

Reproduced:
- `MSInMizFileObj.Read_SimpleTerm` — reads origin, kind, serialnr, varnr after NextElementState, i.e. at the end tag of the empty element, which keeps the start tag's attributes.
- `Read_Locus` — nVarKind from the kind attribute, which the writer fills with nOrigin.
- `Str2VariableKind` — gives Constant for an unknown name.
- `BlockAndItemObj.Process_Block`/`Process_Justification`/`Process_Item` — nothing for a nil block / infSkippedProof; CurPos not set to block end before `Process_FinishBlock`; nothing stacked for items.
- `Process_ItemsContent` — does nothing for an item without content; itAxiom and itSection are never reached (no .par output).
- `StoreAdjective` — a doubly negated adjective passes `true` on, so `non non A` is written as negative (silent wrong output).
- `StoreFormula`/`StoreTerm` — position only for RightSideOfPredicative outside a multi-predicative formula; nothing for an internal forgetful functor term; only the number for a simple term of non-variable kind.
- `StoreResDesType` — drops substitutions of free and reserved variables with Y2 = 0.
- Multi-predicative formula — right-argument count of the first scrap read through PredicativeFormulaPtr (shared prefix with RightSideOfPredicativeFormulaObj).
- itReduction — writes nOriginTerm, then nNewTerm, as the reader filled them (the term swap).
- itDefStruct — fields written as `I0`, selector locus as gConstVarNbr+1, G and J formats looked up (0 if absent) before collecting G, U formats collected.
- `Process_SchemeJustification` — counts the scheme only, does not walk references, so library references of `from` are not in .ref; scheme counted by nSchemeNr only when nSchemeIdNr > 0.
- TheoReferNbr/DefReferNbr — start with (0,0,0) skipped by .ref (written from index 1); SchReferNbr's (0,0,0) is written.
- `$CS`/`$CT` pragma in any block (nBlockPtr <> nil) — error 278, still written as canceled items.
- `CheckClusterTermObj` — makes the term an error term before walking it, so subterms of a reported choice/Fraenkel term are not checked.
- `CompletePragmas` — gets the line of CurPos after the walk (end of last top-level item; 1 if none).
- `Transfer2ExporterObj` — `Process_FinishBlock` does not restore gConstVarNbr after diffuse/hereby/case/suppose; `Done` does not call `CompletePragmas`, writes no .ref, does not dispose the tree; `$SECTION` skipped, other pragmas pass `CanceledPragma` twice.

Not reproduced (port differs, unreachable on MML):
- Nil or mismatched content, nil definiens label, empty conditional definiens list, multi-predicative formula with non-predicative scraps — panics (crash in Pascal); `BlockAndItemObj.CreateItem` never called, not ported.

## Kernel loading

Details: rust/mizar-kernel/PORTING_NOTES.md, sections "Quirks reproduced (not fixed)", "Not reproduced (documented differences, unreachable on the MML)" (and "Aliasing and pointer identity" item 5).

Reproduced:
- `In_ConjFormula` (InMMLFileObj version) — no flattening; produces a ConjFrm even with 0 or 1 conjuncts.
- Cluster readers / `InEnvFileObj.In_Type` — upper := CopyCluster(lower); rounds up the upper only once AfterClusters is true, with the type whose upper is still the lower.
- `In_PropertyReg` — reads argument types with `In_ArgList` (no LocArgTyp), so they are rounded up with stale LocArgTyp entries (silent wrong output).
- `In_EnvDefiniens` — sets LocArgTyp[k] after each primary, so later primaries see the earlier ones.
- `Load_EnvConstructors` RCluster loop — rounds primaries one at a time through aliased LocArgTyp; later primaries see earlier rounded ones.
- `CheckLociTypes` — loop `until (ll >= Count) or (gSubstTrm[ll] <> nil)` then fail: the last locus can never be backtracked to.
- `CompareFrms` — applies `SkipLocPred` to the first formula only; `CompareTrmLists`/`CompTrmLists` assume the second list is not shorter (nil dereference, crash).
- `EqFrm` — on conjunctions of different lengths flattens one level; on `rqEqualsTo` is symmetric.
- `WithinTrmList` (`RenBound`) — run-time error 2018 for lists of MaxElemNbr (20) or more though it processes the first 20 (crash); `WithinTrm` panics on `qua` terms, error 2053 (crash).
- `NewNegDis` — removes double negations while reading; `NewUniv`/`NewQualFrm` give an incorrect formula when a part is incorrect; `NewStandardTyp` mode 0 and `NewFuncTrm(0)` give incorrect objects.
- `SwapArguments` — swaps min/max of fFirstArg/fSecondArg; asserts 2578 when the two are equal or 0 (crash).
- `fSuperfluous` — is a byte; the `superfluous` attribute is truncated to u8 (silent wrong output).
- `Out_Constructor` for item 0 — writes aid="" and no relnr; struct types written with kind `G` (ikTypStruct).
- gTermCollection — cleared (FreeAll) after each cluster, constructor, definiens, property registration, and once more at the end of `Load_EnvConstructors`.

Not reproduced (port differs, unreachable on MML):
- `InstTyp`/`InstCluster`/`InstSubstTrm` — leave older Instantiation entries beyond Count; a locus beyond the list reads a stale term in Pascal (silent wrong output), here None and a panic.
- No range checks on `LocArgTyp`, `BoundVar`, `nAttrClusters` (MaxAttrNbr), `Instantiation` — overflow panics here (crash/garbage in Pascal).
- `In_Constructor1` — leaves structmodeaggrnr/aggregbase uninitialized when the attribute is absent; port uses 0.

## Analyzer

Details: rust/mizar-kernel/PORTING_NOTES.md, section "Analyzer (step 2b-1)" (paragraphs "Quirks reproduced:", including those under "Ellipses").

Reproduced:
- `Decompose` — reads Items^[1] after `AtDelete(0)`, which does not clear the slot (correct by accident); tail of a longer conjunction keeps its pattern number.
- `DiffPerCasesReasoning` — calls `MarkTermsInTTColl` once but `DisposeLevel` (`RemoveTermsFromTTColl`) per block, so gTermScope drops below its level.
- `Matches` (`InitEssentialsArgs`) — clears gSubstTrm but not gExactly.
- `ChopVars` with fWidenable — a nil Widening is dereferenced (crash); increments gFixedBase per chopped variable.
- `SpreadAtomicFormula` — leaves lWord.Nr and lArgs undefined for other formula kinds (never read).
- `Justify`/`RegularStatement` — treat only `"` as an inference marker; the kind is the next word.
- `reconsider` — reads terms with FixedVar[i].nTyp not yet set (harmless: parser resolved identifiers).
- `PerCasesReasoning` — writes the thesis after the per cases with lThesis (marked broken in a Pascal comment); itisCase undefined with no block.
- `DiffPerCasesReasoning` — writes NewInCorFrm when its result is nil; a nil result read by `ReasResult` would be a nil dereference (crash).
- `SkelList`/`SkelSnt` — on an error leave the entry unlinked (leak).
- `WithinTrmList` — processes at most MaxElemNbr terms, RunTimeError 2018 for 20 or more (crash).
- Numerals and `it` — have no position; ExpPos is left undefined, never read.
- `CollectTermsFromFormulas` (ellipses) — does not skip private predicates and does not compare predicate numbers.
- Ellipses pairing of conjuncts, cluster attributes, argument lists — by position with the first formula's count; a shorter second list is read past its end (crash).
- Ellipses choice terms — pair only mode arguments, not clusters; private functors paired through arguments while `StrictEqTrm` compares expansions.
- `EllipsesEqFrm` — compares shapes only (no terms, attribute arguments, flexary expansions); for `=` takes two arguments of each side.
- `StrictEqTyp` — compares mode arguments with non-strict `EqTrmList`; choice and Fraenkel terms in `StrictEqTrm` use `EqTyp`/`EqFrm`.
- `FindDifference` — goes up from the first path only; a single path is returned without the natural-number check; `HasNaturalAdjective` calls `GetTrmType` (can add to gTermCollection).
- `LociToBoundVar` (Pascal only; corrected in Rust, error 9 of PASCAL_ERRORS.md) — turns every locus of the expansion into the new bound variable.
- Ellipsis result — built from original arguments; guards go into the flexary formula, expansion gets copies of guards; guard predicates and flexary formula have pattern number 0.

Not reproduced (port differs, unreachable on MML):
- Replaced slot inside an already-replaced term — Pascal writes into the discarded term (no effect); port skips the write (and writes into the unused second copy).

## Definitional blocks

Details: rust/mizar-kernel/PORTING_NOTES.md, section "Definitional blocks (step 2b-2)" ("State kept as in Pascal", "Quirks reproduced:", "Not reproduced (unreachable on the MML):").

Reproduced:
- `ReadDefiniens`/`ProcessProperties` — gDefiniens reset only by `ReadDefiniens`, so an item without a definiens (expandable mode, structure) sees an earlier item's definiens (silent wrong output).
- `gDefiniendumArgs` — grows over the block (`CompatibleArgs` prepends); `ReNewArgs` drops the first ones.
- gPrimaries beyond gPrimNbr, `LocusAsConst`, `ConstNr`, `gSelectorNr`, `gPropertyCond` — left stale; a non-sethood property registration justifies the previous one.
- `ItTyp` — set to nil at item start, not after it (Pascal disposes it, pointer dangles); `NotatFuncPattern` passes nil.
- `Notation` — `RedefAntonym`, `gRedef`, correctness conditions are not reset.
- `Registration` — calls `RemoveTermsFromTTColl` twice (in `DisposeLevel` and at its end) after one `MarkTermsInTTColl`.
- `Redef*Pattern`, `Notat*Pattern` — loop variable used after the loop as fRedefNr - 1: index found; 0 / -1 after running out; undefined without a loop (format 0), 0 here.
- `TheFormula` (properties) — without a definiens in a redefinition builds a predicate formula from the last predicate pattern, also for functors (silent wrong output).
- `Associativity`, `Transitivity` — are error 77.
- `Correctness` with `correctness` — `NewConj(cFrm, gCorrCond[k])` may change/dispose gCorrCond[k], written afterwards; conjunction/conjunction is written as an empty conjunction (silent wrong output).
- `CheckAccess` — calls `InitAccess`, clearing the loci `DefStruct` marked just before for the aggregate.
- `DefStruct` — sets FixedVar[g.VarNbr].nTyp to a copy of each prefix and disposes it; dangling pointer not read.
- `FindPattern`/`DefIdentify` — mix fixed-variable numbers with locus numbers (`CollectLoci`, `LociOcc`); agree only when gDefBase is 0.
- `not rdSet.ElemNr(rNr) >= 0` — is `(not ElemNr) >= 0` (bitwise not); true exactly when absent (correct by accident).
- `AnalyzeCluster` — checks fConsistent of the copied type, which attributes are never added to; attribute sign flipped unless the node is negated.
- `ProcessProperties` — reports the property element before checking it; status 0 justifies an incorrect formula without an error.
- `DefinitionalTheorems` — writes constrkind/constrnr only for K, M, R, V.
- Incorrect expressions and `verum` (`InitExp`) — keep CurPos as position; `anadrv` parses with AxiomsAllowed false also for the exporter (set only after the parser in extunit.pas).

Not reproduced (port differs, unreachable on MML):
- `NewNegDis` of an antonymic identify pattern — Pascal copies a freed formula (silent wrong output / crash).
- `FindPattern` — uninitialized lPattNr when the pattern is not found (0 here).
- `LociOcc`/`gPrimaries` with numbers outside 1..2*MaxArgNbr — no range check in Pascal, panic here.

## Exporter

Details: rust/mizar-kernel/PORTING_NOTES.md, section "Exporter (step 2c)" ("Quirks reproduced:", "Not reproduced:").

Reproduced:
- `Transf`/`STrans` — identity: analyzer.pas sets DoCtrans/DoStrans false in `Analyze` and the exporter never resets them; gTrans from `InConstrNum`/`AddArticleConstr` is unused, `L`/`J` symbol numbers written as is.
- `OutMMLFileObj.Out_TypeWithId` — writes no upper cluster, no case for the incorrect type (`ConstructorKind` fails, crash); `Out_RCluster`/`Out_CCluster`/`Out_FCluster` write no upper cluster of the consequent.
- `OutSgn` — empty imported signature writes an empty Signature, without the current article even with constructors; .dco written with WriteCurArticle false.
- .dfr — written with the indenting `XMLOutStreamObj` (`MFormatObj.Out_Format`), others with the non-indenting `MizXOutStream` (formats.pas `Out_Format`).
- `Out_PatternWithFormat` — writes neither formatnr nor relnr, called also for format 0 (reads gFormatsColl.Items^[-1], crash).
- `Out_Constructor` in .dco — gets the index in Constr[c] as relnr.
- `In_Vocs` — adds up counts of a symbol kind in a `word` (wraps, silent wrong output).

Not reproduced (port differs, unreachable on MML):
- Run-time error during these steps — Pascal reports it at CurPos in .err with the complete .xml; `anadrv` does not catch panics there.

## Checker environment

Details: rust/mizar-kernel/PORTING_NOTES.md, section "Checker environment (step 2a-1)" ("Quirks reproduced:", "Not reproduced (unreachable on the MML)").

Reproduced:
- `EqualsDefObj.Init` — does not set nConstr.Nr: `Equal nr="0"` in the dump (silent wrong output).
- `In_Identify`/`In_Reduction` — read primaries with `In_TypeColl`, which does not set LocArgTyp.
- Round up of an identification's primaries — sees earlier ones rounded up (LocArgTyp points to the list's types).
- `CollectConstInCluster` — builds a new cluster by `Insert`, so an inconsistent cluster becomes an empty consistent one (silent wrong output).
- `In_ArgColl(CurSchFuncTyp)` — fills CurSchFuncTyp as it reads; `SchTypes.MoveCollection` leaves it empty.
- `NextTag` — skips unreferenced theorems/schemes (attributes skipped, end tags set the element name).
- Theorem key already present — not inserted, after its constants were collected (they stay in InferConstDef).

Not reproduced (port differs, unreachable on MML):
- `ErrorIdentify`/`ErrorReduction` — give nil in Pascal, dereferenced later (crash); panic here.
- `Identify` with another constrkind — patterns uninitialized in Pascal; panic here.
- Collected types — collected on a copy and written back (Pascal in place; differs only if a type reaches itself).

## Checker preparator

Details: rust/mizar-kernel/PORTING_NOTES.md, section "Checker-stage preparator (step 2a-2)" ("Quirks reproduced:", "Not reproduced / unverified:", Aliasing paragraph).

Reproduced:
- `FreeConstDef` — inserts kept constants into the sorted index by definitions before renumbering; their fEqConst keep numbers below the new count that are not renumbered, also numbers of disposed constants (silent wrong output).
- `RoundUpFurther` — never extends the set of rounded-up constants.
- `FunctorCluster` — not re-sorted after the renumbering at a block end.
- `Schematize` — leaves BoundVarNbr 0; `SchEqFrm` of universal formulas leaves BoundVarNbr increased when types differ; `SchWidennings` of structures is true once fields are a subset, whatever the widening path gives.
- `SchemeInfer` — scheme types and propositions cleared once its reference count (`SchReferNbr.Down`) reaches 0.

Not reproduced (port differs, unreachable on MML):
- Position of an `ErrorInf` inference — garbage in Pascal (CurPos set from it), (0,0) here.
- Run-time error inside the preparator — Pascal writes no .cdm (closes it in finalization); same here, none on the golden corpus.
- `SchTypes` shares types of CurSchFuncTyp (`move`) and `In_Pattern` sets LocArgTyp to primaries it then disposes (dangling in Pascal) — clones here.

## Checker prechecker

Details: rust/mizar-kernel/PORTING_NOTES.md, section "Checker: prechecker and InferenceChecker up to the equalizer (step 2b-1, partial)" (state list; no separate quirks paragraph).

Reproduced:
- `PreInst` insertion into a full collection with Delta 0 — overflow (ListError: Done, LatOvfl, Count 0, nOverflow); only `JoinWith` past MaxInstNbr (6000) reaches it.
- `Done; Count:=0` on a Top — leaves a Top with Count 0; UnionWith/JoinWith paths depend on LatStatus.
- `NatFunc.CompareWith` — asymmetric: when Count <= the other's Count only the first inclusion is tried.
- gZeroFunctor (ellipses) — kept from one `ExpandFlex` to the next; a flex-conjunction from numeral 0 uses the last one.
- FixedVar entries the prechecker adds — Pascal leaves dangling pointers after disposing them (port sets typ None).

## Equalizer

Details: rust/mizar-kernel/PORTING_NOTES.md, section "Checker: the equalizer (step 2b, Equate)" ("Quirks reproduced:", "Not reached (by reading)").

Reproduced:
- `YTerm` (Functor; Pascal only, corrected in Rust, error 11 of PASCAL_ERRORS.md) — lCommTrm1^.TrmInfo := TrmNbr: the commuted copy gets the current TrmNbr, differing from its class's slot when `InsertType` made new classes in between (silent wrong output).
- gANInstantiation — unit global never reset; set only for Regular instantiations (`RoundUpSuperCluster`/`ProcessReductionsAN`) and disposed, so for a Top one `LocateTerm` reads a dangling pointer (crash/garbage; not observed).
- `RenumEqClasses` — changes keys of sorted collections without re-sorting; binary searches read the live keys.
- TrmOvfl (TrmNbr = MaxTrmNbr = 4000) — `YEqClass` overwrites slot 4000, EqClassNbr keeps growing, `Equate` exits with Contr 0 after `InitStructuresInEqClass` (silent wrong output; unreached in corpus).
- Equalizer loops — read arguments only where Pascal does (functor without arguments, PosBas/NegBas predicate loops for non-builtin predicates).
- `GetArgs1`/`GetArgs2` (3122), MizAssert 2000, 2027, 2999, 3292, 3453, 7321, RunTimeError 2018, 2020-2026, 2625, nil dereferences — panics with the Pascal message (crash).

Not reproduced (port differs, unreachable on MML):
- Second round of `Equate` (`lEqPendings.Count > 0` after `ContradictionVerify`) and the Fraenkel tail of `YTerm` after MizAssert 2027 — not reached by reading.

## Unifier

Details: rust/mizar-kernel/PORTING_NOTES.md, section "Checker: PreUnification, InitUnifier and the unifier (step 2b)" (the "Quirks reproduced:" paragraph, "Not reproduced / unreached:", and the FreeVarUnifs item of "Representation").

Reproduced:
- `FreeVarUnifs` (`UNIEqClassTyps`) — the place is found before the recursive calls, which can insert; the result is inserted at the stale place, so the collection can become unsorted and later searches miss (silent wrong output).
- `COMPInstAsTrue` — drops the entries of free variables beyond FreeVarType.Count on every exit (label 1).
- `PreUnification` — reflexivity/irreflexivity loops fix the count at the start, the "one difference" loop over NegBas uses the live count; Contr checks follow only the first three loops; `ContradictoryAttrs` `continue` goes to the until test.
- `OneDiffInTrmLists` — MizAssert 2577 when the lists do not differ (crash).
- `UnifyTypsWithConsts` — unions the substitutions of the clusters even when mode numbers differ.
- `COMPInstAsTrue` of a predicate — falls through to the NegBas loop of `UNIFrm` after the builtin cases; `COMPInstAsFalse` BelongsTo case does goto 55 into the PosBas loop.
- `Unification` — a contradiction exits without restoring LatOvfl (goto 10); otherwise LatOvfl is the OR of the stages.
- `AllocInequality` — duplicate test is pointer identity.

Not reproduced (port differs, unreachable on MML):
- `EqClassNr` of a PrivFunc term — mismatch does `goto 3` into the SchFunc loop whose bound is undefined (silent wrong output); only the match is ported, mismatch panics.
- `NatFunc.Assign` of another value — panic in `nat_func_assign`; cannot happen by reading.
- `FreeVarUnifs.AtInsert` overflow past the end — assert here (index error in Pascal, crash).
- InitUnifier arrays [1..MaxTrmNbr] — keep earlier values where not written; None here (panic if read).

## Checker stage (step 3)

Details: rust/mizar-kernel/PORTING_NOTES.md, section "The verifier's checker stage in Rust (step 3)" ("Differences (not on a correct input):", "Not read from the Pascal").

Reproduced:
- `UnexpectedElem` (iocorrel), `UnexpectedKind`/`UnexpectedNumber` (prephan) — end with RunTimeError N on a broken .xml or environment (crash).

Not reproduced (port differs, unreachable on MML):
- Missing .ref with missing .ere — Pascal RunError(2) at the reset of .ref, the bridge at FileExam of .ere; a missing .xml with `-c` crashes Pascal (217), bridge gives RunError(2) (error 1002).
- Pascal run-time errors without a Mizar number (index out of range, nil pointer, 216/217) — all RunError(216) here.
- More than MaxTrmNbr (4000) terms in one inference; constant number beyond MaxVarNbr in `fixed_var` (~500-640 universally quantified variables) — Pascal reads past an array (217), here 216; from 660 both stop with MizAssert 2543.
- Numbered assertions equalizer 2136, 4623, 3271; unifier 3891, 2550; prepobj 2142; schemes 2452 — plain panics (216 instead of 98/99); schemes 2452: sort case folds the else into the last branch.
- Ctrl+C (RunTimeError 1255) — reports 1255 at the CurPos of the last progress point, errors found since are lost (Pascal reports each error at once).
- Checker starts from `Kernel::new()` — cannot see the correl globals (`gSubstTrm`, `Instantiation`, `gExactly`, ...) the Pascal analyzer leaves.

## Accommodator

Details: rust/mizar-kernel/PORTING_NOTES.md, sections "Sub-step 2: the vocabularies (accdict, dicthan)", "Sub-step 3: the constructors and the requirements (accconstr)" "Sub-step 4: the clusters (accclusters)" and "Sub-step 5: the notations and formats (accnotation)" "Sub-step 6: identify, reductions, properties (accidentify)" "Sub-step 7: definitions .. schemes (acctheorems)" and "Sub-step 8: the driver" (the prose "Quirks kept:"; sub-step 1 lists none).

Reproduced:
- `ProcessVocabularies` (theorems) — a theorems name always takes an 'A' number, even when it gives 815.
- `ProcessVocabularies` (schemes) — a schemes name already present is skipped silently.
- `Out_TypeWithId` — translates a structure type ('G') by ConstructorKind('G') = coAggregate, though `TransMMLType`/`ChosenType` take it as coStructMode.
- `Out_Constructor` — translates fStructModeAggrNr by coStructMode (the constructor's kind), though `TransMML` took it as coAggregate.
- `ChooseAggregate` — refuses in coAttribute when the primaries or the second test of the type fail.
- `TransMMLFormula` — takes ikFrmFlexConj only (FlexDisj is RunTimeError 1808, crash); `TransMMLType` does not re-sort the cluster.
- `RestoreDCOBases` — leaves ImpConstr[ConstructorsBase+1] as it is: with signatures added by .dre, it is the first of them (with its name), its nBase the restored gConstrNbr.
- `ProcessClusters` — the nAbsNr of an existential cluster in .ecl counts every cluster of its .dcl (lRegNr is incremented for each kind), functor/conditional ones only their kind (silent wrong output).
- `ProcessClusters` — a cluster with accessible primaries and type counts for gAccRegistrations even when its consequent/antecedent is inaccessible and the cluster is dropped (so no 809/831 for it).
- `AccessibleFormula` — of a flex conjunction tests only the two original formulas.
- `ProcessClusters` — a .dcl without clusters is skipped whole (signature unchecked); a missing .dcl gives no error (809 commented out).
- `ProcessNotation` — CollectFormat runs before the accessibility test: formats of dropped patterns stay in .frm and raise the .prf max args, dropped patterns still take a gNotat number (silent wrong output).
- `ProcessNotation` — a .dno vocabulary missing from the article is appended to DictBase and persists for later notations directives.
- `ProcessNotation` — RestoreDCOBases also runs after 803 (no InitDCOBases before it; idempotent).
- `AccessiblePattern` — a mode pattern with constructor number 0 skips the chosen-mode test.
- `TransMMLProperty`/`AccesibleProperty` — the object type is translated and tested only for sethood, but `Out_PropertyReg` always writes it (another kind would be written untranslated, silent wrong output; MML has only sethood).
- `ProcessIdentify`/`ProcessReductions`/`ProcessProperties`/`ProcessClusters` — the per-phase 809/831 are commented out; only the loop after ProcessProperties raises them (809 when none of .dcl .did .drd .dpr exists, short-circuit lookup).
- `ProcessTheorems` — the defined constructor of a 'D' theorem is translated but not tested for accessibility; written through Transf, 0 when not chosen (silent wrong output).
- `ProcessTheorems`/`ProcessSchemes` — articlenr/aid come from the .dct token of the directive's spelling: after a 815 for the theorems name they are the earlier symbol's number (silent wrong output).
- `ProcessTheorems` — a .the without theorems runs RestoreDCOBases without InitDCOBases before 806 (idempotent).
- `GetSchemes`/`ProcessSchemes` — a Canceled scheme has no types and no formulas, so it is always accessible and written to .esh as an empty scheme (no library .sch has one).
- `AccesibleDefiniens`/`ProcessEqualities`/`ProcessExpansions` — the defined constructor is tested only for R/M/K/V; .dfe and .dfx are made by the body of ProcessDefinitions, so they take every accessible definiens of the .def.
- `OutConstructorsList` (log) — heads structure modes "Structural Modes: G" and aggregates "Aggregates: L", though the items are written as L / G (silent wrong output).
- `ProcessClusters` (log) — a rejected cluster is logged with the count of clusters of its kind accepted so far, not its own number (silent wrong output).
- `OunInaccessibility`/`ImpConstrNr` — a constructor outside every signature range dereferences ImpConstr[0] = nil; port panics (crash).
- `RunTimeError` with -s — ErrImm in the exit procedure hits StopOnError: 'Stopped on first error', exit 1, the error never reaches the .err (silent wrong output).
- `InitDisplayLine` — -q suppresses only DisplayLine; the phase names are still written.
- `GetAccOptions` -v/-f/-P/-e — the phases switched off are not called, so their env files from an earlier run stay (stale .eno/.nol/.ano with -f/-P, identify .. schemes with -e) (silent wrong output).
- `CatchSignal` (monitor) — installed by monitor's initialization, after librenv's (which reads mml.ini): a SIGINT/SIGQUIT/SIGTERM while mml.ini is read kills the program (exit 130/131/143); after it RunTimeError(1255): "line col 1255" at CurPos in the .err, "User break", exit 99; with -s "Stopped on first error", an empty .err, exit 1; before InitExitProc FPC's "Runtime error 99 at $..." with a backtrace, exit 99 (tests/harness/acc_sig.sh, work/acc_sig_pascal.txt).
- `ProcessVocabularies` — CurPos is the vocabulary being read (a signal there reports e.g. 17 37), the other phases start at 1 1, before Accomodate it is the end of the environ.
- `MFileExists`/`GetFileTime` (FPC FileExists/FileAge) — anything but a directory exists: a FIFO named prel/x.dno is opened (and blocks) rather than skipped.
- `ReportTime` (mtime) — the seconds are rounded from hundredths without a carry into the minutes: 59.5 s prints " 0:60".

Not reproduced (port differs, unreachable on MML):
- Private dict/<name>.voc — Pascal would leave an uninitialized symbol for an empty or invalid line (silent wrong output); port skips it (`IsValidSymbol` accepts every mml.vct line).
- `Val` — port reads decimal only (Pascal also takes $hex, %bin, &oct).
- `ProcessIdentify`/`ProcessReductions`/`ProcessProperties` — a RunTimeError leaves the env file opened by OpenFileWithXSL (contents depend on buffering at Halt); the port writes no file.
- `ProcessNotation` (IncIndex of gNotat) — the overflow (OverflowError, RunError 97, crash) is a panic in the port; limits (1000/400/200/40) far above MML.
- `ProcessDefinitions`..`ProcessSchemes` — a RunTimeError leaves the env file opened (for .eth/.esh partly written); the port writes no file. MizAssert 2382/2383 (no .dct token for a theorems/schemes name, unreachable) is RunError 98 in Pascal, exit 99 in the port.

## Transfer

Golden: tests/harness/transfer_golden.sh (tests/transfer/), cases in work/transfer_golden/edge. Found with the Pascal build (step 0c of docs/PORTING_HISTORY.md); to reproduce in the Rust transfer unless decided otherwise.

- `GetTransfOptions` — the option is read only from ParamStr(2) and must be exactly 2 chars `-p`/`/p` (any case): `transfer -p art` writes flat prel/ (the article name is ParamStr(2)); `-px`, `-z`, a third parameter are ignored silently.
- `GetMizFileName` — any extension of the name is dropped (`art.xyz` = `art`); the first letter of prel/<x>/ keeps the case of the name given (`COUNTERS -p` -> prel/C/).
- `GetMizFileName` — an empty argument (`transfer ""`) reads ParamStr(i)[1] of an empty string: access violation, RC 217 (crash).
- `transfer -p` alone: the name is empty, transfer looks for '.aco' (File not found, RC 1).
- `Transfer` — needs MIZFILES/mml.ini (librenv) though it never reads the library; without MIZFILES it looks for <program dir>/mml.ini (RC 1).
- `CreatePREL` — mkdir errors are ignored; a read-only target, `prel` being a file, or a read-only existing prel file end in EInOutError "File not open" printed as "Segmentation fault" plus the FPC exception dump, RC 217, with the files written before left in place (crash).
- `PRELTransfer` — .dfr is transferred before GetACO, so a missing/empty .aco still leaves prel/<x>/art.dfr; missing .aco: RC 1, empty or truncated .aco/.dco/.dfr: InternalError RC 98.
- XML readers — a .dfr or .dno cut in half is read without any error: RC 0 and a shorter prel file (silent wrong output).
- `ProcessTYP` — without .dco the later files are still written, renumbered against the .aco constructors only (silent wrong output).
- `Theorems` (ImpTheoremsObj.Mark) — the constructor of a definitional theorem is marked as an attribute whatever its kind (a `K` definiens marks attribute nr); lConstr.Nr is kept from the previous theorem when a `D` theorem has no constrkind (not written).
- hidden.miz cannot be exported (exporter errors 253/73), so prel/h/hidden.dco/.dno are not made by the chain; they and the .dre/.axm files are shipped as they are.
- Rebuilt prel vs the distributed work/mizfiles/prel (8.1.15 files): 8591 of 8593 files identical; e/eulrpart.the and f/flexary1.the differ only in some `<Var nr>` numbers. The exporter makes them (same with the pure Pascal work/newbuild and against the distributed prel), not transfer; the transfer golden is the chain output (work/transfer_golden/chain_prel.sums), not the distributed files.

## Drivers: verifier and exporter start-up (step 0 golden, work/vrf_golden_opts, work/exp_golden_opts)

Observed on the main build (work/newbuild16) by tests/verifier/run_opts.sh; to reproduce in the Rust drivers.
- `GetMizFileName`/`GetEnvironName` — an empty argument ("") reads ParamStr(i)[1] of an empty string: Access violation, exit 217 (crash).
- `GetOptions` — an unknown option letter ends the parsing of that argument (`else break`): `-zq` is not quiet, `-q -z` is.
- `GetOptions` — option letters only, no argument check: `-ac` runs no pass at all (CheckerOnly skips parsing/analysis, AnalyzerOnly the checker), exit 0.
- `-c` after `-a` — the checker reopens the .err, so the analyzer's errors are lost and the exit code reflects only the checker's errors (8 of 116 sample articles exit 1 instead of 1/98; mut_032_robbins5 ends 216).
- Options-only command line (`-q`, `-`): no "Empty Parameter List", FileExam('') prints "Can't open ' .miz '", exit 1; the exporter has no EmptyParameterList at all (no argument -> the same message, exit 1, no "Processing:" line since it calls FileExam before DrawArticleName).
- A second (environ) name: unusable. Main build: the parser writes <env>.frx/.idx, then opens <article>.dct and dies with I/O error 2 reported as 101 "Disk write error" (exit 101). Pure Pascal (work/newbuild): EInOutError "File not found", exit 217. Golden = main build.
- `DrawIOResult`/`_Halt_` — exit code 2 (file not found when the parser opens a missing .prf/.xml) is printed as "I/O error / File not found" with exit 2, other missing env files exit 1.
- MIZFILES unset or empty — the library is the program's directory, the message box pads "File not found" to the length of the path.
- .axm articles (AxiomsAllowed) and `-x`: tarski_0 gets the same .err (*4 on each of the 6 axioms) as without them; only the .wsx/.msx differ (an axiom is not exempt from checking).
- SIGINT/SIGTERM/SIGQUIT — "User break", 1255 in the .err, exit 99 (verifier and exporter).
- Exporter: e_prep's FinishTheoremBody is called by prephan's Parse_Theorem/Parse_DefinitionalTheorem (no-op elsewhere); a canceled theorem gets nDefConstr.Kind := ikError with Nr left from the last definitional theorem; FixedVar idents of .the/.sch are the Pascal side's (never set: the analyzer runs in Rust).
- FPC `Output` buffering — with stdout not a terminal, the console text goes out in 256-byte blocks (TextRecBufSize) and the rest at exit, so a message written straight to stderr (e.g. a Rust panic from the bridged stages) lands at the last 256-byte boundary of stdout in a merged 2>&1 log (seen in mut_032_robbins5 under -a -c). The Rust verifier reproduces it (console::set_fpc_buffering, opt-in, only when !isatty(1)).

## Addtools: errflag, addfmsg, remflags, chkerr, edtfile (edt_han), prune

Details: rust/mizar-tools/PORTING_NOTES.md; interface and golden: tests/addtools/INTERFACE.md, work/addtools_golden (step R2 of docs/PORTING_HISTORY.md). All reproduced by the Rust tools (rust/mizar-tools).

Reproduced:
- `GetMizFileName` — an empty argument reads ParamStr(i)[1] of an empty string: access violation, RC 217 (crash); `prune a ''` crashes the same way on Options[1].
- `prune` — a line of spaces only, or (with `-c`) a comment-only line, makes `while Line[length(Line)] = ' '` read Line[0]: access violation, RC 217, empty `.$-$` (5 MML articles) (crash). Only spaces are trimmed, not tabs; trailing empty lines are dropped even without `-l`.
- `errflag` — line numbers count the existing `::>` lines, which are dropped on output, so running it twice on one `.err` shifts the flags (silent wrong output).
- `errflag` — `readln` of three integers reads across line ends: an `.err` line `1 2` takes the next line's first number as its code (silent wrong output); a non-numeric field is EInOutError "Invalid input", RC 217 (crash).
- `errflag` — a number is read as Int64 and truncated to 32 bits (`99999999999` becomes line 1215752191, no error) (silent wrong output); a negative column distance writes one blank (`write(' ':w)` writes max(w,1)).
- `errflag` — more than 5000 errors: Error[5000].Code := 499 is set after the sort.
- `errflag`/`remflags`/`prune` — the target (`.$$$`, `.$-$`) is always rewritten, so a read-only directory gives EInOutError "Access denied", RC 217, even with nothing to do (crash).
- `addfmsg` — a code absent from the .msg file gives `::> N:   ???`, an empty message `::> N:   ?`; up to 3000 errors are read, codes outside 1..9999 are ignored.
- `edt_han` — `L n` writes n-1 empty lines to stdout, not to the target (silent wrong output).
- `edt_han` — any bad instruction halts at once with `Bug Instruction: N`, RC 1; the first source line is read before the target is rewritten, so an empty source leaves no `.$-$`, a later stop leaves only whole 0x3001-byte buffers.
- `edt_han` — a buffer name defined twice keeps the first definition; `d` strips leading spaces of the name, `b` does not.
- `edtfile` — needs MIZFILES/mml.ini (librenv) though it reads no library file; a read-only directory gives `**** Segmentation fault ****` (InitExitProc) plus the EInOutError dump, RC 217 (crash).
- Unflushed output — FPC writes text files only in whole buffers before close, so a halt or crash leaves the target truncated to a multiple of the buffer size (errflag/remflags 0x6001, prune 0x6000, addfmsg 0x4001, edt_han 0x3001).
- Line ends and ^Z (analysed on the golden ctrlz/cr/crlf cases): `readln` and reading a string end a line at LF, CR or CRLF (one line end); output is always LF and a missing final newline is added. ^Z (#26) is ordinary data (CtrlZMarksEOF is false on Linux) for `eof`, `eoln` and reads, so it stays in the text, but `SeekEof` skips it like a blank (its `#26` case arm is empty when CtrlZMarksEOF is false): an .err of `^Z` alone is empty for chkerr (RC 0), and `^Z` lines are skipped by the error loops; reading an integer skips every char <= ' ' (^Z, NUL, line ends).

## Review tools: relprem, chkrprem (relpprep), relinfer (inf_prep), reliters (itr_prep), trivdemo (td_prep)

Details: rust/mizar-kernel/PORTING_NOTES.md ("relprem and chkrprem", "relinfer and reliters", "trivdemo"); interface and golden: tests/review/INTERFACE.md, work/rev_golden_opts (steps R1.2, R1.3, R1.4 of docs/PORTING_HISTORY.md). All reproduced by the Rust tools (rust/mizar-kernel/src/bin/relprem.rs, chkrprem.rs, relinfer.rs, reliters.rs, trivdemo.rs).

Reproduced:
- `chkrprem` — FindRelPrem never checks the full inference, so an unjustified `by` gets no error 4 (relprem reports it): e.g. golden `edge.no_dfx` (relprem: three `4`, chkrprem: none), `mut_070_real_1` (silent wrong output).
- `relprem`/`chkrprem` — RelPremPItemObj.Justify checks only `by`: scheme (`from`) inferences are not checked at all and show no progress line, so a wrong scheme justification gives no error.
- `relinfer` — SimpleJustInferObj.Justify replaces ChInferObj.Justify: no inference is checked itself (ChkInference is nil), so a wrong `by`/`from` gives no error 4 etc. (golden `edge.no_dfx`: relprem three `4`, relinfer none); pragmas ($V-) are ignored (silent wrong output).
- `relinfer` — library references are collected again for every expansion, so error 190/192 appears only at inferences that get expanded, once per expansion: golden `edge.no_eth` has `303 29 190` and `348 32 190` twice and lacks most of relprem's 190 lines.
- `relinfer` — DisplayLine is called without setting CurPos, so the progress counter shows the line of the previous position, not of the inference.
- `relinfer` — the link is expanded also for `then ... from` (only the non-linked loop skips schemes); GetLabeled is evaluated before the scheme test.
- `reliters` — FinishSimpleJustification is empty: simple justifications are never checked (so no 190 with a missing .eth, no error 4 anywhere); in an iterative equality only pairs of subsequent steps are checked, the last step never alone; the checker's errors are not reported (silent wrong output).
- `reliters` — a `from` step of an iterative equality becomes `by` (nInferSort := ikInfBy) and is checked with the scheme premises as references; the step's references keep the copies of the next step's ones.
- `reliters` — gIrrStepFound has no effect: reliters.dpr sets gFullChecking, so Justify always calls the inherited one.
- `trivdemo` — no inference is checked (TDemoPItemObj.Justify never calls ChInferObj.Justify): an unjustified `by` gives no error 4; only error 607 (trivial proof) and CollectRef1's 190/192 are reported (silent wrong output).
- `trivdemo` — a proof's thesis is checked with only its negation when the block collected MaxPremNbr or more external references (the references are dropped, not the check), so such a proof is reported only if its thesis is obvious alone; the references of nested blocks are not passed to the enclosing block, and the enclosing block's nVarNbr is used.
- `trivdemo` — trivdemo.dpr uses the in-memory Pascal front end instead of ReviewArticle: progress lines of the parser (three per item, one per block end), MSM (at each item start) and analyzer, and missing files are unhandled EInOutError "File not found" (exception dump, "Segmentation fault", rc 217, `1217` in the .err): no .prf at `1 0` (golden `edge.no_prf`), and with an environment name other than the article's, Write_WSMizArticle reads `<article>.dct` and crashes at the end of the parse (golden `edge.env_other`).
- `trivdemo` — the in-memory passes share the global CurPos: the analyzer starts at the transfer's last position, so a canceled theorem (`::$CT`) before any other item gets the position of the article's last item end in the .xml (golden `borsuk_5.q`, `xprimes2.q`); with -s the MSM pass stops at its first error and writes no .msx (`ae_xboole_1.s`).

## Parser-based tools: absedt, chklab, inacc, refrem, renthlab, dellink, unhereby

Interface and golden: tests/parsertools/INTERFACE.md, work/pt_golden (step R3.0 of docs/PORTING_HISTORY.md). Recorded, not fixed:
- `renthlab` — uses labelact, but InitAuxiliaryLabels/SaveAuxiliaryLabels/GenAuxiliaryLabel are never called: `auxlabs.doc` is ignored (output identical with, without, with garbage in, or a directory named `auxlabs.doc`).
- `refrem` — an empty or missing `<art>.$er` halts silently with RC 0 after OpenErrors (only an empty `.err`); a non-numeric `.$er` crashes (Segmentation fault, RC 217); an error positioned after the last justification is ignored, RC 0, with no `unused errors` message; the message for a 603 without link is spelled `Wrong error numer`.
- `chklab`, `inacc`, `renthlab`, `dellink`, `unhereby`, `refrem` — `.prf` is not checked by FileExam: a missing `.prf` is an unhandled I/O error, RC 217, `1217` in the `.err` (absedt checks it: `Can't open`, RC 1).
- `dellink` — the only one with RC 2 and `Empty Parameter List` for no arguments; the others give `Can't open ' .miz '`, RC 1.

- `dellink` — `arrLab: array[1..10000]` has no range check: the 10001st statement/label overwrites the memory after the array and the AnsiString assignment crashes (Access violation, RC 217, `1217` at the label's position in the `.err`); the `.edt` keeps only its full 256-byte buffers (golden `xprimes2.none`, crash at line 7083). Rust: an access violation at label index 10001 (rust/mizar-tools/src/bin/dellink.rs, `check_lab`).
- `absedt` — the `.edt` is a Text with a 32768-byte buffer: a halt (stop on error) or crash leaves it truncated to whole buffers.
- `chklab`, `inacc` — the reported irrelevant labels / inaccessible items are subtracted from ErrorNbr at the end (chklab: 1 per label; inacc: 2 per item + 1 per linkage), so the final `**** N errors ****` line counts only the other errors, while the `.err` keeps all of them.
- `chklab` — RefNbr is a Word: 65536 references to one label wrap to 0 and the label is reported as irrelevant; MaxLabNbr 3000 labels in scope is `OverflowError 913`.
- `inacc` — SaveEdtFile's lPos is uninitialised: an end entry (code 1) before any start writes a deletion from position 0 0.
- `refrem` — the same check has two message spellings: `Wrong error number,` (with a comma, at a reference of a `by`) and `Wrong error number` (private reference); `FinishDrawing` is called twice at the end (around the errors message).
- `unhereby` — scanner only: the `.edt` deletion starts at `CurPos.Col-5` (the column of `hereby`'s first letter for the usual spelling); no Mizar screen banner, `Parsing` without progress counter.

## XML processors: wsmparser, msmprocessor, esmprocessor

Interface and golden: tests/wsm/INTERFACE.md, work/wsm_golden (step R5.0 of docs/PORTING_HISTORY.md); details in rust/mizar-kernel/PORTING_NOTES.md, "The XML processors (R5)". Reproduced:
- `esmprocessor` — InitProcessing examines `<art>.msm` (missing: `Can't open`, RC 1) but never reads it; the program then needs `.wsx` without FileExam: a missing `.wsx` is an unhandled `File not open`, RC 217, `1217` in the `.err`.
- `wsmparser` — ParseArticle('', ...) writes no `.frx`; it reports the parser's errors only after the whole parse, all with CurPos line 1; the `.wsm` is printed after syntax errors too.
- `msmprocessor`/`esmprocessor` — LoadFormats without Done (no effect on the output); a missing `.dct`/`.idx` is noticed only after First Identification, in Write_MSMizArticle's InitScannerNames (unhandled `File not found`, RC 217, at the last item's position).
- Print_WSMizArticle/Print_MSMizArticle — the file is rewritten in {$I-}: an output that cannot be created (a directory, a read-only directory) is an unhandled `File not open`, RC 217, at the CurPos before printing (wsmparser: the `.wsx` reader's last position; msmprocessor: 1 1 of the Printing pass).
- `.msm` — a `thus`/`hence` linkage `then` is dropped; labels are `L<serial>:` whatever their identifier.
- `msmprocessor -s` stops on the first MSM error before the `.msx` is written; the displayed line is CurPos (the item's start), the `.err` has the error's own position.

## Environment/vocabulary tools: envget, irrvoc, irrths, tokenizer (R4)

Interface and golden: work/envtools_golden, tests/envtools; details in rust/mizar-tools/PORTING_NOTES.md, "Environment tools (R4)". Reproduced:
- `envget` — an empty non-option argument crashes: `ParamStr(i)[1]` of an empty AnsiString is an access violation (EAccessViolation, RC 217; 3 backtrace frames in GetMizFileName, 2 in GetEnvironName; no `.err` yet).
- `envget` parses no options at all (`-q` has no effect); InsertHiddenFiles stays false, so only HIDDEN in vocabularies goes into the `.evl` (unlike makeenv, whose InitAccOptions sets it true).
- `envget` writes the `.evl` even when the environment had errors; the exit code is then 1 (`_Halt_(ExitCode)` at the exit procedure, not 0).
- `envget` on an article that is a directory: FileExam's `reset` succeeds, the scanner's read fails -> RunError(2): `I/O error`/`File not found`, error `1002` at 1 1 in the `.err`, RC 2.
- `envget` opens the `.err` with OpenErrors before anything is read: a missing/unwritable `.err` is `Can't open errors file '<art>.err' for writing`, RC 1 (no `.evl`).
- `irrvoc` calls InitExitProc before GetArticleName (envget after): the access violation of an empty argument is then reported by `_Halt_`, which also prints `Segmentation fault` (RC 217; 3 backtrace frames in GetMizFileName, 2 in GetEnvironName).
- `irrvoc` reports a vocabulary of the `.evl` with no used lexems as error 709 at the item's position and drops the item from the `.$ev` it stores (StoreEvl's Pack removes the nil items and keeps the insertion order; the `.$ev` is written only when there are errors).
- `irrvoc` writes the `.irv` before the halt on errors (RC 1); the `.irv` lines are `<Kind><Nr> <count> ` per lexem, vocabularies with none omitted, each block ending `;`.
- `irrvoc` reads `.dct`/`.prf` from EnvFileName (the second argument), the `.vcl` from MizFileName; a missing `.dct` is RunError(2) at 1 1 (`1002`, RC 2), a missing/garbage `.prf` an unhandled EInOutError (`1217` at 1 0, RC 217).
- `irrvoc` on a garbage or empty `.evl`/`.vcl`: the XML parser's assertion -> `Internal Error`, RC 98 (`7502`/`7506` in the `.err`); a missing `.evl` is FileExam's `Can't open`, RC 1 (after the `.irv` is written).
- `irrths` reads `.prf` too (InitScanning calls LoadPrf even though it never parses): a missing/garbage `.prf` is an unhandled EInOutError (`1217` at 1 0, RC 217, 4 backtrace frames).
- `irrths`' LoadDct reads the `.dct` as FPC's text file (`readln(kind, nr, dummy, string)`): a garbage line is EInOutError Invalid input (RC 217); a theorem/scheme name absent from the `.dct` is `lToken^.fLexem.Nr` with a nil `lToken` (assertions off): EAccessViolation (RC 217, `1217` at the scanner's last CurPos, 2 frames).
- `irrths` writes `EnvFileName.idx` (FinishScanning) and prints its own `**** N irrelevant ... directives detected.` lines instead of DrawErrorsMsg; the exit code is 1 when 706/707 were counted; the `.$ev` is rewritten only when some directive was irrelevant (Pack, order kept).
- `irrths -a` takes the environment from `.$ev` (not `.evl`) when ParamStr(2) or ParamStr(3) is exactly `-a`.
- `tokenizer` draws no Mizar screen and opens no `.err`: the scanner's errors are only counted, and the exit procedure turns them into exit code 1 (`_Halt_(ExitCode)`).
- `tokenizer`'s AddToken stores `gScanner^.fLexem`, the token *after* CurWord: the first token is skipped and EOT is stored last (the `.tok` holds t1..EOT).
- `tokenizer` calls InitExitProc before GetArticleName (empty argument: access violation plus `Segmentation fault`, RC 217) and FileExam of the `.dct` before the scanner (`Can't open`, RC 1, unlike the RunError(2) of the other tools).
- `tokenizer` in a read-only directory: the `.tok` rewrite fails, the writes do nothing, and Done's Close reports EInOutError `File not open` (103), RC 217, 7 backtrace lines.

## clrenv tools: mglue, commextr, createvd, msplit (R6)

Interface and golden: tests/r6tools, work/r6_golden; details in rust/mizar-tools/PORTING_NOTES.md. Reproduced:
- `mglue` reads no options (`-q` has no effect; GetMizFileName('') only skips option arguments). The `^Z` cut of the `.evd` is per BlockRead chunk ($E001 bytes) and checks `Buffer[NumRead]` down to `Buffer[1]`, never `Buffer[0]` (and the byte past the array on a full read): a `^Z` at the first byte of a chunk is kept, and chunks after a truncated one are still glued. The `.tpr` is copied whole.
- `mglue` calls FileExam of the `.evd` and `.tpr` before `Processing`, and InitExitProc before the `.miz` rewrite: a `.miz` that cannot be rewritten (read-only file, directory) is an unhandled EInOutError (`Segmentation fault`, RC 217, one backtrace line); a `.tpr` that is a directory passes FileExam and fails at BlockRead.
- `commextr` reads no options and prints the syntax line without halting when there is no argument; FileExam(MizFileName+ArticleExt) with no argument is FileExam('') (`Can't open ' .miz '`). InitExitProc comes after GetMizFileName (an empty argument is an access violation without the `Segmentation fault` line, 2 frames).
- `commextr` writes every line of the `.evd` from its first `::` to the end into article.cmm (a text file, buffer $1000). A `.evd` that is a directory passes `reset` and fails at the first read (unhandled EInOutError, RC 217, one frame, the empty `.cmm` left behind); a `.cmm` that is a directory fails at rewrite.
- `createvd` keeps the order of the `.evl` when it loads it (no sort of MSortedStrList: the items are inserted in file order), and the `HIDDEN` test of PrintDirectives is on item 0 only. Directives are printed in the source's order (vocabularies, notations, constructors, registrations, requirements, definitions, equalities, expansions, theorems, schemes), wrapped at 79 columns (a continuation line starts with 5 blanks plus the one of WriteString).
- `createvd` rewrites the `.evd` before loading the `.evl`: a missing `.evl` or an XML assertion (empty/garbage `.evl`: `Internal Error`, RC 98) leaves an empty `.evd`. A `.evl` that is a directory passes FileExam and crashes the XML reader (EAccessViolation, RC 217, 3 frames). The mml.ini check is the librenv unit initialization (nothing is drawn before it fails).
- `createvd` copies article.cmm when it exists as a regular file (a directory is not a file for MFileExists/FileExists) and adds a blank line after it; a `.cmm` that is a directory is silently ignored.
- `msplit` calls GetOptions before GetMizFileName, so `ArticleExt` is still empty when GetOptions checks for `.axm`; `-l` is the only option that changes anything here.
- `msplit` creates the `.err` (OpenErrors) but its text is always lost: the Pascal `Halt(1)` after `**** N error(s) detected.` does not flush the text buffer, so the `.err` is empty in every golden case (including scanner errors).
- `msplit` does not call InitExitProc: a source or `.dct` that cannot be read (a directory) is FPC's `Runtime error 2` on stderr with 4 backtrace lines, RC 2 (not `_Halt_`). It uses InitSourceFile, not InitScanning: no `.prf` is read.
- `msplit` splits at `CurPos` of `begin` minus 4 columns: the `.evd` is everything before it (the rest of that line kept only when not blank) and the `.tpr` from it on; the source text is always MizFileName+'.miz' (not ArticleExt).
## Vocabulary tools (findvoc, listvoc, checkvoc)

Details: rust/mizar-tools/PORTING_NOTES.md, section "Vocabulary tools (step R4 of docs/PORTING_HISTORY.md)".

Reproduced:
- `Pos(sub, s)` with an empty `sub` is 0 (not the first position): an empty search pattern matches nothing (`findvoc ''` after options, `findvoc -`).
- `lPattern[1]` of an empty first argument (`findvoc ''`) and `ParamStr(i)[1]` of an empty parameter (`listvoc ''` and the other tools' GetMizFileName) dereference an empty AnsiString: EAccessViolation (crash).
- `NewStr('')` is nil: inserting an empty vocabulary or name into a sorted list crashes on the next comparison or on `P^` when printed (crash); a list of names that already has entries crashes when the empty one is inserted.
- A vocabulary name in mml.vct with no PString (a blank line) is not looked up safely: `ObjectOf` crashes in its binary search (crash).
- A count that is not a number in a mml.vct counts line leaves FPC with an undefined count and crashes inside the loader (crash).
- A duplicate vocabulary name in mml.vct is `StringListError(dupError)` -> RunError(217): "Segmentation fault" and exit 217 (no stderr).
- A vocabulary file that is a directory (or cannot be read) is an unhandled EInOutError after the first read (crash).
- `DrawMessage('Can''t open '' '+name,'')` of checkvoc has no closing quote after the name.
Not reproduced: none (all are ported).

## R6 tools: replthls (and lisppars, msplit, commextr, createvd, mglue below)

Golden master: tests/r6tools (tests/r6tools/GOLDEN-REPORT.md); self-check with
`tests/r6tools/check.sh golden`.
Reproduced, not fixed:
- `replthls` — `UpperCase(fIdent)` is called as a statement, its result is discarded: an article name in `replthls.doc` matches only in upper case.
- `replthls` — an empty `replthls.doc` (or a block without its final `;`): `ReadLn` at EOF returns an empty line without an error, and the inner `repeat ... until l = ';'` loops forever (the run hangs).
- `replthls` — a `.evl` that cannot be rewritten (read-only file, a directory): the XML stream's text file is not open, the first write raises EInOutError, the exit chain reports 217 at CurPos ("Segmentation fault", `1217` in the `.err`), then FPC's unhandled-exception report on stderr, exit 217.
- `replthls` — `IntArray = array[0..ArraySize]` with `ArraySize = 100`: a `replthls.doc` with more than 101 substituted references writes out of bounds (not reproduced; the extra entries are ignored).
- `replthls` — a missing `replthls.doc`: message `!!!  File replthls.doc does not exist  !!!` and `Halt(20)` (the `.err` gets `1 1 20`, "Internal Error"), the empty `.edt` already created.
- `lisppars` — an `.lsp` that cannot be created (a directory): `OutFile.OpenFile` does not check the rewrite, the exit chain reports 217 at the scanner's initial CurPos (`1 0 1217` in the `.err`, "Segmentation fault"), then FPC's unhandled EInOutError ("File not open") on stderr, exit 217.
- `lisppars`, `replthls` (and the other parser tools) — an empty command-line parameter: `GetMizFileName` reads `ParamStr(i)[1]` of an empty AnsiString, an EAccessViolation (3 backtrace lines on stderr, "Segmentation fault" on stdout, exit 217).
- `lisppars`, `replthls` (and the other parser tools) — `LoadPrf` reads the `.prf` with FPC's text `Read(integer)`: a read at EOF gives 0, a number FPC's `Val` rejects raises EInOutError "Invalid input" (exit 217). An empty `.prf` therefore parses with all-zero max-args arrays.
- `lisppars` — a `.idx` that cannot be written (a directory): `SaveXDct`'s rewrite fails, the writes are no-ops and `Close` of the unopened file raises EInOutError "File not open" (217 at the scanner's CurPos, `305 6 1217` in the `.err`); the buffered `.lsp` is never flushed and stays empty.

Not reproduced:
- `lisppars` with an empty `.prf` (`edge.empty_prf`) reads `IntSequence.fList^[i]` beyond the values in the file (parser.pas indexes the array directly, no bounds check): the values are uninitialized memory whose contents depend on the process environment (the same Pascal binary gives 91 errors with a plain shell environment and 54 under the harness's). The port reads 0 there and drops the writes.
  Details, the evidence and how the tests treat this case: `VERIFICATION.md`.

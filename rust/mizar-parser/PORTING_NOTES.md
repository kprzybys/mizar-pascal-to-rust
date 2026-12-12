# Parser-stage port: notes

Build and checks: `make` (or `cargo build --release` in `rust/`) needs only
cargo and make, no fpc. The Pascal oracle is built with `make pascal-ref`
(tag `pascal-last`, needs fpc). `./test.sh` runs the unit and
characterization tests; the golden masters are `tests/envtools/check.sh`,
`tests/r6tools/check.sh` and `tests/mml/` (`run_verifier.sh`,
`run_chktest.sh`). Recorded Pascal quirks and exemptions: `PASCAL_QUIRKS.md`.

## Status (step 2c): done

Ported, behaviour reproduced (acceptance: `tests/parser/run_mml.sh parse`
over `work/parse_inputs`, 1522 MML + 300 mutated articles: 0 differences
to `work/parse_golden`, counts.tsv included):

| Pascal | Rust |
|---|---|
| base/mscanner.pas (TokenKind, ReadToken, StartScaner, InitScanning, FinishScanning/SaveXDct, LoadPrf) | src/mscanner.rs (`MScanner`, token kind constants) |
| base/errhan.pas (Error/WriteError, ErrorNbr; ErrImm) | src/errhan.rs (`Errors`), `Parser::err_imm` |
| base/pragmas.pas (SetParserPragma, CanceledPragma) | src/pragmas.rs |
| base/syntax.pas (KillBlock/KillItem/KillExpression/KillSubexpression) | src/syntax.rs |
| base/parser.pas | src/parser.rs (`Parser`) |
| base/parseraddition.pas (ext objects, InitWsMizarArticle) | src/parseraddition.rs |
| tests/parser/parsdrv.dpr | src/bin/parsdrv.rs |
| (virtuals of tool descendants) | src/hooks.rs (`Hooks`, `VerifierHooks`) |
| tests/parser/hooktrace.dpr | src/bin/hooktrace.rs |

Design: only the verifier's descendants (extBlockObj, extItemObj,
extExpressionObj, extSubexpObj) exist, so their virtual methods are plain
methods of `Parser` (`blk_*`, `itm_*`, `sub_*`); the object stacks
(gBlockPtr, gItemPtr, gSubexpPtr) are vectors in `Addition`. Empty base
methods that the ext objects do not override are not called. Methods with
identical bodies are merged (named in the doc comment), e.g.
`itm_process_synonym` = ProcessModeSynonym/ProcessAttrSynonym/.../
ProcessFuncIdentify.

Tool descendants (step R3.1): `Parser<H: Hooks = VerifierHooks>`. A tool
built on plain BlockObj/ItemObj sets `H::ADDITION = false`; every
parseraddition method then returns at once (after calling the matching hook,
e.g. `itm_process_label` -> `H::process_label`), and KillBlock/KillItem call
`H::block_pop`/`H::item_pop` instead of the ext stacks. Merged Rust methods
dispatch by argument (`itm_process_means`: ProcessMeans or ProcessEquals);
`itm_start_library_references` also serves StartSchemeLibraryReference, which
no tool overrides, so that call site is guarded by `H::ADDITION`. Virtuals no
ext object overrides (StartTheoremBody, FinishSchemeDeclaration,
StartEquals, StartReferences, FinishTheLibraryReferences, FinishReferences)
are hook-only calls in parser.rs. Checked: hook traces of
tests/parser/hooktrace.dpr and src/bin/hooktrace.rs identical on all 1823
inputs of work/parse_inputs (work/r3/htr.cmp empty); VerifierHooks is
monomorphised, cost +0.4..0.5% instructions (cachegrind).

Pascal pointers kept in globals and stored in the tree (gLastFormula,
gLastTerm, gLastType, the Term stack, lists) are cloned when stored; no
object is changed after being shared, so this gives the Pascal output.

## Not ported

- TokenName, DirectiveName (unused by the parser).
- pragmas InsertPragma/CompletePragmas and their NatSet/NatFunc (verifier only).
- DisplayLine (screen output), StopOnError, GetOptions other than -l/-x.
- Run-time errors (RunTimeError, Mizassert, nil dereferences, .prf index
  out of range) are panics (process abort) instead of Pascal's RunError
  exit codes or reads of garbage. None occurs in the test set.

## Quirks preserved (do not "fix")

- extItemObj.Pop sets nItemEndPos := PrevPos of the *global* gLastWSItem;
  for let/reserve/set/take items (which do not create their item in Init)
  this overwrites the end position of the previous item.
- wsTextProper.NewItem/NewBlock ignore aPos (CurPos is used), see wsm.rs.
- CreateArgs(aBase) with aBase > TermNbr+1 raises TermNbr: stale Term slots
  can be read again (Term stack is clone-on-read to keep this).
- FinishBracketedTerm does nothing when not StillCorrect (gLastTerm keeps the
  previous term).
- ProcessAttribute: if no 'V' format matches, the adjective gets symbol 0, a
  preceding `non` is dropped, error 175 at CurPos.
- Multi-predicative `does not P`: ProcessNegative wraps gLastFormula after
  the right side was put into the scraps list, so the list keeps the
  unnegated scrap.
- FinishQualifyingFormula clusters with nAttrCollection without emptying it
  (but CompleteType has already emptied it).
- `equals` definiens: StartEquals is not overridden, so it_Allowed is not set
  for the definiens expression (only for `means`).
- GetStructPatterns compares StructModeMaxArgs with gVisibleNbr even when
  there is no `over` (stale count of an earlier pattern).
- FinishSchemeSegment adds no segment when the qualification is neither `(`
  nor `[` (after error 364).
- ProcessSchemeNumber takes PrevPos; FinishType's error 185 is SemErr at
  CurPos; FinishSimpleJustification turns the justification into infError
  when not StillCorrect or not followed by `;`/`.=`.
- extBlockObj.Init(blProof) leaves nInDiffuse false; blCase/blSuppose copy
  it from the enclosing block.
- A functorial cluster's term is gLastTerm, i.e. the last term *built*, not
  the top of the term stack (with `qua` the qualification is not in it) -
  read from the code, not exercised by a test.
- Without the proof pragma a scheme gets a synthetic `thus thesis` item with
  a skipped proof (StartSchemeDemonstration).

# The .wsx reader: notes

Ported: InWSMizFileObj, Read_WSMizArticle, InitWSLookupTables /
DisposeWSLookupTables and the Str2... look-ups of base/wsmarticle.pas
(src/wsx_reader.rs); XMLScannObj and XMLParserObj of base/xml_parser.pas
and XMLInStreamObj, XMLToStr of base/xml_inout.pas (src/xml_parser.rs).
src/bin/msmdrv.rs started as tests/msm/msmdrv.dpr up to the .rwx file
(the .wsx read back and written again); the MSM stage is described below.

Acceptance: `OUTEXTS=rwx tests/parser/run_mml.sh parse` over
`work/parse_inputs` (1822 articles) with msmdrv and the Pascal
`harness/msmdrv_pascal`: no differences.

Design: the reader keeps the scanner's global CurPos as `cur_pos`
(`read_wsx` returns its last value). Items and blocks go into the arenas of
WsTextProper in Pascal allocation order. Where Pascal leaves a function
result undefined (Read_VariableSegment, Read_FunctorPattern,
Read_RegularStatement, Read_Justification at an end tag, Str2PropertyKind,
Str2CorrectnessKind for unknown names) or stores a nil pattern that is
dereferenced later, the Rust reader panics. Bad XML and a missing required
attribute (run-time errors in Pascal) are panics as well. Not ported: the
display on screen (nDisplayInformationOnScreen), NextTag, AcceptStartState,
AcceptEndState, and FPC Val's hexadecimal/octal/binary prefixes.

## Quirks preserved (do not "fix")

- The XML scanner works on lines: tokens and attribute values end at the
  line end. GetToken skips blanks after the opening `"` of a value, so
  leading spaces and tabs of attribute values are lost. Entities are not
  decoded (only XMLToStr does it, for the pragma spelling).
- A repeated attribute name is not inserted again (sorted list without
  duplicates), and SetAttributeValue sets the value of the attribute
  inserted *last*: the repeated attribute's value overwrites the previous
  attribute's.
- End tags change neither nElName nor nAttrVals: after an end tag both are
  those of the last start tag. Read_StraightforwardJustification tests for
  Link by nElName alone, itChoice tests for Proposition by nElName alone
  (also at the end of Conditions), and itCorrectness reads the condition of
  an empty element after its end.
- GetAttrPos gives 1,1 unless both line and col are present; values that
  Val rejects give 0.
- Read_Proposition never assigns lPos: nSntPos is an uninitialized local
  in Pascal, 0,0 here (the writer does not write it).
- Read_Justification takes any other element (a Block) as a proof at the
  global CurPos, without consuming it.
- itReduction: the first term read becomes nNewTerm and the second
  nOriginTerm (Init(lPos,Read_Term,lTrm)), so the .rwx file has the two
  terms of every reduction swapped against the .wsx file.
- itPragma: the spelling goes through XMLToStr, which decodes `&#xHH;`
  and trims characters <= ' ' at both ends (SysUtils.Trim).
- itChoice: without a Proposition the conditions list is nil in Pascal
  (the Pascal writer would dereference it); here it is empty.
- itCorrCond and itCorrectness get their content in Read_ItemContentsAttr
  at CurPos with a nil justification, which Read_ItemContents fills in; if
  the item element is empty it stays nil in Pascal. Rust has no nil
  justification: an infError justification at CurPos stands for it.
  For itCorrectness Pascal stores the justification through a cast to
  CorrectnessConditionPtr; the field is in the common ancestor
  CorrectnessObj, so the cast is harmless.
- Predicate, functor, mode and attribute definitions, notations,
  property, reduction, identify and the existential assumption are created
  at CurPos (the item position); IdentifyRegistrationObj is created before
  the loci equalities, whose loop then reuses lPos.
- Read_ItemContents leaves nContent nil when no branch matches (itDefMode
  without Expandable-/Standard-Mode, itCluster and the assumptions with an
  unknown element, itPropertyRegistration other than sethood); Read_Item
  then skips the item's elements up to a Block or the item end.
- Read_References never consumes an element of another name (endless
  loop on such input).
- Read_Pattern gives nil for Structure-Pattern and unknown names.
- In a conditional definiens the shape attribute decides term or formula
  for all partial definientia and the otherwise part.
- Read_Term reads the position of the right circumflex symbol and drops it.
- DisposeWSLookupTables does not dispose PatternKindLookupTable (a leak,
  without effect here).

# The MSM stage (first identification): notes

Ported, behaviour reproduced (acceptance: `OUTEXTS="msx err ufr rwx"
tests/parser/run_mml.sh parse` over `work/parse_inputs`, 1822 articles,
with msmdrv: 0 differences to `work/msm_golden`, counts.tsv included):

| Pascal | Rust |
|---|---|
| base/block_and_item.pas (ProcessingArticleObj) | src/block_and_item.rs (trait `ProcessingArticle`) |
| base/abstract_syntax.pas (WithinExprObj) | src/within_expr.rs (trait `WithinExpr`) |
| base/first_identification.pas (MS objects) | `ms` fields of the tree types (abstract_syntax.rs, wsm.rs), `ReservedDscrType` |
| base/first_identification.pas (FirstIdentArticleObj, FreeVarsInExprObj, ..., MSOutMizFileObj, Write_MSMizArticle, MSMAnalyzer) | src/first_identification.rs |
| base/mobjects.pas (NatSet, IntSet, NatSeq, Int2PairOfIntFunc as used here) | src/mobjects.rs |
| tests/msm/msmdrv.dpr | src/bin/msmdrv.rs |

Design: virtual methods are trait methods whose default bodies are free
functions of the same name (called for `inherited`). An MS object that
replaces a parser object (`aVar:=new(MSVariablePtr,...)`) is the same
node with its `ms` field set; a cast to an MS type of an object that is
not one panics (Pascal reads past the object). The unit globals
(gVariable, gLabIdents, ...) are `FirstIdGlobals`; their dynamic arrays are
`DynArray`s, zero-filled when grown and never shrunk, so stale entries are
read as in Pascal. The walker's stack objects (FirstIdBlockObj,
FirstIdItemObj, FirstIdSubexprObj) are one record, `FirstIdStacked`. The
global CurPos lives in `ProcessingArticleObj`. While an item is walked
its content is taken out of the tree and put back afterwards.
SetBoundVarStackedObj (the levels of AddFreeVarInScopeObj and
SetVarInExpressionObj) is a stack of saved (gVarNbr, gBoundVarNbr).

## Not ported

- MSMizarPrinterObj/Print_MSMizArticle, ProcessingArticleObj.CreateExpression,
  the display on screen. (MSInMizFileObj/Read_MSMizArticle and
  BlockAndItemObj: see the transfer stage below.)
- Run-time errors (nil block or definiens label dereferenced,
  Int2PairOfIntFunc.Assign of a duplicate with other values) are panics.
  The WithinExprObj stack overflow at nesting depth 50 is not reproduced.

## Quirks preserved (do not "fix")

- MSSchemeJustificationObj.Init sets nSchemeInfPos to nInfPos: the scheme
  name position read from the .wsx file is lost in the .msx file.
- Out_Link reads nLabelNr of an MSStraightforwardJustificationObj, which
  is never created (past the object in Pascal): the .msx has labelnr="0".
- Out_Locus writes VariableKindName[nOrigin] as the kind.
- AppVar sets no nSerialNr for the origin ReservedVar: the gVariable entry
  keeps the serial number of its previous occupant.
- Complete_FreeVars and the EnlargeBy loop of Process_FinishReservedVariables
  delete the last element after inserting, which is not the element
  processed if a larger one was inserted.
- Process_Label of a nil label makes an MSLabelObj with id 0 at CurPos.
- A local scheme that is not found gets the number gCanceledSch; error 191
  only when that is 0. Error 146 and 191 are at CurPos (ErrImm).
- gBoundVarNbr is reset to 0 by AddFreeVarInScopeObj.Init and
  SetVarInExpressionObj.Init; the quantifier and Fraenkel levels of
  FirstIdentArticleObj restore gVarNbr only.
- Process_ConstantDefinition, Process_RedefinedVariable and
  Process_ExemplifyingVariable append the (pending) constant before the
  term is processed (a reference to it gives error 160); without a term
  the exemplification analyses the variable as a term first.
- AdjustFreeVarScopeObj and AddFreeVarInScopeObj stop in
  Process_SimpleFraenkelTerm when the postqualification binds the free
  variable, but the Fraenkel term's formula is still walked.
- Error 374 compares the locus' variable number with gVarNbr.
- Process_TermWithFVScope reports unscoped free variables (143) also
  inside a reservation; Process_TypeWithFVScope does not.
- Process_FormulaWithFVScope leaves nLastFreeVars unchanged when no free
  variable remains (it is not emptied).
- Process_FinishReservedVariables reports error 163 at the position of the
  free argument's reserved variable (inner `with`); a free argument not in
  gVariable reads gVariable[0] (as do SetVarInExpressionObj and
  Process_Locus for an unknown variable).
- A proof block after a statement with free reserved variables gets
  itGeneralization items at the block position (wsItemObj.Init, so the end
  position is the same), before the block's own items.

# The transfer stage (trans2analyzer): notes

## The .msx reader and BlockAndItemObj

| Pascal | Rust |
|---|---|
| base/first_identification.pas (MSInMizFileObj, Read_MSMizArticle) | src/first_identification.rs (`InWsMizFile::ms_read_...`, `read_ms_miz_article`) |
| base/block_and_item.pas (BlockAndItemObj) | src/block_and_item.rs (trait `BlockAndItem`, `bi_...` functions) |

Design: MSInMizFileObj is the .wsx reader with `ms` set; the overridden
Read_ methods dispatch to `ms_read_...` (as the .msx writer does with
`ms_out_...`). An MSReservedDscrTypeObj is not a `Type` in the Rust tree:
the ReservedDscr-Type elements of a reservation's type list are read into
`MsReservation::free_vars`, and one in any other type position (never
written) panics. The nLabelNr of MSStraightforwardJustificationObj (the
labelnr of a Link) is read but not kept (nothing reads it).
BlockAndItemObj.CreateItem is never called and is not ported.

Checked: reading the .msx files of a sample of articles and writing them
again gives the same files, except for the reductions (the term swap of
Read_ItemContents, see the .wsx reader).

Quirks preserved:

- MSInMizFileObj.Read_SimpleTerm reads the origin, kind, serialnr and
  varnr attributes after NextElementState, i.e. at the end tag of the
  empty element, which keeps the attributes of the start tag.
- Read_Locus gives nVarKind from the kind attribute, which the writer
  fills with nOrigin.
- Str2VariableKind gives Constant for an unknown name.
- BlockAndItemObj.Process_Block does nothing for a nil block (unlike
  ProcessingArticleObj); Process_Justification does nothing for
  infSkippedProof; Process_Item does not set CurPos to the block end
  before Process_FinishBlock and stacks nothing for items.

## The stage

Ported, behaviour reproduced (acceptance: `OUTEXTS="par ref err prg ufr"
tests/parser/run_mml.sh parse` over `work/trans_inputs`, 1862 articles
(MML, 300 mut_* with syntax errors, 40 prg_* with pragma lines), with
transdrv, without and with TRANSDRV_EXPORTER=1: no differences to
`work/trans_golden` and `work/trans_golden_exp`, counts.tsv included):

| Pascal | Rust |
|---|---|
| kernel/trans2analyzer.pas (Transfer2AnalyserObj, Transfer2ExporterObj, CheckClusterTermObj, the Store procedures, Transfer2Analyzer, Transfer2Exporter) | src/trans2analyzer.rs |
| kernel/inout.pas (MizOutStream, the output side) | src/inout.rs |
| kernel/lexicon.pas (the ik... characters written) | src/lexicon.rs |
| base/pragmas.pas (InsertPragma, CompletePragmas and the tables) | src/pragmas.rs (`PragmaTables`) |
| base/mobjects.pas (NatFunc, BinIntFunc as used here) | src/mobjects.rs |
| tests/trans/transdrv.dpr | src/bin/transdrv.rs |

Design: Transfer2ExporterObj is `Transfer2Analyser` with `exporter` set;
its overriding methods are the `t2e_` methods, which call the `t2a_` ones
of Transfer2AnalyserObj for `inherited` (Process_Justification,
Process_RegularStatement, Process_Scheme and Process_DiffuseStatement test
the flag in place). The globals the stage uses (OutFile, gFormatsColl,
TheoReferNbr/DefReferNbr/SchReferNbr, the pragma tables, CurPos,
gConstVarNbr, gSchemeDemonstration) are fields of it or are passed in
`TransferFiles`. MizOutStream keeps the bytes and writes them in Done.
ProofPragma, set by the parser, is `Parser::proof_pragma`.
CheckClusterTermObj changes nTermSort of a choice or Fraenkel term to
wsErrorTerm; here the term is replaced by an error term at its position,
which is walked and written alike.

Not ported: the display on screen, MizOutStream other than the output
operations the stage calls. Run-time errors (nil or mismatched content,
nil definiens label, an empty conditional definiens list, a multi-
predicative formula whose scraps are not predicative) are panics; none
occurs in the test set.

Quirks preserved:

- Process_ItemsContent does nothing for an item without content: the
  itAxiom and itSection cases are never reached (no .par output for them).
- StoreAdjective of a doubly negated adjective passes `true` on, so
  `non non A` is written as negative.
- StoreFormula writes only the position for a RightSideOfPredicative
  formula outside a multi-predicative one; StoreTerm writes nothing for an
  internal forgetful functor term and only the number for a simple term
  whose kind is not a variable kind.
- StoreResDesType drops the substitutions of free and reserved variables
  with Y2 = 0.
- In a multi-predicative formula the right-argument count of the first
  scrap is read through PredicativeFormulaPtr (the shared prefix with
  RightSideOfPredicativeFormulaObj).
- itReduction writes nOriginTerm, then nNewTerm, as the reader filled
  them (see the reduction term swap of the .msx round trip).
- itDefStruct writes the fields as `I0`, the selector locus as
  gConstVarNbr+1, looks up the G and J formats (0 if absent) before
  collecting the G format, and collects the U formats.
- Process_SchemeJustification counts the scheme only and does not walk the
  references, so library references in `from` justifications are not in
  the .ref file; a scheme of the article is counted by nSchemeNr only when
  nSchemeIdNr > 0.
- TheoReferNbr and DefReferNbr start with an entry (0,0,0) that the .ref
  file skips (written from index 1); SchReferNbr's (0,0,0) is written.
- A `$CS`/`$CT` pragma in any block (nBlockPtr <> nil) gives error 278 and
  is still written as canceled items.
- CheckClusterTermObj makes the term an error term before walking it, so
  the subterms of a reported choice or Fraenkel term are not checked; the
  checks apply to all subterms otherwise (also inside simple Fraenkel
  terms and types).
- CompletePragmas gets the line of CurPos after the walk: the end of the
  last top-level item (1 if there is none).
- Transfer2ExporterObj: Process_FinishBlock does not restore gConstVarNbr
  after the diffuse, hereby, case and suppose blocks it skips; Done does
  not call CompletePragmas, writes no .ref file and does not dispose the
  tree (it does not call the inherited Done); `$SECTION` pragmas are
  skipped and the other pragmas go through CanceledPragma a second time in
  the inherited method.

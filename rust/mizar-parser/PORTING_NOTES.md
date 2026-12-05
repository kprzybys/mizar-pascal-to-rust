# Parser-stage port: notes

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

Design: only the verifier's descendants (extBlockObj, extItemObj,
extExpressionObj, extSubexpObj) exist, so their virtual methods are plain
methods of `Parser` (`blk_*`, `itm_*`, `sub_*`); the object stacks
(gBlockPtr, gItemPtr, gSubexpPtr) are vectors in `Addition`. Empty base
methods that the ext objects do not override are not called. Methods with
identical bodies are merged (named in the doc comment), e.g.
`itm_process_synonym` = ProcessModeSynonym/ProcessAttrSynonym/.../
ProcessFuncIdentify.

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

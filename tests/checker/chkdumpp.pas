(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// Characterization of the checker stage's preparator (prephan, prepobj,
// stdprep, mizprep, schemes, justhan): records what the preparator hands
// to the checker, in <article>.cdm, written with the iocorrel writer
// (inference constants not expanded):
//   Env    once, after InitPrepData: what it built from the environment:
//          EqDefinientia, ExDefinientia, gEquals, gFuncIds,
//          gIdentifications (after their round up), gReductions,
//          gPropertiesList
//   By     at every inference the checker runs on (ChkInference): the
//          position, nVarNbr, the references (the negated thesis first),
//          FixedVar[1..nVarNbr], InferConstDef, then the checker's
//          verdict (ChErrNr)
//          With CHKDUMP_NOCHECK=1 the checker is not run (no verdicts, and
//          .err has no checker errors): what the preparator alone does,
//          for a port of the preparator without the checker.
//          With CHKDUMP_TRACE=1 the check is done by tracechk.pas (a copy
//          of checker.pas), which also records in Trace the number of
//          disjuncts (N) and Contr after Equate (E; with EqClassNbr C and
//          TrmNbr T), PreUnification (P)
//          and Unification (U) of each: the checker's stages, for a port
//          of the equalizer before the unifier. CHKDUMP_TRACEFB=1 adds the
//          records F (a fingerprint of the classes after Equate) and B
//          (NegBas.Count after PreUnification), see tracechk.pas.
//          With CHKDUMP_ENVONLY=1 the program ends after Env (exit code 1
//          if there were errors, else 0): the environment alone.
//   From   at every scheme justification, before it is checked (as
//          tests/chktest/chkprep.pas probes it): the position, the scheme
//          and its state, its types and formulas, and the formula list
//          Schematize gets, with the references' positions
// The inferences are checked as by the verifier, so <article>.err must be
// the verifier's.

unit chkdumpp;

interface

uses mobjects,justhan,correl,stdprep,mizprep,prepobj,prephan,propcoll;

procedure ChkDump(fBlock:MizPBlockPtr);

type
 DumpPBlockPtr = ^DumpPBlockObj;
 DumpPBlockObj = object(MizPBlockObj)
  procedure InitPrepData; virtual;
  function CreateItem(fItemKind:ItemKind):PrepItemPtr; virtual;
  procedure CreateBlock(fBlockKind:BlockKind); virtual;
 end;

 DumpPItemPtr = ^DumpPItemObj;
 DumpPItemObj = object(MizPItemObj)
  procedure Justify(fInferencePtr:pointer); virtual;
 end;

implementation

uses sysutils,errhan,mizenv,inout,xml_inout,limits,lexicon,identify,iocorrel,
     schemhan,checker,pragmas,numbers,tracechk;

var gOut: OutVRFFileObj; gOpen: boolean = false;
    gNoCheck: boolean; // CHKDUMP_NOCHECK=1: the checker is not run
    gEnvOnly: boolean; // CHKDUMP_ENVONLY=1: stop after Env
    gTrace: boolean;   // CHKDUMP_TRACE=1: the stages of each check

procedure OpenOut;
begin
 if gOpen then exit;
 gOut.OpenFile(MizFileName+'.cdm');
 gOut.nExpandInferConsts:=false;
 XMLOutStreamObj(gOut).Out_XElStart0('ChkDump');
 gOpen:=true;
end;

procedure CloseOut;
begin
 if not gOpen then exit;
 XMLOutStreamObj(gOut).Out_XElEnd('ChkDump');
 gOut.Done;
 gOpen:=false;
end;

procedure ElStart(const aEl: string);
begin XMLOutStreamObj(gOut).Out_XElStart(aEl) end;
procedure ElStart0(const aEl: string);
begin XMLOutStreamObj(gOut).Out_XElStart0(aEl) end;
procedure ElEnd(const aEl: string);
begin XMLOutStreamObj(gOut).Out_XElEnd(aEl) end;
procedure El1(const aEl: string);
begin XMLOutStreamObj(gOut).Out_XEl1(aEl) end;
procedure Attr(const aAt,aVal: string);
begin XMLOutStreamObj(gOut).Out_XAttr(aAt,aVal) end;
procedure IntAttr(const aAt: string; aVal: integer);
begin XMLOutStreamObj(gOut).Out_XIntAttr(aAt,aVal) end;
procedure PosAttrs(const aPos: Position);
begin IntAttr('line',aPos.Line); IntAttr('col',aPos.Col) end;

procedure Types(const aEl: string; const aList: MList);
 var i: integer;
begin
 ElStart0(aEl);
 for i:=0 to aList.Count-1 do gOut.Out_Type(TypPtr(aList.Items^[i]));
 ElEnd(aEl);
end;

procedure IntSeq(const aEl: string; const aSeq: IntSequence);
 var i: integer;
begin
 ElStart0(aEl);
 for i:=0 to aSeq.fCount-1 do gOut.Out_Int(aSeq.Value(i));
 ElEnd(aEl);
end;

procedure NatSetEl(const aEl: string; const aSet: NatSet);
 var i: integer;
begin
 ElStart0(aEl);
 for i:=0 to aSet.Count-1 do gOut.Out_Int(aSet.Items^[i].X);
 ElEnd(aEl);
end;

procedure TermOrNil(aTrm: TrmPtr);
begin if aTrm = nil then El1('Nil') else gOut.Out_Term(aTrm) end;

procedure TypeOrNil(aTyp: TypPtr);
begin if aTyp = nil then El1('Nil') else gOut.Out_Type(aTyp) end;

procedure LexemKey(const aLexem: Lexem; aCount: integer);
begin
 ElStart('Key');
 Attr('kind',aLexem.Kind);
 IntAttr('nr',aLexem.Nr);
 IntAttr('count',aCount);
 gOut.Out_XAttrEnd;
end;

procedure DumpEnv;
 var i,j: integer;
begin
 OpenOut;
 ElStart0('Env');
 ElStart0('EqDefinientia');
 for i:=0 to EqDefinientia.Count-1 do
  gOut.Out_Definiens(DefiniensPtr(EqDefinientia.Items^[i])^,0);
 ElEnd('EqDefinientia');
 ElStart0('ExDefinientia');
 for i:=0 to ExDefinientia.Count-1 do
  gOut.Out_Definiens(DefiniensPtr(ExDefinientia.Items^[i])^,0);
 ElEnd('ExDefinientia');
 ElStart0('Equals');
 for i:=0 to gEquals.Count-1 do
  with MLexemAndListPtr(gEquals.Items^[i])^ do
  begin
   LexemKey(fLexem,fList.Count);
   for j:=0 to fList.Count-1 do
    with EqualsDefPtr(fList.Items^[j])^ do
    begin
     ElStart('Equal');
     Attr('kind',nConstr.Kind);
     IntAttr('nr',nConstr.Nr);
     gOut.Out_XAttrEnd;
     Types('PrimaryList',PrimaryList);
     TermOrNil(TrmPtr(nPattern));
     TermOrNil(TrmPtr(nExpansion));
     IntSeq('Essentials',nEssentials);
     ElEnd('Equal');
    end;
   ElEnd('Key');
  end;
 ElEnd('Equals');
 ElStart0('FuncIds');
 for i:=0 to gFuncIds.Count-1 do
  with MLexemAndListPtr(gFuncIds.Items^[i])^ do
  begin
   LexemKey(fLexem,fList.Count);
   for j:=0 to fList.Count-1 do
    gOut.Out_Int(gIdentifications.IndexOf(fList.Items^[j]));
   ElEnd('Key');
  end;
 ElEnd('FuncIds');
 ElStart0('Identifications');
 for i:=0 to gIdentifications.Count-1 do
  gOut.Out_Identify(IdentifyPtr(gIdentifications.Items^[i]));
 ElEnd('Identifications');
 ElStart0('Reductions');
 for i:=0 to gReductions.Count-1 do
  gOut.Out_Reduction(ReductionPtr(gReductions.Items^[i]));
 ElEnd('Reductions');
 ElStart0('Properties');
 for i:=0 to gPropertiesList.Count-1 do
  gOut.Out_PropertyReg(PropertyPtr(gPropertiesList.Items^[i]));
 ElEnd('Properties');
 ElEnd('Env');
end;

procedure DumpFixedVars(aVarNbr: integer);
 var i: integer;
begin
 ElStart0('Fixed');
 for i:=1 to aVarNbr do
  with FixedVar[i] do
  begin
   ElStart('V');
   IntAttr('id',nIdent);
   IntAttr('exp',ord(nExp));
   IntAttr('skel',nSkelConstNr);
   gOut.Out_XAttrEnd;
   TypeOrNil(nTyp);
   TermOrNil(nDef);
   ElEnd('V');
  end;
 ElEnd('Fixed');
end;

procedure DumpInferConsts;
 var i: integer;
begin
 ElStart0('Consts');
 for i:=0 to InferConstDef.Count-1 do
  with ConstDefPtr(InferConstDef.Items^[i])^ do
  begin
   ElStart('C');
   IntAttr('setting',nSetting);
   if fDetermined then
    begin
     Attr('re',fNumericValue.Re.Num+'/'+fNumericValue.Re.Den);
     Attr('im',fNumericValue.Im.Num+'/'+fNumericValue.Im.Den);
    end;
   gOut.Out_XAttrEnd;
   TermOrNil(fDef);
   TypeOrNil(fTyp);
   NatSetEl('EqConst',fEqConst);
   ElEnd('C');
  end;
 ElEnd('Consts');
end;

procedure Verdict;
 var e: integer;
begin
 ElStart0('Verdict');
 with ChErrNr do for e:=0 to Count-1 do gOut.Out_Int(Items^[e].X);
 ElEnd('Verdict');
end;

procedure EmitTrace(aTag: char; aVal: integer);
begin
 ElStart('T');
 Attr('k',aTag);
 IntAttr('v',aVal);
 gOut.Out_XElEnd0;
end;

// Replaces ClassicalChecker (mizprep.pas): records, then checks as it does.
procedure ChkDump(fBlock:MizPBlockPtr);
 var i: integer;
begin
 OpenOut;
 ElStart('By');
 PosAttrs(CurPos);
 IntAttr('vars',fBlock^.nVarNbr);
 IntAttr('prems',PremNbr);
 gOut.Out_XAttrEnd;
 ElStart0('Refs');
 for i:=1 to PremNbr do gOut.Out_Formula(Reference[i]);
 ElEnd('Refs');
 DumpFixedVars(fBlock^.nVarNbr);
 DumpInferConsts;
 if gTrace then
  begin
   ElStart0('Trace');
   tracechk.InferenceChecker(Reference,PremNbr,fBlock^.nVarNbr);
   ElEnd('Trace');
   with ChErrNr do for i:=0 to Count-1 do ErrImm(Items^[i].X);
   Verdict;
  end
 else if not gNoCheck then
  begin
   ClassicalChecker(fBlock);
   Verdict;
  end;
 ElEnd('By');
end;

var gCaught: integer;

procedure CatchError(Pos:Position; ErrNr:integer);
begin inc(gCaught) end;

// Mirrors the steps of ChInferObj.SchemeInfer (mizprep.pas) up to
// Schematize, without reporting errors (ErrorNbr is restored).
procedure SchemeDump(aInf: ChInferPtr);
 var lScheme: SchRefPtr; i: integer; lPut: ErrorReport; lErr: integer;
begin
 OpenOut;
 ElStart('From');
 PosAttrs(aInf^.nPos);
 IntAttr('file',aInf^.nSchFileNr);
 IntAttr('nr',aInf^.nSchemeNr);
 for i:=0 to SchemePragmaIntervals.Count-1 do
  with SchemePragmaIntervals.Items^[i] do
   if (aInf^.nPos.Line>=X) and (aInf^.nPos.Line<=Y) then
    begin
     Attr('skipped','1');
     gOut.Out_XElEnd0;
     exit;
    end;
 lPut:=PutError; lErr:=ErrorNbr;
 PutError:=CatchError; gCaught:=0;
 with aInf^ do
 begin
  PremNbr:=0; InferOK:=true;
  CollectRefs;
  IntAttr('prems',PremNbr);
  IntAttr('inferok',ord(InferOK));
  IntAttr('errors',gCaught);
  lScheme:=SchRefPtr(Ord_Scheme.FirstThat(nSchFileNr));
  if lScheme <> nil then
   lScheme:=SchRefPtr(Ord_Scheme.ObjectOf(nSchFileNr,nSchemeNr));
  if lScheme = nil then Attr('state','none')
  else IntAttr('state',ord(lScheme^.nSchState));
  gOut.Out_XAttrEnd;
  if lScheme <> nil then
   begin
    Types('SchTypes',lScheme^.SchTypes);
    ElStart0('SchProps');
    for i:=0 to lScheme^.SchProps.Count-1 do
     gOut.Out_Formula(FrmPtr(lScheme^.SchProps.Items^[i]));
    ElEnd('SchProps');
   end;
  ElStart0('List');
  gOut.Out_Formula(Propositions^.GetCurrProp^.nSentence);
  for i:=1 to PremNbr do
   begin
    ElStart('P');
    PosAttrs(RefPos[i]);
    gOut.Out_XAttrEnd;
    gOut.Out_Formula(Reference[i]);
    ElEnd('P');
   end;
  ElEnd('List');
 end;
 PutError:=lPut; ErrorNbr:=lErr;
 ElEnd('From');
end;

procedure DumpPBlockObj.InitPrepData;
begin
 inherited InitPrepData;
 DumpEnv;
 if gEnvOnly then
  if ErrorNbr > 0 then Halt(1) else Halt(0);
end;

function DumpPBlockObj.CreateItem(fItemKind:ItemKind): PrepItemPtr;
begin
 nCurrItm := new(DumpPItemPtr, Init(fItemKind, @Self));
 nCurrItm^.StartItem;
 CreateItem := nCurrItm;
end;

procedure DumpPBlockObj.CreateBlock(fBlockKind:BlockKind);
begin
 DebugBlockCreate(fBlockKind);
 gPrBlockPtr := new(DumpPBlockPtr,Init(fBlockKind));
 gPrBlockPtr^.StartBlock;
end;

procedure DumpPItemObj.Justify(fInferencePtr:pointer);
begin
 if ChInferPtr(fInferencePtr)^.nInferSort = ikInfFrom then
  SchemeDump(ChInferPtr(fInferencePtr));
 inherited Justify(fInferencePtr);
end;

initialization
 gNoCheck:=GetEnvironmentVariable('CHKDUMP_NOCHECK') = '1';
 gEnvOnly:=GetEnvironmentVariable('CHKDUMP_ENVONLY') = '1';
 gTrace:=GetEnvironmentVariable('CHKDUMP_TRACE') = '1';
 TraceFB:=GetEnvironmentVariable('CHKDUMP_TRACEFB') = '1';
 TraceEvent:=@EmitTrace;
finalization
 CloseOut; // also after Halt and run-time errors
end.

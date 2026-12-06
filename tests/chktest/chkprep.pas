(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// Checker golden master: at every inference of an article, runs the checker
// on the original inference and on mutated variants, and writes one line per
// run to <article>.chk:
//
//   line:col kind index verdict
//
// verdict is 'ok' or the comma-separated multiset of checker error codes.
// Simple justifications (by):
//   O  n  original inference, n = number of references (thesis included)
//   D  i  i-th reference dropped (i >= 2; reference 1 is the negated thesis)
//   NT 0  negated thesis dropped (premises alone)
//   PT 0  thesis not negated (tries to prove the negation of the thesis)
// Scheme justifications (from), probed before the real check:
//   SO n  original, n = number of premises
//   SN i  i-th formula negated (0 = thesis)
//   SX i  thesis swapped with the i-th premise
//   SO2 n original again, after the mutations
// Self-checks: NONIDEMP (original checked twice gives different verdicts),
// STATELEAK (original after the mutations gives a different verdict).
// Errors of the original inferences are reported exactly as by the verifier,
// so <article>.err must be identical to the verifier's.

unit chkprep;

interface

uses mobjects,mconsole,justhan,correl,stdprep,mizprep,prepobj,prephan,propcoll;

procedure ChkTest(fBlock:MizPBlockPtr);

type
 ChkPBlockPtr = ^ChkPBlockObj;
 ChkPBlockObj = object(MizPBlockObj)
  function CreateItem(fItemKind:ItemKind):PrepItemPtr; virtual;
  procedure CreateBlock(fBlockKind:BlockKind); virtual;
 end;

 ChkPItemPtr = ^ChkPItemObj;
 ChkPItemObj = object(MizPItemObj)
  procedure Justify(fInferencePtr:pointer); virtual;
 end;

implementation

uses sysutils,errhan,mizenv,monitor,inout,limits,lexicon,inenviro,
     schemhan,schemes,checker,pragmas;

var gOut: text; gOpen: boolean = false;

procedure OpenOut;
begin
 if gOpen then exit;
 assign(gOut,MizFileName+'.chk'); rewrite(gOut); gOpen:=true;
end;

function ChkPBlockObj.CreateItem(fItemKind:ItemKind): PrepItemPtr;
begin
 nCurrItm := new(ChkPItemPtr, Init(fItemKind, @Self));
 nCurrItm^.StartItem;
 CreateItem := nCurrItm;
end;

procedure ChkPBlockObj.CreateBlock(fBlockKind:BlockKind);
begin
 DebugBlockCreate(fBlockKind);
 gPrBlockPtr := new(ChkPBlockPtr,Init(fBlockKind));
 gPrBlockPtr^.StartBlock;
end;

procedure Emit(const aKind:string; i:integer; const aVerdict:string);
begin
 writeln(gOut,CurPos.Line,':',CurPos.Col,' ',aKind,' ',i,' ',aVerdict);
 // flushed per record: after a timeout the .chk ends at the last finished run
 flush(gOut);
end;

function Verdict: string;
var e: integer; s: string;
begin
 s:='';
 with ChErrNr do for e:=0 to Count-1 do
  begin if s<>'' then s:=s+','; s:=s+IntToStr(Items^[e].X) end;
 if s='' then s:='ok';
 Verdict:=s;
end;

function Run(const aRef:RefSntArr; aNbr:integer; fBlock:MizPBlockPtr): string;
begin
 ChErrNr.DeleteAll;
 InferenceChecker(aRef,aNbr,fBlock^.nVarNbr);
 Run:=Verdict;
end;

// Replaces ClassicalChecker (mizprep.pas) for simple justifications.
procedure ChkTest(fBlock:MizPBlockPtr);
var i,r,e: integer; lRef: RefSntArr; lOrig,v: string;
begin
 OpenOut;
 lOrig:=Run(Reference,PremNbr,fBlock);
 Emit('O',PremNbr,lOrig);
 v:=Run(Reference,PremNbr,fBlock);
 if v<>lOrig then Emit('NONIDEMP',0,v);
 for i:=2 to PremNbr do
  begin
   for r:=1 to i-1 do lRef[r]:=Reference[r];
   for r:=i+1 to PremNbr do lRef[r-1]:=Reference[r];
   Emit('D',i,Run(lRef,PremNbr-1,fBlock));
  end;
 if PremNbr>=2 then
  begin
   for r:=2 to PremNbr do lRef[r-1]:=Reference[r];
   Emit('NT',0,Run(lRef,PremNbr-1,fBlock));
  end;
 lRef:=Reference;
 lRef[1]:=Propositions^.GetCurrProp^.nSentence;
 Emit('PT',0,Run(lRef,PremNbr,fBlock));
 // The original runs last, so ChErrNr holds its verdict for reporting.
 v:=Run(Reference,PremNbr,fBlock);
 if v<>lOrig then Emit('STATELEAK',0,v);
 flush(gOut);
 with ChErrNr do
  for e:=0 to Count-1 do ErrImm(Items^[e].X);
end;

var gCaught: string;

procedure CatchError(Pos:Position; ErrNr:integer);
begin
 if gCaught<>'' then gCaught:=gCaught+',';
 gCaught:=gCaught+IntToStr(ErrNr);
end;

function RunSch(const aSch:SchRefItem; var aList:MCollection): string;
begin
 gCaught:='';
 Schematize(aSch,aList);
 if gCaught='' then gCaught:='ok';
 RunSch:=gCaught;
end;

// Mirrors the preconditions of ChInferObj.SchemeInfer (mizprep.pas); inferences
// the verifier would reject before Schematize are not probed. Runs before the
// real check, because SchemeInfer may dispose the scheme afterwards. All errors
// raised here are captured, never reported, and ErrorNbr is restored.
procedure SchemeProbe(aInf: ChInferPtr);
var lScheme: SchRefPtr; lList: MCollection; i: integer; lSave,lNeg: FrmPtr;
    lPut: ErrorReport; lErr: integer;
begin
 for i:=0 to SchemePragmaIntervals.Count-1 do
  with SchemePragmaIntervals.Items^[i] do
   if (aInf^.nPos.Line>=X) and (aInf^.nPos.Line<=Y) then exit;
 OpenOut;
 lPut:=PutError; lErr:=ErrorNbr;
 PutError:=CatchError;
 with aInf^ do
 begin
  PremNbr:=0; InferOK:=true;
  CollectRefs;
  lScheme:=SchRefPtr(Ord_Scheme.FirstThat(nSchFileNr));
  if lScheme <> nil then
   lScheme:=SchRefPtr(Ord_Scheme.ObjectOf(nSchFileNr,nSchemeNr));
  if (lScheme <> nil) and (lScheme^.nSchState = schStateQuotable)
     and (PremNbr = lScheme^.SchProps.Count - 1) and InferOK
     and (Propositions^.GetCurrProp^.nSentence^.FrmSort <> ikError) then
  begin
   lList.Init(PremNbr+1,0);
   lList.Insert(Propositions^.GetCurrProp^.nSentence);
   move(Reference[1], lList.Items^[1],PremNbr*sizeof(FrmPtr));
   lList.Count:=PremNbr+1;
   Emit('SO',PremNbr,RunSch(lScheme^,lList));
   for i:=0 to PremNbr do
    begin
     lSave:=lList.Items^[i];
     lNeg:=NewNeg(lSave);
     lList.Items^[i]:=lNeg;
     Emit('SN',i,RunSch(lScheme^,lList));
     lList.Items^[i]:=lSave;
     // NewNeg (correl.pas) allocates a node only when its argument is
     // neither a negation nor an error; otherwise it returns a shared one.
     if not (lSave^.FrmSort in [ikFrmNeg,ikError]) then dispose(lNeg);
    end;
   for i:=1 to PremNbr do
    begin
     lSave:=lList.Items^[0]; lList.Items^[0]:=lList.Items^[i]; lList.Items^[i]:=lSave;
     Emit('SX',i,RunSch(lScheme^,lList));
     lSave:=lList.Items^[0]; lList.Items^[0]:=lList.Items^[i]; lList.Items^[i]:=lSave;
    end;
   Emit('SO2',PremNbr,RunSch(lScheme^,lList));
   lList.DeleteAll; lList.Done;
   flush(gOut);
  end;
 end;
 PutError:=lPut; ErrorNbr:=lErr;
end;

procedure ChkPItemObj.Justify(fInferencePtr:pointer);
begin
 if ChInferPtr(fInferencePtr)^.nInferSort = ikInfFrom then
  begin
   CurPos:=ChInferPtr(fInferencePtr)^.nPos;
   SchemeProbe(ChInferPtr(fInferencePtr));
  end;
 inherited Justify(fInferencePtr);
end;

end.

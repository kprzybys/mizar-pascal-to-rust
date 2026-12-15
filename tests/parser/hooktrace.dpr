(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// Hook-trace driver for the parser (step R3.0 of docs/PORTING_HISTORY.md): parses
// with plain BlockObj/ItemObj descendants (no parseraddition, as the user
// tools absedt, chklab, inacc, refrem, renthlab, dellink do) and logs every
// virtual a ported tool overrides, with the scanner state.
//   hooktrace article   (with article.dct, .prf in place)
// Writes article.htr (the trace) and article.err.
// Line: Method[ arg] | C line col kind nr spelling | P line col
//       | A line col kind nr spelling
// (kind = ord(TokenKind)). The Rust counterpart is
// rust/mizar-parser/src/bin/hooktrace.rs.

program HookTrace;

uses mizenv,mconsole,errhan,syntax,parser,mscanner;

type
 TraceBlockPtr = ^TraceBlockObj;
 TraceBlockObj =
  object(BlockObj)
   constructor Init(fBlockKind:BlockKind);
   procedure Pop; virtual;
   procedure ProcessLink; virtual;
   procedure ProcessRedefine; virtual;
   procedure ProcessBegin; virtual;
   procedure ProcessPragma; virtual;
   procedure CreateItem(fItemKind:ItemKind); virtual;
   procedure CreateBlock(fBlockKind:BlockKind); virtual;
   procedure StartSchemeDemonstration; virtual;
   procedure FinishSchemeDemonstration; virtual;
  end;

 TraceItemPtr = ^TraceItemObj;
 TraceItemObj =
  object(ItemObj)
   constructor Init(fItemKind:ItemKind);
   procedure Pop; virtual;
   procedure ProcessLabel; virtual;
   procedure StartTheoremBody; virtual;
   procedure StartSimpleJustification; virtual;
   procedure FinishSimpleJustification; virtual;
   procedure FinishSchemeDeclaration; virtual;
   procedure ProcessMeans; virtual;
   procedure ProcessEquals; virtual;
   procedure ProcessDefiniensLabel; virtual;
   procedure StartDefiniens; virtual;
   procedure StartEquals; virtual;
   procedure FinishFixedVariables; virtual;
   procedure ProcessPrivateReference; virtual;
   procedure StartReferences; virtual;
   procedure StartLibraryReferences; virtual;
   procedure ProcessDef; virtual;
   procedure ProcessTheoremNumber; virtual;
   procedure FinishTheLibraryReferences; virtual;
   procedure FinishReferences; virtual;
  end;

var T: text;

procedure Log(const aName: string);
begin
 writeln(T,aName,
  ' | C ',CurPos.Line,' ',CurPos.Col,' ',ord(CurWord.Kind),' ',CurWord.Nr,' ',CurWord.Spelling,
  ' | P ',PrevPos.Line,' ',PrevPos.Col,
  ' | A ',AheadPos.Line,' ',AheadPos.Col,' ',ord(AheadWord.Kind),' ',AheadWord.Nr,' ',AheadWord.Spelling);
end;

function IntStr(i: integer): string;
 var s: string;
begin str(i,s); IntStr:=s end;

constructor TraceBlockObj.Init(fBlockKind:BlockKind);
begin inherited Init(fBlockKind) end;
procedure TraceBlockObj.Pop;
begin Log('Block.Pop '+IntStr(ord(nBlockKind))); inherited Pop end;
procedure TraceBlockObj.ProcessLink; begin Log('ProcessLink') end;
procedure TraceBlockObj.ProcessRedefine; begin Log('ProcessRedefine') end;
procedure TraceBlockObj.ProcessBegin; begin Log('ProcessBegin') end;
procedure TraceBlockObj.ProcessPragma; begin Log('ProcessPragma') end;
procedure TraceBlockObj.CreateItem(fItemKind:ItemKind);
begin
 Log('CreateItem '+IntStr(ord(fItemKind)));
 gItemPtr:=new(TraceItemPtr, Init(fItemKind));
end;
procedure TraceBlockObj.CreateBlock(fBlockKind:BlockKind);
begin
 Log('CreateBlock '+IntStr(ord(fBlockKind)));
 gBlockPtr:=new(TraceBlockPtr, Init(fBlockKind));
end;
procedure TraceBlockObj.StartSchemeDemonstration; begin Log('StartSchemeDemonstration') end;
procedure TraceBlockObj.FinishSchemeDemonstration; begin Log('FinishSchemeDemonstration') end;

constructor TraceItemObj.Init(fItemKind:ItemKind);
begin inherited Init(fItemKind) end;
procedure TraceItemObj.Pop;
begin Log('Item.Pop '+IntStr(ord(nItemKind))); inherited Pop end;
procedure TraceItemObj.ProcessLabel; begin Log('ProcessLabel') end;
procedure TraceItemObj.StartTheoremBody; begin Log('StartTheoremBody') end;
procedure TraceItemObj.StartSimpleJustification; begin Log('StartSimpleJustification') end;
procedure TraceItemObj.FinishSimpleJustification; begin Log('FinishSimpleJustification') end;
procedure TraceItemObj.FinishSchemeDeclaration; begin Log('FinishSchemeDeclaration') end;
procedure TraceItemObj.ProcessMeans; begin Log('ProcessMeans') end;
procedure TraceItemObj.ProcessEquals; begin Log('ProcessEquals') end;
procedure TraceItemObj.ProcessDefiniensLabel; begin Log('ProcessDefiniensLabel') end;
procedure TraceItemObj.StartDefiniens; begin Log('StartDefiniens') end;
procedure TraceItemObj.StartEquals; begin Log('StartEquals') end;
procedure TraceItemObj.FinishFixedVariables; begin Log('FinishFixedVariables') end;
procedure TraceItemObj.ProcessPrivateReference; begin Log('ProcessPrivateReference') end;
procedure TraceItemObj.StartReferences; begin Log('StartReferences') end;
procedure TraceItemObj.StartLibraryReferences; begin Log('StartLibraryReferences') end;
procedure TraceItemObj.ProcessDef; begin Log('ProcessDef') end;
procedure TraceItemObj.ProcessTheoremNumber; begin Log('ProcessTheoremNumber') end;
procedure TraceItemObj.FinishTheLibraryReferences; begin Log('FinishTheLibraryReferences') end;
procedure TraceItemObj.FinishReferences; begin Log('FinishReferences') end;

begin
 GetArticleName;
 GetEnvironName;
 GetOptions;
 OpenErrors(MizFileName);
 assign(T,MizFileName+'.htr');
 rewrite(T);
 gBlockPtr:=new(TraceBlockPtr, Init(blMain));
 FileExam(EnvFileName+'.dct');
 InitScanning(MizFileName+ArticleExt,EnvFileName);
 Parse;
 FinishScanning;
 close(T);
 CloseErrors;
end.

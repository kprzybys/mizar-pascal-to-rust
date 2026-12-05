(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// The analyzer stage done in Rust (rust/mizar-kernel, a line-by-line port
// of analyzer.pas with correl, iocorrel, identify, generato and the
// others, and of the exporter's SaveFormats .. SaveProperties of
// extunit.pas): reads MizFileName.par and the environment, writes
// MizFileName.xml. The errors are reported here through errhan.Error, in
// the order they were found; a run-time error of the analyzer ends the
// program here as errhan's OverflowError, Mizassert and RunTimeError do,
// and any other failure of the Rust code as RunError(216). The files the
// Pascal examined with FileExam are examined here, at the same points.
// The checker does not use what the analyzer leaves in memory: it loads
// the environment again and reads .xml.
// trivdemo still uses the Pascal analyzer.

unit rsanalyzer;

interface

// Does what Analyze and DisposeAnalyze (analyzer.pas) did in the
// verifier. Call after TransferToAnalyzer.
procedure AnalyzeArticle;

// Does what the exporter (extunit.pas) did from Analyze, with Verifying
// false, up to DisposeAnalyze: when Analyze finds no errors (ErrorNbr = 0),
// SaveFormats, InConstrNum, ReadSignatureList, AddArticleConstr and
// SaveSignature .. SaveProperties, which write MizFileName.dfr, .dno,
// .dco, .dcl, .def, .did, .drd, .dpr. Leaves the state the exporter's
// later steps (Prepare, SaveTheoremsAndSchemes) read: ConstrBase as
// Analyze set it, gImpSgnNames as ReadSignatureList set it, DoCtrans and
// DoStrans false as Analyze set them (with them OutMMLFileObj writes the
// constructor and symbol numbers as they are). Call after
// TransferToExporter.
procedure AnalyzeExportArticle;

implementation

uses mizenv,librenv,mconsole,errhan,enums,correl,_formats,formats,iocorrel,outlibr;

// rust/mizar-kernel/src/ffi.rs
type
 ErrorCb = procedure(aLine, aCol, aNr: longint); cdecl;
 CrashCb = procedure(aCode, aNr, aLine, aCol: longint); cdecl;

function mz_analyze(aEnvFileName, aMizFileName, aArticleId, aMizFiles: PAnsiChar;
                    aVerifying, aAxiomsAllowed, aStopOnError: byte;
                    aErrorCb: ErrorCb; aCrashCb: CrashCb): pointer; cdecl; external;
function mz_analyze_error_count(aAnalysis: pointer): longint; cdecl; external;
procedure mz_analyze_error(aAnalysis: pointer; aIndex: longint;
                           var aLine, aCol, aNr: longint); cdecl; external;
function mz_analyze_constr_base(aAnalysis: pointer; aKind: longint): longint; cdecl; external;
procedure mz_analyze_cur_pos(aAnalysis: pointer; var aLine, aCol: longint); cdecl; external;
function mz_analyze_export(aAnalysis: pointer; aEnvFileName, aMizFileName,
                           aArticleName: PAnsiChar): longint; cdecl; external;
procedure mz_analyze_close(aAnalysis: pointer); cdecl; external;

procedure ReportError(aLine, aCol, aNr: longint); cdecl;
 var lPos: Position;
begin
 lPos.Line:=aLine;
 lPos.Col:=aCol;
 Error(lPos,aNr);
end;

procedure Crash(aCode, aNr, aLine, aCol: longint); cdecl;
begin
 CurPos.Line:=aLine;
 CurPos.Col:=aCol;
 case aCode of
  97: OverflowError(aNr);
  98: Mizassert(aNr,false);
  99: RunTimeError(aNr);
  else RunError(aCode);
 end;
end;

function Analyze(aVerifying: boolean): pointer;
 var lAnalysis: pointer; i: integer; lLine, lCol, lNr: longint;
     c: ConstructorsKind; lXml: file;
begin
 { Load_EnvConstructors }
 FileExam(EnvFileName+'.ere');
 FileExam(EnvFileName+'.atr');
 FileExam(EnvFileName+'.ecl');
 { AReport.OpenFileWithXSL creates .xml before LoadSGN }
 assign(lXml,MizFileName+'.xml'); rewrite(lXml); close(lXml);
 FileExam(EnvFileName+'.eno');
 lAnalysis:=mz_analyze(PAnsiChar(EnvFileName),PAnsiChar(MizFileName),
                       PAnsiChar(ArticleID),PAnsiChar(MizFiles),
                       ord(aVerifying),ord(AxiomsAllowed),ord(StopOnError),
                       @ReportError,@Crash);
 if lAnalysis = nil then RunError(2); { File not found, as reset did }
 for i:=0 to mz_analyze_error_count(lAnalysis)-1 do
  begin
   mz_analyze_error(lAnalysis,i,lLine,lCol,lNr);
   ReportError(lLine,lCol,lNr);
  end;
 for c:=Low(ConstructorsKind) to High(ConstructorsKind) do
  ConstrBase[c]:=mz_analyze_constr_base(lAnalysis,ord(c));
 mz_analyze_cur_pos(lAnalysis,lLine,lCol);
 CurPos.Line:=lLine;
 CurPos.Col:=lCol;
 { The analyzer showed its progress after each item; the last one stays }
 DisplayLine(CurPos.Line,ErrorNbr);
 DoCtrans:=false;
 DoStrans:=false;
 Analyze:=lAnalysis;
end;

procedure AnalyzeArticle;
begin
 mz_analyze_close(Analyze(true));
end;

procedure AnalyzeExportArticle;
 var lAnalysis: pointer; lExport: longint;
begin
 lAnalysis:=Analyze(false);
 if ErrorNbr = 0 then
  begin
   { SaveFormats }
   if gFormatsBase < gFormatsColl.Count then FileExam(EnvFileName+'.vcl');
   lExport:=mz_analyze_export(lAnalysis,PAnsiChar(EnvFileName),PAnsiChar(MizFileName),
                              PAnsiChar(ArticleName));
   case lExport of
    0: ;
    2: FileExam(EnvFileName+'.cho'); { InConstrNum }
    3: FileExam(EnvFileName+'.sgl'); { ReadSignatureList }
   end;
   if lExport <> 0 then RunError(2); { File not found, as reset did }
   ReadSignatureList;
  end;
 mz_analyze_close(lAnalysis);
end;

end.

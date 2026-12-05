(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// The parser, MSM and transfer stages done in Rust (rust/mizar-parser, a
// line-by-line port of parser.pas, parseraddition.pas, syntax.pas,
// wsmarticle.pas's reader and writer, block_and_item.pas,
// first_identification.pas and trans2analyzer.pas): scanning, parsing with
// the verifier's block and item objects, writing the results, first
// identification on the tree read back from .wsx, then the transfer from
// .msx to .par and .ref. The errors are reported here through
// errhan.Error, in the order they were found.
// The other programs, which parse with their own block and item objects,
// still use the Pascal parser.

unit rsparser;

interface

// Does what InitScanning, InitWSMizarArticle, Parse, StoreFormats (to
// aFrxName, skipped if empty), gFormatsColl.Done, FinishScanning and
// Write_WSMizArticle (to aWsxName) did, and leaves _formats in the state
// they left it: gFormatsColl empty, gPriority loaded from the .frm file,
// gFormatsBase the number of formats in it (the exporter's SaveFormats
// stores the formats from there on).
procedure ParseArticle(const aFrxName, aWsxName: string);

// Does what first_identification.MSMAnalyzer did: reads MizFileName.wsx,
// writes MizFileName.msx. The formats it collects are not kept: the
// transfer stage loads them again. Call after ParseArticle.
procedure MSMArticle;

// Do what trans2analyzer.Transfer2Analyzer and Transfer2Exporter did: read
// EnvFileName.msx, write MizFileName.par (and .ref), and leave the state
// they left for the next stages: gFormatsColl and gPriority loaded from
// EnvFileName.frx, the pragma tables of pragmas.pas filled. Call after
// MSMArticle.
procedure TransferToAnalyzer;
procedure TransferToExporter;

implementation

uses mizenv,librenv,mconsole,errhan,_formats,pragmas;

{$linklib mizar_ffi}
{$linklib gcc_s}
{$linklib util}
{$linklib rt}
{$linklib pthread}
{$linklib m}
{$linklib dl}
{$linklib c}

// rust/mizar-parser/src/ffi.rs
function mz_parse(aArticle, aArticleId, aArticleExt, aEnv: PAnsiChar;
                  aLongLines, aAxiomsAllowed: byte): pointer; cdecl; external;
function mz_parse_error_count(aParser: pointer): longint; cdecl; external;
procedure mz_parse_error(aParser: pointer; aIndex: longint;
                         var aLine, aCol, aNr: longint); cdecl; external;
function mz_parse_write(aParser: pointer; aFrx, aIdx, aWsx, aMizFileName,
                        aArticleId, aMizFiles: PAnsiChar): longint; cdecl; external;
procedure mz_parse_close(aParser: pointer); cdecl; external;
function mz_msm(aMizFileName, aFrm: PAnsiChar): pointer; cdecl; external;
function mz_msm_error_count(aMsm: pointer): longint; cdecl; external;
procedure mz_msm_error(aMsm: pointer; aIndex: longint;
                       var aLine, aCol, aNr: longint); cdecl; external;
procedure mz_msm_close(aMsm: pointer); cdecl; external;
function mz_transfer(aEnvFileName, aMizFileName: PAnsiChar;
                     aExporter: byte): pointer; cdecl; external;
function mz_transfer_error_count(aTransfer: pointer): longint; cdecl; external;
procedure mz_transfer_error(aTransfer: pointer; aIndex: longint;
                            var aLine, aCol, aNr: longint); cdecl; external;
function mz_transfer_pragma_count(aTransfer: pointer;
                                  aTable: longint): longint; cdecl; external;
procedure mz_transfer_pragma(aTransfer: pointer; aTable, aIndex: longint;
                             var aX, aY: longint); cdecl; external;
procedure mz_transfer_close(aTransfer: pointer); cdecl; external;

procedure ParseArticle(const aFrxName, aWsxName: string);
 var lParser: pointer; i: integer; lLine, lCol, lNr: longint; lPos: Position;
begin
 FileExam(EnvFileName+'.dct');
 FileExam(EnvFileName+'.frm');
 lParser:=mz_parse(PAnsiChar(MizFileName+ArticleExt),PAnsiChar(ArticleID),
                   PAnsiChar(ArticleExt),PAnsiChar(EnvFileName),
                   ord(LongLines),ord(AxiomsAllowed));
 if lParser = nil then RunError(2); { File not found, as reset did }
 for i:=0 to mz_parse_error_count(lParser)-1 do
  begin
   mz_parse_error(lParser,i,lLine,lCol,lNr);
   lPos.Line:=lLine;
   lPos.Col:=lCol;
   Error(lPos,lNr);
  end;
 if mz_parse_write(lParser,PAnsiChar(aFrxName),PAnsiChar(EnvFileName+'.idx'),
                   PAnsiChar(aWsxName),PAnsiChar(MizFileName),
                   PAnsiChar(ArticleID),PAnsiChar(MizFiles)) <> 0 then
  RunError(101); { Disk write error }
 mz_parse_close(lParser);
 gFormatsColl.LoadFormats(EnvFileName+'.frm');
 gFormatsBase:=gFormatsColl.Count;
 gFormatsColl.Done;
end;

procedure MSMArticle;
 var lMsm: pointer; i: integer; lLine, lCol, lNr: longint; lPos: Position;
begin
 lMsm:=mz_msm(PAnsiChar(MizFileName),PAnsiChar(EnvFileName+'.frm'));
 if lMsm = nil then RunError(2); { File not found, as reset did }
 for i:=0 to mz_msm_error_count(lMsm)-1 do
  begin
   mz_msm_error(lMsm,i,lLine,lCol,lNr);
   lPos.Line:=lLine;
   lPos.Col:=lCol;
   Error(lPos,lNr);
  end;
 mz_msm_close(lMsm);
end;

procedure Transfer(aExporter: byte);
 var lTransfer: pointer; i: integer; lLine, lCol, lNr, lX, lY: longint;
     lPos: Position;
begin
 FileExam(EnvFileName+'.frx');
 lTransfer:=mz_transfer(PAnsiChar(EnvFileName),PAnsiChar(MizFileName),aExporter);
 if lTransfer = nil then RunError(2); { File not found, as reset did }
 for i:=0 to mz_transfer_error_count(lTransfer)-1 do
  begin
   mz_transfer_error(lTransfer,i,lLine,lCol,lNr);
   lPos.Line:=lLine;
   lPos.Col:=lCol;
   Error(lPos,lNr);
  end;
 { The pragma tables, in the order of mz_transfer_pragma }
 for i:=0 to mz_transfer_pragma_count(lTransfer,0)-1 do
  begin mz_transfer_pragma(lTransfer,0,i,lX,lY); VerifyPragmaOn.InsertElem(lX) end;
 for i:=0 to mz_transfer_pragma_count(lTransfer,1)-1 do
  begin mz_transfer_pragma(lTransfer,1,i,lX,lY); VerifyPragmaOff.InsertElem(lX) end;
 for i:=0 to mz_transfer_pragma_count(lTransfer,2)-1 do
  begin mz_transfer_pragma(lTransfer,2,i,lX,lY); VerifyPragmaIntervals.Assign(lX,lY) end;
 for i:=0 to mz_transfer_pragma_count(lTransfer,3)-1 do
  begin mz_transfer_pragma(lTransfer,3,i,lX,lY); SchemePragmaOn.InsertElem(lX) end;
 for i:=0 to mz_transfer_pragma_count(lTransfer,4)-1 do
  begin mz_transfer_pragma(lTransfer,4,i,lX,lY); SchemePragmaOff.InsertElem(lX) end;
 for i:=0 to mz_transfer_pragma_count(lTransfer,5)-1 do
  begin mz_transfer_pragma(lTransfer,5,i,lX,lY); SchemePragmaIntervals.Assign(lX,lY) end;
 mz_transfer_close(lTransfer);
 gFormatsColl.LoadFormats(EnvFileName+'.frx');
end;

procedure TransferToAnalyzer;
begin
 Transfer(0);
end;

procedure TransferToExporter;
begin
 Transfer(1);
end;

end.

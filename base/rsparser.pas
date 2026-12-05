(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// The parser stage done in Rust (rust/mizar-parser, a line-by-line port of
// parser.pas, parseraddition.pas and syntax.pas): scanning, parsing with the
// verifier's block and item objects, and writing the results. The errors
// are reported here through errhan.Error, in the order the parser found
// them. The later stages read the article tree from the .wsx file.
// The other programs, which parse with their own block and item objects,
// still use the Pascal parser.

unit rsparser;

interface

// Does what InitScanning, InitWSMizarArticle, Parse, StoreFormats (to
// aFrxName, skipped if empty), gFormatsColl.Done, FinishScanning and
// Write_WSMizArticle (to aWsxName) did, and leaves _formats in the state
// they left it: gFormatsColl empty, gPriority loaded from the .frm file
// (the next stage relies on both).
procedure ParseArticle(const aFrxName, aWsxName: string);

implementation

uses mizenv,librenv,mconsole,errhan,_formats;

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
 gFormatsColl.Done;
end;

end.

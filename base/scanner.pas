(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

unit scanner;

interface

uses errhan,mobjects;

const
 MaxLineLength  = 80;
 MaxConstInt = 2147483647; {maximal signed 32-bit integer}

type
 ASCIIArr = array[chr(0)..chr(255)] of byte;

 LexemRec = record Kind: char; Nr: integer; end;

 TokenPtr = ^TokenObj;
 TokenObj = object(MStrObj)
     fLexem: LexemRec;
    constructor Init(aKind:char; aNr:integer; const aSpelling: string);
 end;

 TokensCollection = object(MSortedStrList)
     fFirstChar: array [chr(30)..chr(255)] of integer;
    constructor InitTokens;
    constructor LoadDct(const aDctFileName:string);
    procedure SaveDct(const aDctFileName:string);
    procedure SaveXDct(const aDctFileName:string);
    function CollectToken(const aLexem:LexemRec; const aSpelling:string): boolean;
 end;

 MTokenPtr = ^MTokenObj;
 MTokenObj = object(TokenObj)
     fPos: Position;
    constructor Init(aKind:char; aNr:integer; const aSpelling: string; const aPos: Position);
 end;

 // The scanner. The tokenising is done in Rust (rust/mizar-scanner, a
 // line-by-line port); this object keeps the interface the rest of Mizar
 // uses: the current token (fLexem, fStr, fPos), Allowed, read by the Rust
 // scanner at every GetToken, and fIdents, the identifiers met so far.
 MScannPtr = ^MScannObj;
 MScannObj = object(MTokenObj)
    Allowed: ASCIIArr;
     fIdents: TokensCollection;
     fScanner: pointer;

    constructor InitScanning(const aFileName,aDctFileName:string);
    destructor Done; virtual;

    procedure GetToken; virtual;
    // Only kept for the descendants that override it: the Rust scanner
    // consults Allowed, which is what this returns.
    function IsIdentifierLetter(ch: char): boolean; virtual;
 end;

implementation

    
uses
 mizenv,librenv,mconsole,xml_dict,xml_inout;

var DefaultAllowed:AsciiArr =
   (0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,1,2,2,2,2,2,2,2,2,2,0,0,0,0,0,0,
    0,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,0,0,0,0,1, {'_' allowed in identifiers by default!}
    0,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,
    0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0);


constructor TokenObj.Init(aKind:char; aNr:integer; const aSpelling: string);
begin
 fLexem.Kind:=aKind;
 fLexem.Nr:=aNr;
 fStr:=aSpelling;
end;

constructor TokensCollection.InitTokens;
begin
 Init(100);
end;

function TokensCollection.CollectToken(const aLexem:LexemRec; const aSpelling:string): boolean;
 var k:integer; lToken:TokenPtr;
begin lToken:=new(TokenPtr,Init(aLexem.Kind,aLexem.Nr,aSpelling));
 if Search(lToken,k)
  then
   begin CollectToken:=false;
    dispose(lToken,Done)
   end
  else
   begin CollectToken:=true;
    Insert(lToken)
   end
end;

constructor TokensCollection.LoadDct(const aDctFileName:string);
 var Dct: text;
     lKind,lDummy:AnsiChar; lNr: integer; lString: string;
     i: integer; c:char;
begin
 assign(Dct,aDctFileName+'.dct');
 reset(Dct);
 InitTokens;
 while not seekEof(Dct) do
  begin
    readln(Dct,lKind,lNr,lDummy,lString);
    Insert(new(TokenPtr,Init(char(lKind),lNr,lString)));
  end;
 close(Dct);
 for c:=chr(30) to chr(255) do
  fFirstChar[c]:=-1;
  for i:=0 to Count-1 do
  begin
   c:=TokenPtr(Items^[fIndex^[i]])^.fStr[1];
   if fFirstChar[c] = -1 then
    fFirstChar[c]:=i;
  end;
end;

procedure TokensCollection.SaveDct(const aDctFileName:string);
 var i: integer; DctFile: text;
begin
 assign(DctFile,aDctFileName+'.dct'); rewrite(DctFile);
 for i:=0 to Count-1 do
  with TokenPtr(Items^[i])^, fLexem do
   writeln(DctFile,AnsiChar(Kind),Nr,' ',fStr);
 close(DctFile);
end;

(* ##RNC:
## Local dictionary for an article.
## The symbol kinds still use very internal notation.
elSymbols =
 attribute atAid { xsd:string }?,
 element elSymbols {
   element elSymbol {
    attribute atKind { xsd:string },
    attribute atNr { xsd:integer },
    attribute atName { xsd:integer }
   }*
 }
*)
procedure TokensCollection.SaveXDct(const aDctFileName:string);
var
 lEnvFile: XMLOutStreamObj; i: integer;
begin
 lEnvFile.OpenFile(aDctFileName);
 with lEnvFile do
 begin
  Out_XElStart( XMLElemName[elSymbols]);
  Out_XAttr( XMLAttrName[atAid], ArticleID);
  Out_XQuotedAttr( XMLAttrName[atMizfiles], MizFiles);
  Out_XAttrEnd;
  for i:=0 to Count-1 do
   with TokenPtr(Items^[i])^, fLexem do
  begin
   Out_XElStart( XMLElemName[elSymbol]);
   Out_XQuotedAttr( XMLAttrName[atKind], Kind);
   Out_XIntAttr( XMLAttrName[atNr], Nr);
   Out_XQuotedAttr( XMLAttrName[atName], fStr);
   Out_XElEnd0;
   end;
  Out_XElEnd( XMLElemName[elSymbols]);
 end;
 lEnvFile.Done;
end;

constructor MTokenObj.Init(aKind:char; aNr:integer; const aSpelling: string; const aPos: Position);
begin
 fLexem.Kind:=aKind;
 fLexem.Nr:=aNr;
 fStr:=aSpelling;
 fPos:=aPos;
end;

{$linklib mizar_ffi}
{$linklib gcc_s}
{$linklib util}
{$linklib rt}
{$linklib pthread}
{$linklib m}
{$linklib dl}
{$linklib c}

// rust/mizar-scanner/src/ffi.rs
type
 MzToken = record
   Kind: byte;
   Nr, Line, Col: longint;
   Spelling: PAnsiChar;
   Len: longint;
 end;

function mz_scan_open(aSource, aDct: PAnsiChar; aLongLines: byte): pointer; cdecl; external;
procedure mz_scan_close(aScanner: pointer); cdecl; external;
procedure mz_scan_next(aScanner: pointer; aAllowed: pointer); cdecl; external;
procedure mz_scan_token(aScanner: pointer; var aToken: MzToken); cdecl; external;
function mz_scan_ident_count(aScanner: pointer): longint; cdecl; external;
procedure mz_scan_ident(aScanner: pointer; aIndex: longint; var aToken: MzToken); cdecl; external;

// Copies the current token and the identifiers met since the last call.
procedure ReadScanner(var aScan: MScannObj);
 var lToken: MzToken; s: string;
begin
 with aScan do
 begin
  mz_scan_token(fScanner,lToken);
  fLexem.Kind:=char(lToken.Kind);
  fLexem.Nr:=lToken.Nr;
  SetString(fStr,lToken.Spelling,lToken.Len);
  fPos.Line:=lToken.Line;
  fPos.Col:=lToken.Col;
  while fIdents.Count < mz_scan_ident_count(fScanner) do
   begin
    mz_scan_ident(fScanner,fIdents.Count,lToken);
    SetString(s,lToken.Spelling,lToken.Len);
    fIdents.Insert(new(TokenPtr,Init(char(lToken.Kind),lToken.Nr,s)));
   end;
 end;
end;

constructor MScannObj.InitScanning(const aFileName,aDctFileName:string);
begin
 Allowed:=DefaultAllowed;
 fIdents.Init(100);
 fScanner:=mz_scan_open(PAnsiChar(aFileName),PAnsiChar(aDctFileName+'.dct'),ord(LongLines));
 if fScanner = nil then RunError(2); { File not found, as reset did }
 ReadScanner(self);
end;

destructor MScannObj.Done;
begin
 mz_scan_close(fScanner);
 fIdents.Done;
 inherited Done;
end;

procedure MScannObj.GetToken;
begin
 mz_scan_next(fScanner,@Allowed);
 ReadScanner(self);
end;

function MScannObj.IsIdentifierLetter(ch: char): boolean;
begin
 IsIdentifierLetter:=Allowed[ch]<>0;
end;

end.

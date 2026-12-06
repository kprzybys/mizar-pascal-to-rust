(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// Characterization driver for the transfer stage (trans2analyzer): does
// what the verifier does up to Transfer2Analyzer (kernel/verfinit.pas),
// with the Pascal code, and stops; with TRANSDRV_EXPORTER=1 in the
// environment, Transfer2Exporter instead, as the exporter does
// (kernel/extunit.pas).
//   transdrv article   (after makeenv: article.dct, .prf, .frm in place)
// Writes article.wsx, .frx, .idx, .msx, .par, .ref, .err and article.prg:
// the state the stage leaves in memory to the next ones, the pragma tables
// of pragmas.pas and the formats collection (stored like a .frx file).

program TransDrv;

uses sysutils,mizenv,mconsole,errhan,mobjects,_formats,parser,mscanner,
     parseraddition,wsmarticle,first_identification,trans2analyzer,pragmas;

procedure DumpNatSet(var f: text; const aName: string; var aSet: NatSet);
 var i: integer;
begin
 write(f,aName,' ',aSet.Count,':');
 for i:=0 to aSet.Count-1 do write(f,' ',aSet.Items^[i].X,',',aSet.Items^[i].Y);
 writeln(f);
end;

var lPrg: text;
begin
 GetArticleName;
 GetEnvironName;
 GetOptions;
 OpenErrors(MizFileName);
 FileExam(EnvFileName+'.dct');
 InitScanning(MizFileName+ArticleExt,EnvFileName);
 InitWSMizarArticle;
 Parse;
 gFormatsColl.StoreFormats(EnvFileName+'.frx');
 gFormatsColl.Done;
 FinishScanning;
 Write_WSMizArticle(gWSTextProper,EnvFileName+'.wsx');
 MSMAnalyzer;
 if GetEnvironmentVariable('TRANSDRV_EXPORTER') = '1' then Transfer2Exporter
 else Transfer2Analyzer;
 assign(lPrg,EnvFileName+'.prg');
 rewrite(lPrg);
 writeln(lPrg,'ProofPragma ',ProofPragma);
 DumpNatSet(lPrg,'VerifyPragmaOn',VerifyPragmaOn);
 DumpNatSet(lPrg,'VerifyPragmaOff',VerifyPragmaOff);
 DumpNatSet(lPrg,'VerifyPragmaIntervals',VerifyPragmaIntervals);
 DumpNatSet(lPrg,'SchemePragmaOn',SchemePragmaOn);
 DumpNatSet(lPrg,'SchemePragmaOff',SchemePragmaOff);
 DumpNatSet(lPrg,'SchemePragmaIntervals',SchemePragmaIntervals);
 close(lPrg);
 gFormatsColl.StoreFormats(EnvFileName+'.ufr');
 CloseErrors;
end.

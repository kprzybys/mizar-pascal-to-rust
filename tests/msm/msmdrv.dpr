(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// Characterization driver for the MSM stage (first identification): does
// what the verifier's parsing and MSM phases do (kernel/verfinit.pas),
// with the Pascal parser, and stops.
//   msmdrv article   (after makeenv: article.dct, .prf, .frm in place)
// Writes article.wsx, .frx, .idx, .msx, .err, article.rwx: the .wsx file
// read back and written again (Read_WSMizArticle, as MSMAnalyzer reads it),
// and article.ufr: the formats collection the MSM stage leaves to the next
// one (in memory in the verifier), stored like a .frx file.

program MsmDrv;

uses mizenv,mconsole,errhan,_formats,parser,mscanner,parseraddition,wsmarticle,
     first_identification;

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
 Write_WSMizArticle(Read_WSMizArticle(EnvFileName+'.wsx'),EnvFileName+'.rwx');
 MSMAnalyzer;
 gFormatsColl.StoreFormats(EnvFileName+'.ufr');
 CloseErrors;
end.

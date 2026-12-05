(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// Characterization driver for the parser stage: does what the verifier's
// parsing phase does (kernel/verfinit.pas) and stops.
//   parsdrv article   (after makeenv: article.dct, .prf, .frm in place)
// Writes article.wsx, .frx, .idx and .err.

program ParsDrv;

uses mizenv,mconsole,errhan,_formats,parser,mscanner,parseraddition,wsmarticle;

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
 CloseErrors;
end.

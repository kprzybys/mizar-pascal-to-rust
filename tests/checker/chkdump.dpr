(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// Characterization driver for the checker stage's preparator, see
// chkdumpp.pas. Used like the verifier:
//   chkdump [-q] article   (after makeenv), writes article.cdm and .err
// Built from the repository root, after `make rust`, with
//   fpc -Sdg -FE<dir> -FU<dir> -Flrust/target/release -Fubase -Fukernel
//       -Fulibtools -Futests/checker tests/checker/chkdump.dpr

{$IFDEF WIN32}
{$APPTYPE CONSOLE}
{$ENDIF}
program ChkDump_;

uses verfinit,prepobj,mizprep,chkdumpp;

begin
 ReviewArticle('Checker stage dump',ChkDump,new(DumpPBlockPtr,Init(blMain)));
end.

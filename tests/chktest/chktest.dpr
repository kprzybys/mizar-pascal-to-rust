(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// Checker golden master tool, see chkprep.pas. Used like the verifier:
//   chktest [-q] article   (after makeenv), writes article.chk
// Built from the repository root, after `make rust`, with
//   fpc -Sdg -FE<dir> -FU<dir> -Flrust/target/release -Fubase -Fukernel
//       -Fulibtools -Futests/chktest tests/chktest/chktest.dpr

{$IFDEF WIN32}
{$APPTYPE CONSOLE}
{$ENDIF}
program ChkTest_;

uses verfinit,prepobj,mizprep,chkprep;

begin
 ReviewArticle('Checker golden master',ChkTest,new(ChkPBlockPtr,Init(blMain)));
end.

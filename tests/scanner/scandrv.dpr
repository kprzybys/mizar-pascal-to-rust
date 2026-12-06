(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// Characterization driver for base/scanner.pas and base/mscanner.pas.
//   scandrv [-l] article   (with article.dct and article.prf in place)
// Scans article.miz the way the parser does (InitScanning, ReadToken until
// EOT, FinishScanning, which writes article.idx) and prints, one per line:
//   T kind nr line col spelling   every token, kind as its ordinal
//   E line col nr                 every error reported through errhan

program ScanDrv;

uses mizenv,mconsole,errhan,mscanner;

procedure PrintError(Pos:Position; ErrNr:integer);
begin
 writeln('E ',Pos.Line,' ',Pos.Col,' ',ErrNr);
end;

begin
 GetArticleName;
 GetEnvironName;
 GetOptions;
 PutError:=PrintError;
 InitScanning(MizFileName+ArticleExt,EnvFileName);
 repeat
  ReadToken;
  writeln('T ',ord(CurWord.Kind),' ',CurWord.Nr,' ',CurPos.Line,' ',CurPos.Col,' ',
          CurWord.Spelling);
 until CurWord.Kind = EOT;
 FinishScanning;
end.

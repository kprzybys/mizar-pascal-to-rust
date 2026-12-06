(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

// The checker stage done in Rust (rust/mizar-kernel, a line-by-line port
// of the preparator, prephan.pas, prepobj.pas, stdprep.pas, mizprep.pas,
// propcoll.pas, schemes.pas and justhan.pas, and of the checker,
// checker.pas, prechecker.pas, equalizer.pas, polynom.pas and
// unifier.pas): reads MizFileName.ref, the environment and MizFileName.xml
// and checks every inference. The errors are reported here through
// errhan.Error, in the order they were found, where the preparator showed
// its progress (DisplayLine) and at the end; a run-time error of the
// checker ends the program here as errhan's OverflowError, Mizassert and
// RunTimeError do, and any other failure of the Rust code as
// RunError(216). The files the Pascal examined with FileExam are examined
// here.
// The other programs that check (relprem, chkrprem, relinfer, reliters,
// with their own ChkInference and block objects) still use the Pascal
// preparator and checker.

unit rschecker;

interface

// Does what ChkInference:=ClassicalChecker,
// gPrBlockPtr:=new(MizPBlockPtr,Init(blMain)), its InitPrepData and
// Prepare did in the verifier, and leaves CurPos as they left it. Call
// after AnalyzeArticle (or with the .xml of an earlier run, option -c).
procedure CheckArticle;

implementation

uses mobjects,mizenv,mconsole,errhan,pragmas;

// rust/mizar-kernel/src/ffi.rs
type
 ErrorCb = procedure(aLine, aCol, aNr: longint); cdecl;
 DisplayCb = procedure(aLine, aCol: longint); cdecl;
 CrashCb = procedure(aCode, aNr, aLine, aCol: longint); cdecl;

function mz_check(aEnvFileName, aMizFileName: PAnsiChar; var aLine, aCol: longint;
                  aStopOnError, aSwitchOffUnifier: byte;
                  aVerify: PLongint; aVerifyCount: longint;
                  aScheme: PLongint; aSchemeCount: longint;
                  aErrorCb: ErrorCb; aDisplayCb: DisplayCb;
                  aCrashCb: CrashCb): longint; cdecl; external;

procedure ReportError(aLine, aCol, aNr: longint); cdecl;
 var lPos: Position;
begin
 lPos.Line:=aLine;
 lPos.Col:=aCol;
 Error(lPos,aNr);
end;

procedure Display(aLine, aCol: longint); cdecl;
begin
 CurPos.Line:=aLine;
 CurPos.Col:=aCol;
 DisplayLine(CurPos.Line,ErrorNbr);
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

type Intervals = array of longint;

// The pairs (X, Y) of a pragma table, one after another
function Pairs(const aTable: NatFunc): Intervals;
 var i: integer;
begin
 { one more, so that the first element exists when there are none }
 Result:=nil;
 SetLength(Result,2*aTable.Count+1);
 for i:=0 to aTable.Count-1 do
  begin
   Result[2*i]:=aTable.Items^[i].X;
   Result[2*i+1]:=aTable.Items^[i].Y;
  end;
end;

procedure CheckArticle;
 var lLine, lCol: longint; lVerify, lScheme: Intervals;
begin
 { Load_EnvConstructors }
 FileExam(EnvFileName+'.ere');
 FileExam(EnvFileName+'.atr');
 FileExam(EnvFileName+'.ecl');
 lVerify:=Pairs(VerifyPragmaIntervals);
 lScheme:=Pairs(SchemePragmaIntervals);
 lLine:=CurPos.Line;
 lCol:=CurPos.Col;
 if mz_check(PAnsiChar(EnvFileName),PAnsiChar(MizFileName),lLine,lCol,
             ord(StopOnError),ord(SwitchOffUnifier),
             @lVerify[0],VerifyPragmaIntervals.Count,
             @lScheme[0],SchemePragmaIntervals.Count,
             @ReportError,@Display,@Crash) <> 0 then
  RunError(2); { File not found, as reset did }
 CurPos.Line:=lLine;
 CurPos.Col:=lCol;
end;

end.

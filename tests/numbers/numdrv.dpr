(* Characterization driver for base/numbers.pas.
   Reads one call per line from standard input and writes its result, one
   line per call, to standard output:

     OP arg ...

   Integers are written as strings, a Rational as two tokens (Num Den),
   an RComplex as four (Re.Num Re.Den Im.Num Im.Den); booleans as
   true/false. IsEqWithInt, IntToComplex and CompareInt take integers. *)
program numdrv;

uses sysutils, numbers;

var
  gTok: array of string;
  gPos: integer;

procedure Split(const aLine: string);
var i, s: integer;
begin
  SetLength(gTok, 0);
  i := 1;
  while i <= length(aLine) do
  begin
    while (i <= length(aLine)) and (aLine[i] = ' ') do inc(i);
    s := i;
    while (i <= length(aLine)) and (aLine[i] <> ' ') do inc(i);
    if i > s then
    begin
      SetLength(gTok, length(gTok) + 1);
      gTok[high(gTok)] := copy(aLine, s, i - s);
    end;
  end;
  gPos := 1;
end;

function S: string;
begin
  if gPos > high(gTok) then
  begin
    writeln(stderr, 'numdrv: missing argument');
    halt(2);
  end;
  S := gTok[gPos];
  inc(gPos);
end;

function I: longint;
begin
  I := StrToInt(S);
end;

function R: Rational;
begin
  R.Num := S;
  R.Den := S;
end;

function C: RComplex;
begin
  C.Re := R;
  C.Im := R;
end;

function B(aValue: boolean): string;
begin
  if aValue then B := 'true' else B := 'false';
end;

function RS(const aValue: Rational): string;
begin
  RS := aValue.Num + ' ' + aValue.Den;
end;

function CS(const aValue: RComplex): string;
begin
  CS := RS(aValue.Re) + ' ' + RS(aValue.Im);
end;

function Call(const aOp: string): string;
var lR: Rational; x1, x2: string; lC1, lC2: RComplex; lR1, lR2: Rational;
begin
  if aOp = 'Add' then begin x1 := S; x2 := S; Call := Add(x1, x2); end
  else
  if aOp = 'Sub' then begin x1 := S; x2 := S; Call := Sub(x1, x2); end
  else
  if aOp = 'Mul' then begin x1 := S; x2 := S; Call := Mul(x1, x2); end
  else
  if aOp = 'Diva' then begin x1 := S; x2 := S; Call := Diva(x1, x2); end
  else
  if aOp = '_Div' then begin x1 := S; x2 := S; Call := _Div(x1, x2); end
  else
  if aOp = '_Mod' then begin x1 := S; x2 := S; Call := _Mod(x1, x2); end
  else
  if aOp = 'GCD' then begin x1 := S; x2 := S; Call := GCD(x1, x2); end
  else
  if aOp = 'LCM' then begin x1 := S; x2 := S; Call := LCM(x1, x2); end
  else
  if aOp = 'Abs' then Call := Abs(S)
  else
  if aOp = 'IsPrime' then Call := B(IsPrime(S))
  else
  if aOp = 'Divides' then begin x1 := S; x2 := S; Call := B(Divides(x1, x2)); end
  else
  if aOp = 'RationalReduce' then begin lR := R; RationalReduce(lR); Call := RS(lR); end
  else
  if aOp = 'RationalAdd' then begin lR1 := R; lR2 := R; Call := RS(RationalAdd(lR1, lR2)); end
  else
  if aOp = 'RationalSub' then begin lR1 := R; lR2 := R; Call := RS(RationalSub(lR1, lR2)); end
  else
  if aOp = 'RationalNeg' then Call := RS(RationalNeg(R))
  else
  if aOp = 'RationalMult' then begin lR1 := R; lR2 := R; Call := RS(RationalMult(lR1, lR2)); end
  else
  if aOp = 'RationalInv' then Call := RS(RationalInv(R))
  else
  if aOp = 'RationalDiv' then begin lR1 := R; lR2 := R; Call := RS(RationalDiv(lR1, lR2)); end
  else
  if aOp = 'RationalEq' then begin lR1 := R; lR2 := R; Call := B(RationalEq(lR1, lR2)); end
  else
  if aOp = 'RationalLE' then begin lR1 := R; lR2 := R; Call := B(RationalLE(lR1, lR2)); end
  else
  if aOp = 'RationalGT' then begin lR1 := R; lR2 := R; Call := B(RationalGT(lR1, lR2)); end
  else
  if aOp = 'IsIntegerNumber' then Call := B(IsIntegerNumber(C))
  else
  if aOp = 'IsNaturalNumber' then Call := B(IsNaturalNumber(C))
  else
  if aOp = 'IsPrimeNumber' then Call := B(IsPrimeNumber(C))
  else
  if aOp = 'AreEqComplex' then begin lC1 := C; lC2 := C; Call := B(AreEqComplex(lC1, lC2)); end
  else
  if aOp = 'IsEqWithInt' then begin lC1 := C; Call := B(IsEqWithInt(lC1, I)); end
  else
  if aOp = 'IsRationalLE' then begin lC1 := C; lC2 := C; Call := B(IsRationalLE(lC1, lC2)); end
  else
  if aOp = 'IsRationalGT' then begin lC1 := C; lC2 := C; Call := B(IsRationalGT(lC1, lC2)); end
  else
  if aOp = 'IntToComplex' then Call := CS(IntToComplex(I))
  else
  if aOp = 'ComplexAdd' then begin lC1 := C; lC2 := C; Call := CS(ComplexAdd(lC1, lC2)); end
  else
  if aOp = 'ComplexSub' then begin lC1 := C; lC2 := C; Call := CS(ComplexSub(lC1, lC2)); end
  else
  if aOp = 'ComplexNeg' then Call := CS(ComplexNeg(C))
  else
  if aOp = 'ComplexMult' then begin lC1 := C; lC2 := C; Call := CS(ComplexMult(lC1, lC2)); end
  else
  if aOp = 'ComplexInv' then Call := CS(ComplexInv(C))
  else
  if aOp = 'ComplexDiv' then begin lC1 := C; lC2 := C; Call := CS(ComplexDiv(lC1, lC2)); end
  else
  if aOp = 'ComplexNorm' then Call := RS(ComplexNorm(C))
  else
  if aOp = 'CompareInt' then begin x1 := S; x2 := S; Call := IntToStr(CompareInt(StrToInt(x1), StrToInt(x2))); end
  else
  if aOp = 'CompareIntStr' then begin x1 := S; x2 := S; Call := IntToStr(CompareIntStr(x1, x2)); end
  else
  if aOp = 'CompareComplex' then begin lC1 := C; lC2 := C; Call := IntToStr(CompareComplex(lC1, lC2)); end
  else
    begin
      writeln(stderr, 'numdrv: unknown operation ', aOp);
      halt(2);
    end;
  if gPos <= high(gTok) then
  begin
    writeln(stderr, 'numdrv: too many arguments for ', aOp);
    halt(2);
  end;
end;

var lLine: string;
begin
  while not eof(input) do
  begin
    readln(lLine);
    Split(lLine);
    if length(gTok) = 0 then continue;
    writeln(Call(gTok[0]));
  end;
end.

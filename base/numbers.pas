(******************************************************************************
   This file is part of the Mizar system.
   Copyright (c) Association of Mizar Users.
   License terms: GNU General Public License Version 3 or any later version.
******************************************************************************)

unit numbers;

// This unit provides basic arithmetic operations on arbitrarily long
// signed integers (represented as strings with or without a leading '-')
// and rational complex numbers.
// The computation is done in Rust (rust/mizar-numbers, a line-by-line port
// of the former Pascal implementation); this unit only converts the
// arguments and results. Programs using it link rust/target/release
// (fpc -Fl<that directory>), which `make` builds first.
// *Note1: All _XXX functions presuppose that arguments are positive.
// *Note2: There''s no check whether the parameters contain only digits and '-'.
   
interface

function Add(a,b: string): string;
function Sub(a,b: string): string;
function Mul(a,b: string): string;
function Diva(a,b: string): string; // *Note: divides absolute values and preserves the sign of the division
function _Div(a,b: string): string;
function _Mod(a,b: string): string;
function GCD(a,b: string): string; // *Note: always returns a positive value
function LCM(a,b: string): string; // *Note: always returns a positive value
function Abs(a :string ): string;
function IsPrime(a: string): boolean;
function Divides(a,b: string): boolean;

type
   Rational = record Num,Den : string end;
   RComplex = record  Re,Im: Rational end;

const
   RZero:Rational = (Num:'0'; Den:'1');
   ROne:Rational  = (Num:'1'; Den:'1');
   CZero: RComplex     = (Re:(Num:'0'; Den:'1'); Im:(Num:'0'; Den:'1'));
   COne: RComplex      = (Re:(Num:'1'; Den:'1'); Im:(Num:'0'; Den:'1'));
   CMinusOne: RComplex = (Re:(Num:'-1'; Den:'1'); Im:(Num:'0'; Den:'1'));
   CImUnit: RComplex   = (Re:(Num:'0'; Den:'1'); Im:(Num:'1'; Den:'1'));

procedure RationalReduce(var r: Rational);
function RationalAdd(const r1,r2: Rational): Rational;
function RationalSub(const r1,r2: Rational): Rational;
function RationalNeg(const r1: Rational): Rational;
function RationalMult(const r1,r2: Rational): Rational;
function RationalInv(const r: Rational): Rational;
function RationalDiv(const r1,r2: Rational): Rational;
function RationalEq(const r1,r2: Rational): boolean;
function RationalLE(const r1,r2: Rational): boolean;
function RationalGT(const r1,r2: Rational): boolean;

function IsIntegerNumber(const z: RComplex): boolean;
function IsNaturalNumber(const z: RComplex): boolean;
function IsPrimeNumber(const z: RComplex): boolean;

function AreEqComplex(const z1,z2: RComplex): boolean;
function IsEqWithInt(const z: RComplex; n: longint): boolean;
function IsRationalLE(const z1,z2 : RComplex): boolean;
function IsRationalGT(const z1,z2 : RComplex): boolean;

function IntToComplex(x: integer): RComplex;
function ComplexAdd (const z1,z2: RComplex): RComplex;
function ComplexSub(const z1,z2: RComplex): RComplex;
function ComplexNeg (const z: RComplex): RComplex;
function ComplexMult(const z1,z2: RComplex): RComplex;
function ComplexInv(const z: RComplex): RComplex;
function ComplexDiv(const z1,z2: RComplex): RComplex;
function ComplexNorm(const z: RComplex): Rational;

function CompareInt(X1,X2: Longint): Integer;
function CompareIntStr(X1,X2: String): Integer;
function CompareComplex(const z1,z2: RComplex): Integer;

implementation

uses mizenv
{$IFDEF CH_REPORT},req_info,prephan,builtin{$ENDIF}
{$IFDEF MDEBUG},info{$ENDIF};

// Rust static library and the system libraries it needs
// (cargo rustc -- --print native-static-libs).
{$linklib mizar_numbers}
{$linklib gcc_s}
{$linklib util}
{$linklib rt}
{$linklib pthread}
{$linklib m}
{$linklib dl}
{$linklib c}

// rust/mizar-numbers/src/ffi.rs
type
  MzRational = record Num, Den: PChar end;
  MzComplex = record Re, Im: MzRational end;
  PMzRational = ^MzRational;
  PMzComplex = ^MzComplex;

procedure mz_num_free(p: PChar); cdecl; external;
function mz_num_add(a, b: PChar): PChar; cdecl; external;
function mz_num_sub(a, b: PChar): PChar; cdecl; external;
function mz_num_mul(a, b: PChar): PChar; cdecl; external;
function mz_num_diva(a, b: PChar): PChar; cdecl; external;
function mz_num_div_pos(a, b: PChar): PChar; cdecl; external;
function mz_num_mod_pos(a, b: PChar): PChar; cdecl; external;
function mz_num_gcd(a, b: PChar): PChar; cdecl; external;
function mz_num_lcm(a, b: PChar): PChar; cdecl; external;
function mz_num_abs(a: PChar): PChar; cdecl; external;
function mz_num_is_prime(a: PChar): byte; cdecl; external;
function mz_num_divides(a, b: PChar): byte; cdecl; external;
function mz_num_compare_int_str(a, b: PChar): longint; cdecl; external;
function mz_num_compare_int(x1, x2: longint): longint; cdecl; external;
procedure mz_num_rational_reduce(r, res: PMzRational); cdecl; external;
procedure mz_num_rational_add(r1, r2, res: PMzRational); cdecl; external;
procedure mz_num_rational_sub(r1, r2, res: PMzRational); cdecl; external;
procedure mz_num_rational_mult(r1, r2, res: PMzRational); cdecl; external;
procedure mz_num_rational_div(r1, r2, res: PMzRational); cdecl; external;
procedure mz_num_rational_neg(r, res: PMzRational); cdecl; external;
procedure mz_num_rational_inv(r, res: PMzRational); cdecl; external;
function mz_num_rational_eq(r1, r2: PMzRational): byte; cdecl; external;
function mz_num_rational_le(r1, r2: PMzRational): byte; cdecl; external;
function mz_num_rational_gt(r1, r2: PMzRational): byte; cdecl; external;
function mz_num_is_integer_number(z: PMzComplex): byte; cdecl; external;
function mz_num_is_natural_number(z: PMzComplex): byte; cdecl; external;
function mz_num_is_prime_number(z: PMzComplex): byte; cdecl; external;
function mz_num_are_eq_complex(z1, z2: PMzComplex): byte; cdecl; external;
function mz_num_is_rational_le(z1, z2: PMzComplex): byte; cdecl; external;
function mz_num_is_rational_gt(z1, z2: PMzComplex): byte; cdecl; external;
function mz_num_is_eq_with_int(z: PMzComplex; n: longint): byte; cdecl; external;
function mz_num_compare_complex(z1, z2: PMzComplex): longint; cdecl; external;
procedure mz_num_int_to_complex(x: longint; res: PMzComplex); cdecl; external;
procedure mz_num_complex_add(z1, z2, res: PMzComplex); cdecl; external;
procedure mz_num_complex_sub(z1, z2, res: PMzComplex); cdecl; external;
procedure mz_num_complex_mult(z1, z2, res: PMzComplex); cdecl; external;
procedure mz_num_complex_div(z1, z2, res: PMzComplex); cdecl; external;
procedure mz_num_complex_neg(z, res: PMzComplex); cdecl; external;
procedure mz_num_complex_norm(z: PMzComplex; res: PMzRational); cdecl; external;

// Copies a string returned by Rust and releases it there.
function Take(p: PChar): string;
begin
 Take := p;
 mz_num_free(p);
end;

// The arguments are only borrowed: the records point into the Pascal
// strings, which must outlive the call.
function InR(const r: Rational): MzRational;
begin
 InR.Num := PChar(r.Num);
 InR.Den := PChar(r.Den);
end;

function InC(const z: RComplex): MzComplex;
begin
 InC.Re := InR(z.Re);
 InC.Im := InR(z.Im);
end;

function TakeR(var r: MzRational): Rational;
begin
 TakeR.Num := Take(r.Num);
 TakeR.Den := Take(r.Den);
end;

function TakeC(var z: MzComplex): RComplex;
begin
 TakeC.Re := TakeR(z.Re);
 TakeC.Im := TakeR(z.Im);
end;

function Add(a,b: string): string;
begin Add := Take(mz_num_add(PChar(a), PChar(b))); end;

function Sub(a,b: string): string;
begin Sub := Take(mz_num_sub(PChar(a), PChar(b))); end;

function Mul(a,b: string): string;
begin Mul := Take(mz_num_mul(PChar(a), PChar(b))); end;

function Diva(a,b: string): string;
begin Diva := Take(mz_num_diva(PChar(a), PChar(b))); end;

function _Div(a,b: string): string;
begin _Div := Take(mz_num_div_pos(PChar(a), PChar(b))); end;

function _Mod(a,b: string): string;
begin _Mod := Take(mz_num_mod_pos(PChar(a), PChar(b))); end;

function GCD(a,b: string): string;
begin GCD := Take(mz_num_gcd(PChar(a), PChar(b))); end;

function LCM(a,b: string): string;
begin LCM := Take(mz_num_lcm(PChar(a), PChar(b))); end;

function Abs(a: string): string;
begin Abs := Take(mz_num_abs(PChar(a))); end;

function IsPrime(a: string): boolean;
begin IsPrime := mz_num_is_prime(PChar(a)) <> 0; end;

function Divides(a,b: string): boolean;
begin Divides := mz_num_divides(PChar(a), PChar(b)) <> 0; end;

procedure RationalReduce(var r: Rational);
var lIn, lOut: MzRational;
begin
 lIn := InR(r);
 mz_num_rational_reduce(@lIn, @lOut);
 r := TakeR(lOut);
end;

function RationalAdd(const r1,r2: Rational): Rational;
var l1, l2, lOut: MzRational;
begin
 l1 := InR(r1); l2 := InR(r2);
 mz_num_rational_add(@l1, @l2, @lOut);
 RationalAdd := TakeR(lOut);
end;

function RationalSub(const r1,r2: Rational): Rational;
var l1, l2, lOut: MzRational;
begin
 l1 := InR(r1); l2 := InR(r2);
 mz_num_rational_sub(@l1, @l2, @lOut);
 RationalSub := TakeR(lOut);
end;

function RationalNeg(const r1: Rational): Rational;
var l1, lOut: MzRational;
begin
 l1 := InR(r1);
 mz_num_rational_neg(@l1, @lOut);
 RationalNeg := TakeR(lOut);
end;

function RationalMult(const r1,r2: Rational): Rational;
var l1, l2, lOut: MzRational;
begin
 l1 := InR(r1); l2 := InR(r2);
 mz_num_rational_mult(@l1, @l2, @lOut);
 RationalMult := TakeR(lOut);
end;

function RationalInv(const r: Rational): Rational;
var l1, lOut: MzRational;
begin
 l1 := InR(r);
 mz_num_rational_inv(@l1, @lOut);
 RationalInv := TakeR(lOut);
end;

function RationalDiv(const r1,r2: Rational): Rational;
var l1, l2, lOut: MzRational;
begin
 l1 := InR(r1); l2 := InR(r2);
 mz_num_rational_div(@l1, @l2, @lOut);
 RationalDiv := TakeR(lOut);
end;

function RationalEq(const r1,r2: Rational): boolean;
var l1, l2: MzRational;
begin
 l1 := InR(r1); l2 := InR(r2);
 RationalEq := mz_num_rational_eq(@l1, @l2) <> 0;
end;

function RationalLE(const r1,r2: Rational): boolean;
var l1, l2: MzRational;
begin
 l1 := InR(r1); l2 := InR(r2);
 RationalLE := mz_num_rational_le(@l1, @l2) <> 0;
end;

function RationalGT(const r1,r2: Rational): boolean;
var l1, l2: MzRational;
begin
 l1 := InR(r1); l2 := InR(r2);
 RationalGT := mz_num_rational_gt(@l1, @l2) <> 0;
end;

function IsIntegerNumber(const z: RComplex): boolean;
var l: MzComplex;
begin
 l := InC(z);
 IsIntegerNumber := mz_num_is_integer_number(@l) <> 0;
end;

function IsNaturalNumber(const z: RComplex): boolean;
var l: MzComplex;
begin
 l := InC(z);
 IsNaturalNumber := mz_num_is_natural_number(@l) <> 0;
end;

function IsPrimeNumber(const z: RComplex): boolean;
var l: MzComplex;
begin
 l := InC(z);
 IsPrimeNumber := mz_num_is_prime_number(@l) <> 0;
end;

function AreEqComplex(const z1,z2: RComplex): boolean;
var l1, l2: MzComplex;
begin
 l1 := InC(z1); l2 := InC(z2);
 AreEqComplex := mz_num_are_eq_complex(@l1, @l2) <> 0;
end;

function IsEqWithInt(const z: RComplex; n: longint): boolean;
var l: MzComplex;
begin
 l := InC(z);
 IsEqWithInt := mz_num_is_eq_with_int(@l, n) <> 0;
end;

function IsRationalLE(const z1,z2 : RComplex): boolean;
var l1, l2: MzComplex;
begin
 l1 := InC(z1); l2 := InC(z2);
 IsRationalLE := mz_num_is_rational_le(@l1, @l2) <> 0;
end;

function IsRationalGT(const z1,z2 : RComplex): boolean;
var l1, l2: MzComplex;
begin
 l1 := InC(z1); l2 := InC(z2);
 IsRationalGT := mz_num_is_rational_gt(@l1, @l2) <> 0;
end;

function IntToComplex(x: integer): RComplex;
var lOut: MzComplex;
begin
 mz_num_int_to_complex(x, @lOut);
 IntToComplex := TakeC(lOut);
end;

function ComplexAdd(const z1,z2 : RComplex): RComplex;
var l1, l2, lOut: MzComplex; lRes: RComplex;
begin
 l1 := InC(z1); l2 := InC(z2);
 mz_num_complex_add(@l1, @l2, @lOut);
 lRes := TakeC(lOut);
{$IFDEF CH_REPORT}
 CHReport.Out_NumReq3(rqRealAdd, z1, z2, lRes);
{$ENDIF}
 ComplexAdd := lRes;
end;

function ComplexSub(const z1,z2: RComplex): RComplex;
var l1, l2, lOut: MzComplex; lRes: RComplex;
begin
 l1 := InC(z1); l2 := InC(z2);
 mz_num_complex_sub(@l1, @l2, @lOut);
 lRes := TakeC(lOut);
{$IFDEF CH_REPORT}
 CHReport.Out_NumReq3(rqRealDiff, z1, z2, lRes);
{$ENDIF}
 ComplexSub := lRes;
end;

function ComplexNeg(const z: RComplex): RComplex;
var l, lOut: MzComplex; lRes: RComplex;
begin
 l := InC(z);
 mz_num_complex_neg(@l, @lOut);
 lRes := TakeC(lOut);
{$IFDEF CH_REPORT}
 CHReport.Out_NumReq2(rqRealNeg, z, lRes);
{$ENDIF}
 ComplexNeg := lRes;
end;

// The former Pascal code reported a product by -1 as a negation; the
// report keeps doing so, the result comes from Rust either way.
function ComplexMult(const z1,z2 : RComplex): RComplex;
var l1, l2, lOut: MzComplex; lRes: RComplex;
begin
{$IFDEF CH_REPORT}
 if IsEqWithInt(z1, -1) then begin ComplexMult := ComplexNeg(z2); exit end;
 if IsEqWithInt(z2, -1) then begin ComplexMult := ComplexNeg(z1); exit end;
{$ENDIF}
 l1 := InC(z1); l2 := InC(z2);
 mz_num_complex_mult(@l1, @l2, @lOut);
 lRes := TakeC(lOut);
{$IFDEF CH_REPORT}
 CHReport.Out_NumReq3(rqRealMult, z1, z2, lRes);
{$ENDIF}
 ComplexMult := lRes;
end;

function ComplexDiv(const z1,z2: RComplex) : RComplex;
var l1, l2, lOut: MzComplex; lRes: RComplex;
begin
 l1 := InC(z1); l2 := InC(z2);
 mz_num_complex_div(@l1, @l2, @lOut);
 lRes := TakeC(lOut);
{$IFDEF CH_REPORT}
 // as before: division by zero (result 0) is not reported
 if ComplexNorm(z2).Num <> '0' then
  CHReport.Out_NumReq3(rqRealDiv, z1, z2, lRes);
{$ENDIF}
 ComplexDiv := lRes;
end;

function ComplexInv(const z: RComplex): RComplex;
begin
 ComplexInv := ComplexDiv(COne, z);
end;

function ComplexNorm(const z: RComplex): Rational;
var l: MzComplex; lOut: MzRational;
begin
 l := InC(z);
 mz_num_complex_norm(@l, @lOut);
 ComplexNorm := TakeR(lOut);
end;

function CompareInt(X1, X2: Longint): Integer;
begin CompareInt := mz_num_compare_int(X1, X2); end;

function CompareIntStr(X1, X2: String): Integer;
begin CompareIntStr := mz_num_compare_int_str(PChar(X1), PChar(X2)); end;

function CompareComplex(const z1,z2: RComplex): Integer;
var l1, l2: MzComplex;
begin
 l1 := InC(z1); l2 := InC(z2);
 CompareComplex := mz_num_compare_complex(@l1, @l2);
end;

end.

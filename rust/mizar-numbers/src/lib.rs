// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of `base/numbers.pas`: arithmetic on arbitrarily long signed
//! integers written as decimal strings (with or without a leading '-'),
//! on rationals and on rational complex numbers.
//!
//! This is a line-by-line port: every function keeps the algorithm of its
//! Pascal original, so the results are identical, quirks included. The
//! functions expect canonical integers (no leading zeros, "-" only before
//! a non-zero value) and rationals with a positive denominator, which is
//! what Mizar passes; for other strings they behave like the Pascal code,
//! e.g. any string starting with "-0" counts as zero. Like the Pascal code
//! they do not check that the strings contain only digits and '-', and an
//! empty string is outside their domain (the Pascal code reads past its
//! end; here it panics). Comments name the Pascal function each one ports.

pub mod driver;

/// Pascal `Rational`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rational {
    pub num: String,
    pub den: String,
}

/// Pascal `RComplex`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RComplex {
    pub re: Rational,
    pub im: Rational,
}

impl Rational {
    pub fn new(num: &str, den: &str) -> Rational {
        Rational {
            num: num.to_string(),
            den: den.to_string(),
        }
    }
}

impl RComplex {
    pub fn new(re: Rational, im: Rational) -> RComplex {
        RComplex { re, im }
    }
}

/// Pascal `RZero`.
pub fn r_zero() -> Rational {
    Rational::new("0", "1")
}

/// Pascal `ROne`.
pub fn r_one() -> Rational {
    Rational::new("1", "1")
}

/// Pascal `CZero`.
pub fn c_zero() -> RComplex {
    RComplex::new(r_zero(), r_zero())
}

/// Pascal `COne`.
pub fn c_one() -> RComplex {
    RComplex::new(r_one(), r_zero())
}

/// Pascal `CMinusOne`.
pub fn c_minus_one() -> RComplex {
    RComplex::new(Rational::new("-1", "1"), r_zero())
}

/// Pascal `CImUnit`.
pub fn c_im_unit() -> RComplex {
    RComplex::new(r_zero(), r_one())
}

// ---------------------------------------------------------------------------
// Helpers with the semantics of the Pascal built-ins the original relies on.
// Strings are handled as byte vectors; Pascal indices are 1-based.

type Num = Vec<u8>;

fn num(s: &str) -> Num {
    s.as_bytes().to_vec()
}

fn text(n: Num) -> String {
    String::from_utf8(n).expect("numbers: non-ASCII result")
}

/// `val(c, x, code)` on one character: the digit's value. A non-digit (only
/// possible outside the domain) gives 0.
fn digit(c: u8) -> i32 {
    if c.is_ascii_digit() {
        (c - b'0') as i32
    } else {
        0
    }
}

fn digit_char(v: i32) -> u8 {
    debug_assert!((0..=9).contains(&v));
    b'0' + v as u8
}

/// Free Pascal `copy(s, index, count)`: an index below 1 counts as 1, a count
/// past the end is cut at the end.
fn copy(s: &[u8], index: usize, count: usize) -> Num {
    let i = index.saturating_sub(1);
    let len = s.len();
    if i >= len {
        return Vec::new();
    }
    let count = count.min(len - i);
    s[i..i + count].to_vec()
}

/// Pascal `trimlz`: drops leading zeros, keeping a lone "0" (and "").
fn trimlz(a: &[u8]) -> Num {
    if a == b"0" || a.is_empty() {
        return a.to_vec();
    }
    let mut i = 0;
    loop {
        i += 1;
        if a[i - 1] != b'0' {
            break;
        }
        if i == a.len() {
            break;
        }
    }
    copy(a, i, a.len())
}

/// Pascal `checkzero`: "-0..." becomes "0", then leading zeros go.
fn checkzero(a: &mut Num, b: &mut Num) {
    if a.starts_with(b"-0") {
        *a = num("0");
    }
    if b.starts_with(b"-0") {
        *b = num("0");
    }
    *a = trimlz(a);
    *b = trimlz(b);
}

fn abs_n(a: &[u8]) -> Num {
    if !a.is_empty() && a[0] == b'-' {
        a[1..].to_vec()
    } else {
        a.to_vec()
    }
}

/// Pascal `_leq`: a <= b for non-negative a, b.
fn leq_pos(a: &[u8], b: &[u8]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    checkzero(&mut a, &mut b);
    if a.len() < b.len() {
        return true;
    }
    if a.len() > b.len() {
        return false;
    }
    for i in 0..a.len() {
        let (x, y) = (digit(a[i]), digit(b[i]));
        if x > y {
            return false;
        }
        if x < y {
            return true;
        }
    }
    true
}

/// Pascal `leq`.
fn leq(a: &[u8], b: &[u8]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    checkzero(&mut a, &mut b);
    if a == b {
        return true;
    }
    let (na, nb) = (a[0] == b'-', b[0] == b'-');
    match (na, nb) {
        (true, false) => true,
        (true, true) => !leq_pos(&abs_n(&a), &abs_n(&b)),
        (false, true) => false,
        (false, false) => leq_pos(&a, &b),
    }
}

/// Pascal `geq`.
fn geq(a: &[u8], b: &[u8]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    checkzero(&mut a, &mut b);
    !leq(&a, &b) || a == b
}

/// Pascal `le`.
fn le(a: &[u8], b: &[u8]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    checkzero(&mut a, &mut b);
    a != b && leq(&a, &b)
}

/// Pascal `gt`.
fn gt(a: &[u8], b: &[u8]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    checkzero(&mut a, &mut b);
    !leq(&a, &b)
}

/// Pascal `_Add`: a + b for non-negative a, b.
fn add_pos(a: &[u8], b: &[u8]) -> Num {
    let (mut a1, mut b1) = (a.to_vec(), b.to_vec());
    checkzero(&mut a1, &mut b1);
    if a1.len() < b1.len() {
        std::mem::swap(&mut a1, &mut b1);
    }
    let mut rev = Vec::new(); // digits of r, last digit first
    let mut c = 0;
    for i in 0..b1.len() {
        let x = digit(a1[a1.len() - 1 - i]);
        let y = digit(b1[b1.len() - 1 - i]);
        let v = if x + y + c > 9 {
            let v = x + y + c - 10;
            c = 1;
            v
        } else {
            let v = x + y + c;
            c = 0;
            v
        };
        rev.push(digit_char(v));
    }
    for i in b1.len()..a1.len() {
        let x = digit(a1[a1.len() - 1 - i]);
        let v = if x + c > 9 {
            let v = x + c - 10;
            c = 1;
            v
        } else {
            let v = x + c;
            c = 0;
            v
        };
        rev.push(digit_char(v));
    }
    if c == 1 {
        rev.push(b'1');
    }
    rev.reverse();
    trimlz(&rev)
}

/// Pascal `_Sub`: |a - b| for non-negative a, b.
fn sub_pos(a: &[u8], b: &[u8]) -> Num {
    let (mut a1, mut b1) = (a.to_vec(), b.to_vec());
    checkzero(&mut a1, &mut b1);
    if !leq_pos(&b1, &a1) {
        std::mem::swap(&mut a1, &mut b1);
    }
    // Pascal `Borrow(k)`: takes one from position k-1 (1-based).
    fn borrow(a1: &mut Num, k: usize) {
        let xx = digit(a1[k - 2]);
        if xx >= 1 {
            a1[k - 2] = digit_char(xx - 1);
        } else {
            a1[k - 2] = b'9';
            borrow(a1, k - 1);
        }
    }
    let mut rev = Vec::new();
    for i in 0..b1.len() {
        let mut x = digit(a1[a1.len() - 1 - i]);
        let y = digit(b1[b1.len() - 1 - i]);
        if x < y {
            let k = a1.len() - i;
            borrow(&mut a1, k);
            x += 10;
        }
        rev.push(digit_char(x - y));
    }
    rev.reverse();
    let mut r = a1[..a1.len() - b1.len()].to_vec();
    r.extend_from_slice(&rev);
    trimlz(&r)
}

/// Pascal `_Mul1`: a * y for non-negative a and a digit y.
fn mul1_pos(a: &[u8], y: i32) -> Num {
    let mut rev = Vec::new();
    let mut c = 0;
    for i in 0..a.len() {
        let x = digit(a[a.len() - 1 - i]);
        let v = if x * y + c > 9 {
            let v = (x * y + c) % 10;
            c = (x * y + c) / 10;
            v
        } else {
            let v = x * y + c;
            c = 0;
            v
        };
        rev.push(digit_char(v));
    }
    let mut r: Num = Vec::new();
    if c != 0 {
        r.extend_from_slice(c.to_string().as_bytes());
    }
    rev.reverse();
    r.extend_from_slice(&rev);
    trimlz(&r)
}

/// Pascal `_Mul`: a * b for non-negative a, b.
fn mul_pos(a: &[u8], b: &[u8]) -> Num {
    let (mut a1, mut b1) = (a.to_vec(), b.to_vec());
    checkzero(&mut a1, &mut b1);
    if a1.len() < b1.len() {
        std::mem::swap(&mut a1, &mut b1);
    }
    let mut r = num("0");
    for i in 0..b1.len() {
        let y = digit(b1[b1.len() - 1 - i]);
        let mut s = mul1_pos(&a1, y);
        s.extend(std::iter::repeat_n(b'0', i));
        r = add_pos(&r, &s);
    }
    trimlz(&r)
}

/// Pascal `_Div1`: the one-digit quotient a div b, for b <= a < 10 b.
fn div1_pos(a: &[u8], b: &[u8]) -> Num {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    checkzero(&mut a, &mut b);
    if !leq_pos(&b, &a) {
        return num("0");
    }
    for i in (1..=9).rev() {
        let r = num(&i.to_string());
        if leq_pos(&mul_pos(&b, &r), &a) {
            return trimlz(&r);
        }
    }
    unreachable!("_Div1: b <= a, so 1 * b <= a")
}

/// The value of a canonical integer of at most 17 digits ("0", or digits
/// without a leading zero, with "-" before a non-zero value); None for
/// any other string, which goes the long way. Two such values can be
/// added and subtracted in i64 and multiplied in i128 without overflow.
fn small(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let d = if b.first() == Some(&b'-') { &b[1..] } else { b };
    if d.is_empty() || d.len() > 17 || !d.iter().all(u8::is_ascii_digit) {
        return None;
    }
    if d[0] == b'0' && (d.len() > 1 || b.len() > 1) {
        return None;
    }
    s.parse().ok()
}

fn small_gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Pascal `_Div`: a div b for non-negative a, b; 0 when b = 0.
pub fn div_pos(a: &str, b: &str) -> String {
    if let (Some(x), Some(y)) = (small(a), small(b)) {
        if x >= 0 && y >= 0 {
            return if y == 0 { 0 } else { x / y }.to_string();
        }
    }
    div_pos_long(a, b)
}

fn div_pos_long(a: &str, b: &str) -> String {
    let (mut a, mut b) = (num(a), num(b));
    checkzero(&mut a, &mut b);
    if b == b"0" {
        return "0".to_string();
    }
    if a == b {
        return "1".to_string();
    }
    if !leq_pos(&b, &a) {
        return "0".to_string();
    }
    // Long division; z is the (1-based) position in a of the last digit
    // brought down, s the current partial remainder, r the quotient.
    let mut s: Num = a[..b.len()].to_vec();
    let mut r: Num = Vec::new();
    let mut z;
    if !leq_pos(&b, &s) {
        s.push(a[b.len()]);
        z = b.len() + 1;
    } else {
        z = b.len();
    }
    loop {
        let rs = div1_pos(&s, &b);
        r.extend_from_slice(&rs);
        // Pascal `gets`
        'gets: {
            let mut c = 1;
            s = sub_pos(&s, &mul_pos(&rs, &b));
            if s == b"0" && trimlz(&copy(&a, z + c, a.len())) == b"0" {
                r.extend_from_slice(&copy(&a, z + c, a.len()));
                break 'gets;
            }
            if z < a.len() {
                s.push(a[z]);
                c += 1;
                if !leq_pos(&b, &s) {
                    r.push(b'0');
                }
            }
            while !leq_pos(&b, &s) && z + c <= a.len() {
                s.push(a[z + c - 1]);
                c += 1;
                if !leq_pos(&b, &s) {
                    r.push(b'0');
                }
            }
            z = z + c - 1;
        }
        if !leq_pos(&b, &s) {
            break;
        }
    }
    text(trimlz(&r))
}

/// Pascal `_Mod`: a mod b for non-negative a, b; a when b = 0.
pub fn mod_pos(a: &str, b: &str) -> String {
    if let (Some(x), Some(y)) = (small(a), small(b)) {
        if x >= 0 && y >= 0 {
            return if y == 0 { x } else { x % y }.to_string();
        }
    }
    mod_pos_long(a, b)
}

fn mod_pos_long(a: &str, b: &str) -> String {
    let (mut a, mut b) = (num(a), num(b));
    checkzero(&mut a, &mut b);
    let r = if le(&a, &b) {
        a
    } else {
        let q = num(&div_pos(&text(a.clone()), &text(b.clone())));
        sub_pos(&a, &mul_pos(&b, &q))
    };
    text(trimlz(&r))
}

/// Pascal `GCD`; always non-negative.
pub fn gcd(a: &str, b: &str) -> String {
    if let (Some(x), Some(y)) = (small(a), small(b)) {
        return small_gcd(x.unsigned_abs(), y.unsigned_abs()).to_string();
    }
    gcd_long(a, b)
}

fn gcd_long(a: &str, b: &str) -> String {
    let (mut a1, mut b1) = (num(a), num(b));
    checkzero(&mut a1, &mut b1);
    a1 = abs_n(&a1);
    b1 = abs_n(&b1);
    if a1 == b"1" || b1 == b"1" {
        return "1".to_string();
    }
    if a1 == b"0" && b1 != b"0" {
        return text(b1);
    }
    if b1 == b"0" && a1 != b"0" {
        return text(a1);
    }
    if a1 == b1 {
        return text(a1);
    }
    while gt(&b1, b"0") {
        let p = b1.clone();
        b1 = num(&mod_pos(&text(a1), &text(b1)));
        a1 = p;
    }
    text(a1)
}

/// Pascal `LCM`; always non-negative, 0 if either argument is 0.
pub fn lcm(a: &str, b: &str) -> String {
    let (mut a1, mut b1) = (num(a), num(b));
    checkzero(&mut a1, &mut b1);
    let (a1, b1) = (text(abs_n(&a1)), text(abs_n(&b1)));
    if a1 == "0" || b1 == "0" {
        "0".to_string()
    } else {
        diva(&mul(&a1, &b1), &gcd(&a1, &b1))
    }
}

/// `'-' + x`, with "-0" turned into "0".
fn negated(x: Num) -> String {
    let mut r = vec![b'-'];
    r.extend_from_slice(&x);
    if r == b"-0" {
        "0".to_string()
    } else {
        text(r)
    }
}

/// Pascal `Add`.
pub fn add(a: &str, b: &str) -> String {
    if let (Some(x), Some(y)) = (small(a), small(b)) {
        return (x + y).to_string();
    }
    add_long(a, b)
}

fn add_long(a: &str, b: &str) -> String {
    let (mut a, mut b) = (num(a), num(b));
    checkzero(&mut a, &mut b);
    let (na, nb) = (a[0] == b'-', b[0] == b'-');
    match (na, nb) {
        (true, true) => negated(add_pos(&abs_n(&a), &abs_n(&b))),
        (false, false) => text(add_pos(&a, &b)),
        (true, false) => {
            if gt(&abs_n(&a), &b) {
                negated(sub_pos(&abs_n(&a), &b))
            } else {
                text(sub_pos(&abs_n(&a), &b))
            }
        }
        (false, true) => {
            if gt(&abs_n(&b), &a) {
                negated(sub_pos(&abs_n(&b), &a))
            } else {
                text(sub_pos(&abs_n(&b), &a))
            }
        }
    }
}

/// Pascal `Sub`.
pub fn sub(a: &str, b: &str) -> String {
    if let (Some(x), Some(y)) = (small(a), small(b)) {
        return (x - y).to_string();
    }
    sub_long(a, b)
}

fn sub_long(a: &str, b: &str) -> String {
    let (mut a, mut b) = (num(a), num(b));
    checkzero(&mut a, &mut b);
    let (na, nb) = (a[0] == b'-', b[0] == b'-');
    match (na, nb) {
        (true, false) => negated(add_pos(&abs_n(&a), &b)),
        (false, true) => text(add_pos(&a, &abs_n(&b))),
        (true, true) => {
            if gt(&abs_n(&a), &abs_n(&b)) {
                negated(sub_pos(&abs_n(&a), &abs_n(&b)))
            } else {
                text(sub_pos(&abs_n(&a), &abs_n(&b)))
            }
        }
        (false, false) => {
            if gt(&b, &a) {
                negated(sub_pos(&b, &a))
            } else {
                text(sub_pos(&a, &b))
            }
        }
    }
}

/// Pascal `Mul`.
pub fn mul(a: &str, b: &str) -> String {
    if let (Some(x), Some(y)) = (small(a), small(b)) {
        return (x as i128 * y as i128).to_string();
    }
    mul_long(a, b)
}

fn mul_long(a: &str, b: &str) -> String {
    let (mut a, mut b) = (num(a), num(b));
    checkzero(&mut a, &mut b);
    let r = mul_pos(&abs_n(&a), &abs_n(&b));
    if (a[0] == b'-') != (b[0] == b'-') {
        negated(r)
    } else {
        text(r)
    }
}

/// Pascal `DivA`: divides the absolute values and gives the quotient the
/// sign of the division; 0 when b = 0.
pub fn diva(a: &str, b: &str) -> String {
    if let (Some(x), Some(y)) = (small(a), small(b)) {
        return if y == 0 { 0 } else { x / y }.to_string();
    }
    diva_long(a, b)
}

fn diva_long(a: &str, b: &str) -> String {
    let (mut a, mut b) = (num(a), num(b));
    checkzero(&mut a, &mut b);
    let r = num(&div_pos(&text(abs_n(&a)), &text(abs_n(&b))));
    if (a[0] == b'-') != (b[0] == b'-') {
        negated(r)
    } else {
        text(r)
    }
}

/// Pascal `Abs`: drops a leading '-' (and nothing else).
pub fn abs(a: &str) -> String {
    text(abs_n(a.as_bytes()))
}

/// Pascal `IsPrime` (trial division).
pub fn is_prime(a: &str) -> bool {
    if !leq(b"2", a.as_bytes()) {
        return false;
    }
    let mut i = "2".to_string();
    while leq(mul(&i, &i).as_bytes(), a.as_bytes()) {
        if gcd(a, &i) == i {
            return false;
        }
        i = add(&i, "1");
    }
    true
}

/// Pascal `Divides`: GCD(a, b) = Abs(a).
pub fn divides(a: &str, b: &str) -> bool {
    gcd(a, b) == abs(a)
}

/// Pascal `RationalReduce`.
pub fn rational_reduce(r: &mut Rational) {
    let g = gcd(&r.num, &r.den);
    r.num = diva(&r.num, &g);
    r.den = diva(&r.den, &g);
}

/// Pascal `RationalAdd`.
pub fn rational_add(r1: &Rational, r2: &Rational) -> Rational {
    let mut res = Rational {
        num: add(&mul(&r1.num, &r2.den), &mul(&r1.den, &r2.num)),
        den: mul(&r1.den, &r2.den),
    };
    rational_reduce(&mut res);
    res
}

/// Pascal `RationalSub`.
pub fn rational_sub(r1: &Rational, r2: &Rational) -> Rational {
    let mut res = Rational {
        num: sub(&mul(&r1.num, &r2.den), &mul(&r1.den, &r2.num)),
        den: mul(&r1.den, &r2.den),
    };
    rational_reduce(&mut res);
    res
}

/// Pascal `RationalNeg` (does not reduce).
pub fn rational_neg(r1: &Rational) -> Rational {
    Rational {
        num: mul("-1", &r1.num),
        den: r1.den.clone(),
    }
}

/// Pascal `RationalMult`.
pub fn rational_mult(r1: &Rational, r2: &Rational) -> Rational {
    let mut res = Rational {
        num: mul(&r1.num, &r2.num),
        den: mul(&r1.den, &r2.den),
    };
    rational_reduce(&mut res);
    res
}

/// Pascal `RationalInv`; the inverse of 0 is 0.
pub fn rational_inv(r: &Rational) -> Rational {
    if r.num != "0" {
        let num = if le(r.num.as_bytes(), b"0") {
            mul("-1", &r.den)
        } else {
            r.den.clone()
        };
        Rational {
            num,
            den: abs(&r.num),
        }
    } else {
        r_zero()
    }
}

/// Pascal `RationalDiv`.
pub fn rational_div(r1: &Rational, r2: &Rational) -> Rational {
    rational_mult(r1, &rational_inv(r2))
}

/// Pascal `RationalEq`: compares the strings.
pub fn rational_eq(r1: &Rational, r2: &Rational) -> bool {
    r1.num == r2.num && r1.den == r2.den
}

/// Pascal `RationalLE`.
pub fn rational_le(r1: &Rational, r2: &Rational) -> bool {
    leq(
        mul(&r1.num, &r2.den).as_bytes(),
        mul(&r1.den, &r2.num).as_bytes(),
    )
}

/// Pascal `RationalGT`.
pub fn rational_gt(r1: &Rational, r2: &Rational) -> bool {
    !rational_le(r1, r2)
}

/// Pascal `IsIntegerNumber`.
pub fn is_integer_number(z: &RComplex) -> bool {
    z.im.num == "0" && z.re.den == "1"
}

/// Pascal `IsNaturalNumber`.
pub fn is_natural_number(z: &RComplex) -> bool {
    z.im.num == "0" && z.re.den == "1" && geq(z.re.num.as_bytes(), b"0")
}

/// Pascal `IsPrimeNumber`.
pub fn is_prime_number(z: &RComplex) -> bool {
    is_natural_number(z) && is_prime(&z.re.num)
}

/// Pascal `AreEqComplex`.
pub fn are_eq_complex(z1: &RComplex, z2: &RComplex) -> bool {
    rational_eq(&z1.re, &z2.re) && rational_eq(&z1.im, &z2.im)
}

/// Pascal `IsEqWithInt`.
pub fn is_eq_with_int(z: &RComplex, n: i32) -> bool {
    z.im.num == "0" && z.re.num == n.to_string() && z.re.den == "1"
}

/// Pascal `IsRationalLE`.
pub fn is_rational_le(z1: &RComplex, z2: &RComplex) -> bool {
    z1.im.num == "0" && z2.im.num == "0" && rational_le(&z1.re, &z2.re)
}

/// Pascal `IsRationalGT`.
pub fn is_rational_gt(z1: &RComplex, z2: &RComplex) -> bool {
    z1.im.num == "0" && z2.im.num == "0" && rational_gt(&z1.re, &z2.re)
}

/// Pascal `IntToComplex`.
pub fn int_to_complex(x: i32) -> RComplex {
    let mut res = c_one();
    res.re.num = x.to_string();
    res
}

/// Pascal `ComplexAdd`.
pub fn complex_add(z1: &RComplex, z2: &RComplex) -> RComplex {
    RComplex::new(rational_add(&z1.re, &z2.re), rational_add(&z1.im, &z2.im))
}

/// Pascal `ComplexSub`.
pub fn complex_sub(z1: &RComplex, z2: &RComplex) -> RComplex {
    RComplex::new(rational_sub(&z1.re, &z2.re), rational_sub(&z1.im, &z2.im))
}

/// Pascal `ComplexNeg`.
pub fn complex_neg(z: &RComplex) -> RComplex {
    RComplex::new(rational_neg(&z.re), rational_neg(&z.im))
}

/// Pascal `ComplexMult`.
pub fn complex_mult(z1: &RComplex, z2: &RComplex) -> RComplex {
    if is_eq_with_int(z1, -1) {
        complex_neg(z2)
    } else if is_eq_with_int(z2, -1) {
        complex_neg(z1)
    } else {
        RComplex::new(
            rational_sub(
                &rational_mult(&z1.re, &z2.re),
                &rational_mult(&z1.im, &z2.im),
            ),
            rational_add(
                &rational_mult(&z1.re, &z2.im),
                &rational_mult(&z1.im, &z2.re),
            ),
        )
    }
}

/// Pascal `ComplexDiv`; division by zero gives 0.
pub fn complex_div(z1: &RComplex, z2: &RComplex) -> RComplex {
    let denom = rational_add(
        &rational_mult(&z2.re, &z2.re),
        &rational_mult(&z2.im, &z2.im),
    );
    if denom.num == "0" {
        return c_zero();
    }
    RComplex::new(
        rational_div(
            &rational_add(
                &rational_mult(&z1.re, &z2.re),
                &rational_mult(&z1.im, &z2.im),
            ),
            &denom,
        ),
        rational_div(
            &rational_sub(
                &rational_mult(&z1.im, &z2.re),
                &rational_mult(&z1.re, &z2.im),
            ),
            &denom,
        ),
    )
}

/// Pascal `ComplexInv`.
pub fn complex_inv(z: &RComplex) -> RComplex {
    complex_div(&c_one(), z)
}

/// Pascal `ComplexNorm`: the squared modulus.
pub fn complex_norm(z: &RComplex) -> Rational {
    rational_add(&rational_mult(&z.re, &z.re), &rational_mult(&z.im, &z.im))
}

/// Pascal `CompareInt`.
pub fn compare_int(x1: i32, x2: i32) -> i32 {
    if x1 == x2 {
        0
    } else if x1 > x2 {
        1
    } else {
        -1
    }
}

/// Pascal `CompareIntStr`: 0 only for equal strings.
pub fn compare_int_str(x1: &str, x2: &str) -> i32 {
    if x1 == x2 {
        0
    } else if gt(x1.as_bytes(), x2.as_bytes()) {
        1
    } else {
        -1
    }
}

/// Pascal `CompareComplex`: lexicographic on Re.Num, Re.Den, Im.Num, Im.Den.
pub fn compare_complex(z1: &RComplex, z2: &RComplex) -> i32 {
    let pairs = [
        (&z1.re.num, &z2.re.num),
        (&z1.re.den, &z2.re.den),
        (&z1.im.num, &z2.im.num),
        (&z1.im.den, &z2.im.den),
    ];
    for (a, b) in pairs {
        let c = compare_int_str(a, b);
        if c != 0 {
            return c;
        }
    }
    0
}

#[cfg(test)]
mod small_tests {
    use super::*;
    #[test]
    fn small_is_long() {
        let mut v: Vec<i64> = (-40..=40).collect();
        let mut x: u64 = 88172645463325252;
        for _ in 0..600 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let digits = 1 + (x >> 32) as u32 % 17;
            let n = (x % 10u64.pow(digits)) as i64;
            v.push(n);
            v.push(-n);
        }
        for t in [
            "",
            "-",
            "-0",
            "00",
            "007",
            "-07",
            "+5",
            " 5",
            "5a",
            "100000000000000000",
        ] {
            assert_eq!(small(t), None, "small {t:?}");
        }
        assert_eq!(small("-99999999999999999"), Some(-99999999999999999));
        v.extend([
            99999999999999999,
            -99999999999999999,
            10000000000000000,
            4294967296,
            1000000007,
        ]);
        for &a in &v {
            for &b in &v {
                let (a, b) = (a.to_string(), b.to_string());
                assert_eq!(add(&a, &b), add_long(&a, &b), "add {a} {b}");
                assert_eq!(sub(&a, &b), sub_long(&a, &b), "sub {a} {b}");
                assert_eq!(mul(&a, &b), mul_long(&a, &b), "mul {a} {b}");
                assert_eq!(diva(&a, &b), diva_long(&a, &b), "diva {a} {b}");
                assert_eq!(gcd(&a, &b), gcd_long(&a, &b), "gcd {a} {b}");
                if !a.starts_with('-') && !b.starts_with('-') {
                    assert_eq!(div_pos(&a, &b), div_pos_long(&a, &b), "div {a} {b}");
                    assert_eq!(mod_pos(&a, &b), mod_pos_long(&a, &b), "mod {a} {b}");
                }
            }
        }
    }
}

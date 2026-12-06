//! C interface for base/numbers.pas, which forwards every call here.
//!
//! Strings are NUL-terminated. Arguments are borrowed from the caller.
//! Every string this module returns (directly, or inside an `MzRational` /
//! `MzComplex` it fills in) is allocated here and must be released with
//! `mz_num_free`. Booleans are returned as 0/1.

use crate::*;
use std::ffi::{c_char, CStr, CString};

#[repr(C)]
pub struct MzRational {
    pub num: *mut c_char,
    pub den: *mut c_char,
}

#[repr(C)]
pub struct MzComplex {
    pub re: MzRational,
    pub im: MzRational,
}

/// # Safety
/// `p` must be a valid NUL-terminated string.
unsafe fn arg(p: *const c_char) -> String {
    assert!(!p.is_null(), "numbers: nil string argument");
    CStr::from_ptr(p)
        .to_str()
        .expect("numbers: non-ASCII argument")
        .to_string()
}

fn ret(s: String) -> *mut c_char {
    CString::new(s).expect("numbers: NUL in result").into_raw()
}

/// # Safety
/// `r` must point to an `MzRational` with valid strings.
unsafe fn rational_arg(r: *const MzRational) -> Rational {
    Rational {
        num: arg((*r).num),
        den: arg((*r).den),
    }
}

/// # Safety
/// `z` must point to an `MzComplex` with valid strings.
unsafe fn complex_arg(z: *const MzComplex) -> RComplex {
    RComplex {
        re: rational_arg(&(*z).re),
        im: rational_arg(&(*z).im),
    }
}

/// # Safety
/// `out` must point to writable memory for an `MzRational`.
unsafe fn rational_ret(r: Rational, out: *mut MzRational) {
    (*out).num = ret(r.num);
    (*out).den = ret(r.den);
}

/// # Safety
/// `out` must point to writable memory for an `MzComplex`.
unsafe fn complex_ret(z: RComplex, out: *mut MzComplex) {
    rational_ret(z.re, &mut (*out).re);
    rational_ret(z.im, &mut (*out).im);
}

/// Releases a string returned by this module.
///
/// # Safety
/// `p` must come from this module and not have been released yet.
#[no_mangle]
pub unsafe extern "C" fn mz_num_free(p: *mut c_char) {
    if !p.is_null() {
        drop(CString::from_raw(p));
    }
}

macro_rules! int_fn2 {
    ($name:ident, $f:path) => {
        /// # Safety
        /// `a` and `b` must be valid NUL-terminated strings.
        #[no_mangle]
        pub unsafe extern "C" fn $name(a: *const c_char, b: *const c_char) -> *mut c_char {
            ret($f(&arg(a), &arg(b)))
        }
    };
}

int_fn2!(mz_num_add, add);
int_fn2!(mz_num_sub, sub);
int_fn2!(mz_num_mul, mul);
int_fn2!(mz_num_diva, diva);
int_fn2!(mz_num_div_pos, div_pos);
int_fn2!(mz_num_mod_pos, mod_pos);
int_fn2!(mz_num_gcd, gcd);
int_fn2!(mz_num_lcm, lcm);

/// # Safety
/// `a` must be a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn mz_num_abs(a: *const c_char) -> *mut c_char {
    ret(abs(&arg(a)))
}

/// # Safety
/// `a` must be a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn mz_num_is_prime(a: *const c_char) -> u8 {
    is_prime(&arg(a)) as u8
}

/// # Safety
/// `a` and `b` must be valid NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn mz_num_divides(a: *const c_char, b: *const c_char) -> u8 {
    divides(&arg(a), &arg(b)) as u8
}

/// # Safety
/// `a` and `b` must be valid NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn mz_num_compare_int_str(a: *const c_char, b: *const c_char) -> i32 {
    compare_int_str(&arg(a), &arg(b))
}

#[no_mangle]
pub extern "C" fn mz_num_compare_int(x1: i32, x2: i32) -> i32 {
    compare_int(x1, x2)
}

/// # Safety
/// `r` as for `rational_arg`, `out` as for `rational_ret`.
#[no_mangle]
pub unsafe extern "C" fn mz_num_rational_reduce(r: *const MzRational, out: *mut MzRational) {
    let mut v = rational_arg(r);
    rational_reduce(&mut v);
    rational_ret(v, out);
}

macro_rules! rational_fn2 {
    ($name:ident, $f:path) => {
        /// # Safety
        /// `r1`, `r2` as for `rational_arg`, `out` as for `rational_ret`.
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            r1: *const MzRational,
            r2: *const MzRational,
            out: *mut MzRational,
        ) {
            rational_ret($f(&rational_arg(r1), &rational_arg(r2)), out);
        }
    };
}

rational_fn2!(mz_num_rational_add, rational_add);
rational_fn2!(mz_num_rational_sub, rational_sub);
rational_fn2!(mz_num_rational_mult, rational_mult);
rational_fn2!(mz_num_rational_div, rational_div);

macro_rules! rational_fn1 {
    ($name:ident, $f:path) => {
        /// # Safety
        /// `r` as for `rational_arg`, `out` as for `rational_ret`.
        #[no_mangle]
        pub unsafe extern "C" fn $name(r: *const MzRational, out: *mut MzRational) {
            rational_ret($f(&rational_arg(r)), out);
        }
    };
}

rational_fn1!(mz_num_rational_neg, rational_neg);
rational_fn1!(mz_num_rational_inv, rational_inv);

macro_rules! rational_pred2 {
    ($name:ident, $f:path) => {
        /// # Safety
        /// `r1`, `r2` as for `rational_arg`.
        #[no_mangle]
        pub unsafe extern "C" fn $name(r1: *const MzRational, r2: *const MzRational) -> u8 {
            $f(&rational_arg(r1), &rational_arg(r2)) as u8
        }
    };
}

rational_pred2!(mz_num_rational_eq, rational_eq);
rational_pred2!(mz_num_rational_le, rational_le);
rational_pred2!(mz_num_rational_gt, rational_gt);

macro_rules! complex_pred1 {
    ($name:ident, $f:path) => {
        /// # Safety
        /// `z` as for `complex_arg`.
        #[no_mangle]
        pub unsafe extern "C" fn $name(z: *const MzComplex) -> u8 {
            $f(&complex_arg(z)) as u8
        }
    };
}

complex_pred1!(mz_num_is_integer_number, is_integer_number);
complex_pred1!(mz_num_is_natural_number, is_natural_number);
complex_pred1!(mz_num_is_prime_number, is_prime_number);

macro_rules! complex_pred2 {
    ($name:ident, $f:path) => {
        /// # Safety
        /// `z1`, `z2` as for `complex_arg`.
        #[no_mangle]
        pub unsafe extern "C" fn $name(z1: *const MzComplex, z2: *const MzComplex) -> u8 {
            $f(&complex_arg(z1), &complex_arg(z2)) as u8
        }
    };
}

complex_pred2!(mz_num_are_eq_complex, are_eq_complex);
complex_pred2!(mz_num_is_rational_le, is_rational_le);
complex_pred2!(mz_num_is_rational_gt, is_rational_gt);

/// # Safety
/// `z` as for `complex_arg`.
#[no_mangle]
pub unsafe extern "C" fn mz_num_is_eq_with_int(z: *const MzComplex, n: i32) -> u8 {
    is_eq_with_int(&complex_arg(z), n) as u8
}

/// # Safety
/// `z1`, `z2` as for `complex_arg`.
#[no_mangle]
pub unsafe extern "C" fn mz_num_compare_complex(z1: *const MzComplex, z2: *const MzComplex) -> i32 {
    compare_complex(&complex_arg(z1), &complex_arg(z2))
}

/// # Safety
/// `out` as for `complex_ret`.
#[no_mangle]
pub unsafe extern "C" fn mz_num_int_to_complex(x: i32, out: *mut MzComplex) {
    complex_ret(int_to_complex(x), out);
}

macro_rules! complex_fn2 {
    ($name:ident, $f:path) => {
        /// # Safety
        /// `z1`, `z2` as for `complex_arg`, `out` as for `complex_ret`.
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            z1: *const MzComplex,
            z2: *const MzComplex,
            out: *mut MzComplex,
        ) {
            complex_ret($f(&complex_arg(z1), &complex_arg(z2)), out);
        }
    };
}

complex_fn2!(mz_num_complex_add, complex_add);
complex_fn2!(mz_num_complex_sub, complex_sub);
complex_fn2!(mz_num_complex_mult, complex_mult);
complex_fn2!(mz_num_complex_div, complex_div);

macro_rules! complex_fn1 {
    ($name:ident, $f:path) => {
        /// # Safety
        /// `z` as for `complex_arg`, `out` as for `complex_ret`.
        #[no_mangle]
        pub unsafe extern "C" fn $name(z: *const MzComplex, out: *mut MzComplex) {
            complex_ret($f(&complex_arg(z)), out);
        }
    };
}

complex_fn1!(mz_num_complex_neg, complex_neg);

/// # Safety
/// `z` as for `complex_arg`, `out` as for `rational_ret`.
#[no_mangle]
pub unsafe extern "C" fn mz_num_complex_norm(z: *const MzComplex, out: *mut MzRational) {
    rational_ret(complex_norm(&complex_arg(z)), out);
}

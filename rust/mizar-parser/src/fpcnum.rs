// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Free Pascal (3.2.2, Linux) number conversion `Val` and the integer
//! read of a text file (rtl/inc/sstrings.inc, rtl/inc/text.inc), shared by
//! the parser (`mscanner::MScanner::load_prf`) and the tools' FPC text
//! files (`mizar_tools::fpc`).

/// Val(s, n, code) into a ValSInt (Int64) as fpc_Val_SInt_ShortStr with
/// DestSize 8: (n, code), n = 0 when code <> 0
pub fn val(s: &[u8]) -> (i64, usize) {
    // InitVal (1-based code)
    let len = s.len();
    let at = |i: usize| -> u8 {
        if i >= 1 && i <= len {
            s[i - 1]
        } else {
            0
        }
    };
    let mut code = 1usize;
    let mut negative = false;
    let mut base: u64 = 10;
    if len == 0 {
        return (0, 1);
    }
    while code <= len && (at(code) == b' ' || at(code) == 9) {
        code += 1;
    }
    match at(code) {
        b'-' => {
            negative = true;
            code += 1
        }
        b'+' => code += 1,
        _ => {}
    }
    if code <= len {
        match at(code) {
            b'$' | b'X' | b'x' => {
                base = 16;
                code += 1
            }
            b'%' => {
                base = 2;
                code += 1
            }
            b'&' => {
                base = 8;
                code += 1
            }
            b'0' if code < len && (at(code + 1) == b'x' || at(code + 1) == b'X') => {
                code += 2;
                base = 16;
            }
            _ => {}
        }
    }
    while code < len && at(code) == b'0' {
        code += 1;
    }
    if code > len {
        return (0, code);
    }
    if at(code) == 0 {
        if code > 1 && at(code - 1) == b'0' {
            return (0, 0);
        }
        return (0, code);
    }
    let max_prev = u64::MAX / base;
    let max_new: u64 = if base == 10 {
        i64::MAX as u64 + negative as u64
    } else {
        u64::MAX
    };
    let mut temp: u64 = 0;
    while code <= len {
        let c = at(code);
        let u: u64 = match c {
            b'0'..=b'9' => (c - b'0') as u64,
            b'A'..=b'F' => (c - b'A' + 10) as u64,
            b'a'..=b'f' => (c - b'a' + 10) as u64,
            0 => break,
            _ => 16,
        };
        let prev = temp;
        temp = temp.wrapping_mul(base);
        if u >= base || max_new.wrapping_sub(u) < temp || prev > max_prev {
            return (0, code);
        }
        temp += u;
        code += 1;
    }
    let mut r = temp as i64;
    if negative {
        r = r.wrapping_neg();
    }
    (r, 0)
}

/// Val(s, n, code) into an Integer: the Int64 value truncated to 32 bits
/// (no range check without {$R+})
pub fn val_int(s: &[u8]) -> (i32, usize) {
    let (n, c) = val(s);
    (n as i32, c)
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the part of base/dicthan.pas that the accommodator uses: the
//! symbols of a vocabulary (TSymbol), a private vocabulary dict/\<name>.voc
//! (GetPrivateVoc) and a vocabulary of the library file mml.vct
//! (GetPublicVoc).
//!
//! Lines are byte strings; ReadLn ends a line at LF, CR LF or a lone CR
//! (`lines`). Pascal reads a symbol line into a ShortString: lines longer
//! than 255 characters are not supported (none in the MML).

/// StandardPriority
pub const STANDARD_PRIORITY: u8 = 64;
/// AvailableSymbols, in the order of 'A'..'Z'
pub const AVAILABLE_SYMBOLS: [u8; 8] = *b"GKLMORUV";

/// SymbolCounters: array['A'..'Z'] of word
pub type SymbolCounters = [u16; 26];

pub fn sc(c: u8) -> usize {
    (c - b'A') as usize
}

/// TSymbol
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Symbol {
    pub kind: u8,
    pub repr: Vec<u8>,
    pub infinitive: Vec<u8>,
    pub prior: u8,
}

/// TrimString: spaces only
pub fn trim(s: &[u8]) -> &[u8] {
    let b = s.iter().position(|&c| c != b' ').unwrap_or(s.len());
    let e = s.iter().rposition(|&c| c != b' ').map_or(b, |i| i + 1);
    &s[b..e]
}

/// Pos(' ', s) - 1, as an index
fn space(s: &[u8]) -> Option<usize> {
    s.iter().position(|&c| c == b' ')
}

/// InitVal of FPC's Val: blanks and tabs, a sign, the base ('$', 'x',
/// 'X', '0x', '0X' 16, '%' 2, '&' 8, else 10), leading zeros (not the
/// last character). Returns (the index of the first digit, negative, base).
fn init_val(s: &[u8]) -> (usize, bool, u64) {
    let mut c = 0;
    let (mut neg, mut base) = (false, 10);
    if s.is_empty() {
        return (c, neg, base);
    }
    while c < s.len() && matches!(s[c], b' ' | b'\t') {
        c += 1;
    }
    match s.get(c) {
        Some(b'-') => {
            neg = true;
            c += 1;
        }
        Some(b'+') => c += 1,
        _ => {}
    }
    match s.get(c) {
        Some(b'$' | b'x' | b'X') => {
            base = 16;
            c += 1;
        }
        Some(b'%') => {
            base = 2;
            c += 1;
        }
        Some(b'&') => {
            base = 8;
            c += 1;
        }
        Some(b'0') if matches!(s.get(c + 1), Some(b'x' | b'X')) => {
            base = 16;
            c += 2;
        }
        _ => {}
    }
    while c + 1 < s.len() && s[c] == b'0' {
        c += 1;
    }
    (c, neg, base)
}

/// The digits loop of FPC's Val from index `c` on, with `max` the
/// largest value: the value, or None when Val's code is not 0 (a
/// character not a digit of the base, an overflow). #0 ends the number.
fn val_digits(s: &[u8], mut c: usize, base: u64, max: u64) -> Option<u64> {
    if c >= s.len() {
        return None;
    }
    if s[c] == 0 {
        // code 0 only after a '0' (the value is 0 anyway)
        return (c > 0 && s[c - 1] == b'0').then_some(0);
    }
    let mut t: u64 = 0;
    while c < s.len() {
        let u = match s[c] {
            b'0'..=b'9' => (s[c] - b'0') as u64,
            b'A'..=b'F' => (s[c] - b'A' + 10) as u64,
            b'a'..=b'f' => (s[c] - b'a' + 10) as u64,
            0 => break,
            _ => 16,
        };
        if u >= base || (max - u) / base < t {
            return None;
        }
        t = t * base + u;
        c += 1;
    }
    Some(t)
}

/// Val(s, x, code) of FPC (3.2, 64-bit) for a signed x of `size` bytes
/// (fpc_Val_SInt_ShortStr): the 64-bit value, or None when code <> 0.
/// Decimal numbers go up to High(Int64) (Low(Int64) when negative),
/// $hex/%bin/&oct up to High(QWord), sign-extended from `size` bytes when
/// not negative. The value is not range-checked against `size` (x gets
/// its low bytes).
pub fn val_signed(s: &[u8], size: u32) -> Option<i64> {
    let (c, neg, base) = init_val(s);
    let max = if base == 10 {
        i64::MAX as u64 + neg as u64
    } else {
        u64::MAX
    };
    let t = val_digits(s, c, base, max)?;
    let mut v = t as i64;
    if neg {
        v = v.wrapping_neg();
    } else if base != 10 {
        v = match size {
            1 => v as i8 as i64,
            2 => v as i16 as i64,
            4 => v as i32 as i64,
            _ => v,
        };
    }
    Some(v)
}

/// Val(s, x, code) of FPC for an unsigned x (fpc_Val_UInt_ShortStr): the
/// 64-bit value (x gets its low bytes), or None when code <> 0 (a sign
/// '-' included). On an error Val sets x to 0.
pub fn val_unsigned(s: &[u8]) -> Option<u64> {
    let (c, neg, base) = init_val(s);
    if neg {
        return None;
    }
    val_digits(s, c, base, u64::MAX)
}

/// IsValidSymbol
pub fn is_valid_symbol(line: &[u8]) -> bool {
    let l = trim(line);
    if l.len() <= 1 {
        return false;
    }
    let kind = l[0];
    if !AVAILABLE_SYMBOLS.contains(&kind) {
        return false;
    }
    let l = &l[1..];
    match kind {
        b'O' => match space(l) {
            None => true,
            Some(p) => {
                // Val into an integer (longint): no range check, an
                // overflow of Int64 is an error
                let ok = val_signed(trim(&l[p..]), 4).is_some();
                ok && !trim(&l[..p]).is_empty()
            }
        },
        b'R' => match space(l) {
            None => true,
            Some(p) => space(trim(&l[p..])).is_none(),
        },
        _ => space(l).is_none(),
    }
}

impl Symbol {
    /// TSymbol.Extract (of a line that IsValidSymbol accepts)
    pub fn extract(line: &[u8]) -> Symbol {
        let kind = line[0];
        let mut s = Symbol {
            kind,
            repr: trim(&line[1..]).to_vec(),
            infinitive: Vec::new(),
            prior: 0,
        };
        match kind {
            b'O' => {
                s.prior = STANDARD_PRIORITY;
                if let Some(p) = space(&s.repr) {
                    let r = std::mem::take(&mut s.repr);
                    // Val into the byte Prior: its low byte (300 is 44), 0
                    // on an error (a negative number, an overflow of QWord)
                    s.prior = val_unsigned(trim(&r[p + 1..])).map_or(0, |v| v as u8);
                    s.repr = trim(&r[..p]).to_vec();
                }
            }
            b'R' => {
                if let Some(p) = space(&s.repr) {
                    let r = std::mem::take(&mut s.repr);
                    s.repr = trim(&r[..p]).to_vec();
                    s.infinitive = trim(&r[p + 1..]).to_vec();
                }
            }
            _ => {}
        }
        s
    }
}

/// The lines of a text file as ReadLn gives them while not Eof: a line
/// ends at LF, CR LF or a lone CR (FPC's ReadLn); the last one may have
/// no end.
pub fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut pos = 0;
    std::iter::from_fn(move || {
        if pos >= text.len() {
            return None;
        }
        let b = pos;
        while pos < text.len() && text[pos] != b'\n' && text[pos] != b'\r' {
            pos += 1;
        }
        let line = &text[b..pos];
        if pos < text.len() {
            if text[pos] == b'\r' && text.get(pos + 1) == Some(&b'\n') {
                pos += 1;
            }
            pos += 1;
        }
        Some(line)
    })
}

/// GetPrivateVoc (TVocabulary.ReadPrivateVoc) of the contents of an
/// existing file: the valid symbol lines, in order.
pub fn read_private_voc(text: &[u8]) -> Vec<Symbol> {
    let mut reprs = Vec::new();
    let mut pos = 0;
    loop {
        // seekEOF skips blanks, tabs and line ends (also those starting
        // the next line)
        while pos < text.len() && matches!(text[pos], b' ' | b'\t' | b'\n' | b'\r') {
            pos += 1;
        }
        let Some(line) = lines(&text[pos..]).next() else {
            break;
        };
        pos += line.len();
        if text.get(pos) == Some(&b'\r') && text.get(pos + 1) == Some(&b'\n') {
            pos += 1;
        }
        pos = (pos + 1).min(text.len());
        let l = trim(line);
        if l.len() > 1 && is_valid_symbol(l) {
            reprs.push(Symbol::extract(l));
        }
    }
    reprs
}

/// GetPublicVoc: the vocabulary `name` of mml.vct (the first line
/// "#\<name>"), None when there is none. TVocabulary.LoadVoc reads the
/// counts line and then as many symbol lines as the counts add up to;
/// TSymbol.Load trims each, and leaves an empty or invalid line without
/// a symbol (here: kind 0).
pub fn get_public_voc(vct: &[u8], name: &[u8]) -> Option<Vec<Symbol>> {
    let mut it = lines(vct);
    while let Some(l) = it.next() {
        if l.first() == Some(&b'#') && &l[1..] == name {
            let counts = it.next().unwrap_or(b"");
            let mut n: i64 = 0;
            for w in counts
                .split(|&c| c == b' ')
                .filter(|w| !w.is_empty())
                .take(AVAILABLE_SYMBOLS.len())
            {
                n += val_signed(&w[1..], 4).map_or(0, |v| v as i32 as i64);
            }
            let mut reprs = Vec::new();
            for _ in 0..n {
                let l = trim(it.next().unwrap_or(b""));
                if !l.is_empty() && is_valid_symbol(l) {
                    reprs.push(Symbol::extract(l));
                } else {
                    reprs.push(Symbol::default());
                }
            }
            return Some(reprs);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols() {
        assert!(is_valid_symbol(b"Oqux 70"));
        assert!(!is_valid_symbol(b"G0 K0 L0"));
        assert!(!is_valid_symbol(b"V foo"));
        assert!(is_valid_symbol(b"Rare_c=-comparable"));
        assert!(!is_valid_symbol(b"Ra b c"));
        let s = Symbol::extract(b"O\\+\\ 30");
        assert_eq!((s.repr.as_slice(), s.prior), (&b"\\+\\"[..], 30));
        let s = Symbol::extract(b"Rc= is_less");
        assert_eq!(
            (s.repr.as_slice(), s.infinitive.as_slice()),
            (&b"c="[..], &b"is_less"[..])
        );
        assert_eq!(Symbol::extract(b"Oa").prior, STANDARD_PRIORITY);
    }

    #[test]
    fn fpc_val() {
        // as FPC 3.2.2 -Sd gives them
        assert_eq!(val_signed(b"99999999999", 4), Some(99999999999));
        assert_eq!(val_signed(b"9223372036854775808", 4), None);
        assert_eq!(val_signed(b"-9223372036854775808", 4), Some(i64::MIN));
        assert_eq!(val_signed(b"$FFFFFFFFFFFFFFFF", 4), Some(-1));
        assert_eq!(val_signed(b"$FFFFFFFF", 4), Some(-1));
        assert_eq!(val_signed(b"x10", 4), Some(16));
        assert_eq!(val_signed(b"&17", 4), Some(15));
        assert_eq!(val_signed(b"%101", 4), Some(5));
        assert_eq!(val_signed(b"-$5", 4), Some(-5));
        assert_eq!(val_signed(b"1 2", 4), None);
        assert_eq!(val_signed(b"$", 4), None);
        assert_eq!(val_signed(b"", 4), None);
        assert_eq!(val_unsigned(b"300").map(|v| v as u8), Some(44));
        assert_eq!(val_unsigned(b"99999999999").map(|v| v as u8), Some(255));
        assert_eq!(val_unsigned(b"18446744073709551615"), Some(u64::MAX));
        assert_eq!(val_unsigned(b"18446744073709551616"), None);
        assert_eq!(val_unsigned(b"-0"), None);
        assert_eq!(val_unsigned(b"0X10"), Some(16));
    }

    #[test]
    fn readln_lines() {
        let l: Vec<&[u8]> = lines(b"a\r\nb\rc\n\nd").collect();
        assert_eq!(l, [&b"a"[..], b"b", b"c", b"", b"d"]);
        assert_eq!(lines(b"a\r").count(), 1);
        assert_eq!(lines(b"").count(), 0);
        let v = read_private_voc(b"Rcrlf\r\nOcr 5\r\n\n  Vlast");
        let r: Vec<&[u8]> = v.iter().map(|s| &s.repr[..]).collect();
        assert_eq!(r, [&b"crlf"[..], b"cr", b"last"]);
        assert_eq!(v[1].prior, 5);
    }

    #[test]
    fn public() {
        let vct =
            b"#A\nG0 K0 L0 M1 O1 R0 U0 V0 \nMfoo\nO+ 32\n#B\nG0 K0 L0 M0 O0 R0 U0 V1 \nVbar\n";
        let a = get_public_voc(vct, b"A").unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[1].prior, 32);
        assert_eq!(get_public_voc(vct, b"B").unwrap()[0].repr, b"bar");
        assert!(get_public_voc(vct, b"C").is_none());
    }
}

//! Port of the part of base/dicthan.pas that the accommodator uses: the
//! symbols of a vocabulary (TSymbol), a private vocabulary dict/<name>.voc
//! (GetPrivateVoc) and a vocabulary of the library file mml.vct
//! (GetPublicVoc).
//!
//! Lines are byte strings; ReadLn ends a line at LF (the library files
//! have no CR). Pascal reads a symbol line into a ShortString: lines longer
//! than 255 characters are not supported (none in the MML).

/// StandardPriority
pub const STANDARD_PRIORITY: u8 = 64;
/// AvailableSymbols, in the order of 'A'..'Z'
pub const AVAILABLE_SYMBOLS: [u8; 8] = [b'G', b'K', b'L', b'M', b'O', b'R', b'U', b'V'];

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

/// Val(s, x, code) for a decimal integer: None when code <> 0. (The
/// Pascal Val also takes $hex, %bin and &oct; the library files have only
/// decimal priorities.)
fn val(s: &[u8]) -> Option<i64> {
    let (neg, d) = match s.first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    if d.is_empty() || !d.iter().all(u8::is_ascii_digit) || d.len() > 18 {
        return None;
    }
    let v: i64 = std::str::from_utf8(d).ok()?.parse().ok()?;
    Some(if neg { -v } else { v })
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
                // Val into an integer: a value beyond 32 bits is an error too
                let ok = val(trim(&l[p..])).is_some_and(|v| i32::try_from(v).is_ok());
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
                    // Val into a byte: out of range is an error, Prior 0
                    s.prior = val(trim(&r[p + 1..])).and_then(|v| u8::try_from(v).ok()).unwrap_or(0);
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

/// The lines of a text file as ReadLn gives them
pub fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    let t = text.strip_suffix(b"\n").unwrap_or(text);
    t.split(|&c| c == b'\n').filter(move |_| !text.is_empty())
}

/// GetPrivateVoc (TVocabulary.ReadPrivateVoc) of the contents of an
/// existing file: the valid symbol lines, in order.
pub fn read_private_voc(text: &[u8]) -> Vec<Symbol> {
    let mut reprs = Vec::new();
    for line in lines(text) {
        let l = trim(line);
        // seekEOF skips trailing blank lines, which are too short anyway
        if l.len() > 1 && is_valid_symbol(l) {
            reprs.push(Symbol::extract(l));
        }
    }
    reprs
}

/// GetPublicVoc: the vocabulary `name` of mml.vct (the first line
/// "#<name>"), None when there is none. TVocabulary.LoadVoc reads the
/// counts line and then as many symbol lines as the counts add up to;
/// TSymbol.Load trims each, and leaves an empty or invalid line without
/// a symbol (here: kind 0).
pub fn get_public_voc(vct: &[u8], name: &[u8]) -> Option<Vec<Symbol>> {
    let mut it = lines(vct);
    while let Some(l) = it.next() {
        if l.first() == Some(&b'#') && &l[1..] == name {
            let counts = it.next().unwrap_or(b"");
            let mut n: i64 = 0;
            for w in counts.split(|&c| c == b' ').filter(|w| !w.is_empty()).take(AVAILABLE_SYMBOLS.len()) {
                n += val(&w[1..]).unwrap_or(0);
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
        assert_eq!((s.repr.as_slice(), s.infinitive.as_slice()), (&b"c="[..], &b"is_less"[..]));
        assert_eq!(Symbol::extract(b"Oa").prior, STANDARD_PRIORITY);
    }

    #[test]
    fn public() {
        let vct = b"#A\nG0 K0 L0 M1 O1 R0 U0 V0 \nMfoo\nO+ 32\n#B\nG0 K0 L0 M0 O0 R0 U0 V1 \nVbar\n";
        let a = get_public_voc(vct, b"A").unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[1].prior, 32);
        assert_eq!(get_public_voc(vct, b"B").unwrap()[0].repr, b"bar");
        assert!(get_public_voc(vct, b"C").is_none());
    }
}

//! Port of the parser part of base/pragmas.pas: SetParserPragma (the
//! proof pragma $P+/$P-, ProofPragma) and CanceledPragma. The verifier
//! pragmas (InsertPragma, CompletePragmas and their sets) are not used by
//! the parser and are not ported.

/// SetParserPragma: the new value of ProofPragma.
pub fn set_parser_pragma(prg: &[u8], proof_pragma: &mut bool) {
    if prg.starts_with(b"$P+") {
        *proof_pragma = true;
    }
    if prg.starts_with(b"$P-") {
        *proof_pragma = false;
    }
}

/// CanceledPragma: (aKind, aNbr); aKind is b' ' if aPrg is not a $C pragma
/// of kind D, S or T, and aNbr is then left as `nbr` (a var parameter).
pub fn canceled_pragma(prg: &[u8], nbr: i32) -> (u8, i32) {
    let mut kind = b' ';
    let mut nbr = nbr;
    if prg.starts_with(b"$C") && prg.len() >= 3 && matches!(prg[2], b'D' | b'S' | b'T') {
        kind = prg[2];
        let rest = &prg[3..];
        // TrimString: leading and trailing spaces
        let start = rest.iter().position(|&c| c != b' ').unwrap_or(rest.len());
        let end = rest
            .iter()
            .rposition(|&c| c != b' ')
            .map_or(start, |e| e + 1);
        let s = &rest[start..end.max(start)];
        nbr = 1;
        if !s.is_empty() {
            let k = s
                .iter()
                .position(|c| !c.is_ascii_digit())
                .unwrap_or(s.len());
            let digits = &s[..k];
            if !digits.is_empty() {
                // Val: on overflow aNbr is left as it is (lCod <> 0)
                if let Ok(v) = std::str::from_utf8(digits).unwrap().parse::<i32>() {
                    nbr = v;
                }
            }
        }
    }
    (kind, nbr)
}

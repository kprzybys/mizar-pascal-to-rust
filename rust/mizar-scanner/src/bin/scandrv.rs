// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The Rust counterpart of tests/scanner/scandrv.dpr, with the same output:
//!   scandrv [-l] article   (with article.dct in place)
//! Reproduces mscanner.ReadToken around the scanner and writes article.idx
//! like TokensCollection.SaveXDct.

use mizar_scanner::{Dictionary, Position, Scanner, Token, EOT, ERROR_SYMBOL};
use std::io::Write;

/// The kind of the reserved word `begin` (sy_Begin).
const SY_BEGIN: u8 = 178;
const TOO_LONG_LINE: i32 = 200;

/// xml_inout.QuoteStrForXML.
fn quote(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    for &c in s {
        if c.is_ascii_alphanumeric() || b"- ,.\\/_[]!;:=".contains(&c) {
            out.push(c);
        } else {
            out.extend_from_slice(format!("&#x{c:02X};").as_bytes());
        }
    }
    out
}

fn main() -> std::io::Result<()> {
    let mut long_lines = false;
    let mut article = None;
    for a in std::env::args().skip(1) {
        if let Some(opts) = a.strip_prefix('-') {
            long_lines |= opts.contains('l');
        } else {
            article = Some(a);
        }
    }
    let article = article.expect("usage: scandrv [-l] article");
    let dict = Dictionary::parse(std::fs::read(format!("{article}.dct"))?);
    let mut scanner = Scanner::new(std::fs::read(format!("{article}.miz"))?, dict, long_lines);

    let out = std::io::stdout();
    let mut out = std::io::BufWriter::new(out.lock());
    // mscanner.StartScaner and ReadToken
    let mut ahead: Token = scanner.token.clone();
    loop {
        let cur = ahead;
        let cur_pos: Position = cur.pos;
        if cur.kind == SY_BEGIN {
            scanner.allowed[b'_' as usize] = 0;
        }
        if cur.kind == ERROR_SYMBOL && cur.nr == TOO_LONG_LINE {
            writeln!(out, "E {} {} {}", cur_pos.line, cur_pos.col, cur.nr)?;
        }
        scanner.get_token();
        ahead = scanner.token.clone();
        out.write_all(
            format!(
                "T {} {} {} {} ",
                cur.kind, cur.nr, cur_pos.line, cur_pos.col
            )
            .as_bytes(),
        )?;
        out.write_all(&cur.spelling)?;
        out.write_all(b"\n")?;
        if cur.kind == EOT {
            break;
        }
    }
    out.flush()?;

    // FinishScanning: TokensCollection.SaveXDct of the identifiers
    let mut mizfiles = std::env::var("MIZFILES").unwrap_or_default();
    if !mizfiles.ends_with('/') {
        mizfiles.push('/');
    }
    let mut x = Vec::new();
    x.extend_from_slice(b"<?xml version=\"1.0\"?>\n<Symbols aid=\"");
    x.extend_from_slice(article.to_uppercase().as_bytes());
    x.extend_from_slice(b"\" mizfiles=\"");
    x.extend_from_slice(&quote(mizfiles.as_bytes()));
    x.extend_from_slice(b"\">\n");
    for (kind, nr, s) in &scanner.idents.items {
        x.extend_from_slice(b" <Symbol kind=\"");
        x.extend_from_slice(&quote(&[*kind]));
        x.extend_from_slice(format!("\" nr=\"{nr}\" name=\"").as_bytes());
        x.extend_from_slice(&quote(s));
        x.extend_from_slice(b"\"/>\n");
    }
    x.extend_from_slice(b"</Symbols>\n");
    std::fs::write(format!("{article}.idx"), x)
}

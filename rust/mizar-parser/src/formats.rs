// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of base/_formats.pas: the symbol formats (kind, symbol number,
//! arities) of an article's environment, read from .frm, extended by the
//! parser and written to .frx, and the functor priorities.

use crate::xml::{XmlAttrKind, XmlElemKind, XmlOutStream};
use crate::xml_parser::{ElementState, XmlParser};
use std::cmp::Ordering;

/// MFormatObj and its descendants. The argument counts are bytes in Pascal
/// (fRightArgsNbr, fLeftArgsNbr, fArgsNbr): larger values wrap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// MPrefixFormatObj: kinds M, V, U, J, L, G.
    Prefix { kind: u8, nr: i32, right_args: u8 },
    /// MInfixFormatObj: kinds O, R.
    Infix {
        kind: u8,
        nr: i32,
        left_args: u8,
        right_args: u8,
    },
    /// MBracketFormatObj: kind K, `nr` is the left symbol.
    Bracket {
        nr: i32,
        right_symbol: i32,
        args: u8,
        left_args: u8,
        right_args: u8,
    },
}

impl Format {
    /// fSymbol.Kind
    pub fn kind(&self) -> u8 {
        match *self {
            Format::Prefix { kind, .. } | Format::Infix { kind, .. } => kind,
            Format::Bracket { .. } => b'K',
        }
    }

    /// fSymbol.Nr
    pub fn nr(&self) -> i32 {
        match *self {
            Format::Prefix { nr, .. } | Format::Infix { nr, .. } | Format::Bracket { nr, .. } => nr,
        }
    }

    fn right_args(&self) -> u8 {
        match *self {
            Format::Prefix { right_args, .. }
            | Format::Infix { right_args, .. }
            | Format::Bracket { right_args, .. } => right_args,
        }
    }

    fn left_args(&self) -> u8 {
        match *self {
            Format::Infix { left_args, .. } | Format::Bracket { left_args, .. } => left_args,
            Format::Prefix { .. } => 0,
        }
    }
}

impl Format {
    /// MFormatObj.Out_Format (aFormNr 0: no nr attribute)
    pub fn out_format(&self, o: &mut XmlOutStream, form_nr: i32) {
        o.out_x_el_start(XmlElemKind::ElFormat.name());
        o.out_x_attr(XmlAttrKind::AtKind.name(), &[self.kind()]);
        if form_nr > 0 {
            o.out_x_int_attr(XmlAttrKind::AtNr.name(), form_nr);
        }
        o.out_x_int_attr(XmlAttrKind::AtSymbolNr.name(), self.nr());
        match *self {
            Format::Prefix { right_args, .. } => {
                o.out_x_int_attr(XmlAttrKind::AtArgNr.name(), right_args as i32)
            }
            Format::Infix {
                left_args,
                right_args,
                ..
            } => {
                o.out_x_int_attr(
                    XmlAttrKind::AtArgNr.name(),
                    left_args as i32 + right_args as i32,
                );
                o.out_x_int_attr(XmlAttrKind::AtLeftArgNr.name(), left_args as i32);
            }
            Format::Bracket {
                right_symbol, args, ..
            } => {
                o.out_x_int_attr(XmlAttrKind::AtArgNr.name(), args as i32);
                o.out_x_int_attr(XmlAttrKind::AtRightSymbolNr.name(), right_symbol);
            }
        }
        o.out_x_el_end0();
    }
}

/// CompareFormats. The Pascal function starts from 1 and only assigns -1
/// or 0, so whatever is not "less" or "equal" compares as greater.
pub fn compare_formats(a: &Format, b: &Format) -> Ordering {
    use Ordering::*;
    if a.kind() != b.kind() {
        return if a.kind() < b.kind() { Less } else { Greater };
    }
    if a.nr() != b.nr() {
        return if a.nr() < b.nr() { Less } else { Greater };
    }
    let cmp = |x: u8, y: u8| x.cmp(&y);
    match a.kind() {
        b'J' | b'U' => Equal,
        b'G' | b'L' | b'M' | b'V' => cmp(a.right_args(), b.right_args()),
        b'O' | b'R' => cmp(a.left_args(), b.left_args()).then(cmp(a.right_args(), b.right_args())),
        b'K' => {
            let (
                Format::Bracket {
                    right_symbol: r1,
                    args: n1,
                    ..
                },
                Format::Bracket {
                    right_symbol: r2,
                    args: n2,
                    ..
                },
            ) = (a, b)
            else {
                return Greater;
            };
            r1.cmp(r2)
                .then(n1.cmp(n2))
                .then(cmp(a.left_args(), b.left_args()))
                .then(cmp(a.right_args(), b.right_args()))
        }
        _ => Greater,
    }
}

/// BinIntFunc as used for gPriority: (kind, symbol number) -> priority,
/// sorted by the pair.
#[derive(Default, Debug)]
pub struct Priorities {
    pub list: Vec<(i32, i32, i32)>,
}

impl Priorities {
    fn search(&self, x1: i32, x2: i32) -> Result<usize, usize> {
        self.list
            .binary_search_by(|&(a, b, _)| (a, b).cmp(&(x1, x2)))
    }

    /// BinIntFunc.Assign: a pair already present with another value is a
    /// run-time error in Pascal (RunError).
    pub fn assign(&mut self, x1: i32, x2: i32, y: i32) {
        match self.search(x1, x2) {
            Ok(i) => assert!(self.list[i].2 == y, "BinIntFunc.Assign: duplicate"),
            Err(i) => self.list.insert(i, (x1, x2, y)),
        }
    }

    /// BinIntFunc.Value: a missing pair is a run-time error in Pascal.
    pub fn value(&self, x1: i32, x2: i32) -> i32 {
        match self.search(x1, x2) {
            Ok(i) => self.list[i].2,
            Err(_) => panic!("BinIntFunc.Value: not in the domain"),
        }
    }
}

/// MFormatsList: the formats in order of insertion (their numbers are the
/// positions from 1), with a sorted index; a format already present is not
/// inserted again.
#[derive(Default, Debug)]
pub struct Formats {
    pub items: Vec<Format>,
    index: Vec<usize>,
    pub priority: Priorities,
}

impl Formats {
    /// MSortedList.Find: the first sorted position not less than f.
    fn find(&self, f: &Format) -> (bool, usize) {
        let pos = self
            .index
            .partition_point(|&i| compare_formats(&self.items[i], f) == Ordering::Less);
        let found = pos < self.index.len()
            && compare_formats(&self.items[self.index[pos]], f) == Ordering::Equal;
        (found, pos)
    }

    fn insert(&mut self, f: Format) {
        let (found, pos) = self.find(&f);
        if !found {
            self.items.push(f);
            self.index.insert(pos, self.items.len() - 1);
        }
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// gFormatsColl.Done: the collection is emptied (and stays usable);
    /// gPriority, a separate global in Pascal, is kept.
    pub fn done(&mut self) {
        self.items.clear();
        self.index.clear();
    }

    /// The number (from 1) of format f, 0 if absent (the LookUp_ functions).
    fn look_up(&self, f: &Format) -> i32 {
        match self.find(f) {
            (true, pos) => self.index[pos] as i32 + 1,
            _ => 0,
        }
    }

    /// The Collect*Form functions: the number of f, inserted if absent.
    fn collect(&mut self, f: Format) -> i32 {
        let nr = self.look_up(&f);
        if nr != 0 {
            return nr;
        }
        let nr = self.count() as i32 + 1;
        self.insert(f);
        nr
    }

    pub fn look_up_prefix_format(&self, kind: u8, nr: i32, args: i32) -> i32 {
        assert!(b"MVUJLG".contains(&kind), "Mizassert 3300");
        self.look_up(&Format::Prefix {
            kind,
            nr,
            right_args: args as u8,
        })
    }

    pub fn look_up_func_format(&self, nr: i32, left: i32, right: i32) -> i32 {
        self.look_up(&Format::Infix {
            kind: b'O',
            nr,
            left_args: left as u8,
            right_args: right as u8,
        })
    }

    pub fn look_up_bracket_format(&self, l: i32, r: i32, args: i32, left: i32, right: i32) -> i32 {
        self.look_up(&bracket(l, r, args, left, right))
    }

    pub fn look_up_pred_format(&self, nr: i32, left: i32, right: i32) -> i32 {
        self.look_up(&Format::Infix {
            kind: b'R',
            nr,
            left_args: left as u8,
            right_args: right as u8,
        })
    }

    /// CollectFormat: the new number, or 0 if the format was present.
    pub fn collect_format(&mut self, f: Format) -> i32 {
        if self.find(&f).0 {
            return 0;
        }
        let nr = self.count() as i32 + 1;
        self.insert(f);
        nr
    }

    pub fn collect_prefix_form(&mut self, kind: u8, nr: i32, args: i32) -> i32 {
        assert!(b"MVUJLG".contains(&kind), "Mizassert 3300");
        self.collect(Format::Prefix {
            kind,
            nr,
            right_args: args as u8,
        })
    }

    pub fn collect_func_form(&mut self, nr: i32, left: i32, right: i32) -> i32 {
        self.collect(Format::Infix {
            kind: b'O',
            nr,
            left_args: left as u8,
            right_args: right as u8,
        })
    }

    pub fn collect_bracket_form(
        &mut self,
        l: i32,
        r: i32,
        args: i32,
        left: i32,
        right: i32,
    ) -> i32 {
        self.collect(bracket(l, r, args, left, right))
    }

    pub fn collect_pred_form(&mut self, nr: i32, left: i32, right: i32) -> i32 {
        self.collect(Format::Infix {
            kind: b'R',
            nr,
            left_args: left as u8,
            right_args: right as u8,
        })
    }

    /// MFormatsList.LoadFormats: the Format elements, then the Priority
    /// elements of a .frm file.
    pub fn load(text: &[u8]) -> Formats {
        let mut fs = Formats::default();
        let elements = elements(text);
        assert!(!elements.is_empty(), "MizAssert 7503");
        for (name, attrs) in elements {
            let attr = |n: &str| -> Option<&Vec<u8>> {
                attrs
                    .iter()
                    .find(|(k, _)| k == n.as_bytes())
                    .map(|(_, v)| v)
            };
            let int = |n: &str| -> i32 {
                std::str::from_utf8(attr(n).unwrap_or_else(|| panic!("missing attribute {n}")))
                    .ok()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or_else(|| panic!("bad integer attribute {n}"))
            };
            let kind = || attr("kind").expect("kind")[0];
            match name.as_slice() {
                b"Formats" => {}
                b"Format" => {
                    // In_Format
                    let (k, nr, args) = (kind(), int("symbolnr"), int("argnr"));
                    let f = match k {
                        b'O' | b'R' => {
                            let left = int("leftargnr");
                            Format::Infix {
                                kind: k,
                                nr,
                                left_args: left as u8,
                                right_args: (args - left) as u8,
                            }
                        }
                        b'J' | b'U' | b'V' | b'G' | b'L' | b'M' => Format::Prefix {
                            kind: k,
                            nr,
                            right_args: args as u8,
                        },
                        b'K' => bracket(nr, int("rightsymbolnr"), args, 0, 0),
                        _ => panic!("RunTimeError 2019"),
                    };
                    fs.insert(f);
                }
                b"Priority" => {
                    let k = kind();
                    assert!(b"OLK".contains(&k), "Mizassert 3300");
                    fs.priority.assign(k as i32, int("symbolnr"), int("value"));
                }
                _ => panic!("unexpected element in formats file"),
            }
        }
        fs
    }

    /// MFormatsList.LoadFormats: the structure of the file is checked as
    /// the Pascal reader does (XMLASSERT: MizAssert 7503, AcceptEndState:
    /// 7500, a priority kind not O, L, K: 3300, a format kind unknown:
    /// RunTimeError 2019); the formats are then those of `load`.
    pub fn load_checked(text: &[u8]) -> Formats {
        let mut p = XmlParser::init_parsing(text.to_vec());
        let xml_assert = |c: bool| assert!(c, "MizAssert 7503 (errWrongXMLElement)");
        let accept_end = |p: &mut XmlParser| {
            p.next_element_state();
            assert!(
                p.state == ElementState::EEnd,
                "MizAssert 7500 (errElRedundant)"
            );
        };
        let kind = |p: &XmlParser| p.get_attr(b"kind").first().copied().unwrap_or(0);
        p.next_element_state();
        xml_assert(p.el_name == b"Formats");
        p.next_element_state();
        while p.state != ElementState::EEnd && p.el_name == b"Format" {
            let k = kind(&p);
            p.get_int_attr(b"symbolnr");
            p.get_int_attr(b"argnr");
            match k {
                b'O' | b'R' => {
                    p.get_int_attr(b"leftargnr");
                }
                b'J' | b'U' | b'V' | b'G' | b'L' | b'M' => {}
                b'K' => {
                    p.get_int_attr(b"rightsymbolnr");
                }
                _ => panic!("RunTimeError 2019"),
            }
            accept_end(&mut p);
            p.next_element_state();
        }
        while p.state != ElementState::EEnd {
            xml_assert(p.el_name == b"Priority");
            let k = kind(&p);
            p.get_int_attr(b"symbolnr");
            assert!(matches!(k, b'O' | b'L' | b'K'), "MizAssert 3300");
            p.get_int_attr(b"value");
            accept_end(&mut p);
            p.next_element_state();
        }
        Formats::load(text)
    }

    /// MFormatsList.StoreFormats: the .frx text.
    pub fn store(&self) -> Vec<u8> {
        let mut o = String::from("<?xml version=\"1.0\"?>\n<Formats>\n");
        for (z, f) in self.items.iter().enumerate() {
            // MFormatObj.Out_Format with aFormNr = z + 1
            o += &format!(
                " <Format kind=\"{}\" nr=\"{}\" symbolnr=\"{}\"",
                f.kind() as char,
                z + 1,
                f.nr()
            );
            match *f {
                Format::Prefix { right_args, .. } => o += &format!(" argnr=\"{right_args}\""),
                Format::Infix {
                    left_args,
                    right_args,
                    ..
                } => {
                    o += &format!(
                        " argnr=\"{}\" leftargnr=\"{left_args}\"",
                        left_args as i32 + right_args as i32
                    )
                }
                Format::Bracket {
                    right_symbol, args, ..
                } => o += &format!(" argnr=\"{args}\" rightsymbolnr=\"{right_symbol}\""),
            }
            o += "/>\n";
        }
        for &(x1, x2, y) in &self.priority.list {
            o += &format!(
                " <Priority kind=\"{}\" symbolnr=\"{x2}\" value=\"{y}\"/>\n",
                x1 as u8 as char
            );
        }
        o += "</Formats>\n";
        o.into_bytes()
    }
}

fn bracket(l: i32, r: i32, args: i32, left: i32, right: i32) -> Format {
    Format::Bracket {
        nr: l,
        right_symbol: r,
        args: args as u8,
        left_args: left as u8,
        right_args: right as u8,
    }
}

/// A start tag: the element name and its (name, value) attributes.
type StartTag = (Vec<u8>, Vec<(Vec<u8>, Vec<u8>)>);

/// The start tags of a small machine-written XML file, with their
/// attributes (values unquoted: &#xNN; as written by QuoteStrForXML).
fn elements(text: &[u8]) -> Vec<StartTag> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(off) = text[i..].iter().position(|&c| c == b'<') {
        i += off + 1;
        if matches!(text.get(i), Some(b'?' | b'/' | b'!')) {
            continue;
        }
        let end = i + text[i..]
            .iter()
            .position(|&c| c == b'>')
            .expect("MizAssert 7502");
        let tag = &text[i..end];
        let tag = tag.strip_suffix(b"/").unwrap_or(tag);
        let name_end = tag
            .iter()
            .position(|c| c.is_ascii_whitespace())
            .unwrap_or(tag.len());
        let mut attrs = Vec::new();
        let mut rest = &tag[name_end..];
        while let Some(eq) = rest.iter().position(|&c| c == b'=') {
            let key = rest[..eq].trim_ascii().to_vec();
            let q1 = eq
                + 1
                + rest[eq + 1..]
                    .iter()
                    .position(|&c| c == b'"')
                    .expect("attribute quote");
            let q2 = q1
                + 1
                + rest[q1 + 1..]
                    .iter()
                    .position(|&c| c == b'"')
                    .expect("attribute quote");
            attrs.push((key, unquote(&rest[q1 + 1..q2])));
            rest = &rest[q2 + 1..];
        }
        out.push((tag[..name_end].to_vec(), attrs));
        i = end + 1;
    }
    out
}

fn unquote(v: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < v.len() {
        if v[i..].starts_with(b"&#x") && i + 5 < v.len() + 1 && v.get(i + 5) == Some(&b';') {
            let hex = std::str::from_utf8(&v[i + 3..i + 5])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            if let Some(c) = hex {
                out.push(c);
                i += 6;
                continue;
            }
        }
        out.push(v[i]);
        i += 1;
    }
    out
}

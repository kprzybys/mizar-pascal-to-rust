// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The streams of kernel/inout.pas that the environment uses:
//! MizXOutStream (the XML writer of the kernel: no indentation, since
//! OutIndent is a no-op without _XML_INDENTING), MizXInStream (the XML
//! reader, on mizar_parser's XmlParser) and MizInStream.InInt.

use mizar_parser::xml_parser::{val_int, ElementState, XmlParser, XmlTokenKind};

/// MizXOutStream, writing into memory; `into_bytes` gives the file.
pub struct MizXOutStream {
    buf: Vec<u8>,
}

impl MizXOutStream {
    /// OpenFile: the XML header gXMLHeader.
    pub fn open() -> MizXOutStream {
        MizXOutStream {
            buf: b"<?xml version=\"1.0\"?>\n".to_vec(),
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    /// What has been written so far
    pub fn bytes(&self) -> &[u8] {
        &self.buf
    }

    /// Out_XElStart: '<' and the name
    pub fn el_start(&mut self, el: &[u8]) {
        self.buf.push(b'<');
        self.buf.extend_from_slice(el);
    }

    /// Out_XAttrEnd
    pub fn attr_end(&mut self) {
        self.buf.extend_from_slice(b">\n");
    }

    /// Out_XElStart0: no attributes
    pub fn el_start0(&mut self, el: &[u8]) {
        self.el_start(el);
        self.attr_end();
    }

    /// Out_XElEnd0
    pub fn el_end0(&mut self) {
        self.buf.extend_from_slice(b"/>\n");
    }

    /// Out_XEl1: no attributes and no content
    pub fn el1(&mut self, el: &[u8]) {
        self.el_start(el);
        self.el_end0();
    }

    /// Out_XElEnd
    pub fn el_end(&mut self, el: &[u8]) {
        self.buf.extend_from_slice(b"</");
        self.buf.extend_from_slice(el);
        self.buf.extend_from_slice(b">\n");
    }

    /// Out_XAttr: the value is written as it is (no quoting)
    pub fn attr(&mut self, at: &[u8], val: &[u8]) {
        self.buf.push(b' ');
        self.buf.extend_from_slice(at);
        self.buf.extend_from_slice(b"=\"");
        self.buf.extend_from_slice(val);
        self.buf.push(b'"');
    }

    /// Out_XIntAttr
    pub fn int_attr(&mut self, at: &[u8], val: i32) {
        self.attr(at, val.to_string().as_bytes());
    }
}

/// MizXInStream: XMLParserObj with nElKind (here the element name, which,
/// as nElKind, is set by start tags only and kept at end tags). `vrf`
/// selects the readers of InVRFFileObj (the article's .xml read by the
/// checker stage) instead of those of InEnvFileObj (the environment).
pub struct MizXInStream {
    pub p: XmlParser,
    pub vrf: bool,
    /// InMMLFileObj (the accommodator's .dco reader): In_AttrColl keeps
    /// the attributes in file order (AtInsert) instead of inserting them
    /// sorted
    pub mml: bool,
}

impl MizXInStream {
    /// OpenFile (InitParsing)
    pub fn open(source: Vec<u8>) -> MizXInStream {
        MizXInStream {
            p: XmlParser::init_parsing(source),
            vrf: false,
            mml: false,
        }
    }

    /// InMMLFileObj.OpenFile
    pub fn open_mml(source: Vec<u8>) -> MizXInStream {
        MizXInStream {
            p: XmlParser::init_parsing(source),
            vrf: false,
            mml: true,
        }
    }

    /// InVRFFileObj.OpenFile
    pub fn open_vrf(source: Vec<u8>) -> MizXInStream {
        MizXInStream {
            p: XmlParser::init_parsing(source),
            vrf: true,
            mml: false,
        }
    }

    /// NextElementState. In the .xml file of the checker the end of the file
    /// is MizAssert(errElMissing): Pascal takes it for the end of the element,
    /// so a cut file gave terms without their arguments.
    pub fn next_element_state(&mut self) {
        assert!(
            !(self.vrf && self.p.cur_token_kind == XmlTokenKind::Eotx),
            "MizAssert 7501 (errElMissing): element expected, but end of file found"
        );
        self.p.next_element_state();
    }

    /// NextElementState into an element that must have a child, a formula or
    /// a term. At the end of a cut file it only sets eEnd and nElKind stays
    /// the element's own name, so the reader of the child would call itself
    /// for ever (Pascal: a stack overflow). MizAssert(errElMissing).
    pub fn enter_element(&mut self) {
        self.p.next_element_state();
        self.assert_not_cut();
    }

    /// MizAssert(errElMissing) at the end of a cut file
    pub fn assert_not_cut(&self) {
        assert!(
            !(self.at_end() && self.p.cur_token_kind == XmlTokenKind::Eotx),
            "MizAssert 7501 (errElMissing): element expected, but end of file found"
        );
    }

    /// NextTag (end tags set nElKind too)
    pub fn next_tag(&mut self) {
        self.p.next_tag();
    }

    /// NextTag until nElKind = aElem. Pascal does not check the end of the
    /// file and loops for ever on a cut file; here MizAssert(errElMissing).
    pub fn skip_to(&mut self, el: &[u8]) {
        while !self.el_is(el) {
            self.assert_not_cut();
            self.next_tag();
        }
    }

    /// nState = eEnd
    pub fn at_end(&self) -> bool {
        self.p.state == ElementState::EEnd
    }

    /// nElKind = aElem
    pub fn el_is(&self, el: &[u8]) -> bool {
        self.p.el_name == el
    }

    pub fn el(&self) -> &[u8] {
        &self.p.el_name
    }

    /// AcceptEndState: NextElementState, then MizAssert(errElRedundant,
    /// nState = eEnd).
    pub fn accept_end_state(&mut self) {
        self.next_element_state();
        assert_end(self);
    }

    /// GetAttr (a missing attribute is a run-time error)
    pub fn get_attr(&self, at: &[u8]) -> Vec<u8> {
        self.p.get_attr(at)
    }

    /// GetOptAttr
    pub fn get_opt_attr(&self, at: &[u8]) -> Option<Vec<u8>> {
        self.p.get_opt_attr(at)
    }

    /// GetIntAttr (Val; the error code is ignored)
    pub fn get_int_attr(&self, at: &[u8]) -> i32 {
        self.p.get_int_attr(at)
    }

    /// GetOptIntAttr: when the attribute is present aVal is set (by Val,
    /// so to 0 on an error) and the result says whether Val succeeded;
    /// when it is absent aVal is not changed.
    pub fn get_opt_int_attr(&self, at: &[u8], val: &mut i32) -> bool {
        match self.p.attr_object_of(at) {
            Some(s) => {
                *val = val_int(s);
                val_code_ok(s)
            }
            None => false,
        }
    }

    /// GetLexemAttrs: Kind is the first character of the kind attribute
    /// (if present), Nr by GetOptIntAttr; absent attributes leave the
    /// lexem unchanged.
    pub fn get_lexem_attrs(&self, kind_at: &[u8], nr_at: &[u8], kind: &mut u8, nr: &mut i32) {
        if let Some(k) = self.p.attr_object_of(kind_at) {
            *kind = *k
                .first()
                .expect("GetLexemAttrs: an empty kind attribute (Pascal reads garbage)");
        }
        self.get_opt_int_attr(nr_at, nr);
    }
}

/// MizAssert(errElRedundant, nState = eEnd)
pub fn assert_end(s: &MizXInStream) {
    assert!(
        s.at_end(),
        "MizAssert 7500 (errElRedundant): end of element expected"
    );
}

/// XMLASSERT(aCond): MizAssert(errWrongXMLElement, aCond)
pub fn xml_assert(cond: bool) {
    assert!(cond, "MizAssert 7503 (errWrongXMLElement)");
}

/// Whether Val(s, i, code) gives code 0 for an integer: optional leading
/// blanks, an optional sign and at least one decimal digit, nothing
/// after, no overflow. (Only used for the result of GetOptIntAttr, which
/// the loaders ignore.)
fn val_code_ok(s: &[u8]) -> bool {
    let t: Vec<u8> = s
        .iter()
        .copied()
        .skip_while(|&c| c == b' ' || c == b'\t')
        .collect();
    let digits = match t.first() {
        Some(b'+') | Some(b'-') => &t[1..],
        _ => &t[..],
    };
    !digits.is_empty()
        && digits.iter().all(|c| c.is_ascii_digit())
        && std::str::from_utf8(&t)
            .ok()
            .and_then(|x| x.parse::<i32>().ok())
            .is_some()
}

/// MizInStream with InInt only (the .ere file).
pub struct MizInStream {
    buf: Vec<u8>,
    ind: usize,
}

impl MizInStream {
    pub fn open(buf: Vec<u8>) -> MizInStream {
        MizInStream { buf, ind: 0 }
    }

    /// The current character; the end of the file is chr(26), as the
    /// Pascal buffer has it.
    fn cur(&self) -> u8 {
        self.buf.get(self.ind).copied().unwrap_or(26)
    }

    /// InInt: skips blanks and line ends, reads the decimal digits (no
    /// sign) and one blank after them. The end of the file is the
    /// run-time error 2200.
    pub fn in_int(&mut self) -> i32 {
        loop {
            while self.cur() == b' ' {
                self.ind += 1;
            }
            // InNewLines
            loop {
                let c = self.cur();
                assert!(c != 26, "RunTimeError 2200: end of file");
                if c == b'\n' || c == b'\r' {
                    self.ind += 1;
                } else {
                    break;
                }
            }
            if self.cur() != b' ' {
                break;
            }
        }
        assert!(self.cur() != 26, "RunTimeError 2200: end of file");
        let mut n: i32 = 0;
        while self.cur().is_ascii_digit() {
            n = n.wrapping_mul(10).wrapping_add((self.cur() - b'0') as i32);
            self.ind += 1;
        }
        if self.cur() == b' ' {
            self.ind += 1;
        }
        n
    }
}

/// QuoteXMLAttr
pub fn quote_xml_attr(s: &[u8]) -> Vec<u8> {
    let mut r = Vec::new();
    for &c in s {
        match c {
            b'"' => r.extend_from_slice(b"&quot;"),
            b'&' => r.extend_from_slice(b"&amp;"),
            b'<' => r.extend_from_slice(b"&lt;"),
            b'>' => r.extend_from_slice(b"&gt;"),
            c if c > 127 => r.extend_from_slice(format!("&#x{c:02X};").as_bytes()),
            c => r.push(c),
        }
    }
    r
}

impl MizXOutStream {
    /// Out_XMizQuotedAttr
    pub fn miz_quoted_attr(&mut self, at: &[u8], val: &[u8]) {
        self.attr(at, &quote_xml_attr(val));
    }

    /// OutString
    pub fn out_string(&mut self, s: &[u8]) {
        self.buf.extend_from_slice(s);
    }

    /// OutNewLine
    pub fn out_new_line(&mut self) {
        self.buf.push(b'\n');
    }
}

/// MizInStream as InFile (the .par file): InWord with Current, InInt,
/// InPos, InBool; also InString (the .sgl file) and the .cho file. (InPos also sets CurPos: see Kernel::in_pos.)
pub struct ParInStream {
    s: MizInStream,
    /// Current.Kind
    pub kind: u8,
    /// Current.Nr
    pub nr: i32,
}

impl ParInStream {
    pub fn open(buf: Vec<u8>) -> ParInStream {
        ParInStream {
            s: MizInStream::open(buf),
            kind: 0,
            nr: 0,
        }
    }

    /// InNewLines (line ends only; the end of the file is an error)
    fn in_new_lines(&mut self) {
        loop {
            let c = self.s.cur();
            assert!(c != 26, "RunTimeError 2200: end of file");
            if c == b'\n' || c == b'\r' {
                self.s.ind += 1;
            } else {
                break;
            }
        }
    }

    /// InWord: Current.Kind is the next character, and Current.Nr the
    /// number after a capital letter
    pub fn in_word(&mut self) {
        self.in_new_lines();
        let c = self.s.cur();
        assert!(c != 26, "RunTimeError 2200: end of file");
        self.kind = c;
        self.s.ind += 1;
        if c.is_ascii_uppercase() {
            self.nr = self.s.in_int();
        }
    }

    /// InInt
    pub fn in_int(&mut self) -> i32 {
        self.s.in_int()
    }

    /// InString: after InNewLines, the characters up to the next line end
    /// (the end of the file is an error)
    pub fn in_string(&mut self) -> Vec<u8> {
        self.in_new_lines();
        let mut r = Vec::new();
        loop {
            let c = self.s.cur();
            assert!(c != 26, "RunTimeError 2200: end of file");
            if c == b'\n' || c == b'\r' {
                break;
            }
            r.push(c);
            self.s.ind += 1;
        }
        r
    }

    /// InBool: InWord, then whether Current.Kind is '+'
    pub fn in_bool(&mut self) -> bool {
        self.in_word();
        self.kind == b'+'
    }

    /// InPos without the setting of CurPos
    pub fn in_pos_raw(&mut self) -> mizar_parser::Position {
        let line = self.in_int();
        let col = self.in_int();
        mizar_parser::Position { line, col }
    }
}

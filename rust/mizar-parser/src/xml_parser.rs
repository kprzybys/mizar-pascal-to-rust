// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of base/xml_parser.pas (XMLScannObj, XMLParserObj) and of the
//! input half of base/xml_inout.pas (XMLInStreamObj: GetOptAttr, GetAttr,
//! GetIntAttr; XMLToStr), as far as the .wsx reader uses them.
//!
//! The Pascal scanner reads the file line by line (readln) and appends a
//! space to every line; columns are 1-based. This is kept, so tokens never
//! span lines and an attribute value ends at the line end.
//!
//! Not ported (unused by the reader): NextTag, AcceptEndState,
//! AcceptStartState, the empty CloseStartTag, CloseEmptyElementTag and
//! ProcessEndTag (no-ops), UnexpectedXMLElem, QuoteXMLAttr. The bad-XML
//! run-time errors (ErrorRecovery, XMLASSERT, a missing required
//! attribute) are panics.

use mizar_scanner::Position;

/// XMLTokenKind
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XmlTokenKind {
    /// an error symbol
    Err,
    /// <?
    Bi,
    /// ?>
    Ei,
    /// <!
    Dt,
    /// <
    Lt,
    /// >
    Gt,
    /// </
    Et,
    /// />
    Ee,
    /// "
    Qt,
    /// =
    Eq,
    /// Entity (not produced: entities are part of identifiers)
    En,
    /// Identifier, Name
    Id,
    /// End of text
    Eotx,
}

/// TElementState
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementState {
    EStart,
    EEnd,
}

/// errBadXMLToken
pub const ERR_BAD_XML_TOKEN: i32 = 7506;
/// errMissingXMLAttribute
pub const ERR_MISSING_XML_ATTRIBUTE: i32 = 7502;

/// The CharKind table of XMLScannObj.GetToken: nonzero for the characters
/// that continue an identifier ('#', '&', '-', '.', digits, ':', ';',
/// letters, '_').
fn char_kind(c: u8) -> u8 {
    match c {
        b'a'..=b'z' | b'A'..=b'Z' => 1,
        b'0'..=b'9' => 2,
        b'#' | b'&' | b'-' | b'.' | b':' | b';' | b'_' => 3,
        _ => 0,
    }
}

/// Val(s, i, code) for an integer variable: leading spaces and tabs, an
/// optional sign, decimal digits. On an error (or overflow) the result is
/// 0, as FPC's Val gives. (The hexadecimal, octal and binary prefixes
/// that Val also accepts never occur in the files read here.)
pub fn val_int(s: &[u8]) -> i32 {
    let mut i = 0;
    while i < s.len() && (s[i] == b' ' || s[i] == b'\t') {
        i += 1;
    }
    let mut negative = false;
    if i < s.len() && (s[i] == b'-' || s[i] == b'+') {
        negative = s[i] == b'-';
        i += 1;
    }
    if i >= s.len() {
        return 0;
    }
    let mut v: i64 = 0;
    for &c in &s[i..] {
        if !c.is_ascii_digit() {
            return 0;
        }
        v = v * 10 + (c - b'0') as i64;
        if v > i32::MAX as i64 + 1 {
            return 0;
        }
    }
    let v = if negative { -v } else { v };
    i32::try_from(v).unwrap_or(0)
}

/// XMLToStr: decodes the "&#xHH;" character references (from the right,
/// only those starting at least 5 characters before the end) and trims
/// characters <= ' ' at both ends (SysUtils.Trim). A reference with
/// non-hexadecimal digits raises EConvertError in StrToInt; here it panics.
pub fn xml_to_str(xml_str: &[u8]) -> Vec<u8> {
    let mut result = xml_str.to_vec();
    // for i := Length(Result)-5 downto 1 (the bound is computed once)
    let mut i = result.len() as isize - 5;
    while i >= 1 {
        let k = (i - 1) as usize;
        if result[k] == b'&'
            && result.len() >= k + 6
            && result[k + 1] == b'#'
            && result[k + 2] == b'x'
        {
            let hex = std::str::from_utf8(&result[k + 3..k + 5])
                .ok()
                .and_then(|h| u8::from_str_radix(h, 16).ok())
                .expect("EConvertError in XMLToStr");
            result.drain(k..k + 5);
            result[k] = hex;
        }
        i -= 1;
    }
    let start = result
        .iter()
        .position(|&c| c > b' ')
        .unwrap_or(result.len());
    let end = result
        .iter()
        .rposition(|&c| c > b' ')
        .map_or(start, |e| e + 1);
    result[start..end].to_vec()
}

/// XMLParserObj (with its ancestor XMLScannObj and the input methods of
/// its descendant XMLInStreamObj).
pub struct XmlParser {
    /// The file contents (nSourceFile) and the read position in it.
    source: Vec<u8>,
    source_pos: usize,
    /// nCurTokenKind
    pub cur_token_kind: XmlTokenKind,
    /// nSpelling
    pub spelling: Vec<u8>,
    /// nPos
    pub pos: Position,
    /// nCurCol (1-based index into nLine)
    pub cur_col: usize,
    /// nLine: the current line with a space appended
    pub line: Vec<u8>,
    /// nElName: the name of the last start tag (end tags do not change it)
    pub el_name: Vec<u8>,
    /// nState
    pub state: ElementState,
    /// nAttrVals: the attributes of the last start tag (an MSortedStrList
    /// of XMLAttrObj), in insertion order.
    pub attr_vals: Vec<(Vec<u8>, Vec<u8>)>,
}

impl XmlParser {
    /// nLine[i] (1-based); the terminating #0 past the end.
    fn ch(&self, i: usize) -> u8 {
        if i >= 1 && i <= self.line.len() {
            self.line[i - 1]
        } else {
            0
        }
    }

    /// eof(nSourceFile)
    fn eof(&self) -> bool {
        self.source_pos >= self.source.len()
    }

    /// readln(nSourceFile, nLine): the characters up to #10 or #13; a
    /// #13#10 pair ends one line.
    fn readln(&mut self) -> Vec<u8> {
        let start = self.source_pos;
        let src = &self.source;
        let mut p = start;
        while p < src.len() && src[p] != b'\n' && src[p] != b'\r' {
            p += 1;
        }
        let line = src[start..p].to_vec();
        if p < src.len() {
            if src[p] == b'\r' && src.get(p + 1) == Some(&b'\n') {
                p += 1;
            }
            p += 1;
        }
        self.source_pos = p;
        line
    }

    /// XMLScannObj.InitScanning on the contents of the file.
    fn init_scanning(source: Vec<u8>) -> XmlParser {
        let mut s = XmlParser {
            source,
            source_pos: 0,
            cur_token_kind: XmlTokenKind::Eotx,
            spelling: Vec::new(),
            pos: Position { line: 0, col: 0 },
            cur_col: 0,
            line: Vec::new(),
            el_name: Vec::new(),
            state: ElementState::EStart,
            attr_vals: Vec::new(),
        };
        s.get_token();
        s
    }

    /// XMLScannObj.GetToken
    pub fn get_token(&mut self) {
        while self.cur_col == self.line.len() {
            if self.eof() {
                self.cur_token_kind = XmlTokenKind::Eotx;
                self.spelling.clear();
                return;
            }
            self.line = self.readln();
            self.pos.line += 1;
            self.line.push(b' ');
            self.cur_col = 1;
            while self.cur_col < self.line.len() && self.ch(self.cur_col) == b' ' {
                self.cur_col += 1;
            }
        }
        self.pos.col = self.cur_col as i32;
        match self.ch(self.cur_col) {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'-' | b'&' => {
                self.cur_token_kind = XmlTokenKind::Id;
                loop {
                    self.cur_col += 1;
                    if char_kind(self.ch(self.cur_col)) == 0 {
                        break;
                    }
                }
            }
            b'"' => {
                self.cur_token_kind = XmlTokenKind::Qt;
                self.cur_col += 1;
            }
            b'=' => {
                self.cur_token_kind = XmlTokenKind::Eq;
                self.cur_col += 1;
            }
            b'<' => {
                self.cur_col += 1;
                match self.ch(self.cur_col) {
                    b'/' => {
                        self.cur_token_kind = XmlTokenKind::Et;
                        self.cur_col += 1;
                    }
                    b'?' => {
                        self.cur_token_kind = XmlTokenKind::Bi;
                        self.cur_col += 1;
                    }
                    b'!' => {
                        self.cur_token_kind = XmlTokenKind::Dt;
                        self.cur_col += 1;
                    }
                    _ => self.cur_token_kind = XmlTokenKind::Lt,
                }
            }
            b'>' => {
                self.cur_token_kind = XmlTokenKind::Gt;
                self.cur_col += 1;
            }
            b'/' => {
                self.cur_col += 1;
                if self.ch(self.cur_col) == b'>' {
                    self.cur_token_kind = XmlTokenKind::Ee;
                    self.cur_col += 1;
                } else {
                    self.cur_token_kind = XmlTokenKind::Err;
                }
            }
            b'?' => {
                self.cur_col += 1;
                if self.ch(self.cur_col) == b'>' {
                    self.cur_token_kind = XmlTokenKind::Ei;
                    self.cur_col += 1;
                } else {
                    self.cur_token_kind = XmlTokenKind::Err;
                }
            }
            _ => {
                self.cur_token_kind = XmlTokenKind::Err;
                self.cur_col += 1;
            }
        }
        let start = self.pos.col as usize;
        self.spelling = self.line[start - 1..self.cur_col - 1].to_vec();
        self.skip_blanks();
    }

    /// while (nCurCol<length(nLine)) and (nLine[nCurCol] in [' ',#9]) do
    /// inc(nCurCol)
    fn skip_blanks(&mut self) {
        while self.cur_col < self.line.len() && matches!(self.ch(self.cur_col), b' ' | b'\t') {
            self.cur_col += 1;
        }
    }

    /// XMLScannObj.GetAttrValue: the raw characters up to the next '"' or
    /// the line end (entities are not decoded).
    pub fn get_attr_value(&mut self) {
        let col = self.cur_col;
        while self.cur_col < self.line.len() && self.ch(self.cur_col) != b'"' {
            self.cur_col += 1;
        }
        self.spelling = self.line[col - 1..self.cur_col - 1].to_vec();
        if self.ch(self.cur_col) == b'"' {
            self.cur_col += 1;
        }
        self.skip_blanks();
    }

    /// XMLParserObj.InitParsing (and XMLInStreamObj.OpenFile) on the
    /// contents of the file: skips the prolog and the processing
    /// instructions.
    pub fn init_parsing(source: Vec<u8>) -> XmlParser {
        let mut p = XmlParser::init_scanning(source);
        p.el_name.clear();
        if p.cur_token_kind == XmlTokenKind::Bi {
            p.get_token();
            if p.cur_token_kind == XmlTokenKind::Id && p.spelling == b"xml" {
                p.get_token();
            } else {
                p.error_recovery(10);
            }
            while p.cur_token_kind != XmlTokenKind::Eotx && p.cur_token_kind != XmlTokenKind::Ei {
                p.get_token();
            }
            if p.cur_token_kind == XmlTokenKind::Ei {
                p.get_token();
            }
            while p.cur_token_kind == XmlTokenKind::Bi {
                p.get_token();
                while p.cur_token_kind != XmlTokenKind::Eotx && p.cur_token_kind != XmlTokenKind::Ei
                {
                    p.get_token();
                }
                if p.cur_token_kind == XmlTokenKind::Ei {
                    p.get_token();
                }
            }
        }
        p
    }

    /// XMLParserObj.ErrorRecovery: bad XML is a run-time error
    /// (Mizassert(errBadXMLToken, false)).
    fn error_recovery(&self, err: i32) -> ! {
        panic!(
            "MizAssert {ERR_BAD_XML_TOKEN}: bad XML token (recovery {err}) at line {} col {}",
            self.pos.line, self.pos.col
        );
    }

    /// XMLParserObj.NextElementState: parses the next tag, setting nState
    /// to eStart or eEnd; for a start tag also nElName and nAttrVals.
    pub fn next_element_state(&mut self) {
        match self.cur_token_kind {
            XmlTokenKind::Eotx => self.state = ElementState::EEnd,
            XmlTokenKind::Lt => {
                self.state = ElementState::EStart;
                self.get_token();
                if self.cur_token_kind == XmlTokenKind::Id {
                    self.open_start_tag();
                    self.get_token();
                    loop {
                        match self.cur_token_kind {
                            XmlTokenKind::Gt => {
                                self.get_token();
                                break;
                            }
                            XmlTokenKind::Ee => break,
                            XmlTokenKind::Id => {
                                self.process_attribute_name();
                                self.get_token();
                                if self.cur_token_kind == XmlTokenKind::Eq {
                                    self.get_token();
                                    if self.cur_token_kind == XmlTokenKind::Qt {
                                        self.get_attr_value();
                                        self.process_attribute_value();
                                        self.get_token();
                                    } else {
                                        self.error_recovery(3);
                                    }
                                } else {
                                    self.error_recovery(4);
                                }
                            }
                            _ => self.error_recovery(5),
                        }
                        if self.cur_token_kind == XmlTokenKind::Eotx {
                            break;
                        }
                    }
                } else {
                    self.error_recovery(6);
                }
            }
            XmlTokenKind::Ee => {
                self.state = ElementState::EEnd;
                self.get_token();
            }
            XmlTokenKind::Et => {
                self.state = ElementState::EEnd;
                self.get_token();
                if self.cur_token_kind == XmlTokenKind::Id {
                    // ProcessEndTag: nothing
                    self.get_token();
                    if self.cur_token_kind == XmlTokenKind::Gt {
                        self.get_token();
                    } else {
                        self.error_recovery(7);
                    }
                } else {
                    self.error_recovery(8);
                }
            }
            _ => self.error_recovery(9),
        }
    }

    /// XMLParserObj.NextTag: as NextElementState, but the attributes are
    /// skipped (not stored), and an end tag also sets nElName (and clears
    /// the attributes) through OpenStartTag.
    pub fn next_tag(&mut self) {
        match self.cur_token_kind {
            XmlTokenKind::Eotx => self.state = ElementState::EEnd,
            XmlTokenKind::Lt => {
                self.state = ElementState::EStart;
                self.get_token();
                if self.cur_token_kind == XmlTokenKind::Id {
                    self.open_start_tag();
                    self.get_token();
                    loop {
                        match self.cur_token_kind {
                            XmlTokenKind::Gt => {
                                self.get_token();
                                break;
                            }
                            XmlTokenKind::Ee => break,
                            XmlTokenKind::Id => {
                                self.get_token();
                                if self.cur_token_kind == XmlTokenKind::Eq {
                                    self.get_token();
                                    if self.cur_token_kind == XmlTokenKind::Qt {
                                        self.get_attr_value();
                                        self.get_token();
                                    } else {
                                        self.error_recovery(3);
                                    }
                                } else {
                                    self.error_recovery(4);
                                }
                            }
                            _ => self.error_recovery(5),
                        }
                        if self.cur_token_kind == XmlTokenKind::Eotx {
                            break;
                        }
                    }
                } else {
                    self.error_recovery(6);
                }
            }
            XmlTokenKind::Ee => {
                self.state = ElementState::EEnd;
                self.get_token();
            }
            XmlTokenKind::Et => {
                self.state = ElementState::EEnd;
                self.get_token();
                if self.cur_token_kind == XmlTokenKind::Id {
                    self.open_start_tag();
                    self.get_token();
                    if self.cur_token_kind == XmlTokenKind::Gt {
                        self.get_token();
                    } else {
                        self.error_recovery(7);
                    }
                } else {
                    self.error_recovery(8);
                }
            }
            _ => self.error_recovery(9),
        }
    }

    /// XMLParserObj.OpenStartTag
    fn open_start_tag(&mut self) {
        self.el_name = self.spelling.clone();
        self.attr_vals.clear();
    }

    /// XMLParserObj.ProcessAttributeName: nAttrVals.Insert of a new
    /// attribute with an empty value. The list is sorted without
    /// duplicates: a repeated name is not inserted.
    fn process_attribute_name(&mut self) {
        if !self.attr_vals.iter().any(|(n, _)| *n == self.spelling) {
            self.attr_vals.push((self.spelling.clone(), Vec::new()));
        }
    }

    /// XMLParserObj.ProcessAttributeValue
    fn process_attribute_value(&mut self) {
        let val = self.spelling.clone();
        self.set_attribute_value(val);
    }

    /// XMLParserObj.SetAttributeValue: sets the value of the attribute
    /// inserted last (Items^[Count-1]). Quirk kept: after a repeated
    /// attribute name this is the previous attribute, not the repeated one.
    fn set_attribute_value(&mut self, val: Vec<u8>) {
        let last = self
            .attr_vals
            .last_mut()
            .expect("SetAttributeValue on an empty attribute list");
        last.1 = val;
    }

    /// nAttrVals.ObjectOf(aAttrName)^.nValue, None for nil.
    pub fn attr_object_of(&self, attr_name: &[u8]) -> Option<&[u8]> {
        self.attr_vals
            .iter()
            .find(|(n, _)| n == attr_name)
            .map(|(_, v)| v.as_slice())
    }

    /// XMLInStreamObj.GetOptAttr
    pub fn get_opt_attr(&self, attr_name: &[u8]) -> Option<Vec<u8>> {
        self.attr_object_of(attr_name).map(|v| v.to_vec())
    }

    /// XMLInStreamObj.GetAttr: a missing attribute is the run-time error
    /// errMissingXMLAttribute (a panic).
    pub fn get_attr(&self, attr_name: &[u8]) -> Vec<u8> {
        match self.attr_object_of(attr_name) {
            Some(v) => v.to_vec(),
            None => panic!(
                "MizAssert {ERR_MISSING_XML_ATTRIBUTE}: attribute {} of {} missing",
                String::from_utf8_lossy(attr_name),
                String::from_utf8_lossy(&self.el_name)
            ),
        }
    }

    /// XMLInStreamObj.GetIntAttr (the Val error code is ignored)
    pub fn get_int_attr(&self, attr_name: &[u8]) -> i32 {
        val_int(&self.get_attr(attr_name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Attrs = Vec<(String, String)>;

    fn states(text: &str) -> Vec<(ElementState, String, Attrs)> {
        let mut p = XmlParser::init_parsing(text.as_bytes().to_vec());
        let mut r = Vec::new();
        while p.cur_token_kind != XmlTokenKind::Eotx {
            p.next_element_state();
            r.push((
                p.state,
                String::from_utf8(p.el_name.clone()).unwrap(),
                p.attr_vals
                    .iter()
                    .map(|(n, v)| {
                        (
                            String::from_utf8(n.clone()).unwrap(),
                            String::from_utf8(v.clone()).unwrap(),
                        )
                    })
                    .collect(),
            ));
        }
        r
    }

    #[test]
    fn element_states() {
        use ElementState::*;
        let r = states("<?xml version=\"1.0\"?>\n<A x=\" 1\" y=\"a&#x24;\">\n <B/>\n</A>\n");
        let a = vec![
            ("x".to_string(), "1".to_string()),
            ("y".to_string(), "a&#x24;".to_string()),
        ];
        assert_eq!(
            r,
            vec![
                (EStart, "A".to_string(), a.clone()),
                (EStart, "B".to_string(), vec![]),
                (EEnd, "B".to_string(), vec![]),
                (EEnd, "B".to_string(), vec![]),
            ]
        );
    }

    #[test]
    fn repeated_attribute() {
        let r = states("<A x=\"1\" y=\"2\" x=\"3\"/>");
        assert_eq!(
            r[0].2,
            vec![
                ("x".to_string(), "1".to_string()),
                ("y".to_string(), "3".to_string())
            ]
        );
    }

    #[test]
    fn val_and_xml_to_str() {
        assert_eq!(val_int(b"-12"), -12);
        assert_eq!(val_int(b" 7"), 7);
        assert_eq!(val_int(b"7x"), 0);
        assert_eq!(val_int(b""), 0);
        assert_eq!(val_int(b"2147483648"), 0);
        assert_eq!(val_int(b"-2147483648"), i32::MIN);
        assert_eq!(xml_to_str(b"$1 &#x24;2&#x27;"), b"$1 $2'".to_vec());
        assert_eq!(xml_to_str(b" &#x20;a&#x09;"), b"a".to_vec());
        assert_eq!(xml_to_str(b"&#x41;"), b"A".to_vec());
    }
}

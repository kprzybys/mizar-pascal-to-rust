// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The output half of base/xml_inout.pas (XMLOutStreamObj, QuoteStrForXML,
//! gXMLHeader) and the names of base/xml_dict.pas.
//!
//! The Pascal stream writes through a file buffer; here the bytes are
//! collected in memory and written out at once by the caller (see
//! wsx::write_wsx), which gives the same file contents.

use mizar_scanner::Position;

/// gXMLHeader
pub const XML_HEADER: &[u8] = b"<?xml version=\"1.0\"?>\n";

/// XMLElemKind (xml_dict.pas)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XmlElemKind {
    ElUnknown,
    ElAdjective,
    ElAdjectiveCluster,
    ElArticleID,
    ElAncestors,
    ElArguments,
    ElBlock,
    ElConditions,
    ElCorrectnessConditions,
    ElDefiniens,
    ElDirective,
    ElEnviron,
    ElEquality,
    ElFieldSegment,
    ElFormat,
    ElFormats,
    ElIdent,
    ElItem,
    ElIterativeStep,
    ElLabel,
    ElLink,
    ElLoci,
    ElLociEquality,
    ElLocus,
    ElNegatedAdjective,
    ElPartialDefiniens,
    ElPriority,
    ElProposition,
    ElProvisionalFormulas,
    ElRedefine,
    ElRightCircumflexSymbol,
    ElSchematicVariables,
    ElScheme,
    ElSelector,
    ElSetMember,
    ElSkippedProof,
    ElSymbol,
    ElSymbolCount,
    ElSymbols,
    ElSubstitution,
    ElToken,
    ElTokens,
    ElTypeSpecification,
    ElTypeList,
    ElVariable,
    ElVariables,
    ElVocabularies,
    ElVocabulary,
}

/// XMLElemName (note 'elSkippedProof': the Pascal table has the
/// identifier instead of a name there).
pub const XML_ELEM_NAME: [&[u8]; 48] = [
    b"Unknown",
    b"Adjective",
    b"Adjective-Cluster",
    b"ArticleID",
    b"Ancestors",
    b"Arguments",
    b"Block",
    b"Conditions",
    b"CorrectnessConditions",
    b"Definiens",
    b"Directive",
    b"Environ",
    b"Equality",
    b"Field-Segment",
    b"Format",
    b"Formats",
    b"Ident",
    b"Item",
    b"Iterative-Step",
    b"Label",
    b"Link",
    b"Loci",
    b"LociEquality",
    b"Locus",
    b"NegatedAdjective",
    b"Partial-Definiens",
    b"Priority",
    b"Proposition",
    b"Provisional-Formulas",
    b"Redefine",
    b"Right-Circumflex-Symbol",
    b"Schematic-Variables",
    b"Scheme",
    b"Selector",
    b"SetMember",
    b"elSkippedProof",
    b"Symbol",
    b"SymbolCount",
    b"Symbols",
    b"Substitution",
    b"Token",
    b"Tokens",
    b"Type-Specification",
    b"Type-List",
    b"Variable",
    b"Variables",
    b"Vocabularies",
    b"Vocabulary",
];

impl XmlElemKind {
    /// XMLElemName[self]
    pub fn name(self) -> &'static [u8] {
        XML_ELEM_NAME[self as usize]
    }
}

/// XMLAttrKind (xml_dict.pas)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XmlAttrKind {
    AtUnknown,
    AtAid,
    AtArgNr,
    AtArticleId,
    AtArticleExt,
    AtCol,
    AtCondition,
    AtConstrNr,
    AtIdNr,
    AtInfinitive,
    AtKind,
    AtLabelNr,
    AtLeftArgNr,
    AtLine,
    AtMizfiles,
    AtName,
    AtNegated,
    AtNr,
    AtNumber,
    AtOrigin,
    AtPosLine,
    AtPosCol,
    AtPriority,
    AtProperty,
    AtRightSymbolNr,
    AtSchNr,
    AtSerialNr,
    AtShape,
    AtSpelling,
    AtSymbolNr,
    AtValue,
    AtVarNr,
    AtVarSort,
    AtX,
    AtX1,
    AtX2,
    AtY,
    AtY1,
    AtY2,
}

/// XMLAttrName
pub const XML_ATTR_NAME: [&[u8]; 39] = [
    b"unknown",
    b"aid",
    b"argnr",
    b"articleid",
    b"articleext",
    b"col",
    b"condition",
    b"constrnr",
    b"idnr",
    b"infinitive",
    b"kind",
    b"labelnr",
    b"leftargnr",
    b"line",
    b"mizfiles",
    b"name",
    b"negated",
    b"nr",
    b"number",
    b"origin",
    b"posline",
    b"poscol",
    b"priority",
    b"property",
    b"rightsymbolnr",
    b"schnr",
    b"serialnr",
    b"shape",
    b"spelling",
    b"symbolnr",
    b"value",
    b"varnr",
    b"varsort",
    b"x",
    b"x1",
    b"x2",
    b"y",
    b"y1",
    b"y2",
];

impl XmlAttrKind {
    /// XMLAttrName[self]
    pub fn name(self) -> &'static [u8] {
        XML_ATTR_NAME[self as usize]
    }
}

/// QuoteStrForXML: every character outside the ValidCharTable becomes
/// "&#xHH;" (IntToHex, upper case, two digits). The Pascal routine works
/// backwards, inserting after each replaced character; the inserted text is
/// never revisited, so a forward pass gives the same result.
pub fn quote_str_for_xml(s: &[u8]) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut result = Vec::with_capacity(s.len());
    for &c in s {
        let valid = c.is_ascii_alphanumeric()
            || matches!(
                c,
                b'-' | b' '
                    | b','
                    | b'.'
                    | b'\\'
                    | b'/'
                    | b'_'
                    | b'['
                    | b']'
                    | b'!'
                    | b';'
                    | b':'
                    | b'='
            );
        if valid {
            result.push(c);
        } else {
            result.extend_from_slice(b"&#x");
            result.push(HEX[(c >> 4) as usize]);
            result.push(HEX[(c & 15) as usize]);
            result.push(b';');
        }
    }
    result
}

/// XMLOutStreamObj: the indenting XML writer.
pub struct XmlOutStream {
    /// The bytes written so far.
    pub out: Vec<u8>,
    /// nIndent
    pub indent: i32,
}

impl Default for XmlOutStream {
    fn default() -> Self {
        Self::open()
    }
}

impl XmlOutStream {
    /// XMLOutStreamObj.OpenFile: nIndent:=0 and the XML header.
    pub fn open() -> XmlOutStream {
        let mut s = XmlOutStream {
            out: Vec::new(),
            indent: 0,
        };
        s.out_string(XML_HEADER);
        s
    }

    /// OutChar
    pub fn out_char(&mut self, c: u8) {
        self.out.push(c);
    }

    /// OutNewLine
    pub fn out_new_line(&mut self) {
        self.out_char(b'\n');
    }

    /// OutString
    pub fn out_string(&mut self, s: &[u8]) {
        self.out.extend_from_slice(s);
    }

    /// OutIndent: nIndent spaces.
    pub fn out_indent(&mut self) {
        for _ in 0..self.indent {
            self.out_char(b' ');
        }
    }

    /// Out_XElStart: indent, '<' and the element name.
    pub fn out_x_el_start(&mut self, el: &[u8]) {
        self.out_indent();
        self.indent += 1;
        self.out_char(b'<');
        self.out_string(el);
    }

    /// Out_XAttrEnd: close the attributes with '>'.
    pub fn out_x_attr_end(&mut self) {
        self.out_char(b'>');
        self.out_new_line();
    }

    /// Out_XElStart0: an element without attributes.
    pub fn out_x_el_start0(&mut self, el: &[u8]) {
        self.out_x_el_start(el);
        self.out_x_attr_end();
    }

    /// Out_XElEnd0: '/>'.
    pub fn out_x_el_end0(&mut self) {
        self.out_string(b"/>");
        self.out_new_line();
        self.indent -= 1;
    }

    /// Out_XEl1: an element without attributes and contents.
    pub fn out_x_el1(&mut self, el: &[u8]) {
        self.out_x_el_start(el);
        self.out_x_el_end0();
    }

    /// Out_XElEnd: '</' element '>'.
    pub fn out_x_el_end(&mut self, el: &[u8]) {
        self.indent -= 1;
        self.out_indent();
        self.out_string(b"</");
        self.out_string(el);
        self.out_char(b'>');
        self.out_new_line();
    }

    /// Out_XAttr: one attribute - value pair, the value as it is.
    pub fn out_x_attr(&mut self, at: &[u8], val: &[u8]) {
        self.out_char(b' ');
        self.out_string(at);
        self.out_string(b"=\"");
        self.out_string(val);
        self.out_char(b'"');
    }

    /// Out_XIntAttr: the value is IntToStr(fVal).
    pub fn out_x_int_attr(&mut self, at: &[u8], val: i32) {
        self.out_x_attr(at, val.to_string().as_bytes());
    }

    /// Out_XElWithPos
    pub fn out_x_el_with_pos(&mut self, el: &[u8], pos: Position) {
        self.out_x_el_start(el);
        self.out_pos_as_attrs(pos);
        self.out_x_el_end0();
    }

    /// Out_PosAsAttrs: line and col.
    pub fn out_pos_as_attrs(&mut self, pos: Position) {
        self.out_x_int_attr(XmlAttrKind::AtLine.name(), pos.line);
        self.out_x_int_attr(XmlAttrKind::AtCol.name(), pos.col);
    }

    /// Out_XQuotedAttr: the value through QuoteStrForXML.
    pub fn out_x_quoted_attr(&mut self, at: &[u8], val: &[u8]) {
        self.out_x_attr(at, &quote_str_for_xml(val));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting() {
        assert_eq!(
            quote_str_for_xml(b"a_B-9 ,./\\[]!;:="),
            b"a_B-9 ,./\\[]!;:=".to_vec()
        );
        assert_eq!(quote_str_for_xml(b"$1"), b"&#x24;1".to_vec());
        assert_eq!(
            quote_str_for_xml(b"x'<&\xff"),
            b"x&#x27;&#x3C;&#x26;&#xFF;".to_vec()
        );
    }

    #[test]
    fn indenting() {
        let mut s = XmlOutStream::open();
        s.out_x_el_start(b"A");
        s.out_x_int_attr(b"n", -3);
        s.out_x_attr_end();
        s.out_x_el1(b"B");
        s.out_x_el_with_pos(b"C", Position { line: 1, col: 2 });
        s.out_x_el_end(b"A");
        assert_eq!(
            String::from_utf8(s.out).unwrap(),
            "<?xml version=\"1.0\"?>\n<A n=\"-3\">\n <B/>\n <C line=\"1\" col=\"2\"/>\n</A>\n"
        );
    }
}

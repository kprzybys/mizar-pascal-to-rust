// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the .wsx writer of base/wsmarticle.pas: OutWSMizFileObj,
//! Write_WSMizArticle, and the name tables it spells with
//! (InitScannerNames, IdentRepr). The output is the Pascal output byte for
//! byte; the routines are in the Pascal order and carry the Pascal names.
//!
//! Where the Pascal writer casts nContent (or another pointer) to the type
//! that the item kind (or sort field) implies, the Rust writer expects the
//! matching variant and panics otherwise; the Pascal code would read
//! memory of the wrong object there. Likewise for nil pointers that the
//! Pascal writer dereferences without a test.
//!
//! MSOutMizFileObj (first_identification.pas), the .msx writer, is this
//! writer with `ms` set: the methods it overrides (Out_Label, Out_Variable,
//! Out_SimpleTerm, ...) test `ms` first and then call the MS versions in
//! `first_identification`.
//!
//! Side effect kept: Out_Block, Out_Item and Out_ItemContentsAttr set the
//! scanner's global CurPos; the writer returns the last value it set (None
//! if it set none) so that a caller can update its CurPos. The display on
//! screen (nDisplayInformationOnScreen) is always off in Write_WSMizArticle
//! and is not ported.

use crate::abstract_syntax::{Adjective, Formula, QualifiedSegment, Term, Type, Variable};
use crate::mscanner::{
    CorrectnessKind, PropertyKind, CURLY_BRACKET, EQUALITY_SYM, PLACE_HOLDER_NAME, ROUNDED_BRACKET,
    SET_SYM, SQUARE_BRACKET, STRICT_SYM,
};
use crate::syntax::{BlockKind, ExpKind, ItemKind};
use crate::wsm::*;
use crate::xml::{quote_str_for_xml, XmlAttrKind as At, XmlElemKind as El, XmlOutStream};
use mizar_scanner::Position;
use std::io::{self, Write};

/// The spellings of the symbols (the global arrays IdentifierName,
/// AttributeName, ... of wsmarticle.pas), filled by InitScannerNames.
/// Except for identifiers, the spellings are already quoted with
/// QuoteStrForXML; the identifier names are the raw attribute values of the
/// .idx file, i.e. quoted by the scanner when it wrote them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScannerNames {
    pub identifier_name: Vec<Vec<u8>>,
    pub attribute_name: Vec<Vec<u8>>,
    pub structure_name: Vec<Vec<u8>>,
    pub mode_name: Vec<Vec<u8>>,
    pub predicate_name: Vec<Vec<u8>>,
    pub functor_name: Vec<Vec<u8>>,
    pub selector_name: Vec<Vec<u8>>,
    pub left_bracket_name: Vec<Vec<u8>>,
    pub right_bracket_name: Vec<Vec<u8>>,
    pub mml_identifier_name: Vec<Vec<u8>>,
}

/// The non-blank lines of a text file as `while not seekEof(f) do
/// readln(f, ...)` reads them: seekEof skips spaces, tabs and line ends.
fn seek_eof_lines(data: &[u8]) -> Vec<&[u8]> {
    let mut lines = Vec::new();
    let mut pos = 0;
    loop {
        while pos < data.len() && matches!(data[pos], b' ' | b'\t' | b'\n' | b'\r') {
            pos += 1;
        }
        if pos >= data.len() {
            break;
        }
        let start = pos;
        while pos < data.len() && data[pos] != b'\n' && data[pos] != b'\r' {
            pos += 1;
        }
        lines.push(&data[start..pos]);
        if pos < data.len() {
            if data[pos] == b'\r' && data.get(pos + 1) == Some(&b'\n') {
                pos += 1;
            }
            pos += 1;
        }
    }
    lines
}

/// Name lookup with Pascal's dynamic array indexing; an index outside the
/// array (which Pascal does not check) gives the empty string.
pub(crate) fn name_at(names: &[Vec<u8>], i: i32) -> &[u8] {
    usize::try_from(i)
        .ok()
        .and_then(|i| names.get(i))
        .map_or(&[][..], |v| v.as_slice())
}

impl ScannerNames {
    /// InitScannerNames: reads `<miz_file_name>.dct` and
    /// `<miz_file_name>.idx` (MizFileName, not the name of the .wsx file).
    pub fn load(miz_file_name: &str) -> io::Result<ScannerNames> {
        let dct = std::fs::read(format!("{miz_file_name}.dct"))?;
        let idx = std::fs::read(format!("{miz_file_name}.idx"))?;
        Ok(ScannerNames::from_files(&dct, &idx))
    }

    /// InitScannerNames on the contents of the .dct and .idx files.
    ///
    /// The .dct lines are "\<kind>\<nr>\<one character>\<spelling>" (read with
    /// readln(lDct,lKind,lNr,lDummy,lString)). Every array has as many
    /// entries as the file has lines; the arrays are grown if a number
    /// (or a built-in symbol below) falls outside, where Pascal would write
    /// out of bounds.
    ///
    /// The .idx file is the XML written by TokensCollection.SaveXDct; the
    /// Pascal code reads it with the XML parser, which keeps the attribute
    /// values raw (entities are not decoded). Here the `<Symbol .../>`
    /// elements following the root element are scanned for their `nr` and
    /// `name` attributes.
    pub fn from_files(dct: &[u8], idx: &[u8]) -> ScannerNames {
        let lines = seek_eof_lines(dct);
        let cnt = lines.len();
        let mut n = ScannerNames {
            identifier_name: Vec::new(),
            attribute_name: vec![Vec::new(); cnt],
            structure_name: vec![Vec::new(); cnt],
            mode_name: vec![Vec::new(); cnt],
            predicate_name: vec![Vec::new(); cnt],
            functor_name: vec![Vec::new(); cnt],
            selector_name: vec![Vec::new(); cnt],
            left_bracket_name: vec![Vec::new(); cnt],
            right_bracket_name: vec![Vec::new(); cnt],
            mml_identifier_name: vec![Vec::new(); cnt],
        };
        fn set(v: &mut Vec<Vec<u8>>, i: i32, s: Vec<u8>) {
            let i = i as usize;
            if i >= v.len() {
                v.resize(i + 1, Vec::new());
            }
            v[i] = s;
        }
        for line in lines {
            let kind = line[0];
            let mut i = 1;
            let neg = line.get(i) == Some(&b'-');
            if neg {
                i += 1;
            }
            let mut nr: i32 = 0;
            while i < line.len() && line[i].is_ascii_digit() {
                nr = nr * 10 + (line[i] - b'0') as i32;
                i += 1;
            }
            if neg {
                nr = -nr;
            }
            // lDummy: one character, then the spelling up to the line end
            let spelling = line.get(i + 1..).unwrap_or_default();
            let target = match kind {
                b'A' => &mut n.mml_identifier_name,
                b'G' => &mut n.structure_name,
                b'M' => &mut n.mode_name,
                b'K' => &mut n.left_bracket_name,
                b'L' => &mut n.right_bracket_name,
                b'O' => &mut n.functor_name,
                b'R' => &mut n.predicate_name,
                b'U' => &mut n.selector_name,
                b'V' => &mut n.attribute_name,
                _ => continue,
            };
            set(target, nr, quote_str_for_xml(spelling));
        }
        set(&mut n.attribute_name, STRICT_SYM, b"strict".to_vec());
        set(&mut n.mode_name, SET_SYM, b"set".to_vec());
        set(&mut n.predicate_name, EQUALITY_SYM, b"=".to_vec());
        set(&mut n.left_bracket_name, SQUARE_BRACKET, b"[".to_vec());
        set(&mut n.left_bracket_name, CURLY_BRACKET, b"{".to_vec());
        set(&mut n.left_bracket_name, ROUNDED_BRACKET, b"(".to_vec());
        set(&mut n.right_bracket_name, SQUARE_BRACKET, b"]".to_vec());
        set(&mut n.right_bracket_name, CURLY_BRACKET, b"}".to_vec());
        set(&mut n.right_bracket_name, ROUNDED_BRACKET, b")".to_vec());
        // Identifiers
        n.identifier_name = vec![Vec::new(); seek_eof_lines(idx).len()];
        set(&mut n.identifier_name, 0, Vec::new());
        for (nr, name) in idx_symbols(idx) {
            set(&mut n.identifier_name, nr, name);
        }
        n
    }

    /// IdentRepr. MizAssert(2000, aIdNr <= length(IdentifierName)) is kept
    /// (a panic); aIdNr = length passes the assertion and reads past the
    /// array in Pascal, here it gives ''.
    pub fn ident_repr(&self, id_nr: i32) -> &[u8] {
        assert!(
            id_nr as i64 <= self.identifier_name.len() as i64,
            "MizAssert 2000 in IdentRepr"
        );
        if id_nr > 0 {
            name_at(&self.identifier_name, id_nr)
        } else {
            b""
        }
    }
}

/// The (nr, name) attributes of the Symbol elements of an .idx file, in
/// order, stopping at the first element that is not a Symbol start (the
/// loop of InitScannerNames). Attribute values are taken raw, up to the
/// next '"', as XMLScannObj.GetAttrValue does.
fn idx_symbols(idx: &[u8]) -> Vec<(i32, Vec<u8>)> {
    let mut result = Vec::new();
    let mut elements = idx.split(|&c| c == b'<').skip(1);
    // the processing instruction and the root element (Symbols)
    for e in elements.by_ref() {
        if !e.starts_with(b"?") {
            break;
        }
    }
    for e in elements {
        let Some(mut rest) = e.strip_prefix(b"Symbol") else {
            break;
        };
        if !rest
            .first()
            .is_some_and(|c| matches!(c, b' ' | b'\t' | b'/' | b'>' | b'\n' | b'\r'))
        {
            break;
        }
        let mut nr = 0;
        let mut name = Vec::new();
        loop {
            let skip = rest
                .iter()
                .take_while(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r'))
                .count();
            rest = &rest[skip..];
            let Some(eq) = rest.iter().position(|&c| c == b'=') else {
                break;
            };
            if rest[..eq].iter().any(|c| matches!(c, b'/' | b'>')) {
                break;
            }
            let attr = &rest[..eq];
            rest = &rest[eq + 1..];
            if rest.first() != Some(&b'"') {
                break;
            }
            rest = &rest[1..];
            let end = rest.iter().position(|&c| c == b'"').unwrap_or(rest.len());
            let value = &rest[..end];
            rest = &rest[(end + 1).min(rest.len())..];
            match attr {
                b"nr" => nr = parse_int(value),
                b"name" => name = value.to_vec(),
                _ => {}
            }
        }
        result.push((nr, name));
    }
    result
}

/// Val(s, i, code) for the numbers of an .idx file (0 if malformed, as
/// GetIntAttr leaves it unchecked).
fn parse_int(s: &[u8]) -> i32 {
    std::str::from_utf8(s)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0)
}

/// OutWSMizFileObj: the .wsx writer.
pub struct OutWsMizFile<'a> {
    pub stream: XmlOutStream,
    /// nMizarAppearance: write the spellings of the symbols.
    pub mizar_appearance: bool,
    /// The spellings (the global name arrays).
    pub names: &'a ScannerNames,
    /// The tree being written (for its blocks and items).
    pub tree: &'a WsTextProper,
    /// The last value the writer assigned to the global CurPos.
    pub cur_pos: Option<Position>,
    /// The object is an MSOutMizFileObj (the .msx writer).
    pub ms: bool,
}

impl<'a> OutWsMizFile<'a> {
    /// OutWSMizFileObj.OpenFile (nMizarAppearance false).
    pub fn open(tree: &'a WsTextProper, names: &'a ScannerNames) -> OutWsMizFile<'a> {
        OutWsMizFile {
            stream: XmlOutStream::open(),
            mizar_appearance: false,
            names,
            tree,
            cur_pos: None,
            ms: false,
        }
    }

    pub(crate) fn spelling(&mut self, s: &[u8]) {
        self.stream.out_x_attr(At::AtSpelling.name(), s);
    }

    /// Out_TextProper
    pub fn out_text_proper(&mut self) {
        let tp = self.tree;
        let main = tp.block(WsTextProper::MAIN);
        let s = &mut self.stream;
        s.out_x_el_start(BLOCK_NAME[BlockKind::BlMain as usize]);
        s.out_x_attr(At::AtArticleId.name(), &tp.article_id);
        s.out_x_attr(At::AtArticleExt.name(), &tp.article_ext);
        s.out_pos_as_attrs(main.block_pos);
        s.out_x_attr_end();
        for &item in &main.items {
            self.out_item(item);
        }
        self.stream
            .out_x_el_end(BLOCK_NAME[BlockKind::BlMain as usize]);
    }

    /// Out_Block. A nil block is dereferenced in Pascal; here it panics.
    pub fn out_block(&mut self, block: Option<BlockId>) {
        let b = self.tree.block(block.expect("Out_Block of a nil block"));
        let s = &mut self.stream;
        s.out_x_el_start(El::ElBlock.name());
        s.out_x_attr(At::AtKind.name(), BLOCK_NAME[b.block_kind as usize]);
        self.cur_pos = Some(b.block_pos);
        s.out_pos_as_attrs(b.block_pos);
        s.out_x_int_attr(At::AtPosLine.name(), b.block_end_pos.line);
        s.out_x_int_attr(At::AtPosCol.name(), b.block_end_pos.col);
        s.out_x_attr_end();
        for &item in &b.items {
            self.out_item(item);
        }
        self.stream.out_x_el_end(El::ElBlock.name());
    }

    /// Out_TermList
    pub fn out_term_list(&mut self, trm_list: &[Term]) {
        for t in trm_list {
            self.out_term(t);
        }
    }

    /// Out_Adjective
    pub fn out_adjective(&mut self, attr: &Adjective) {
        match attr {
            Adjective::Positive {
                pos,
                adjective_symbol,
                args,
                ..
            } => {
                self.stream.out_x_el_start(El::ElAdjective.name());
                self.stream
                    .out_x_int_attr(At::AtNr.name(), *adjective_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.attribute_name, *adjective_symbol));
                }
                self.stream.out_pos_as_attrs(*pos);
                if args.is_empty() {
                    self.stream.out_x_el_end0();
                } else {
                    self.stream.out_x_attr_end();
                    self.out_term_list(args);
                    self.stream.out_x_el_end(El::ElAdjective.name());
                }
            }
            Adjective::Negated { pos, arg } => {
                self.stream.out_x_el_start(El::ElNegatedAdjective.name());
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_adjective(arg);
                self.stream.out_x_el_end(El::ElNegatedAdjective.name());
            }
        }
    }

    /// Out_AdjectiveList
    pub fn out_adjective_list(&mut self, cluster: &[Adjective]) {
        self.stream.out_x_el_start(El::ElAdjectiveCluster.name());
        if cluster.is_empty() {
            self.stream.out_x_el_end0();
            return;
        }
        self.stream.out_x_attr_end();
        for a in cluster {
            self.out_adjective(a);
        }
        self.stream.out_x_el_end(El::ElAdjectiveCluster.name());
    }

    /// Out_Type
    pub fn out_type(&mut self, typ: &Type) {
        match typ {
            Type::Standard {
                pos,
                mode_symbol,
                args,
            } => {
                let name = TYPE_NAME[typ.sort() as usize];
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *mode_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.mode_name, *mode_symbol));
                }
                self.stream.out_pos_as_attrs(*pos);
                if args.is_empty() {
                    self.stream.out_x_el_end0();
                } else {
                    self.stream.out_x_attr_end();
                    self.out_term_list(args);
                    self.stream.out_x_el_end(name);
                }
            }
            Type::Struct {
                pos,
                struct_symbol,
                args,
            } => {
                let name = TYPE_NAME[typ.sort() as usize];
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *struct_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.structure_name, *struct_symbol));
                }
                self.stream.out_pos_as_attrs(*pos);
                if args.is_empty() {
                    self.stream.out_x_el_end0();
                } else {
                    self.stream.out_x_attr_end();
                    self.out_term_list(args);
                    self.stream.out_x_el_end(name);
                }
            }
            Type::Clustered {
                pos,
                adjective_cluster,
                ty,
            } => {
                let name = TYPE_NAME[typ.sort() as usize];
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_adjective_list(adjective_cluster);
                self.out_type(ty);
                self.stream.out_x_el_end(name);
            }
            Type::Incorrect { pos } => {
                self.stream
                    .out_x_el_with_pos(TYPE_NAME[typ.sort() as usize], *pos);
            }
        }
    }

    /// Out_Variable
    pub fn out_variable(&mut self, var: &Variable) {
        if self.ms {
            return self.ms_out_variable(var);
        }
        self.stream.out_x_el_start(El::ElVariable.name());
        self.stream.out_x_int_attr(At::AtIdNr.name(), var.ident);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(var.ident));
        }
        self.stream.out_pos_as_attrs(var.pos);
        self.stream.out_x_el_end0();
    }

    /// Out_ReservedVariable
    pub fn out_reserved_variable(&mut self, var: &Variable) {
        self.out_variable(var);
    }

    /// Out_ImplicitlyQualifiedVariable (of an implicitly qualified segment)
    pub fn out_implicitly_qualified_variable(&mut self, segm: &QualifiedSegment) {
        if self.ms {
            return self.ms_out_implicitly_qualified_variable(segm);
        }
        let QualifiedSegment::Implicit {
            pos, identifier, ..
        } = segm
        else {
            panic!("Out_ImplicitlyQualifiedVariable of an explicitly qualified segment")
        };
        let pos = *pos;
        let name =
            SEGMENT_KIND_NAME[crate::abstract_syntax::SegmentKind::IkImplQualifiedSegm as usize];
        self.stream.out_x_el_start(name);
        self.stream.out_pos_as_attrs(pos);
        self.stream.out_x_attr_end();
        self.out_variable(identifier);
        self.stream.out_x_el_end(name);
    }

    /// Out_VariableSegment
    pub fn out_variable_segment(&mut self, segm: &QualifiedSegment) {
        match segm {
            QualifiedSegment::Implicit { .. } => self.out_implicitly_qualified_variable(segm),
            QualifiedSegment::Explicit {
                pos,
                identifiers,
                ty,
            } => {
                let name = SEGMENT_KIND_NAME[segm.sort() as usize];
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.stream.out_x_el_start0(El::ElVariables.name());
                for v in identifiers {
                    self.out_variable(v);
                }
                self.stream.out_x_el_end(El::ElVariables.name());
                self.out_type(ty);
                self.stream.out_x_el_end(name);
            }
        }
    }

    /// Out_PrivatePredicativeFormula
    pub fn out_private_predicative_formula(&mut self, frm: &Formula) {
        if self.ms {
            return self.ms_out_private_predicative_formula(frm);
        }
        let Formula::PrivatePredicative {
            pos,
            pred_id_nr,
            args,
            ..
        } = frm
        else {
            panic!("Out_PrivatePredicativeFormula of another formula")
        };
        let name = FORMULA_NAME[frm.sort() as usize];
        self.stream.out_x_el_start(name);
        self.stream.out_x_int_attr(At::AtIdNr.name(), *pred_id_nr);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(*pred_id_nr));
        }
        self.stream.out_pos_as_attrs(*pos);
        if args.is_empty() {
            self.stream.out_x_el_end0();
        } else {
            self.stream.out_x_attr_end();
            self.out_term_list(args);
            self.stream.out_x_el_end(name);
        }
    }

    /// The two argument lists of Out_Formula/Out_Term: <Arguments/> when
    /// empty.
    fn out_arguments(&mut self, args: &[Term]) {
        if args.is_empty() {
            self.stream.out_x_el1(El::ElArguments.name());
        } else {
            self.stream.out_x_el_start0(El::ElArguments.name());
            self.out_term_list(args);
            self.stream.out_x_el_end(El::ElArguments.name());
        }
    }

    /// Out_Formula
    pub fn out_formula(&mut self, frm: &Formula) {
        let name = FORMULA_NAME[frm.sort() as usize];
        match frm {
            Formula::Negative { pos, arg } => {
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_formula(arg);
                self.stream.out_x_el_end(name);
            }
            Formula::Conjunctive {
                pos,
                left_arg,
                right_arg,
            }
            | Formula::Disjunctive {
                pos,
                left_arg,
                right_arg,
            }
            | Formula::Conditional {
                pos,
                left_arg,
                right_arg,
            }
            | Formula::Biconditional {
                pos,
                left_arg,
                right_arg,
            }
            | Formula::FlexaryConjunctive {
                pos,
                left_arg,
                right_arg,
            }
            | Formula::FlexaryDisjunctive {
                pos,
                left_arg,
                right_arg,
            } => {
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_formula(left_arg);
                self.out_formula(right_arg);
                self.stream.out_x_el_end(name);
            }
            Formula::Predicative {
                pos,
                pred_nr,
                left_args,
                right_args,
            } => {
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *pred_nr);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.predicate_name, *pred_nr));
                }
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_arguments(left_args);
                self.out_arguments(right_args);
                self.stream.out_x_el_end(name);
            }
            Formula::RightSideOfPredicative {
                pos,
                pred_nr,
                right_args,
            } => {
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *pred_nr);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.predicate_name, *pred_nr));
                }
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_arguments(right_args);
                self.stream.out_x_el_end(name);
            }
            Formula::MultiPredicative { pos, scraps } => {
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                for f in scraps {
                    self.out_formula(f);
                }
                self.stream.out_x_el_end(name);
            }
            Formula::PrivatePredicative { .. } => self.out_private_predicative_formula(frm),
            Formula::Attributive {
                pos,
                subject,
                adjectives,
            } => {
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_term(subject);
                self.out_adjective_list(adjectives);
                self.stream.out_x_el_end(name);
            }
            Formula::Qualifying { pos, subject, ty } => {
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_term(subject);
                self.out_type(ty);
                self.stream.out_x_el_end(name);
            }
            Formula::Universal {
                pos,
                segment,
                scope,
            }
            | Formula::Existential {
                pos,
                segment,
                scope,
            } => {
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_variable_segment(segment);
                self.out_formula(scope);
                self.stream.out_x_el_end(name);
            }
            Formula::Contradiction { pos }
            | Formula::Thesis { pos }
            | Formula::Incorrect { pos } => {
                self.stream.out_x_el_with_pos(name, *pos);
            }
        }
    }

    /// Out_SimpleTerm
    pub fn out_simple_term(&mut self, trm: &Term) {
        if self.ms {
            return self.ms_out_simple_term(trm);
        }
        let Term::Simple { pos, ident, .. } = trm else {
            panic!("Out_SimpleTerm of another term")
        };
        self.stream.out_x_el_start(TERM_NAME[trm.sort() as usize]);
        self.stream.out_x_int_attr(At::AtIdNr.name(), *ident);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(*ident));
        }
        self.stream.out_pos_as_attrs(*pos);
        self.stream.out_x_el_end0();
    }

    /// Out_PrivateFunctorTerm
    pub fn out_private_functor_term(&mut self, trm: &Term) {
        if self.ms {
            return self.ms_out_private_functor_term(trm);
        }
        let Term::PrivateFunctor {
            pos,
            functor_ident,
            args,
            ..
        } = trm
        else {
            panic!("Out_PrivateFunctorTerm of another term")
        };
        let name = TERM_NAME[trm.sort() as usize];
        self.stream.out_x_el_start(name);
        self.stream
            .out_x_int_attr(At::AtIdNr.name(), *functor_ident);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(*functor_ident));
        }
        self.stream.out_pos_as_attrs(*pos);
        if args.is_empty() {
            self.stream.out_x_el_end0();
        } else {
            self.stream.out_x_attr_end();
            self.out_term_list(args);
            self.stream.out_x_el_end(name);
        }
    }

    /// Out_InternalSelectorTerm
    pub fn out_internal_selector_term(&mut self, trm: &Term) {
        if self.ms {
            return self.ms_out_internal_selector_term(trm);
        }
        let Term::InternalSelector {
            pos,
            selector_symbol,
            ..
        } = trm
        else {
            panic!("Out_InternalSelectorTerm of another term")
        };
        self.stream.out_x_el_start(TERM_NAME[trm.sort() as usize]);
        self.stream
            .out_x_int_attr(At::AtNr.name(), *selector_symbol);
        if self.mizar_appearance {
            self.spelling(name_at(&self.names.selector_name, *selector_symbol));
        }
        self.stream.out_pos_as_attrs(*pos);
        self.stream.out_x_el_end0();
    }

    /// Out_Term
    pub fn out_term(&mut self, trm: &Term) {
        let name = TERM_NAME[trm.sort() as usize];
        match trm {
            Term::Placeholder { pos, locus_nr } => {
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *locus_nr);
                if self.mizar_appearance {
                    // PlaceHolderName: array[1..10]; out of range reads
                    // outside the array in Pascal, gives '' here
                    let ph = usize::try_from(*locus_nr - 1)
                        .ok()
                        .and_then(|i| PLACE_HOLDER_NAME.get(i))
                        .copied()
                        .unwrap_or(b"");
                    self.spelling(&quote_str_for_xml(ph));
                }
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_el_end0();
            }
            Term::Simple { .. } => self.out_simple_term(trm),
            Term::Numeral { pos, value } => {
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNumber.name(), *value);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_el_end0();
            }
            Term::Infix {
                pos,
                functor_symbol,
                left_args,
                right_args,
            } => {
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *functor_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.functor_name, *functor_symbol));
                }
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_arguments(left_args);
                self.out_arguments(right_args);
                self.stream.out_x_el_end(name);
            }
            Term::Circumfix {
                pos,
                left_bracket_symbol,
                right_bracket_symbol,
                args,
            } => {
                self.stream.out_x_el_start(name);
                self.stream
                    .out_x_int_attr(At::AtNr.name(), *left_bracket_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.left_bracket_name, *left_bracket_symbol));
                }
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.stream
                    .out_x_el_start(El::ElRightCircumflexSymbol.name());
                self.stream
                    .out_x_int_attr(At::AtNr.name(), *right_bracket_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(
                        &self.names.right_bracket_name,
                        *right_bracket_symbol,
                    ));
                }
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_el_end0();
                self.out_term_list(args);
                self.stream.out_x_el_end(name);
            }
            Term::PrivateFunctor { .. } => self.out_private_functor_term(trm),
            Term::Aggregate {
                pos,
                struct_symbol,
                args,
            } => {
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *struct_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.structure_name, *struct_symbol));
                }
                self.stream.out_pos_as_attrs(*pos);
                if args.is_empty() {
                    self.stream.out_x_el_end0();
                } else {
                    self.stream.out_x_attr_end();
                    self.out_term_list(args);
                    self.stream.out_x_el_end(name);
                }
            }
            Term::Selector {
                pos,
                selector_symbol,
                arg,
            } => {
                self.stream.out_x_el_start(name);
                self.stream
                    .out_x_int_attr(At::AtNr.name(), *selector_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.selector_name, *selector_symbol));
                }
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_term(arg);
                self.stream.out_x_el_end(name);
            }
            Term::InternalSelector { .. } => self.out_internal_selector_term(trm),
            Term::ForgetfulFunctor {
                pos,
                struct_symbol,
                arg,
            } => {
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *struct_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.structure_name, *struct_symbol));
                }
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_term(arg);
                self.stream.out_x_el_end(name);
            }
            Term::InternalForgetfulFunctor { pos, struct_symbol } => {
                // no spelling here, unlike the other symbols
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *struct_symbol);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_el_end0();
            }
            Term::Fraenkel {
                pos,
                postqualification,
                sample,
                formula,
            } => {
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                for s in postqualification {
                    self.out_variable_segment(s);
                }
                self.out_term(sample);
                self.out_formula(formula);
                self.stream.out_x_el_end(name);
            }
            Term::SimpleFraenkel {
                pos,
                postqualification,
                sample,
            } => {
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                for s in postqualification {
                    self.out_variable_segment(s);
                }
                self.out_term(sample);
                self.stream.out_x_el_end(name);
            }
            Term::Qualified {
                pos,
                subject,
                qualification,
            } => {
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_term(subject);
                self.out_type(qualification);
                self.stream.out_x_el_end(name);
            }
            Term::Exactly { pos, subject } => {
                // Quirk kept: written as a Qualification-Term (without type)
                let name =
                    TERM_NAME[crate::abstract_syntax::TermSort::WsQualificationTerm as usize];
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_term(subject);
                self.stream.out_x_el_end(name);
            }
            Term::Choice { pos, choice_type } => {
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(*pos);
                self.stream.out_x_attr_end();
                self.out_type(choice_type);
                self.stream.out_x_el_end(name);
            }
            Term::It { pos } => self.stream.out_x_el_with_pos(name, *pos),
            // Quirk kept: no position
            Term::Incorrect { .. } => self.stream.out_x_el1(name),
        }
    }

    /// Out_TypeList
    pub fn out_type_list(&mut self, type_list: &[Type]) {
        self.stream.out_x_el_start0(El::ElTypeList.name());
        for t in type_list {
            self.out_type(t);
        }
        self.stream.out_x_el_end(El::ElTypeList.name());
    }

    /// Out_Locus
    pub fn out_locus(&mut self, locus: &Locus) {
        if self.ms {
            return self.ms_out_locus(locus);
        }
        self.stream.out_x_el_start(El::ElLocus.name());
        self.stream.out_x_int_attr(At::AtIdNr.name(), locus.var_id);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(locus.var_id));
        }
        self.stream.out_pos_as_attrs(locus.var_id_pos);
        self.stream.out_x_el_end0();
    }

    /// Out_Loci (a nil list is an empty one)
    pub fn out_loci(&mut self, loci: &[Locus]) {
        if loci.is_empty() {
            self.stream.out_x_el1(El::ElLoci.name());
        } else {
            self.stream.out_x_el_start0(El::ElLoci.name());
            for l in loci {
                self.out_locus(l);
            }
            self.stream.out_x_el_end(El::ElLoci.name());
        }
    }

    /// Out_Pattern
    pub fn out_pattern(&mut self, pattern: &Pattern) {
        let pos = pattern.pattern_pos;
        match pattern.pattern_sort {
            ItemKind::ItDefPred => {
                let PatternBody::Predicate {
                    pred_symbol,
                    left_args,
                    right_args,
                } = &pattern.body
                else {
                    panic!("an itDefPred pattern that is not a PredicatePatternObj")
                };
                let name = def_pattern_name(ItemKind::ItDefPred);
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *pred_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.predicate_name, *pred_symbol));
                }
                self.stream.out_pos_as_attrs(pos);
                self.stream.out_x_attr_end();
                self.out_loci(left_args);
                self.out_loci(right_args);
                self.stream.out_x_el_end(name);
            }
            ItemKind::ItDefFunc => match &pattern.body {
                PatternBody::InfixFunctor {
                    oper_symb,
                    left_args,
                    right_args,
                } => {
                    let name = FUNCTOR_PATTERN_NAME[FunctorSort::InfixFunctor as usize];
                    self.stream.out_x_el_start(name);
                    self.stream.out_x_int_attr(At::AtNr.name(), *oper_symb);
                    if self.mizar_appearance {
                        self.spelling(name_at(&self.names.functor_name, *oper_symb));
                    }
                    self.stream.out_pos_as_attrs(pos);
                    self.stream.out_x_attr_end();
                    self.out_loci(left_args);
                    self.out_loci(right_args);
                    self.stream.out_x_el_end(name);
                }
                PatternBody::CircumfixFunctor {
                    left_bracket_symb,
                    right_bracket_symb,
                    args,
                } => {
                    let name = FUNCTOR_PATTERN_NAME[FunctorSort::CircumfixFunctor as usize];
                    self.stream.out_x_el_start(name);
                    self.stream
                        .out_x_int_attr(At::AtNr.name(), *left_bracket_symb);
                    if self.mizar_appearance {
                        self.spelling(name_at(&self.names.left_bracket_name, *left_bracket_symb));
                    }
                    self.stream.out_pos_as_attrs(pos);
                    self.stream.out_x_attr_end();
                    // Quirk kept: no position, and an empty element written
                    // with a start and an end tag
                    self.stream
                        .out_x_el_start(El::ElRightCircumflexSymbol.name());
                    self.stream
                        .out_x_int_attr(At::AtNr.name(), *right_bracket_symb);
                    if self.mizar_appearance {
                        self.spelling(name_at(&self.names.right_bracket_name, *right_bracket_symb));
                    }
                    self.stream.out_x_attr_end();
                    self.stream.out_x_el_end(El::ElRightCircumflexSymbol.name());
                    self.out_loci(args);
                    self.stream.out_x_el_end(name);
                }
                _ => panic!("an itDefFunc pattern that is not a FunctorPatternObj"),
            },
            ItemKind::ItDefMode => {
                let PatternBody::Mode { mode_symbol, args } = &pattern.body else {
                    panic!("an itDefMode pattern that is not a ModePatternObj")
                };
                let name = def_pattern_name(ItemKind::ItDefMode);
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *mode_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.mode_name, *mode_symbol));
                }
                self.stream.out_pos_as_attrs(pos);
                self.stream.out_x_attr_end();
                self.out_loci(args);
                self.stream.out_x_el_end(name);
            }
            ItemKind::ItDefAttr => {
                let PatternBody::Attribute {
                    attr_symbol,
                    arg,
                    args,
                } = &pattern.body
                else {
                    panic!("an itDefAttr pattern that is not an AttributePatternObj")
                };
                let name = def_pattern_name(ItemKind::ItDefAttr);
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *attr_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.attribute_name, *attr_symbol));
                }
                self.stream.out_pos_as_attrs(pos);
                self.stream.out_x_attr_end();
                self.out_locus(arg);
                self.out_loci(args);
                self.stream.out_x_el_end(name);
            }
            // other sorts (itDefStruct): nothing
            _ => {}
        }
    }

    /// Out_Label: nothing for nil.
    pub fn out_label(&mut self, lab: Option<&Label>) {
        if self.ms {
            return self.ms_out_label(lab);
        }
        if let Some(lab) = lab {
            self.stream.out_x_el_start(El::ElLabel.name());
            self.stream
                .out_x_int_attr(At::AtIdNr.name(), lab.label_id_nr);
            if self.mizar_appearance {
                self.spelling(self.names.ident_repr(lab.label_id_nr));
            }
            self.stream.out_pos_as_attrs(lab.pos);
            self.stream.out_x_el_end0();
        }
    }

    /// The `case nExprKind of exTerm: ..; exFormula: ..; end` of
    /// Out_Definiens: other kinds write nothing.
    fn out_def_expression(&mut self, e: &DefExpression) {
        match e.expr_kind {
            ExpKind::ExTerm => match &e.expr {
                DefExpr::Term(t) => self.out_term(t),
                DefExpr::Formula(_) => panic!("an exTerm definiens expression that is not a term"),
            },
            ExpKind::ExFormula => match &e.expr {
                DefExpr::Formula(f) => self.out_formula(f),
                DefExpr::Term(_) => {
                    panic!("an exFormula definiens expression that is not a formula")
                }
            },
            _ => {}
        }
    }

    /// Out_Definiens: nothing for nil.
    pub fn out_definiens(&mut self, def: Option<&Definiens>) {
        let Some(def) = def else { return };
        self.stream.out_x_el_start(El::ElDefiniens.name());
        self.stream.out_pos_as_attrs(def.def_pos);
        match &def.body {
            DefiniensBody::Simple { expression } => {
                self.stream.out_x_attr(
                    At::AtKind.name(),
                    DEFINIENS_KIND_NAME[DefiniensSort::SimpleDefiniens as usize],
                );
                self.stream
                    .out_x_attr(At::AtShape.name(), EXP_NAME[expression.expr_kind as usize]);
                self.stream.out_x_attr_end();
                self.out_label(def.def_label.as_ref());
                self.out_def_expression(expression);
            }
            DefiniensBody::Conditional {
                conditional_definiens_list,
                otherwise,
            } => {
                self.stream.out_x_attr(
                    At::AtKind.name(),
                    DEFINIENS_KIND_NAME[DefiniensSort::ConditionalDefiniens as usize],
                );
                let expr_kind = if let Some(o) = otherwise {
                    o.expr_kind
                } else if let Some(p) = conditional_definiens_list.first() {
                    p.part_definiens.expr_kind
                } else {
                    ExpKind::ExFormula
                };
                self.stream
                    .out_x_attr(At::AtShape.name(), EXP_NAME[expr_kind as usize]);
                self.stream.out_x_attr_end();
                self.out_label(def.def_label.as_ref());
                for p in conditional_definiens_list {
                    self.stream.out_x_el_start0(El::ElPartialDefiniens.name());
                    self.out_def_expression(&p.part_definiens);
                    self.out_formula(&p.guard);
                    self.stream.out_x_el_end(El::ElPartialDefiniens.name());
                }
                if let Some(o) = otherwise {
                    self.out_def_expression(o);
                }
            }
        }
        self.stream.out_x_el_end(El::ElDefiniens.name());
    }

    /// Out_Proposition (nSntPos is not written)
    pub fn out_proposition(&mut self, prop: &Proposition) {
        self.stream.out_x_el_start(El::ElProposition.name());
        self.stream.out_x_attr_end();
        self.out_label(prop.lab.as_ref());
        self.out_formula(&prop.sentence);
        self.stream.out_x_el_end(El::ElProposition.name());
    }

    /// Out_LocalReference
    pub fn out_local_reference(&mut self, r: &Reference) {
        if self.ms {
            return self.ms_out_local_reference(r);
        }
        let Reference::Local { pos, lab_id, .. } = *r else {
            panic!("Out_LocalReference of a library reference")
        };
        self.stream
            .out_x_el_start(REFERENCE_KIND_NAME[ReferenceKind::LocalReference as usize]);
        self.stream.out_pos_as_attrs(pos);
        self.stream.out_x_int_attr(At::AtIdNr.name(), lab_id);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(lab_id));
        }
        self.stream.out_x_el_end0();
    }

    /// Out_References
    pub fn out_references(&mut self, refs: &[Reference]) {
        for r in refs {
            match r {
                Reference::Local { .. } => self.out_local_reference(r),
                Reference::Theorem {
                    pos,
                    article_nr,
                    theo_nr,
                } => {
                    self.stream.out_x_el_start(
                        REFERENCE_KIND_NAME[ReferenceKind::TheoremReference as usize],
                    );
                    self.stream.out_pos_as_attrs(*pos);
                    self.stream.out_x_int_attr(At::AtNr.name(), *article_nr);
                    if self.mizar_appearance {
                        self.spelling(name_at(&self.names.mml_identifier_name, *article_nr));
                    }
                    self.stream.out_x_int_attr(At::AtNumber.name(), *theo_nr);
                    self.stream.out_x_el_end0();
                }
                Reference::Definition {
                    pos,
                    article_nr,
                    def_nr,
                } => {
                    self.stream.out_x_el_start(
                        REFERENCE_KIND_NAME[ReferenceKind::DefinitionReference as usize],
                    );
                    self.stream.out_pos_as_attrs(*pos);
                    self.stream.out_x_int_attr(At::AtNr.name(), *article_nr);
                    if self.mizar_appearance {
                        // (read through a TheoremReferencePtr cast in
                        // Pascal; nArticleNr is the same field)
                        self.spelling(name_at(&self.names.mml_identifier_name, *article_nr));
                    }
                    self.stream.out_x_int_attr(At::AtNumber.name(), *def_nr);
                    self.stream.out_x_el_end0();
                }
            }
        }
    }

    /// Out_Link
    pub fn out_link(&mut self, linked: bool, link_pos: Position) {
        if self.ms {
            return self.ms_out_link(linked, link_pos);
        }
        if linked {
            self.stream.out_x_el_start(El::ElLink.name());
            self.stream.out_pos_as_attrs(link_pos);
            self.stream.out_x_el_end0();
        }
    }

    /// Out_SchemeJustification
    pub fn out_scheme_justification(&mut self, inf: &Justification) {
        if self.ms {
            return self.ms_out_scheme_justification(inf);
        }
        let JustificationBody::Scheme {
            references,
            sch_file_nr,
            scheme_id_nr,
            scheme_inf_pos,
            ..
        } = &inf.body
        else {
            panic!("Out_SchemeJustification of another justification")
        };
        let name = INFERENCE_NAME[InferenceKind::InfSchemeJustification as usize];
        self.stream.out_x_el_start(name);
        self.stream.out_x_int_attr(At::AtNr.name(), *sch_file_nr);
        self.stream.out_x_int_attr(At::AtIdNr.name(), *scheme_id_nr);
        if self.mizar_appearance {
            if *sch_file_nr > 0 {
                self.spelling(name_at(&self.names.mml_identifier_name, *sch_file_nr));
            } else if *scheme_id_nr > 0 {
                self.spelling(self.names.ident_repr(*scheme_id_nr));
            }
        }
        self.stream.out_pos_as_attrs(inf.inf_pos);
        self.stream
            .out_x_int_attr(At::AtPosLine.name(), scheme_inf_pos.line);
        self.stream
            .out_x_int_attr(At::AtPosCol.name(), scheme_inf_pos.col);
        self.stream.out_x_attr_end();
        self.out_references(references);
        self.stream.out_x_el_end(name);
    }

    /// Out_Justification
    pub fn out_justification(&mut self, inf: &Justification, block: Option<BlockId>) {
        match inf.inf_sort {
            InferenceKind::InfStraightforwardJustification => {
                let JustificationBody::Straightforward {
                    references,
                    linked,
                    link_pos,
                } = &inf.body
                else {
                    panic!("an infStraightforwardJustification that is not a StraightforwardJustificationObj")
                };
                let name = INFERENCE_NAME[InferenceKind::InfStraightforwardJustification as usize];
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(inf.inf_pos);
                if !*linked && references.is_empty() {
                    self.stream.out_x_el_end0();
                } else {
                    self.stream.out_x_attr_end();
                    self.out_link(*linked, *link_pos);
                    self.out_references(references);
                    self.stream.out_x_el_end(name);
                }
            }
            InferenceKind::InfSchemeJustification => self.out_scheme_justification(inf),
            InferenceKind::InfError | InferenceKind::InfSkippedProof => {
                self.stream
                    .out_x_el_with_pos(INFERENCE_NAME[inf.inf_sort as usize], inf.inf_pos);
            }
            InferenceKind::InfProof => self.out_block(block),
        }
    }

    /// Out_CompactStatement
    pub fn out_compact_statement(&mut self, c_stm: &CompactStatement, block: Option<BlockId>) {
        self.out_proposition(&c_stm.prop);
        self.out_justification(&c_stm.justification, block);
    }

    /// Out_RegularStatement
    pub fn out_regular_statement(&mut self, r_stm: &RegularStatement, block: Option<BlockId>) {
        match r_stm.statement_sort() {
            RegularStatementKind::StDiffuseStatement => {
                let RegularStatement::Diffuse { lab, .. } = r_stm else {
                    panic!("a stDiffuseStatement that is not a DiffuseStatementObj")
                };
                self.out_label(lab.as_ref());
                self.out_block(block);
            }
            RegularStatementKind::StCompactStatement => {
                self.out_compact_statement(r_stm.as_compact(), block)
            }
            RegularStatementKind::StIterativeEquality => {
                self.out_compact_statement(r_stm.as_compact(), None);
                let RegularStatement::IterativeEquality(it) = r_stm else {
                    panic!("a stIterativeEquality that is not an IterativeEqualityObj")
                };
                for step in &it.iter_steps {
                    self.stream.out_x_el_start(El::ElIterativeStep.name());
                    self.stream.out_pos_as_attrs(step.iter_pos);
                    self.stream.out_x_attr_end();
                    self.out_term(&step.term);
                    self.out_justification(&step.justification, None);
                    self.stream.out_x_el_end(El::ElIterativeStep.name());
                }
            }
        }
    }

    /// Out_ReservationSegment
    pub fn out_reservation_segment(&mut self, res: &ReservationSegment) {
        if self.ms {
            return self.ms_out_reservation_segment(res);
        }
        self.stream.out_x_el_start0(El::ElVariables.name());
        for v in &res.identifiers {
            self.out_reserved_variable(v);
        }
        self.stream.out_x_el_end(El::ElVariables.name());
        self.out_type(&res.res_type);
    }

    /// Out_SchemeNameInSchemeHead
    pub fn out_scheme_name_in_scheme_head(&mut self, sch: &Scheme) {
        if self.ms {
            return self.ms_out_scheme_name_in_scheme_head(sch);
        }
        self.stream
            .out_x_int_attr(At::AtIdNr.name(), sch.scheme_id_nr);
        if self.mizar_appearance {
            self.spelling(self.names.ident_repr(sch.scheme_id_nr));
        }
    }

    /// Out_ItemContentsAttr
    pub fn out_item_contents_attr(&mut self, item: &WsItem) {
        self.cur_pos = Some(item.item_pos);
        let content = item
            .content
            .as_ref()
            .expect("Out_ItemContentsAttr of an item without content");
        match item.item_kind {
            ItemKind::ItConclusion | ItemKind::ItRegularStatement => {
                let ItemContent::RegularStatement(r) = content else {
                    panic!("a statement item whose content is not a RegularStatementObj")
                };
                self.stream.out_x_attr(
                    At::AtShape.name(),
                    REGULAR_STATEMENT_NAME[r.statement_sort() as usize],
                );
            }
            ItemKind::ItCorrCond => {
                let ItemContent::CorrectnessCondition(c) = content else {
                    panic!("an itCorrCond item whose content is not a CorrectnessConditionObj")
                };
                self.stream
                    .out_x_attr(At::AtCondition.name(), c.corr_cond_sort.name());
            }
            ItemKind::ItCorrectness => {
                self.stream.out_x_attr(
                    At::AtCondition.name(),
                    CorrectnessKind::SyCorrectness.name(),
                );
            }
            ItemKind::ItProperty | ItemKind::ItPropertyRegistration => {
                // PropertyPtr(nContent)^.nPropertySort; for
                // itPropertyRegistration the content is a
                // PropertyRegistrationObj, whose nPropertySort is at the
                // same place
                let sort = match content {
                    ItemContent::Property(p) => p.property_sort,
                    ItemContent::PropertyRegistration(p) => p.property_sort,
                    _ => panic!("a property item whose content is not a property"),
                };
                self.stream.out_x_attr(At::AtProperty.name(), sort.name());
            }
            ItemKind::ItDefFunc => {
                let ItemContent::FunctorDefinition(f) = content else {
                    panic!("an itDefFunc item whose content is not a FunctorDefinitionObj")
                };
                self.stream.out_x_attr(
                    At::AtShape.name(),
                    DEFINING_WAY_NAME[f.defining_way as usize],
                );
            }
            ItemKind::ItPragma => {
                let ItemContent::Pragma(p) = content else {
                    panic!("an itPragma item whose content is not a PragmaObj")
                };
                self.stream
                    .out_x_attr(At::AtSpelling.name(), &quote_str_for_xml(&p.pragma_str));
            }
            _ => {}
        }
    }

    /// Out_ItemContents
    pub fn out_item_contents(&mut self, item: &WsItem) {
        let content = item
            .content
            .as_ref()
            .expect("Out_ItemContents of an item without content");
        let block = item.block;
        let mismatch =
            || -> ! { panic!("item kind {:?} with content {:?}", item.item_kind, content) };
        match item.item_kind {
            ItemKind::ItDefinition | ItemKind::ItSchemeBlock => self.out_block(block),
            ItemKind::ItSchemeHead => {
                let ItemContent::Scheme(sch) = content else {
                    mismatch()
                };
                self.stream.out_x_el_start(El::ElScheme.name());
                self.out_scheme_name_in_scheme_head(sch);
                self.stream.out_x_el_end0();
                self.stream.out_x_el_start0(El::ElSchematicVariables.name());
                for segm in &sch.scheme_params {
                    let name = SCHEME_SEGMENT_NAME[segm.segm_sort as usize];
                    self.stream.out_x_el_start(name);
                    self.stream.out_pos_as_attrs(segm.pos);
                    self.stream.out_x_attr_end();
                    self.stream.out_x_el_start0(El::ElVariables.name());
                    for v in &segm.vars {
                        self.out_variable(v);
                    }
                    self.stream.out_x_el_end(El::ElVariables.name());
                    self.out_type_list(&segm.type_exp_list);
                    if segm.segm_sort == SchemeSegmentKind::FunctorSegment {
                        self.stream.out_x_el_start0(El::ElTypeSpecification.name());
                        self.out_type(
                            segm.specification
                                .as_ref()
                                .expect("a FunctorSegment without specification"),
                        );
                        self.stream.out_x_el_end(El::ElTypeSpecification.name());
                    }
                    self.stream.out_x_el_end(name);
                }
                self.stream.out_x_el_end(El::ElSchematicVariables.name());
                self.out_formula(&sch.scheme_conclusion);
                if !sch.scheme_premises.is_empty() {
                    self.stream
                        .out_x_el_start0(El::ElProvisionalFormulas.name());
                    for p in &sch.scheme_premises {
                        self.out_proposition(p);
                    }
                    self.stream.out_x_el_end(El::ElProvisionalFormulas.name());
                }
            }
            ItemKind::ItTheorem => {
                let ItemContent::RegularStatement(r) = content else {
                    mismatch()
                };
                self.out_compact_statement(r.as_compact(), block);
            }
            ItemKind::ItAxiom => {}
            ItemKind::ItReservation => {
                let ItemContent::ReservationSegment(r) = content else {
                    mismatch()
                };
                self.out_reservation_segment(r);
            }
            ItemKind::ItSection => {}
            ItemKind::ItConclusion | ItemKind::ItRegularStatement => {
                let ItemContent::RegularStatement(r) = content else {
                    mismatch()
                };
                self.out_regular_statement(r, block);
            }
            ItemKind::ItChoice => {
                let ItemContent::ChoiceStatement(c) = content else {
                    mismatch()
                };
                for s in &c.qual_vars {
                    self.out_variable_segment(s);
                }
                self.stream.out_x_el_start0(El::ElConditions.name());
                for p in &c.conditions {
                    self.out_proposition(p);
                }
                self.stream.out_x_el_end(El::ElConditions.name());
                self.out_justification(&c.justification, None);
            }
            ItemKind::ItReconsider => {
                let ItemContent::TypeChangingStatement(t) = content else {
                    mismatch()
                };
                for tc in &t.type_change_list {
                    match tc.type_change_kind {
                        TypeChangeSort::Equating => {
                            self.stream.out_x_el_start0(El::ElEquality.name());
                            self.out_variable(&tc.var);
                            self.out_term(
                                tc.term_expr
                                    .as_ref()
                                    .expect("an Equating type change without a term"),
                            );
                            self.stream.out_x_el_end(El::ElEquality.name());
                        }
                        TypeChangeSort::VariableIdentifier => self.out_variable(&tc.var),
                    }
                }
                self.out_type(&t.type_expr);
                self.out_justification(&t.justification, None);
            }
            ItemKind::ItPrivFuncDefinition => {
                let ItemContent::PrivateFunctorDefinition(d) = content else {
                    mismatch()
                };
                self.out_variable(&d.func_id);
                self.out_type_list(&d.type_exp_list);
                self.out_term(&d.term_expr);
            }
            ItemKind::ItPrivPredDefinition => {
                let ItemContent::PrivatePredicateDefinition(d) = content else {
                    mismatch()
                };
                self.out_variable(&d.pred_id);
                self.out_type_list(&d.type_exp_list);
                self.out_formula(&d.sentence);
            }
            ItemKind::ItConstantDefinition => {
                let ItemContent::ConstantDefinition(d) = content else {
                    mismatch()
                };
                self.out_variable(&d.var_id);
                self.out_term(&d.term_expr);
            }
            ItemKind::ItLociDeclaration | ItemKind::ItGeneralization => {
                let ItemContent::QualifiedSegment(s) = content else {
                    mismatch()
                };
                self.out_variable_segment(s);
            }
            ItemKind::ItCaseHead | ItemKind::ItSupposeHead | ItemKind::ItAssumption => {
                let ItemContent::Assumption(a) = content else {
                    mismatch()
                };
                match a.assumption_sort {
                    AssumptionKind::SingleAssumption => {
                        let AssumptionBody::Single { prop } = &a.body else {
                            mismatch()
                        };
                        let name = ASSUMPTION_KIND_NAME[AssumptionKind::SingleAssumption as usize];
                        self.stream.out_x_el_start(name);
                        self.stream.out_pos_as_attrs(a.assumption_pos);
                        self.stream.out_x_attr_end();
                        self.out_proposition(prop);
                        self.stream.out_x_el_end(name);
                    }
                    AssumptionKind::CollectiveAssumption => {
                        // CollectiveAssumptionPtr(nContent): also an
                        // ExistentialAssumptionObj
                        let (AssumptionBody::Collective { conditions }
                        | AssumptionBody::Existential { conditions, .. }) = &a.body
                        else {
                            mismatch()
                        };
                        let name =
                            ASSUMPTION_KIND_NAME[AssumptionKind::CollectiveAssumption as usize];
                        self.stream.out_x_el_start(name);
                        self.stream.out_pos_as_attrs(a.assumption_pos);
                        self.stream.out_x_attr_end();
                        self.stream.out_x_el_start0(El::ElConditions.name());
                        for p in conditions {
                            self.out_proposition(p);
                        }
                        self.stream.out_x_el_end(El::ElConditions.name());
                        self.stream.out_x_el_end(name);
                    }
                    AssumptionKind::ExistentialAssumption => {}
                }
            }
            ItemKind::ItExistentialAssumption => {
                let ItemContent::Assumption(a) = content else {
                    mismatch()
                };
                let AssumptionBody::Existential { q_vars, conditions } = &a.body else {
                    mismatch()
                };
                for s in q_vars {
                    self.out_variable_segment(s);
                }
                self.stream.out_x_el_start0(El::ElConditions.name());
                for p in conditions {
                    self.out_proposition(p);
                }
                self.stream.out_x_el_end(El::ElConditions.name());
            }
            ItemKind::ItExemplification => {
                let ItemContent::Example(e) = content else {
                    mismatch()
                };
                if let Some(v) = &e.var_id {
                    self.out_variable(v);
                }
                if let Some(t) = &e.term_expr {
                    self.out_term(t);
                }
            }
            ItemKind::ItPerCases => {
                let ItemContent::Justification(j) = content else {
                    mismatch()
                };
                self.out_justification(j, None);
            }
            ItemKind::ItCaseBlock => self.out_block(block),
            ItemKind::ItCorrCond => {
                let ItemContent::CorrectnessCondition(c) = content else {
                    mismatch()
                };
                self.out_justification(&c.justification, block);
            }
            ItemKind::ItCorrectness => {
                let ItemContent::CorrectnessConditions(c) = content else {
                    mismatch()
                };
                self.stream
                    .out_x_el_start0(El::ElCorrectnessConditions.name());
                for s in c.conditions.iter() {
                    self.stream
                        .out_x_el_start(ITEM_NAME[ItemKind::ItCorrectness as usize]);
                    self.stream.out_x_attr(At::AtCondition.name(), s.name());
                    self.stream.out_x_el_end0();
                }
                self.stream.out_x_el_end(El::ElCorrectnessConditions.name());
                self.out_justification(&c.justification, block);
            }
            ItemKind::ItProperty => {
                let ItemContent::Property(p) = content else {
                    mismatch()
                };
                self.out_justification(&p.justification, block);
            }
            ItemKind::ItDefMode => {
                let ItemContent::ModeDefinition(m) = content else {
                    mismatch()
                };
                if m.redefinition {
                    self.stream.out_x_el1(El::ElRedefine.name());
                }
                self.out_pattern(&m.def_mode_pattern);
                match &m.body {
                    ModeDefinitionBody::Expandable { expansion } => {
                        let name = MODE_DEFINITION_SORT_NAME
                            [ModeDefinitionSort::DefExpandableMode as usize];
                        self.stream.out_x_el_start0(name);
                        self.out_type(expansion);
                        self.stream.out_x_el_end(name);
                    }
                    ModeDefinitionBody::Standard {
                        specification,
                        definiens,
                    } => {
                        let name =
                            MODE_DEFINITION_SORT_NAME[ModeDefinitionSort::DefStandardMode as usize];
                        self.stream.out_x_el_start0(name);
                        if let Some(spec) = specification {
                            self.stream.out_x_el_start0(El::ElTypeSpecification.name());
                            self.out_type(spec);
                            self.stream.out_x_el_end(El::ElTypeSpecification.name());
                        }
                        self.out_definiens(definiens.as_ref());
                        self.stream.out_x_el_end(name);
                    }
                }
            }
            ItemKind::ItDefAttr => {
                let ItemContent::AttributeDefinition(d) = content else {
                    mismatch()
                };
                if d.redefinition {
                    self.stream.out_x_el1(El::ElRedefine.name());
                }
                self.out_pattern(&d.def_attr_pattern);
                self.out_definiens(d.definiens.as_ref());
            }
            ItemKind::ItDefPred => {
                let ItemContent::PredicateDefinition(d) = content else {
                    mismatch()
                };
                if d.redefinition {
                    self.stream.out_x_el1(El::ElRedefine.name());
                }
                self.out_pattern(&d.def_pred_pattern);
                self.out_definiens(d.definiens.as_ref());
            }
            ItemKind::ItDefFunc => {
                let ItemContent::FunctorDefinition(d) = content else {
                    mismatch()
                };
                if d.redefinition {
                    self.stream.out_x_el1(El::ElRedefine.name());
                }
                self.out_pattern(&d.def_func_pattern);
                if let Some(spec) = &d.specification {
                    self.stream.out_x_el_start0(El::ElTypeSpecification.name());
                    self.out_type(spec);
                    self.stream.out_x_el_end(El::ElTypeSpecification.name());
                }
                self.out_definiens(d.definiens.as_ref());
            }
            ItemKind::ItDefStruct => {
                let ItemContent::StructureDefinition(d) = content else {
                    mismatch()
                };
                let PatternBody::Mode { mode_symbol, args } = &d.def_struct_pattern.body else {
                    mismatch()
                };
                self.stream.out_x_el_start0(El::ElAncestors.name());
                for t in &d.ancestors {
                    self.out_type(t);
                }
                self.stream.out_x_el_end(El::ElAncestors.name());
                let name = def_pattern_name(ItemKind::ItDefStruct);
                self.stream.out_x_el_start(name);
                self.stream.out_x_int_attr(At::AtNr.name(), *mode_symbol);
                if self.mizar_appearance {
                    self.spelling(name_at(&self.names.structure_name, *mode_symbol));
                }
                self.stream.out_pos_as_attrs(d.str_pos);
                self.stream.out_x_attr_end();
                self.out_loci(args);
                for fs in &d.sgm_fields {
                    self.stream.out_x_el_start(El::ElFieldSegment.name());
                    self.stream.out_pos_as_attrs(fs.field_segm_pos);
                    self.stream.out_x_attr_end();
                    for f in &fs.fields {
                        self.stream.out_x_el_start(El::ElSelector.name());
                        self.stream.out_x_int_attr(At::AtNr.name(), f.field_symbol);
                        if self.mizar_appearance {
                            self.spelling(name_at(&self.names.selector_name, f.field_symbol));
                        }
                        self.stream.out_pos_as_attrs(f.field_pos);
                        self.stream.out_x_el_end0();
                    }
                    self.out_type(&fs.specification);
                    self.stream.out_x_el_end(El::ElFieldSegment.name());
                }
                self.stream.out_x_el_end(name);
            }
            ItemKind::ItPredSynonym
            | ItemKind::ItPredAntonym
            | ItemKind::ItFuncNotation
            | ItemKind::ItModeNotation
            | ItemKind::ItAttrSynonym
            | ItemKind::ItAttrAntonym => {
                let ItemContent::NotationDeclaration(n) = content else {
                    mismatch()
                };
                self.out_pattern(&n.origin_pattern);
                self.out_pattern(&n.new_pattern);
            }
            ItemKind::ItCluster => {
                let ItemContent::Cluster(c) = content else {
                    mismatch()
                };
                let name = CLUSTER_REGISTRATION_NAME[c.cluster_kind() as usize];
                self.stream.out_x_el_start(name);
                self.stream.out_pos_as_attrs(c.cluster_pos);
                self.stream.out_x_attr_end();
                match &c.body {
                    ClusterBody::Existential => {
                        self.out_adjective_list(&c.consequent);
                        self.out_type(
                            c.cluster_type
                                .as_ref()
                                .expect("an EClusterObj without a type"),
                        );
                    }
                    ClusterBody::Conditional { antecedent } => {
                        self.out_adjective_list(antecedent);
                        self.out_adjective_list(&c.consequent);
                        self.out_type(
                            c.cluster_type
                                .as_ref()
                                .expect("a CClusterObj without a type"),
                        );
                    }
                    ClusterBody::Functorial { cluster_term } => {
                        self.out_term(cluster_term);
                        self.out_adjective_list(&c.consequent);
                        if let Some(t) = &c.cluster_type {
                            self.out_type(t);
                        }
                    }
                }
                self.stream.out_x_el_end(name);
            }
            ItemKind::ItIdentify => {
                let ItemContent::IdentifyRegistration(r) = content else {
                    mismatch()
                };
                self.out_pattern(&r.origin_pattern);
                self.out_pattern(&r.new_pattern);
                for eq in &r.eq_loci_list {
                    self.stream.out_x_el_start(El::ElLociEquality.name());
                    self.stream.out_pos_as_attrs(eq.eq_pos);
                    self.stream.out_x_attr_end();
                    self.out_locus(&eq.left_locus);
                    self.out_locus(&eq.right_locus);
                    self.stream.out_x_el_end(El::ElLociEquality.name());
                }
            }
            ItemKind::ItPropertyRegistration => {
                let ItemContent::PropertyRegistration(r) = content else {
                    mismatch()
                };
                if r.property_sort == PropertyKind::SySethood {
                    self.out_type(
                        r.sethood_type
                            .as_ref()
                            .expect("a sethood registration without a type"),
                    );
                    let j = r
                        .justification
                        .as_ref()
                        .expect("a sethood registration without a justification");
                    self.out_justification(j, block);
                }
            }
            ItemKind::ItReduction => {
                let ItemContent::ReduceRegistration(r) = content else {
                    mismatch()
                };
                self.out_term(&r.origin_term);
                self.out_term(&r.new_term);
            }
            ItemKind::ItPragma | ItemKind::ItIncorrItem | ItemKind::ItCanceled => {}
        }
    }

    /// Out_Item
    pub fn out_item(&mut self, item_id: ItemId) {
        let item = self.tree.item(item_id);
        self.cur_pos = Some(item.item_pos);
        self.stream.out_x_el_start(El::ElItem.name());
        self.stream
            .out_x_attr(At::AtKind.name(), ITEM_NAME[item.item_kind as usize]);
        if item.content.is_some() {
            self.out_item_contents_attr(item);
        }
        self.stream.out_pos_as_attrs(item.item_pos);
        self.stream
            .out_x_int_attr(At::AtPosLine.name(), item.item_end_pos.line);
        self.stream
            .out_x_int_attr(At::AtPosCol.name(), item.item_end_pos.col);
        self.stream.out_x_attr_end();
        if item.content.is_none() {
            if item.block.is_some() {
                self.out_block(item.block);
            }
        } else {
            self.out_item_contents(item);
        }
        self.stream.out_x_el_end(El::ElItem.name());
    }
}

/// The body of Write_WSMizArticle after InitScannerNames: writes the .wsx
/// text of `tree`, with spellings (nMizarAppearance true), to `out`.
/// Returns the last value the writer gave to the global CurPos.
pub fn write_wsx<W: Write>(
    tree: &WsTextProper,
    names: &ScannerNames,
    out: &mut W,
) -> io::Result<Option<Position>> {
    let mut w = OutWsMizFile::open(tree, names);
    w.mizar_appearance = true;
    w.out_text_proper();
    out.write_all(&w.stream.out)?;
    Ok(w.cur_pos)
}

/// Write_WSMizArticle(aWSTextProper, aFileName): InitScannerNames (from
/// `<miz_file_name>.dct` and `.idx`; MizFileName in Pascal) and the .wsx
/// file `file_name`. Returns the last value the writer gave to CurPos.
pub fn write_ws_miz_article(
    tree: &WsTextProper,
    file_name: &str,
    miz_file_name: &str,
) -> io::Result<Option<Position>> {
    let names = ScannerNames::load(miz_file_name)?;
    let mut out = Vec::new();
    let cur_pos = write_wsx(tree, &names, &mut out)?;
    std::fs::write(file_name, out)?;
    Ok(cur_pos)
}

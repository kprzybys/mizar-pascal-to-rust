// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of base/mscanner.pas: the token kinds (TokenKind, as byte
//! constants: the kind of a token is the character of its dictionary
//! entry), the correctness condition and property kinds with their names,
//! the homonymic built-in symbol numbers, the placeholder names, and the
//! scanner interface of the parser (PrevWord, CurWord, AheadWord and their
//! positions, ReadToken, StartScaner, InitScanning, FinishScanning, LoadPrf
//! with ModeMaxArgs, StructModeMaxArgs, PredMaxArgs) as `MScanner`.
//!
//! Not ported (not used by the parser): TokenName, DirectiveName,
//! InitSourceFile/CloseSourceFile on their own.

use crate::errhan::Errors;
use mizar_scanner::{Dictionary, Position, Scanner};

/// CorrectnessKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CorrectnessKind {
    SyCorrectness,
    SyCoherence,
    SyCompatibility,
    SyConsistency,
    SyExistence,
    SyUniqueness,
    SyReducibility,
}

impl CorrectnessKind {
    /// All kinds in their Pascal (ordinal) order.
    pub const ALL: [CorrectnessKind; 7] = [
        CorrectnessKind::SyCorrectness,
        CorrectnessKind::SyCoherence,
        CorrectnessKind::SyCompatibility,
        CorrectnessKind::SyConsistency,
        CorrectnessKind::SyExistence,
        CorrectnessKind::SyUniqueness,
        CorrectnessKind::SyReducibility,
    ];

    /// CorrectnessKind(aNr)
    pub fn from_ordinal(nr: i32) -> CorrectnessKind {
        CorrectnessKind::ALL[nr as usize]
    }

    /// CorrectnessName[self]
    pub fn name(self) -> &'static [u8] {
        CORRECTNESS_NAME[self as usize]
    }
}

/// CorrectnessName
pub const CORRECTNESS_NAME: [&[u8]; 7] = [
    b"correctness",
    b"coherence",
    b"compatibility",
    b"consistency",
    b"existence",
    b"uniqueness",
    b"reducibility",
];

/// PropertyKind
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PropertyKind {
    SErrProperty,
    SySymmetry,
    SyReflexivity,
    SyIrreflexivity,
    SyAssociativity,
    SyTransitivity,
    SyCommutativity,
    SyConnectedness,
    SyAsymmetry,
    SyIdempotence,
    SyInvolutiveness,
    SyProjectivity,
    SySethood,
    SyAbstractness,
}

impl PropertyKind {
    /// All kinds in their Pascal (ordinal) order.
    pub const ALL: [PropertyKind; 14] = [
        PropertyKind::SErrProperty,
        PropertyKind::SySymmetry,
        PropertyKind::SyReflexivity,
        PropertyKind::SyIrreflexivity,
        PropertyKind::SyAssociativity,
        PropertyKind::SyTransitivity,
        PropertyKind::SyCommutativity,
        PropertyKind::SyConnectedness,
        PropertyKind::SyAsymmetry,
        PropertyKind::SyIdempotence,
        PropertyKind::SyInvolutiveness,
        PropertyKind::SyProjectivity,
        PropertyKind::SySethood,
        PropertyKind::SyAbstractness,
    ];

    /// PropertyKind(aNr)
    pub fn from_ordinal(nr: i32) -> PropertyKind {
        PropertyKind::ALL[nr as usize]
    }

    /// PropertyName[self]
    pub fn name(self) -> &'static [u8] {
        PROPERTY_NAME[self as usize]
    }
}

/// PropertyName
pub const PROPERTY_NAME: [&[u8]; 14] = [
    b"",
    b"symmetry",
    b"reflexivity",
    b"irreflexivity",
    b"associativity",
    b"transitivity",
    b"commutativity",
    b"connectedness",
    b"asymmetry",
    b"idempotence",
    b"involutiveness",
    b"projectivity",
    b"sethood",
    b"abstractness",
];

/// Homonymic selector symbol "strict" (StrictSym).
pub const STRICT_SYM: i32 = 1;
/// Homonymic mode symbol 'set' (SetSym).
pub const SET_SYM: i32 = 1;
/// Homonymic predicate symbol '=' (EqualitySym).
pub const EQUALITY_SYM: i32 = 1;
/// Homonymic circumfix symbols '[' ']' (SquareBracket).
pub const SQUARE_BRACKET: i32 = 1;
/// Homonymic circumfix symbols '{' '}' (CurlyBracket).
pub const CURLY_BRACKET: i32 = 2;
/// Homonymic circumfix symbols '(' ')' (RoundedBracket).
pub const ROUNDED_BRACKET: i32 = 3;

/// PlaceHolderName: array\[1..10]; index 0 here is PlaceHolderName\[1].
pub const PLACE_HOLDER_NAME: [&[u8]; 10] = [
    b"$1", b"$2", b"$3", b"$4", b"$5", b"$6", b"$7", b"$8", b"$9", b"$10",
];

/// TokenKind: the named kinds (the unnamed syTnn are not listed).
pub type TokenKind = u8;

pub const PRAGMA: TokenKind = 32;
pub const EOT: TokenKind = 33;
pub const SY_FROM: TokenKind = 34;
pub const SY_IDENTIFY: TokenKind = 35;
pub const SY_THESIS: TokenKind = 36;
pub const SY_CONTRADICTION: TokenKind = 37;
pub const SY_AMPERSAND: TokenKind = 38;
pub const SY_BY: TokenKind = 39;
pub const SY_LEFT_PARANTHESIS: TokenKind = 40;
pub const SY_RIGHT_PARANTHESIS: TokenKind = 41;
pub const SY_REGISTRATION: TokenKind = 42;
pub const SY_DEFINITION: TokenKind = 43;
pub const SY_COMMA: TokenKind = 44;
pub const SY_NOTATION: TokenKind = 45;
pub const SY_ELLIPSIS: TokenKind = 46;
pub const SY_PROOF: TokenKind = 47;
pub const SY_COLON: TokenKind = 58;
pub const SY_SEMICOLON: TokenKind = 59;
pub const SY_NOW: TokenKind = 60;
pub const SY_EQUAL: TokenKind = 61;
pub const SY_END: TokenKind = 62;
pub const SY_ERROR: TokenKind = 63;
pub const MML_IDENTIFIER: TokenKind = 65;
pub const SY_LIBRARY_DIRECTIVE: TokenKind = 68;
pub const STRUCTURE_SYMBOL: TokenKind = 71;
pub const IDENTIFIER: TokenKind = 73;
pub const FORGETFUL_FUNCTOR: TokenKind = 74;
pub const LEFT_CIRCUMFIX_SYMBOL: TokenKind = 75;
pub const RIGHT_CIRCUMFIX_SYMBOL: TokenKind = 76;
pub const MODE_SYMBOL: TokenKind = 77;
pub const NUMERAL: TokenKind = 78;
pub const INFIX_OPERATOR_SYMBOL: TokenKind = 79;
pub const REFERENCE_SORT: TokenKind = 81;
pub const PREDICATE_SYMBOL: TokenKind = 82;
pub const SELECTOR_SYMBOL: TokenKind = 85;
pub const ATTRIBUTE_SYMBOL: TokenKind = 86;
pub const SY_PROPERTY: TokenKind = 88;
pub const SY_CORRECTNESS_CONDITION: TokenKind = 89;
pub const SY_DOLAR: TokenKind = 90;
pub const SY_LEFT_SQUARE_BRACKET: TokenKind = 91;
pub const SY_RIGHT_SQUARE_BRACKET: TokenKind = 93;
pub const SY_ACCORDING: TokenKind = 97;
pub const SY_REDUCE: TokenKind = 99;
pub const SY_EQUALS: TokenKind = 101;
pub const SY_WITH: TokenKind = 104;
pub const SY_WRT: TokenKind = 114;
pub const SY_TO: TokenKind = 116;
pub const SY_WHEN: TokenKind = 119;
pub const SY_AXIOM: TokenKind = 120;
pub const SY_LEFT_CURLY_BRACKET: TokenKind = 123;
pub const SY_RIGHT_CURLY_BRACKET: TokenKind = 125;
pub const SY_CORRECTNESS: TokenKind = 135;
pub const SY_IF: TokenKind = 140;
pub const SY_IS: TokenKind = 144;
pub const SY_ARE: TokenKind = 145;
pub const SY_OTHERWISE: TokenKind = 147;
pub const SY_EX: TokenKind = 156;
pub const SY_FOR: TokenKind = 157;
pub const SY_DEFINE: TokenKind = 159;
pub const SY_BEING: TokenKind = 161;
pub const SY_OVER: TokenKind = 162;
pub const SY_CANCELED: TokenKind = 164;
pub const SY_DO: TokenKind = 165;
pub const SY_DOES: TokenKind = 166;
pub const SY_OR: TokenKind = 167;
pub const SY_WHERE: TokenKind = 168;
pub const SY_NON: TokenKind = 169;
pub const SY_NOT: TokenKind = 170;
pub const SY_CLUSTER: TokenKind = 171;
pub const SY_ATTR: TokenKind = 172;
pub const SY_STRUCT_LEFT_BRACKET: TokenKind = 174;
pub const SY_STRUCT_RIGHT_BRACKET: TokenKind = 175;
pub const SY_ENVIRON: TokenKind = 176;
pub const SY_BEGIN: TokenKind = 178;
pub const SY_HENCE: TokenKind = 185;
pub const SY_HEREBY: TokenKind = 188;
pub const SY_THEN: TokenKind = 192;
pub const SY_DOT_EQUALS: TokenKind = 193;
pub const SY_SYNONYM: TokenKind = 196;
pub const SY_ANTONYM: TokenKind = 197;
pub const SY_LET: TokenKind = 200;
pub const SY_TAKE: TokenKind = 201;
pub const SY_ASSUME: TokenKind = 202;
pub const SY_THUS: TokenKind = 203;
pub const SY_GIVEN: TokenKind = 204;
pub const SY_SUPPOSE: TokenKind = 205;
pub const SY_CONSIDER: TokenKind = 206;
pub const SY_ARROW: TokenKind = 211;
pub const SY_AS: TokenKind = 212;
pub const SY_QUA: TokenKind = 213;
pub const SY_BE: TokenKind = 214;
pub const SY_RESERVE: TokenKind = 215;
pub const SY_SET: TokenKind = 224;
pub const SY_SELECTOR: TokenKind = 225;
pub const SY_CASES: TokenKind = 226;
pub const SY_PER: TokenKind = 227;
pub const SY_SCHEME: TokenKind = 228;
pub const SY_REDEFINE: TokenKind = 229;
pub const SY_RECONSIDER: TokenKind = 230;
pub const SY_CASE: TokenKind = 231;
pub const SY_PREFIX: TokenKind = 232;
pub const SY_THE: TokenKind = 233;
pub const SY_IT: TokenKind = 234;
pub const SY_ALL: TokenKind = 235;
pub const SY_THEOREM: TokenKind = 236;
pub const SY_STRUCT: TokenKind = 237;
pub const SY_EXACTLY: TokenKind = 238;
pub const SY_MODE: TokenKind = 239;
pub const SY_IFF: TokenKind = 240;
pub const SY_FUNC: TokenKind = 241;
pub const SY_PRED: TokenKind = 242;
pub const SY_IMPLIES: TokenKind = 243;
pub const SY_ST: TokenKind = 244;
pub const SY_HOLDS: TokenKind = 245;
pub const SY_PROVIDED: TokenKind = 246;
pub const SY_MEANS: TokenKind = 247;
pub const SY_OF: TokenKind = 248;
pub const SY_DEFPRED: TokenKind = 249;
pub const SY_DEFFUNC: TokenKind = 250;
pub const SY_SUCH: TokenKind = 251;
pub const SY_THAT: TokenKind = 252;
pub const SY_AGGREGATE: TokenKind = 253;
pub const SY_AND: TokenKind = 254;

/// LibraryReferenceKind: ord(syThe), ord(syDef), ord(sySch).
pub const SY_THE_REF: i32 = 0;
pub const SY_DEF_REF: i32 = 1;
pub const SY_SCH_REF: i32 = 2;

/// scTooLongLineErrorNr
pub const SC_TOO_LONG_LINE_ERROR_NR: i32 = 200;

/// Token
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub nr: i32,
    pub spelling: Vec<u8>,
}

/// The scanner state of mscanner.pas: gScanner, PrevWord, CurWord,
/// AheadWord, PrevPos, AheadPos, the global CurPos of errhan, and the .prf
/// arrays ModeMaxArgs, StructModeMaxArgs, PredMaxArgs (index 0 is the 0
/// inserted by LoadPrf, then the values of the file).
pub struct MScanner {
    pub scanner: Scanner,
    pub prev_word: Token,
    pub cur_word: Token,
    pub ahead_word: Token,
    pub prev_pos: Position,
    /// errhan.CurPos
    pub cur_pos: Position,
    pub ahead_pos: Position,
    pub mode_max_args: Vec<i32>,
    pub struct_mode_max_args: Vec<i32>,
    pub pred_max_args: Vec<i32>,
    /// The InOutRes left by LoadPrf's reads of the .prf (0: none; 106 for
    /// an invalid number): the caller reports it as the {$I+} check does.
    pub prf_in_out_res: i32,
}

/// read(f, n) of an Integer from the text `prf` (fpc_Read_Text_SInt):
/// whitespace is skipped, at most 255 chars are taken up to the next one
/// <= ' ', and Val'd; EOF gives 0, a bad number sets `res` to 106.
fn read_prf_int(prf: &[u8], pos: &mut usize, res: &mut i32) -> i32 {
    if *res != 0 {
        return 0;
    }
    let mut hs: Vec<u8> = Vec::new();
    if *pos < prf.len() {
        let mut p = *pos;
        // IgnoreSpaces
        while p < prf.len() && prf[p] <= b' ' {
            p += 1;
        }
        if p >= prf.len() {
            *pos = p;
            return 0;
        }
        // ReadNumeric
        while p < prf.len() {
            hs.push(prf[p]);
            p += 1;
            if hs.len() == 255 || p >= prf.len() || prf[p] <= b' ' {
                break;
            }
        }
        *pos = p;
    }
    if hs.is_empty() {
        return 0;
    }
    let (n, code) = crate::fpcnum::val_int(&hs);
    if code != 0 {
        *res = 106;
    }
    n
}

impl MScanner {
    /// InitScanning(aFileName, aDctFileName) on the contents of the source
    /// file, the .dct file and the .prf file: MScannObj.InitScanning,
    /// StartScaner, LoadPrf.
    pub fn init_scanning(source: Vec<u8>, dct: Vec<u8>, prf: &[u8], long_lines: bool) -> MScanner {
        let scanner = Scanner::new(source, Dictionary::parse(dct), long_lines);
        let mut s = MScanner {
            scanner,
            prev_word: Token::default(),
            cur_word: Token::default(),
            ahead_word: Token::default(),
            prev_pos: Position::default(),
            cur_pos: Position::default(),
            ahead_pos: Position::default(),
            mode_max_args: Vec::new(),
            struct_mode_max_args: Vec::new(),
            pred_max_args: Vec::new(),
            prf_in_out_res: 0,
        };
        s.start_scaner();
        s.load_prf(prf);
        s
    }

    /// StartScaner
    pub fn start_scaner(&mut self) {
        self.cur_pos = Position { line: 1, col: 0 };
        self.take_ahead();
    }

    fn take_ahead(&mut self) {
        let t = &self.scanner.token;
        self.ahead_word = Token {
            kind: t.kind,
            nr: t.nr,
            spelling: t.spelling.clone(),
        };
        self.ahead_pos = t.pos;
    }

    /// ReadToken
    pub fn read_token(&mut self, err: &mut Errors) {
        self.prev_word = std::mem::take(&mut self.cur_word);
        self.prev_pos = self.cur_pos;
        self.cur_word = std::mem::take(&mut self.ahead_word);
        self.cur_pos = self.ahead_pos;
        // '_' is not allowed in an identifiers in the text proper
        if self.cur_word.kind == SY_BEGIN {
            self.scanner.allowed[b'_' as usize] = 0;
        }
        if self.cur_word.kind == SY_ERROR && self.cur_word.nr == SC_TOO_LONG_LINE_ERROR_NR {
            err.error(self.cur_pos, self.cur_word.nr);
        }
        self.scanner.get_token();
        self.take_ahead();
    }

    /// LoadPrf: three sizes, then the values of the three arrays, all read
    /// with Read(integer) of an FPC text file: a read at EOF gives 0, an
    /// invalid number leaves InOutRes 106 (fpc_Read_Text_SInt).
    pub fn load_prf(&mut self, prf: &[u8]) {
        let mut pos = 0;
        let mut res = 0;
        let m = read_prf_int(prf, &mut pos, &mut res);
        let s = read_prf_int(prf, &mut pos, &mut res);
        let p = read_prf_int(prf, &mut pos, &mut res);
        let read = |n: i32, pos: &mut usize, res: &mut i32| {
            let mut v = vec![0];
            for _ in 0..n {
                v.push(read_prf_int(prf, pos, res));
            }
            v
        };
        self.mode_max_args = read(m, &mut pos, &mut res);
        self.struct_mode_max_args = read(s, &mut pos, &mut res);
        self.pred_max_args = read(p, &mut pos, &mut res);
        self.prf_in_out_res = res;
    }

    /// FinishScanning: gScanner^.fIdents.SaveXDct(EnvFileName+'.idx'); the
    /// contents of the .idx file. `article_id` is ArticleID, `mizfiles` the
    /// MizFiles directory (with its trailing separator).
    pub fn finish_scanning(&self, article_id: &[u8], mizfiles: &[u8]) -> Vec<u8> {
        use crate::xml::quote_str_for_xml;
        let mut x = Vec::new();
        x.extend_from_slice(b"<?xml version=\"1.0\"?>\n<Symbols aid=\"");
        x.extend_from_slice(article_id);
        x.extend_from_slice(b"\" mizfiles=\"");
        x.extend_from_slice(&quote_str_for_xml(mizfiles));
        x.extend_from_slice(b"\">\n");
        for (kind, nr, s) in &self.scanner.idents.items {
            x.extend_from_slice(b" <Symbol kind=\"");
            x.extend_from_slice(&quote_str_for_xml(&[*kind]));
            x.extend_from_slice(format!("\" nr=\"{nr}\" name=\"").as_bytes());
            x.extend_from_slice(&quote_str_for_xml(s));
            x.extend_from_slice(b"\"/>\n");
        }
        x.extend_from_slice(b"</Symbols>\n");
        x
    }
}

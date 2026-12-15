// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of base/scanner.pas: the dictionary (TokensCollection), the
//! tokeniser (MTokeniser.SliceIt, GetToken) and the file scanner
//! (MScannObj.GetPhrase, EndOfText). The behaviour is reproduced exactly,
//! quirks included (see tests/scanner/expected). Strings are byte strings,
//! as in Pascal; positions and the helpers `at` and `copy` are 1-based like
//! the Pascal code they mirror.

pub const MAX_LINE_LENGTH: usize = 80;
pub const MAX_CONST_INT: i64 = 2147483647;

pub const NUMERAL: u8 = b'N';
pub const IDENTIFIER: u8 = b'I';
pub const ERROR_SYMBOL: u8 = b'?';
pub const EOT: u8 = b'!';

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Position {
    pub line: i32,
    pub col: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: u8,
    pub nr: i32,
    pub spelling: Vec<u8>,
    pub pos: Position,
}

/// s[i] of a Pascal string (1-based).
fn at(s: &[u8], i: usize) -> u8 {
    s[i - 1]
}

/// Pascal copy(s, index, count), clamped like Free Pascal's.
fn copy(s: &[u8], index: usize, count: usize) -> Vec<u8> {
    let start = index.max(1) - 1;
    if start >= s.len() {
        return Vec::new();
    }
    let end = s.len().min(start + count);
    s[start..end].to_vec()
}

/// A sorted string list (MSortedStrList of TokenObj): items keep their
/// insertion order, `index` lists them by spelling; an item whose spelling
/// is already present is not inserted.
#[derive(Default)]
pub struct Tokens {
    pub items: Vec<(u8, i32, Vec<u8>)>,
    index: Vec<usize>,
}

impl Tokens {
    /// MSortedList.Find: the first sorted position whose spelling is >= s.
    fn find(&self, s: &[u8]) -> (bool, usize) {
        let pos = self
            .index
            .partition_point(|&i| self.items[i].2.as_slice() < s);
        let found = pos < self.index.len() && self.items[self.index[pos]].2 == s;
        (found, pos)
    }

    /// MSortedList.Search: the item index of spelling s.
    pub fn search(&self, s: &[u8]) -> Option<usize> {
        match self.find(s) {
            (true, pos) => Some(self.index[pos]),
            _ => None,
        }
    }

    pub fn insert(&mut self, kind: u8, nr: i32, spelling: Vec<u8>) {
        let (found, pos) = self.find(&spelling);
        if !found {
            self.items.push((kind, nr, spelling));
            self.index.insert(pos, self.items.len() - 1);
        }
    }

    pub fn count(&self) -> usize {
        self.items.len()
    }

    /// The item at sorted position i (Items^[fIndex^[i]]).
    fn sorted(&self, i: usize) -> &(u8, i32, Vec<u8>) {
        &self.items[self.index[i]]
    }
}

/// Splits text into lines as Free Pascal's readln does: a line ends at LF,
/// CR LF or a lone CR.
pub struct TextFile {
    data: Vec<u8>,
    pos: usize,
}

impl TextFile {
    pub fn new(data: Vec<u8>) -> Self {
        TextFile { data, pos: 0 }
    }

    pub fn eof(&self) -> bool {
        self.pos >= self.data.len()
    }

    pub fn readln(&mut self) -> Vec<u8> {
        let start = self.pos;
        while self.pos < self.data.len()
            && self.data[self.pos] != b'\n'
            && self.data[self.pos] != b'\r'
        {
            self.pos += 1;
        }
        let line = self.data[start..self.pos].to_vec();
        if self.pos < self.data.len() {
            if self.data[self.pos] == b'\r' && self.data.get(self.pos + 1) == Some(&b'\n') {
                self.pos += 1;
            }
            self.pos += 1;
        }
        line
    }
}

/// The dictionary (TokensCollection.LoadDct): lines "\<kind>\<nr> \<spelling>".
pub struct Dictionary {
    pub tokens: Tokens,
    first_char: [i32; 256],
}

impl Dictionary {
    pub fn parse(data: Vec<u8>) -> Dictionary {
        let mut tokens = Tokens::default();
        let mut f = TextFile::new(data);
        loop {
            // seekEof: skip white space, stop at the end
            while !f.eof() && matches!(f.data[f.pos], b' ' | b'\t' | b'\n' | b'\r') {
                f.pos += 1;
            }
            if f.eof() {
                break;
            }
            let line = f.readln();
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
            // one separator character, then the spelling
            let spelling = line.get(i + 1..).map(<[u8]>::to_vec).unwrap_or_default();
            tokens.insert(kind, nr, spelling);
        }
        let mut first_char = [-1; 256];
        for i in 0..tokens.count() {
            let c = tokens.sorted(i).2[0] as usize;
            if first_char[c] == -1 {
                first_char[c] = i as i32;
            }
        }
        Dictionary { tokens, first_char }
    }
}

const DEFAULT_ALLOWED: [u8; 256] = {
    let mut a = [0u8; 256];
    let mut c = b'0';
    while c <= b'9' {
        a[c as usize] = 2;
        c += 1;
    }
    let mut c = b'A';
    while c <= b'Z' {
        a[c as usize] = 1;
        a[(c + 32) as usize] = 1;
        c += 1;
    }
    a[b'_' as usize] = 1; // '_' allowed in identifiers by default
    a
};

fn prohibited(c: u8) -> bool {
    !(32..=126).contains(&c)
}

/// MScannObj: scans a source text with a dictionary.
pub struct Scanner {
    /// The current token (fLexem, fStr, fPos).
    pub token: Token,
    /// Characters allowed in identifiers (Allowed).
    pub allowed: [u8; 256],
    /// The identifiers met so far, numbered from 1 in order of appearance.
    pub idents: Tokens,
    pub long_lines: bool,
    phrase: Vec<u8>,
    phrase_pos: Position,
    buf: std::collections::VecDeque<Token>,
    dict: Dictionary,
    source: TextFile,
    current_line: Vec<u8>,
}

impl Scanner {
    /// MScannObj.InitScanning: reads the first token.
    pub fn new(source: Vec<u8>, dict: Dictionary, long_lines: bool) -> Scanner {
        let mut s = Scanner {
            token: Token {
                kind: b' ',
                nr: 0,
                spelling: Vec::new(),
                pos: Position::default(),
            },
            allowed: DEFAULT_ALLOWED,
            idents: Tokens::default(),
            long_lines,
            phrase: b"  ".to_vec(),
            phrase_pos: Position::default(),
            buf: Default::default(),
            dict,
            source: TextFile::new(source),
            current_line: b" ".to_vec(),
        };
        s.get_token();
        s
    }

    fn is_identifier_letter(&self, ch: u8) -> bool {
        self.allowed[ch as usize] != 0
    }

    fn end_of_text(&self) -> bool {
        self.phrase_pos.col as usize >= self.current_line.len() && self.source.eof()
    }

    fn push(&mut self, kind: u8, nr: i32, spelling: Vec<u8>, pos: Position) {
        self.buf.push_back(Token {
            kind,
            nr,
            spelling,
            pos,
        });
    }

    /// MTokeniser.GetToken.
    pub fn get_token(&mut self) {
        if self.token.kind == EOT {
            return;
        }
        if self.buf.is_empty() {
            self.get_phrase();
            if self.end_of_text() {
                self.token.kind = EOT;
                self.token.spelling = Vec::new();
                self.token.pos = self.phrase_pos;
                self.token.pos.col += 1;
                return;
            }
            self.slice_it();
        }
        self.token = self.buf.pop_front().expect("SliceIt produced a token");
    }

    /// MScannObj.GetPhrase: the next space-delimited phrase of the source.
    fn get_phrase(&mut self) {
        self.phrase_pos.col += self.phrase.len() as i32 - 1;
        while at(&self.current_line, self.phrase_pos.col as usize) == b' ' {
            if self.phrase_pos.col as usize >= self.current_line.len() {
                if self.end_of_text() {
                    return;
                }
                self.phrase_pos.line += 1;
                let mut line = self.source.readln();
                if line.starts_with(b"::$") {
                    let k = line.iter().rposition(|&c| c != b' ').map_or(0, |k| k + 1);
                    line.truncate(k);
                    line.push(b' ');
                    self.phrase = line.clone();
                    self.current_line = line;
                    self.phrase_pos.col = 1;
                    return;
                }
                if let Some(k) = line.windows(2).position(|w| w == b"::") {
                    line.truncate(k + 1);
                    line[k] = b' ';
                }
                let k = line.iter().rposition(|&c| c != b' ').map_or(0, |k| k + 1);
                line.truncate(k);
                // the last character is left as it is
                let n = line.len();
                for c in line.iter_mut().take(n.saturating_sub(1)) {
                    if prohibited(*c) {
                        *c = 31;
                    }
                }
                line.push(b' ');
                if !self.long_lines && line.len() > MAX_LINE_LENGTH {
                    line.truncate(MAX_LINE_LENGTH);
                    line[MAX_LINE_LENGTH - 2] = 30;
                    line[MAX_LINE_LENGTH - 1] = b' ';
                }
                self.current_line = line;
                self.phrase_pos.col = 0;
            }
            self.phrase_pos.col += 1;
        }
        let start = self.phrase_pos.col as usize;
        let mut i = start;
        while i < self.current_line.len() && at(&self.current_line, i) != b' ' {
            i += 1;
        }
        self.phrase = copy(&self.current_line, start, i - start + 1);
    }

    /// MTokeniser.SliceIt: splits the phrase into tokens.
    fn slice_it(&mut self) {
        let phrase = std::mem::take(&mut self.phrase);
        let ph = |i: usize| at(&phrase, i);
        let base_col = self.phrase_pos.col;
        let mut pos = self.phrase_pos;
        if pos.col == 1 && phrase.starts_with(b"::$") {
            self.push(b' ', 0, copy(&phrase, 3, phrase.len() - 3), pos);
            if phrase.starts_with(b"::$EOF") {
                self.push(EOT, 0, phrase.clone(), pos);
            }
            self.phrase = phrase;
            return;
        }
        let mut cur = 1usize;
        while ph(cur) != b' ' {
            // 1. an identifier
            let mut end_of_ident = cur;
            if self.is_identifier_letter(ph(end_of_ident)) {
                while end_of_ident < phrase.len() && self.is_identifier_letter(ph(end_of_ident)) {
                    end_of_ident += 1;
                }
            }
            let ident_length = end_of_ident - cur;
            if ph(end_of_ident) <= 31 {
                pos.col = base_col + end_of_ident as i32 - 1;
                let nr = if ph(end_of_ident) == 30 { 200 } else { 201 };
                self.push(ERROR_SYMBOL, nr, Vec::new(), pos);
                cur = end_of_ident + 1;
                continue;
            }
            let end_of_ident = end_of_ident - 1;
            // 2. the longest dictionary symbol
            let mut end_of_phrase = cur;
            let mut found: Option<usize> = None;
            let mut end_of_symbol = end_of_phrase - 1;
            let mut tok = self.dict.first_char[ph(end_of_phrase) as usize];
            end_of_phrase += 1;
            if tok >= 0 {
                let t = &self.dict.tokens;
                let mut index = 2usize;
                loop {
                    let s = &t.sorted(tok as usize).2;
                    if index > s.len() {
                        found = Some(tok as usize);
                        end_of_symbol = end_of_phrase - 1;
                    }
                    if ph(end_of_phrase) == b' ' {
                        break;
                    }
                    if index <= s.len() && at(s, index) == ph(end_of_phrase) {
                        index += 1;
                        end_of_phrase += 1;
                    } else if (tok as usize) < t.count() - 1 {
                        let next = &t.sorted(tok as usize + 1).2;
                        if copy(s, 1, index - 1) == copy(next, 1, index - 1) {
                            tok += 1;
                        } else {
                            break;
                        }
                    } else {
                        break;
                    }
                }
            }
            if end_of_symbol < end_of_ident {
                // a numeral or an identifier
                let spelling = copy(&phrase, cur, ident_length);
                pos.col = base_col + end_of_ident as i32 - 1;
                if ph(cur) > b'0' && ph(cur) <= b'9' {
                    let failed = (1..ident_length).any(|i| !ph(cur + i).is_ascii_digit());
                    if !failed {
                        let number = if ident_length > MAX_CONST_INT.to_string().len() {
                            None
                        } else {
                            let n = spelling
                                .iter()
                                .fold(0i64, |n, &c| n * 10 + (c - b'0') as i64);
                            (n <= MAX_CONST_INT).then_some(n)
                        };
                        match number {
                            Some(n) => self.push(NUMERAL, n as i32, spelling, pos),
                            None => self.push(ERROR_SYMBOL, 202, spelling, pos),
                        }
                        cur = end_of_ident + 1;
                        continue;
                    }
                }
                let i = match self.idents.search(&spelling) {
                    Some(i) => i,
                    None => {
                        let nr = self.idents.count() as i32 + 1;
                        self.idents.insert(IDENTIFIER, nr, spelling.clone());
                        self.idents.count() - 1
                    }
                };
                let nr = self.idents.items[i].1;
                self.push(IDENTIFIER, nr, spelling, pos);
                cur = end_of_ident + 1;
                continue;
            }
            if let Some(f) = found {
                let (kind, nr, s) = self.dict.tokens.sorted(f).clone();
                pos.col = base_col + end_of_symbol as i32 - 1;
                self.push(kind, nr, s, pos);
                cur = end_of_symbol + 1;
                continue;
            }
            pos.col = base_col + cur as i32 - 1;
            self.push(ERROR_SYMBOL, 203, vec![ph(cur)], pos);
            cur += 1;
        }
        self.phrase = phrase;
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! A small language of inferences: one line is one test.
//!
//! ```text
//! ok   name : P[a]; for x holds P[x] implies Q[x] |- Q[a]
//! ```
//!
//! Formulas are written as in Mizar, without types (everything is an
//! `object`): `for x holds`, `ex x st`, `iff`, `implies`, `or`, `&`, `not`,
//! `=`, `<>`, `contradiction`. `P[..]` is a predicate, `f(..)` a function;
//! a name that no quantifier binds is a constant.

use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
pub enum T {
    /// Bound variable, by the number of the quantifier that binds it,
    /// counted from the outermost one (1, 2, ...)
    Var(usize),
    Const(String),
    App(String, Vec<T>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum F {
    False,
    Pred(String, Vec<T>),
    Eq(T, T),
    Not(Box<F>),
    And(Box<F>, Box<F>),
    Or(Box<F>, Box<F>),
    Imp(Box<F>, Box<F>),
    Iff(Box<F>, Box<F>),
    All(Box<F>),
    Ex(Box<F>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expect {
    /// Valid, and the checker accepts it.
    Ok,
    /// Not valid: a countermodel exists, and the checker must reject it.
    Fail,
    /// Valid, but beyond the power of one Mizar inference: rejected.
    Gap,
}

#[derive(Clone, Debug)]
pub struct Case {
    pub expect: Expect,
    pub name: String,
    pub premises: Vec<F>,
    pub goal: F,
}

/// The symbols of a case: constants, and predicates and functions with arity.
#[derive(Default, Debug)]
pub struct Symbols {
    pub consts: BTreeSet<String>,
    pub preds: BTreeMap<String, usize>,
    pub funcs: BTreeMap<String, usize>,
}

impl Case {
    pub fn symbols(&self) -> Symbols {
        let mut s = Symbols::default();
        for f in self.premises.iter().chain([&self.goal]) {
            s.frm(f);
        }
        s
    }
}

impl Symbols {
    fn arity(map: &mut BTreeMap<String, usize>, n: &str, a: usize) {
        let old = map.insert(n.to_string(), a);
        assert!(
            old.is_none() || old == Some(a),
            "{n} used with different numbers of arguments"
        );
    }
    fn trm(&mut self, t: &T) {
        match t {
            T::Var(_) => {}
            T::Const(c) => {
                self.consts.insert(c.clone());
            }
            T::App(f, a) => {
                Self::arity(&mut self.funcs, f, a.len());
                a.iter().for_each(|t| self.trm(t));
            }
        }
    }
    fn frm(&mut self, f: &F) {
        match f {
            F::False => {}
            F::Pred(p, a) => {
                Self::arity(&mut self.preds, p, a.len());
                a.iter().for_each(|t| self.trm(t));
            }
            F::Eq(a, b) => {
                self.trm(a);
                self.trm(b);
            }
            F::Not(a) | F::All(a) | F::Ex(a) => self.frm(a),
            F::And(a, b) | F::Or(a, b) | F::Imp(a, b) | F::Iff(a, b) => {
                self.frm(a);
                self.frm(b);
            }
        }
    }
}

/// The cases of a file; `#` starts a comment.
pub fn parse_file(text: &str) -> Vec<Case> {
    let lines = text.lines().map(|l| l.split('#').next().unwrap().trim());
    lines.filter(|l| !l.is_empty()).map(parse_case).collect()
}

pub fn parse_case(line: &str) -> Case {
    let (head, body) = line
        .split_once(" : ")
        .unwrap_or_else(|| panic!("no ` : ` in: {line}"));
    let (expect, name) = head
        .trim()
        .split_once(' ')
        .unwrap_or_else(|| panic!("no name in: {line}"));
    let (prem, goal) = body
        .split_once("|-")
        .unwrap_or_else(|| panic!("no |- in: {line}"));
    Case {
        expect: match expect {
            "ok" => Expect::Ok,
            "fail" => Expect::Fail,
            "gap" => Expect::Gap,
            e => panic!("unknown expectation {e} in: {line}"),
        },
        name: name.trim().to_string(),
        premises: prem
            .split(';')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(parse_frm)
            .collect(),
        goal: parse_frm(goal),
    }
}

pub fn parse_frm(s: &str) -> F {
    let mut toks = Vec::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c.is_alphanumeric() {
            let mut w = c.to_string();
            while let Some(d) = it.next_if(|d| d.is_alphanumeric()) {
                w.push(d);
            }
            toks.push(w);
        } else if c == '<' && it.next_if_eq(&'>').is_some() {
            toks.push("<>".into());
        } else if !c.is_whitespace() {
            toks.push(c.into());
        }
    }
    let mut p = Parser {
        toks,
        at: 0,
        bound: Vec::new(),
        text: s,
    };
    let f = p.quantified();
    assert!(p.at == p.toks.len(), "text after the formula: {s}");
    f
}

struct Parser<'a> {
    toks: Vec<String>,
    at: usize,
    bound: Vec<String>,
    text: &'a str,
}

impl Parser<'_> {
    fn peek(&self) -> &str {
        self.toks.get(self.at).map_or("", String::as_str)
    }
    fn eat(&mut self, t: &str) -> bool {
        let yes = self.peek() == t;
        self.at += yes as usize;
        yes
    }
    fn need(&mut self, t: &str) {
        assert!(
            self.eat(t),
            "expected {t}, found `{}` in: {}",
            self.peek(),
            self.text
        );
    }
    fn word(&mut self) -> String {
        let w = self.peek().to_string();
        assert!(
            w.starts_with(char::is_alphanumeric),
            "expected a name, found `{w}` in: {}",
            self.text
        );
        self.at += 1;
        w
    }
    fn quantified(&mut self) -> F {
        let all = self.peek() == "for";
        if !all && self.peek() != "ex" {
            return self.iff();
        }
        self.at += 1;
        let n = self.bound.len();
        loop {
            let w = self.word();
            self.bound.push(w);
            if !self.eat(",") {
                break;
            }
        }
        self.need(if all { "holds" } else { "st" });
        let mut f = self.quantified();
        for _ in n..self.bound.len() {
            f = if all {
                F::All(f.into())
            } else {
                F::Ex(f.into())
            };
        }
        self.bound.truncate(n);
        f
    }
    fn iff(&mut self) -> F {
        let a = self.or();
        if self.eat("iff") {
            return F::Iff(a.into(), self.or().into());
        }
        if self.eat("implies") {
            return F::Imp(a.into(), self.or().into());
        }
        a
    }
    fn or(&mut self) -> F {
        let mut a = self.and();
        while self.eat("or") {
            a = F::Or(a.into(), self.and().into());
        }
        a
    }
    fn and(&mut self) -> F {
        let mut a = self.unary();
        while self.eat("&") {
            a = F::And(a.into(), self.unary().into());
        }
        a
    }
    fn unary(&mut self) -> F {
        if self.eat("not") {
            return F::Not(self.unary().into());
        }
        if self.eat("(") {
            let f = self.quantified();
            self.need(")");
            return f;
        }
        if matches!(self.peek(), "for" | "ex") {
            return self.quantified();
        }
        if self.eat("contradiction") {
            return F::False;
        }
        if self.toks.get(self.at + 1).is_some_and(|t| t == "[") {
            let p = self.word();
            return F::Pred(p, self.args("[", "]"));
        }
        let a = self.term();
        if self.eat("<>") {
            return F::Not(F::Eq(a, self.term()).into());
        }
        self.need("=");
        F::Eq(a, self.term())
    }
    fn args(&mut self, open: &str, close: &str) -> Vec<T> {
        self.need(open);
        let mut v = Vec::new();
        while !self.eat(close) {
            v.push(self.term());
            if self.peek() != close {
                self.need(",");
            }
        }
        v
    }
    fn term(&mut self) -> T {
        let w = self.word();
        if self.peek() == "(" {
            return T::App(w, self.args("(", ")"));
        }
        match self.bound.iter().rposition(|b| *b == w) {
            Some(i) => T::Var(i + 1),
            None => T::Const(w),
        }
    }
}

// The Mizar text of a case, for the comparison with the Pascal verifier.

fn miz_trm(t: &T) -> String {
    match t {
        T::Var(n) => format!("x{n}"),
        T::Const(c) => c.clone(),
        T::App(f, a) => format!(
            "{f}({})",
            a.iter().map(miz_trm).collect::<Vec<_>>().join(",")
        ),
    }
}

fn miz_frm(f: &F, depth: usize) -> String {
    let d = depth;
    match f {
        F::False => "contradiction".into(),
        F::Pred(p, a) => format!(
            "{p}[{}]",
            a.iter().map(miz_trm).collect::<Vec<_>>().join(",")
        ),
        F::Eq(a, b) => format!("{} = {}", miz_trm(a), miz_trm(b)),
        F::Not(a) => format!("not ({})", miz_frm(a, d)),
        F::And(a, b) => format!("(({}) & ({}))", miz_frm(a, d), miz_frm(b, d)),
        F::Or(a, b) => format!("(({}) or ({}))", miz_frm(a, d), miz_frm(b, d)),
        F::Imp(a, b) => format!("(({}) implies ({}))", miz_frm(a, d), miz_frm(b, d)),
        F::Iff(a, b) => format!("(({}) iff ({}))", miz_frm(a, d), miz_frm(b, d)),
        F::All(a) => format!("(for x{} being object holds {})", d + 1, miz_frm(a, d + 1)),
        F::Ex(a) => format!("(ex x{} being object st {})", d + 1, miz_frm(a, d + 1)),
    }
}

/// One article with a scheme for each case. The inference under test stands
/// in a `now ... end` block, where no thesis has to be matched; the block
/// ends with the line `:: case <name>`, so any error 4 above that line (and
/// below the previous such line) is the verdict on the case.
pub fn miz_article(cases: &[Case]) -> String {
    let mut o = String::from("environ\n\nbegin\n\n");
    for (i, c) in cases.iter().enumerate() {
        let s = c.symbols();
        let objs = |n: &usize| vec!["object"; *n].join(", ");
        let mut par: Vec<String> = s
            .funcs
            .iter()
            .map(|(f, n)| format!("{f}({}) -> object", objs(n)))
            .collect();
        par.extend(s.preds.iter().map(|(p, n)| format!("{p}[{}]", objs(n))));
        if par.is_empty() {
            par.push("Dummy[object]".into());
        }
        let mut t = format!(
            "scheme S{}{{ {} }}: not contradiction proof now ",
            i + 1,
            par.join(", ")
        );
        if !s.consts.is_empty() {
            t += &format!(
                "let {} be object; ",
                s.consts.iter().cloned().collect::<Vec<_>>().join(", ")
            );
        }
        for (i, p) in c.premises.iter().enumerate() {
            t += &format!("assume A{}: {}; ", i + 1, miz_frm(p, 0));
        }
        t += &format!("thus {}", miz_frm(&c.goal, 0));
        let refs: Vec<String> = (1..=c.premises.len()).map(|i| format!("A{i}")).collect();
        if !refs.is_empty() {
            t += &format!(" by {}", refs.join(", "));
        }
        t += "; end;";
        // Mizar does not read lines of more than 80 characters.
        let mut col = 0;
        for w in t.split(' ') {
            if col + w.len() > 76 {
                o.push('\n');
                col = 0;
            }
            o += w;
            o.push(' ');
            col += w.len() + 1;
        }
        o += &format!("\n:: case {}\nthus thesis; end;\n\n", c.name);
    }
    o
}

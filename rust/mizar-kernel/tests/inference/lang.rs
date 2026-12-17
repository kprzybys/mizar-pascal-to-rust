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

/// A type as in `for x being non A T holds`: adjectives and a mode.
/// The mode of a type without a mode name is `object`.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeExpr {
    /// (attribute, negative), in the order written
    pub attrs: Vec<(String, bool)>,
    pub mode: Option<String>,
    /// The arguments of the mode: `Element of y` is mode `Element` with `y`.
    pub mode_args: Vec<T>,
}

impl TypeExpr {
    pub fn object() -> TypeExpr {
        TypeExpr {
            attrs: Vec::new(),
            mode: None,
            mode_args: Vec::new(),
        }
    }
    /// The adjectives and the mode as Mizar text, e.g. `non A T`.
    pub fn miz(&self, spec: &Spec, depth: usize) -> String {
        let mut s = String::new();
        for (a, neg) in &self.attrs {
            if *neg {
                s.push_str("non ");
            }
            s.push_str(a);
            s.push(' ');
        }
        s.push_str(self.mode.as_deref().unwrap_or("object"));
        if !self.mode_args.is_empty() {
            s.push_str(" of ");
            s.push_str(
                &self
                    .mode_args
                    .iter()
                    .map(|t| miz_trm(spec, t, depth))
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        s
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum T {
    /// Bound variable, by the number of the quantifier that binds it,
    /// counted from the outermost one (1, 2, ...)
    Var(usize),
    Const(String),
    App(String, Vec<T>),
    /// A numeral, e.g. `12`
    Num(i64),
    /// `the T`: an (arbitrary) element of a type
    Choice(TypeExpr),
    /// `{ scope where xN is T : compr }`: the set of the `scope` of the
    /// elements of the type that satisfy the comprehension. `var` is the
    /// number of the bound variable (for printing; it is the number of
    /// binders around the term plus one).
    Fraenkel {
        typ: TypeExpr,
        var: usize,
        scope: Box<T>,
        compr: Box<F>,
    },
}

/// The arithmetic functors the language knows by their Mizar notation.
pub fn is_arith_func(name: &str) -> bool {
    matches!(name, "+" | "*" | "-")
}

/// The arithmetic predicates the language knows by their Mizar notation.
pub fn is_arith_pred(name: &str) -> bool {
    name == "<="
}

/// The set-theoretic predicates and functors of the Mizar library.
pub fn is_set_pred(name: &str) -> bool {
    matches!(name, "in" | "c=")
}

pub fn is_set_func(name: &str) -> bool {
    name == "bool"
}

/// A symbol of the standard environment (HIDDEN, SUBSET), which the article
/// gets from its environ directives instead of defining it itself.
pub fn is_standard_mode(name: &str) -> bool {
    matches!(name, "object" | "set" | "Element")
}

pub fn is_standard_pred(name: &str) -> bool {
    name == "=" || is_set_pred(name)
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
    /// `for x being T holds f`; no type is `object`
    All(Option<TypeExpr>, Box<F>),
    /// `ex x being T st f`
    Ex(Option<TypeExpr>, Box<F>),
    /// `t is A` (positive) or `t is non A` (negative)
    Is(T, String, bool),
    /// `lower & ... & upper : body` (conj) or `lower or ... or upper : body`.
    /// The body is written with the index as a bound variable: it is the
    /// innermost binder where the flex formula stands, so at depth `d` the
    /// index is `Var(d + 1)`.
    Flex {
        conj: bool,
        lower: T,
        upper: T,
        body: Box<F>,
    },
}

/// Replace the flex index `Var(depth + 1)` by `by` in a term. The index is an
/// outer binder for everything inside the body, so its number does not change
/// under the binders of the body and nothing else is renumbered.
pub fn subst_index_trm(t: &T, depth: usize, by: &T) -> T {
    match t {
        T::Var(n) if *n == depth + 1 => by.clone(),
        T::Var(n) => T::Var(*n),
        T::Const(c) => T::Const(c.clone()),
        T::Num(n) => T::Num(*n),
        T::App(f, a) => T::App(
            f.clone(),
            a.iter().map(|t| subst_index_trm(t, depth, by)).collect(),
        ),
        T::Choice(typ) => T::Choice(subst_index_typ(typ, depth, by)),
        T::Fraenkel {
            typ,
            var,
            scope,
            compr,
        } => T::Fraenkel {
            typ: subst_index_typ(typ, depth, by),
            var: *var,
            scope: Box::new(subst_index_trm(scope, depth, by)),
            compr: Box::new(subst_index_frm(compr, depth, by)),
        },
    }
}

fn subst_index_typ(t: &TypeExpr, depth: usize, by: &T) -> TypeExpr {
    TypeExpr {
        attrs: t.attrs.clone(),
        mode: t.mode.clone(),
        mode_args: t
            .mode_args
            .iter()
            .map(|t| subst_index_trm(t, depth, by))
            .collect(),
    }
}

pub fn subst_index_frm(f: &F, depth: usize, by: &T) -> F {
    let s = |f: &F| Box::new(subst_index_frm(f, depth, by));
    match f {
        F::False => F::False,
        F::Pred(p, a) => F::Pred(
            p.clone(),
            a.iter().map(|t| subst_index_trm(t, depth, by)).collect(),
        ),
        F::Eq(a, b) => F::Eq(subst_index_trm(a, depth, by), subst_index_trm(b, depth, by)),
        F::Not(a) => F::Not(s(a)),
        F::And(a, b) => F::And(s(a), s(b)),
        F::Or(a, b) => F::Or(s(a), s(b)),
        F::Imp(a, b) => F::Imp(s(a), s(b)),
        F::Iff(a, b) => F::Iff(s(a), s(b)),
        F::All(t, a) => F::All(t.as_ref().map(|t| subst_index_typ(t, depth, by)), s(a)),
        F::Ex(t, a) => F::Ex(t.as_ref().map(|t| subst_index_typ(t, depth, by)), s(a)),
        F::Is(t, a, n) => F::Is(subst_index_trm(t, depth, by), a.clone(), *n),
        F::Flex {
            conj,
            lower,
            upper,
            body,
        } => F::Flex {
            conj: *conj,
            lower: subst_index_trm(lower, depth, by),
            upper: subst_index_trm(upper, depth, by),
            body: Box::new(subst_index_frm(body, depth, by)),
        },
    }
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
    /// The Pascal original accepts the case although the checker rejects it:
    /// the known ellipsis error (PASCAL-ERROR 5). Written as the comment
    /// `# pascal accepts`; only the comparison with Pascal uses it.
    #[allow(dead_code)]
    pub pascal_accepts: bool,
    pub name: String,
    pub premises: Vec<F>,
    pub goal: F,
}

/// The symbols of a case: constants, predicates and functions with arity,
/// and the modes and attributes of its types.
#[derive(Default, Debug, Clone)]
pub struct Symbols {
    pub consts: BTreeSet<String>,
    pub preds: BTreeMap<String, usize>,
    pub funcs: BTreeMap<String, usize>,
    pub modes: BTreeSet<String>,
    pub attrs: BTreeSet<String>,
}

impl Symbols {
    fn typ(&mut self, t: &TypeExpr) {
        if let Some(m) = &t.mode {
            self.modes.insert(m.clone());
        }
        for (a, _) in &t.attrs {
            self.attrs.insert(a.clone());
        }
        for a in &t.mode_args {
            self.trm(a);
        }
    }
    pub fn union(&mut self, other: &Symbols) {
        self.consts.extend(other.consts.iter().cloned());
        self.modes.extend(other.modes.iter().cloned());
        self.attrs.extend(other.attrs.iter().cloned());
        for (p, n) in &other.preds {
            self.preds.insert(p.clone(), *n);
        }
        for (f, n) in &other.funcs {
            self.funcs.insert(f.clone(), *n);
        }
    }
}

/// The declarations of a file and its cases.
#[derive(Default, Debug)]
pub struct Spec {
    /// declared types of the constants `const a T`
    pub consts: BTreeMap<String, TypeExpr>,
    /// declared properties `prop R symmetry` of a predicate or functor
    pub props: Vec<(String, String)>,
    /// registered clusters `cluster A -> B` (conditional, over `object`)
    pub clusters: Vec<(String, String)>,
    pub cases: Vec<Case>,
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
            T::Num(_) => {}
            T::Choice(t) => self.typ(t),
            T::Fraenkel {
                typ, scope, compr, ..
            } => {
                self.typ(typ);
                self.trm(scope);
                self.frm(compr);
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
            F::Is(a, att, _) => {
                self.trm(a);
                self.attrs.insert(att.clone());
            }
            F::Not(a) => self.frm(a),
            F::All(t, a) | F::Ex(t, a) => {
                if let Some(t) = t {
                    self.typ(t);
                }
                self.frm(a)
            }
            F::And(a, b) | F::Or(a, b) | F::Imp(a, b) | F::Iff(a, b) => {
                self.frm(a);
                self.frm(b);
            }
            F::Flex {
                lower, upper, body, ..
            } => {
                // The kernel formula has the guards `L <= i` / `i <= R` and
                // the index type `set` with `natural`.
                Self::arity(&mut self.preds, "<=", 2);
                self.attrs.insert("natural".into());
                self.trm(lower);
                self.trm(upper);
                self.frm(body);
            }
        }
    }
}

/// The declarations and cases of a file; `#` starts a comment.
pub fn parse_file(text: &str) -> Spec {
    let mut spec = Spec::default();
    for raw in text.lines() {
        let raw = raw.trim();
        let line = raw.split('#').next().unwrap().trim();
        if line.is_empty() {
            continue;
        }
        let (head, rest) = line.split_once(' ').unwrap_or((line, ""));
        match head {
            "prop" => {
                let (sym, prop) = rest
                    .split_once(' ')
                    .unwrap_or_else(|| panic!("no property in: {line}"));
                spec.props.push((sym.trim().into(), prop.trim().into()));
            }
            "cluster" => {
                let (a, b) = rest
                    .split_once("->")
                    .unwrap_or_else(|| panic!("no `->` in: {line}"));
                spec.clusters.push((a.trim().into(), b.trim().into()));
            }
            "const" => {
                let (name, typ) = rest
                    .split_once(' ')
                    .unwrap_or_else(|| panic!("no type in: {line}"));
                let words: Vec<String> = typ.split_whitespace().map(Into::into).collect();
                spec.consts
                    .insert(name.trim().into(), typ_from_words(&words));
            }
            _ => {
                let mut c = parse_case(line);
                // `# pascal accepts`: the Pascal original accepts although
                // the Rust verdict is "rejected" (PASCAL-ERROR 5).
                c.pascal_accepts = raw.contains("# pascal accepts");
                spec.cases.push(c);
            }
        }
    }
    spec
}

/// A type from its words: `[A | non A]* [mode]`. The last word is the mode
/// unless it follows `non`; without a mode the type is `object`.
pub fn typ_from_words(words: &[String]) -> TypeExpr {
    let mut t = TypeExpr::object();
    let mut i = 0;
    while i < words.len() {
        if words[i] == "non" {
            assert!(i + 1 < words.len(), "`non` at the end of a type");
            t.attrs.push((words[i + 1].clone(), true));
            i += 2;
        } else if i + 1 == words.len() {
            // `object` is the implicit mode of a type without one
            if words[i] != "object" {
                t.mode = Some(words[i].clone());
            }
            i += 1;
        } else {
            t.attrs.push((words[i].clone(), false));
            i += 1;
        }
    }
    t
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
        pascal_accepts: false,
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
            // `c=` is one token (the inclusion predicate)
            if w == "c" && it.next_if_eq(&'=').is_some() {
                w.push('=');
            }
            toks.push(w);
        } else if c == '<' && it.next_if_eq(&'>').is_some() {
            toks.push("<>".into());
        } else if c == '<' && it.next_if_eq(&'=').is_some() {
            toks.push("<=".into());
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
        let mut types = Vec::new();
        loop {
            let w = self.word();
            let typ = if self.eat("being") {
                Some(self.typ_expr())
            } else {
                None
            };
            self.bound.push(w);
            types.push(typ);
            if !self.eat(",") {
                break;
            }
        }
        self.need(if all { "holds" } else { "st" });
        let mut f = self.quantified();
        // The kernel numbers bound variables from the outermost quantifier
        // (prechecker RemoveExtQuantifier), so the first name is outermost.
        for i in (n..self.bound.len()).rev() {
            let t = types[i - n].take();
            f = if all {
                F::All(t, f.into())
            } else {
                F::Ex(t, f.into())
            };
        }
        self.bound.truncate(n);
        f
    }
    /// A type in a quantifier: `[A | non A]* [mode [of t]]`, up to `,`,
    /// `holds` or `st`. A word with another word after it is an adjective;
    /// the last word is the mode, and `Element of t` is a mode with an
    /// argument.
    fn typ_expr(&mut self) -> TypeExpr {
        let mut t = TypeExpr::object();
        while !matches!(self.peek(), "," | "holds" | "st" | ":" | "") {
            if self.eat("non") {
                t.attrs.push((self.word(), true));
                continue;
            }
            let w = self.word();
            if self.eat("of") {
                t.mode = Some(w);
                t.mode_args.push(self.add());
            } else if matches!(self.peek(), "," | "holds" | "st" | ":" | "") {
                if w != "object" {
                    t.mode = Some(w);
                }
            } else {
                t.attrs.push((w, false));
            }
        }
        t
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
        // `& L .. R : F` / `or L .. R : F`: a flexary conjunction or
        // disjunction with the limits L and R and the body F, in which the
        // index is the bound variable `i`.
        if matches!(self.peek(), "&" | "or") {
            let conj = self.peek() == "&";
            self.at += 1;
            return self.flex(conj);
        }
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
        let a = self.add();
        if self.eat("is") {
            let neg = self.eat("non");
            return F::Is(a, self.word(), neg);
        }
        if self.eat("<>") {
            return F::Not(F::Eq(a, self.add()).into());
        }
        if self.eat("<=") {
            return F::Pred("<=".into(), vec![a, self.add()]);
        }
        if self.eat("in") {
            return F::Pred("in".into(), vec![a, self.add()]);
        }
        if self.eat("c=") {
            return F::Pred("c=".into(), vec![a, self.add()]);
        }
        self.need("=");
        F::Eq(a, self.add())
    }
    /// `L .. R : F` after the `&` or `or` (`&` consumed): the limits, then
    /// the body with the index `i` as the innermost bound variable.
    fn flex(&mut self, conj: bool) -> F {
        let lower = self.add();
        self.need(".");
        self.need(".");
        let upper = self.add();
        self.need(":");
        self.bound.push("i".into());
        // One unary formula: `& L .. R : F & G` is `(& L .. R : F) & G`,
        // as in Mizar; a body with a lower precedence needs parentheses.
        let body = self.unary();
        self.bound.pop();
        F::Flex {
            conj,
            lower,
            upper,
            body: body.into(),
        }
    }

    fn args(&mut self, open: &str, close: &str) -> Vec<T> {
        self.need(open);
        let mut v = Vec::new();
        while !self.eat(close) {
            v.push(self.add());
            if self.peek() != close {
                self.need(",");
            }
        }
        v
    }
    /// `t + t - t`, left associative, over `mul`
    fn add(&mut self) -> T {
        let mut t = self.mul();
        loop {
            if self.eat("+") {
                t = T::App("+".into(), vec![t, self.mul()]);
            } else if self.eat("-") {
                t = T::App("-".into(), vec![t, self.mul()]);
            } else {
                return t;
            }
        }
    }
    /// `t * t`, left associative, over `atom`
    fn mul(&mut self) -> T {
        let mut t = self.atom();
        while self.eat("*") {
            t = T::App("*".into(), vec![t, self.atom()]);
        }
        t
    }
    fn atom(&mut self) -> T {
        if self.eat("{") {
            return self.fraenkel();
        }
        let w = self.word();
        if w == "the" {
            let mut words = Vec::new();
            while self.peek().starts_with(char::is_alphanumeric)
                && !matches!(
                    self.peek(),
                    "holds" | "st" | "implies" | "iff" | "or" | "for" | "ex"
                )
            {
                words.push(self.word());
            }
            assert!(!words.is_empty(), "no type after `the` in: {}", self.text);
            return T::Choice(typ_from_words(&words));
        }
        if self.peek() == "(" {
            return T::App(w, self.args("(", ")"));
        }
        if let Ok(n) = w.parse::<i64>() {
            return T::Num(n);
        }
        match self.bound.iter().rposition(|b| *b == w) {
            Some(i) => T::Var(i + 1),
            None => T::Const(w),
        }
    }

    /// `{ scope where xN is T : compr }` (the `{` is consumed). The binder
    /// is named after the scope, so it is found by scanning for `where` at
    /// the depth of this term.
    fn fraenkel(&mut self) -> T {
        let mut depth = 1usize;
        let mut wi = None;
        for i in self.at..self.toks.len() {
            match self.toks[i].as_str() {
                "{" => depth += 1,
                "}" => depth -= 1,
                "where" if depth == 1 => {
                    wi = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let wi = wi.expect("no `where` in a Fraenkel term");
        let name = self
            .toks
            .get(wi + 1)
            .unwrap_or_else(|| panic!("no bound variable after `where`"))
            .clone();
        self.bound.push(name.clone());
        let var = self.bound.len();
        let scope = self.add();
        self.need("where");
        self.need(&name);
        self.need("is");
        let typ = self.typ_expr();
        self.need(":");
        let compr = self.quantified();
        self.need("}");
        self.bound.truncate(var - 1);
        T::Fraenkel {
            typ,
            var,
            scope: Box::new(scope),
            compr: Box::new(compr),
        }
    }
}

// The Mizar text of a case, for the comparison with the Pascal verifier.

/// The variables and constants that stand at a limit of an ellipsis. Mizar
/// needs the limits of `& ... &` and `or ... or` of type `Nat`; the index of
/// the ellipsis gets that type from the construct itself.
fn limit_names(f: &F, vars: &mut BTreeSet<usize>, consts: &mut BTreeSet<String>) {
    match f {
        F::False | F::Pred(..) | F::Eq(..) | F::Is(..) => {}
        F::Not(a) => limit_names(a, vars, consts),
        F::And(a, b) | F::Or(a, b) | F::Imp(a, b) | F::Iff(a, b) => {
            limit_names(a, vars, consts);
            limit_names(b, vars, consts);
        }
        F::All(_, a) | F::Ex(_, a) => limit_names(a, vars, consts),
        F::Flex {
            lower, upper, body, ..
        } => {
            trm_names(lower, vars, consts);
            trm_names(upper, vars, consts);
            limit_names(body, vars, consts);
        }
    }
}

fn typ_names(t: &TypeExpr, vars: &mut BTreeSet<usize>, consts: &mut BTreeSet<String>) {
    for a in &t.mode_args {
        trm_names(a, vars, consts);
    }
}

fn trm_names(t: &T, vars: &mut BTreeSet<usize>, consts: &mut BTreeSet<String>) {
    match t {
        T::Var(n) => {
            vars.insert(*n);
        }
        T::Const(c) => {
            consts.insert(c.clone());
        }
        T::Num(_) => {}
        T::App(_, a) => a.iter().for_each(|t| trm_names(t, vars, consts)),
        T::Choice(t) => typ_names(t, vars, consts),
        T::Fraenkel {
            typ, scope, compr, ..
        } => {
            typ_names(typ, vars, consts);
            trm_names(scope, vars, consts);
            limit_names(compr, vars, consts);
        }
    }
}

fn miz_trm(spec: &Spec, t: &T, depth: usize) -> String {
    match t {
        T::Var(n) => format!("x{n}"),
        T::Const(c) => c.clone(),
        T::Num(n) => n.to_string(),
        T::Choice(t) => format!("the {}", t.miz(spec, depth)),
        T::Fraenkel {
            typ,
            var,
            scope,
            compr,
        } => format!(
            "{{ {} where x{var} is {} : {} }}",
            miz_trm(spec, scope, *var),
            typ.miz(spec, *var),
            miz_frm(spec, compr, *var)
        ),
        T::App(f, a) if is_arith_func(f) && a.len() == 2 => {
            format!(
                "({} {f} {})",
                miz_trm(spec, &a[0], depth),
                miz_trm(spec, &a[1], depth)
            )
        }
        T::App(f, a) => format!(
            "{f}({})",
            a.iter()
                .map(|t| miz_trm(spec, t, depth))
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

fn miz_frm(spec: &Spec, f: &F, depth: usize) -> String {
    let d = depth;
    match f {
        F::False => "contradiction".into(),
        F::Pred(p, a) => {
            let args: Vec<String> = a.iter().map(|t| miz_trm(spec, t, d)).collect();
            if (is_arith_pred(p) || is_set_pred(p)) && args.len() == 2 {
                return format!("({} {p} {})", args[0], args[1]);
            }
            // A predicate declared in the environ has the notation of its
            // pattern; a scheme parameter is written with brackets.
            if spec.props.iter().any(|(s, _)| s == p) {
                match args.len() {
                    1 => format!("({} {})", p, args[0]),
                    2 => format!("({} {} {})", args[0], p, args[1]),
                    _ => format!("{p}({})", args.join(",")),
                }
            } else {
                format!("{p}[{}]", args.join(","))
            }
        }
        F::Eq(a, b) => format!("{} = {}", miz_trm(spec, a, d), miz_trm(spec, b, d)),
        F::Not(a) => format!("not ({})", miz_frm(spec, a, d)),
        F::And(a, b) => format!("(({}) & ({}))", miz_frm(spec, a, d), miz_frm(spec, b, d)),
        F::Or(a, b) => format!("(({}) or ({}))", miz_frm(spec, a, d), miz_frm(spec, b, d)),
        F::Imp(a, b) => format!(
            "(({}) implies ({}))",
            miz_frm(spec, a, d),
            miz_frm(spec, b, d)
        ),
        F::Iff(a, b) => format!("(({}) iff ({}))", miz_frm(spec, a, d), miz_frm(spec, b, d)),
        F::Is(a, att, neg) => {
            let f = format!("({} is {})", miz_trm(spec, a, d), att);
            if *neg {
                format!("not {f}")
            } else {
                f
            }
        }
        // The ends of the ellipsis: the body at the lower and at the upper
        // limit. Mizar infers the body from them.
        F::Flex {
            conj,
            lower,
            upper,
            body,
        } => {
            let op = if *conj { "&" } else { "or" };
            let left = subst_index_frm(body, d, lower);
            let right = subst_index_frm(body, d, upper);
            // Mizar rejects an ellipsis whose ends are identical (error
            // 283); its meaning is the single instance.
            if left == right {
                return miz_frm(spec, &left, d);
            }
            format!(
                "(({}) {op} ... {op} ({}))",
                miz_frm(spec, &left, d),
                miz_frm(spec, &right, d)
            )
        }
        F::All(t, a) => {
            let mut vars = BTreeSet::new();
            let mut consts = BTreeSet::new();
            limit_names(a, &mut vars, &mut consts);
            let typ = match t {
                Some(t) => t.miz(spec, d + 1),
                None if vars.contains(&(d + 1)) => "Nat".into(),
                None => "object".into(),
            };
            format!(
                "(for x{} being {} holds {})",
                d + 1,
                typ,
                miz_frm(spec, a, d + 1)
            )
        }
        F::Ex(t, a) => {
            let mut vars = BTreeSet::new();
            let mut consts = BTreeSet::new();
            limit_names(a, &mut vars, &mut consts);
            let typ = match t {
                Some(t) => t.miz(spec, d + 1),
                None if vars.contains(&(d + 1)) => "Nat".into(),
                None => "object".into(),
            };
            format!(
                "(ex x{} being {} st {})",
                d + 1,
                typ,
                miz_frm(spec, a, d + 1)
            )
        }
    }
}

/// The name of the vocabulary of the article, and of its file in `dict/`.
pub const VOCABULARY: &str = "INFER";

/// All symbols of a spec, merged over its cases.
pub fn all_symbols(spec: &Spec) -> Symbols {
    let mut s = Symbols::default();
    for c in &spec.cases {
        s.union(&c.symbols());
    }
    for t in spec.consts.values() {
        let mut s2 = Symbols::default();
        s2.typ(t);
        s.union(&s2);
    }
    for (a, b) in &spec.clusters {
        s.attrs.insert(a.clone());
        s.attrs.insert(b.clone());
    }
    // `bool` is the functor behind the powerset requirement, which the
    // kernel uses in its `c=` rules; it need not appear in a formula.
    if s.preds.contains_key("c=") {
        s.funcs.insert("bool".into(), 1);
    }
    s
}

fn has_prop(spec: &Spec, sym: &str) -> bool {
    spec.props.iter().any(|(s, _)| s == sym)
}

fn prop_keywords(spec: &Spec, sym: &str) -> Vec<String> {
    spec.props
        .iter()
        .filter(|(s, _)| s == sym)
        .map(|(_, p)| p.clone())
        .collect()
}

fn pred_pattern(p: &str, n: usize) -> String {
    let xs: Vec<String> = (1..=n).map(|i| format!("x{i}")).collect();
    match n {
        1 => format!("{p} {}", xs[0]),
        2 => format!("{} {p} {}", xs[0], xs[1]),
        _ => format!("{p} {}", xs.join(", ")),
    }
}

/// The definitions of the environ: the modes, the attributes, and the
/// predicates and functors that have a property. Opaque, as with `-x`.
fn miz_environ(spec: &Spec) -> String {
    let s = all_symbols(spec);
    let mut o = String::new();
    for m in s.modes.iter().filter(|m| !is_standard_mode(m)) {
        o += &format!("definition\n  mode {m} -> object;\nend;\n\n");
    }
    // An attribute of a registered cluster gets a definiens that makes the
    // cluster provable; the kernel and the oracle treat it as opaque but
    // obey the cluster. Both sides are `x = x`, so `A -> B` is trivial.
    let in_cluster = |a: &str| spec.clusters.iter().any(|(x, y)| x == a || y == a);
    // `natural` comes from the registrations of NAT_1, not from this article.
    for a in s.attrs.iter().filter(|a| *a != "natural") {
        if in_cluster(a) {
            o += &format!("definition\n  let x be object;\n  attr x is {a} means x = x;\nend;\n\n");
        } else {
            o += &format!("definition\n  let x be object;\n  attr x is {a};\nend;\n\n");
        }
    }
    for (a, b) in &spec.clusters {
        o += &format!("registration\n  cluster {a} -> {b} for object;\n  coherence;\nend;\n\n");
    }
    // A type may name a clustered attribute only if it is known to be
    // nonempty; `A` means `x = x`, so 0 is a witness.
    for a in s.attrs.iter().filter(|a| in_cluster(a)) {
        o += &format!(
            "registration\n  cluster {a} for object;\n  existence proof take 0; thus thesis; end;\nend;\n\n"
        );
    }
    for (p, n) in &s.preds {
        if !has_prop(spec, p) {
            continue;
        }
        let props: Vec<String> = prop_keywords(spec, p)
            .iter()
            .map(|p| format!("  {p};\n"))
            .collect();
        o += &format!(
            "definition\n  let {} be object;\n  pred {};\n{}end;\n\n",
            (1..=*n)
                .map(|i| format!("x{i}"))
                .collect::<Vec<_>>()
                .join(", "),
            pred_pattern(p, *n),
            props.concat()
        );
    }
    for (f, n) in &s.funcs {
        if !has_prop(spec, f) {
            continue;
        }
        let props: Vec<String> = prop_keywords(spec, f)
            .iter()
            .map(|p| format!("  {p};\n"))
            .collect();
        o += &format!(
            "definition\n  let {} be object;\n  func {f}({}) -> object;\n{}end;\n\n",
            (1..=*n)
                .map(|i| format!("x{i}"))
                .collect::<Vec<_>>()
                .join(", "),
            (1..=*n)
                .map(|i| format!("x{i}"))
                .collect::<Vec<_>>()
                .join(", "),
            props.concat()
        );
    }
    o
}

/// The symbols of the vocabulary file, one per line with its kind letter.
pub fn miz_vocabulary(spec: &Spec) -> String {
    let s = all_symbols(spec);
    let mut v = Vec::new();
    v.extend(
        s.modes
            .iter()
            .filter(|m| !is_standard_mode(m))
            .map(|m| format!("M{m}")),
    );
    v.extend(
        s.attrs
            .iter()
            .filter(|a| *a != "natural")
            .map(|a| format!("V{a}")),
    );
    v.extend(
        s.preds
            .keys()
            .filter(|p| has_prop(spec, p) && !is_standard_pred(p))
            .map(|p| format!("R{p}")),
    );
    v.extend(
        s.funcs
            .keys()
            .filter(|f| has_prop(spec, f) && !is_set_func(f))
            .map(|f| format!("O{f}")),
    );
    v.join("\n") + "\n"
}

/// One article with a scheme for each case. The inference under test stands
/// in a `now ... end` block, where no thesis has to be matched; the block
/// ends with the line `:: case <name>`, so any error 4 above that line (and
/// below the previous such line) is the verdict on the case.
pub fn miz_article(spec: &Spec) -> String {
    // The arithmetic symbols and the numerals are the standard ones; the
    // directives are those of an MML article that uses them (absvalue).
    let mut o = format!(
        "environ\n\n \
         vocabularies {VOCABULARY}, NUMBERS, XREAL_0, COMPLEX1, CARD_1, XXREAL_0,\n      \
         ARYTM_1, ARYTM_3, RELAT_1, SQUARE_1, REAL_1, ABSVALUE, INT_1, NAT_1,\n      \
         TARSKI, XBOOLE_0, ZFMISC_1, SUBSET_1;\n \
         notations ORDINAL1, NUMBERS, XCMPLX_0, XREAL_0, REAL_1, INT_1, COMPLEX1,\n      \
         SQUARE_1, XXREAL_0, TARSKI, XBOOLE_0, ZFMISC_1, SUBSET_1, NAT_1;\n \
         constructors REAL_1, SQUARE_1, COMPLEX1, INT_1, XXREAL_0, TARSKI, XBOOLE_0,\n      \
         ZFMISC_1, SUBSET_1, NAT_1;\n \
         registrations XXREAL_0, XREAL_0, ORDINAL1, NAT_1, INT_1, XBOOLE_0, SUBSET_1;\n \
         requirements REAL, NUMERALS, SUBSET, ARITHM;\n\nbegin\n\n"
    );
    o += &miz_environ(spec);
    for (i, c) in spec.cases.iter().enumerate() {
        let s = c.symbols();
        let objs = |n: &usize| vec!["object"; *n].join(", ");
        let mut par: Vec<String> = s
            .funcs
            .iter()
            .filter(|(f, _)| !has_prop(spec, f) && !is_arith_func(f) && !is_set_func(f))
            .map(|(f, n)| format!("{f}({}) -> object", objs(n)))
            .collect();
        par.extend(
            s.preds
                .iter()
                .filter(|(p, _)| !has_prop(spec, p) && !is_arith_pred(p) && !is_set_pred(p))
                .map(|(p, n)| format!("{p}[{}]", objs(n))),
        );
        if par.is_empty() {
            par.push("Dummy[object]".into());
        }
        let mut t = format!(
            "scheme S{}{{ {} }}: not contradiction proof now ",
            i + 1,
            par.join(", ")
        );
        // A constant at an ellipsis limit must be a Nat in Mizar.
        let mut lim_vars = BTreeSet::new();
        let mut lim_consts = BTreeSet::new();
        for f in c.premises.iter().chain([&c.goal]) {
            limit_names(f, &mut lim_vars, &mut lim_consts);
        }
        for a in &s.consts {
            let typ = spec.consts.get(a).cloned().unwrap_or_else(|| {
                if lim_consts.contains(a) {
                    TypeExpr {
                        mode: Some("Nat".into()),
                        ..TypeExpr::object()
                    }
                } else {
                    TypeExpr::object()
                }
            });
            t += &format!("let {a} be {}; ", typ.miz(spec, 0));
        }
        for (i, p) in c.premises.iter().enumerate() {
            t += &format!("assume A{}: {}; ", i + 1, miz_frm(spec, p, 0));
        }
        t += &format!("thus {}", miz_frm(spec, &c.goal, 0));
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

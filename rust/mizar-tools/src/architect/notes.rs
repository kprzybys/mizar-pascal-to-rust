// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) 2026 Karol Przybyszewski

//! The comments of an article that name results of a paper: the pragma
//! `::$N <paper> <result>`, the older free comments (`:: (4.28)`,
//! `:: Twierdzenie 4.3`) and `:: @blueprint uses: ...`. The scanner drops
//! comments, so they are read from the source lines next to the positions
//! that the parser gives. The rules are those of cpl-toolkit's
//! scripts/mizar_architect/mizar_architect.py.

/// One source line split at the first `::`
pub struct Line {
    pub raw: String,
    /// the text before `::`
    pub code: String,
    /// the text after `::` (empty when there is no comment)
    pub comment: String,
}

pub fn split_lines(text: &str) -> Vec<Line> {
    text.lines()
        .map(|raw| match raw.find("::") {
            Some(p) => Line {
                raw: raw.to_string(),
                code: raw[..p].to_string(),
                comment: raw[p + 2..].to_string(),
            },
            None => Line {
                raw: raw.to_string(),
                code: raw.to_string(),
                comment: String::new(),
            },
        })
        .collect()
}

fn is_comment_only(l: &Line) -> bool {
    l.raw.trim_start().starts_with("::")
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// `\d+\.\d+` at `i`: the number and the index after it
fn number_at(s: &[char], i: usize) -> Option<(String, usize)> {
    let digits = |mut k: usize| {
        let k0 = k;
        while k < s.len() && s[k].is_ascii_digit() {
            k += 1;
        }
        (k > k0).then_some(k)
    };
    let a = digits(i)?;
    if s.get(a) != Some(&'.') {
        return None;
    }
    let b = digits(a + 1)?;
    Some((s[i..b].iter().collect(), b))
}

fn skip_ws(s: &[char], mut i: usize) -> usize {
    while i < s.len() && s[i].is_whitespace() {
        i += 1;
    }
    i
}

/// A word pattern (a list of character alternatives, `None` marks the
/// optional last `i` of `Właściwości`) at `i`, at a word boundary
fn word_at(s: &[char], i: usize, pat: &[&str]) -> Option<usize> {
    if i > 0 && is_word(s[i - 1]) {
        return None;
    }
    let mut k = i;
    for alts in pat {
        if let Some(opt) = alts.strip_suffix('?') {
            if k < s.len() && opt.contains(s[k]) {
                k += 1;
            }
            continue;
        }
        if k < s.len() && alts.contains(s[k]) {
            k += 1;
        } else {
            return None;
        }
    }
    Some(k)
}

fn chars(w: &str) -> Vec<&str> {
    let mut v = Vec::new();
    let mut rest = w;
    while let Some(c) = rest.chars().next() {
        v.push(&rest[..c.len_utf8()]);
        rest = &rest[c.len_utf8()..];
    }
    v
}

/// The references to results in a comment, normalized and in the order of
/// their position: `Tw. x.y`, `Lemat x.y`, `Wniosek x.y`, `Właściwość x.y`,
/// `Uwaga x.y`, `(x.y)`
pub fn normalize_refs(text: &str) -> Vec<String> {
    let s: Vec<char> = text.chars().collect();
    // (prefix, word, whitespace required before the number)
    let twierdzenie = chars("Twierdzenie");
    let tw = chars("Tw.");
    let lemat = chars("Lemat");
    let wniosek = chars("Wniosek");
    let wlasc = vec!["W", "łl", "a", "sś", "c", "i", "w", "o", "sś", "cć", "i?"];
    let uwaga = chars("Uwaga");
    let words: [(&str, &[&str], bool); 6] = [
        ("Tw.", &twierdzenie, true),
        ("Tw.", &tw, false),
        ("Lemat", &lemat, true),
        ("Wniosek", &wniosek, true),
        ("Właściwość", &wlasc, true),
        ("Uwaga", &uwaga, true),
    ];
    let mut found: Vec<(usize, String)> = Vec::new();
    for (prefix, pat, ws) in words {
        let mut i = 0;
        while i < s.len() {
            let m = word_at(&s, i, pat).and_then(|k| {
                let k2 = skip_ws(&s, k);
                if ws && k2 == k {
                    return None;
                }
                number_at(&s, k2)
            });
            match m {
                Some((num, end)) => {
                    found.push((i, format!("{prefix} {num}")));
                    i = end;
                }
                None => i += 1,
            }
        }
    }
    let mut i = 0;
    while i < s.len() {
        if s[i] == '(' {
            if let Some((num, end)) = number_at(&s, i + 1) {
                if s.get(end) == Some(&')') {
                    found.push((i, format!("({num})")));
                    i = end + 1;
                    continue;
                }
            }
        }
        i += 1;
    }
    found.sort();
    let mut out: Vec<String> = Vec::new();
    for (_, r) in found {
        if !out.contains(&r) {
            out.push(r);
        }
    }
    out
}

/// `$N <paper> <result>` -> (paper, results); `None` when the comment is
/// not this pragma. The paper ends with its year (four digits).
pub fn parse_pragma(comment: &str) -> Option<(Option<String>, Vec<String>)> {
    let c = comment.trim();
    let rest = c.strip_prefix("$N")?;
    if rest.chars().next().is_some_and(is_word) {
        return None;
    }
    let rest = rest.trim();
    if rest.is_empty() {
        return Some((None, Vec::new()));
    }
    let toks: Vec<&str> = rest.split_whitespace().collect();
    let mut work = None;
    let mut rest = rest.to_string();
    if let Some(i) = toks
        .iter()
        .position(|t| t.len() == 4 && t.bytes().all(|b| b.is_ascii_digit()))
    {
        work = Some(toks[..=i].join(" "));
        rest = toks[i + 1..].join(" ");
    }
    let mut refs = normalize_refs(&rest);
    if refs.is_empty() && !rest.trim().is_empty() {
        refs = vec![rest.trim().to_string()];
    }
    Some((work, refs))
}

/// `@blueprint uses: a, b` -> [a, b] (each normalized when it can be)
pub fn parse_blueprint_uses(comment: &str) -> Option<Vec<String>> {
    let mut from = 0;
    while let Some(p) = comment[from..].find("@blueprint") {
        let start = from + p + "@blueprint".len();
        from = start;
        let r = &comment[start..];
        let t = r.trim_start();
        if t.len() == r.len() {
            continue;
        }
        let Some(t) = t.strip_prefix("uses") else {
            continue;
        };
        let Some(t) = t.trim_start().strip_prefix(':') else {
            continue;
        };
        let mut out: Vec<String> = Vec::new();
        for part in t.trim_start().split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let norm = normalize_refs(part);
            let vals = if norm.is_empty() {
                vec![part.to_string()]
            } else {
                norm
            };
            for v in vals {
                if !out.contains(&v) {
                    out.push(v);
                }
            }
        }
        return Some(out);
    }
    None
}

/// What the comments say about one node
#[derive(Default)]
pub struct Annotations {
    pub refs: Vec<String>,
    /// `pragma`, `comment` or `none`
    pub ref_source: &'static str,
    pub work: Option<String>,
    pub uses_declared: Vec<String>,
}

/// The comment-only lines just above line `first` (1-based); one empty line
/// between them and the line does not break the block
fn collect_block(lines: &[Line], first: usize) -> Vec<&Line> {
    let mut block = Vec::new();
    let mut skipped_blank = false;
    let mut i = first as isize - 2;
    while i >= 0 {
        let l = &lines[i as usize];
        if is_comment_only(l) {
            block.push(l);
        } else if l.raw.trim().is_empty() && !skipped_blank {
            skipped_blank = true;
        } else {
            break;
        }
        i -= 1;
    }
    block.reverse();
    block
}

fn push_new(dst: &mut Vec<String>, src: Vec<String>) {
    for x in src {
        if !dst.contains(&x) {
            dst.push(x);
        }
    }
}

#[derive(Default)]
struct Acc {
    refs: Vec<String>,
    work: Option<String>,
    pragma: bool,
    uses: Vec<String>,
}

impl Acc {
    fn pragma(&mut self, comment: &str) -> bool {
        if !comment.trim().starts_with("$N") {
            return false;
        }
        let Some((w, rs)) = parse_pragma(comment) else {
            return false;
        };
        self.pragma = true;
        if w.is_some() {
            self.work = w;
        }
        push_new(&mut self.refs, rs);
        true
    }

    /// a line of a comment block: a pragma, a `@blueprint uses:` or a free comment
    fn block_line(&mut self, comment: &str) {
        if self.pragma(comment) {
            return;
        }
        if let Some(u) = parse_blueprint_uses(comment) {
            push_new(&mut self.uses, u);
            return;
        }
        push_new(&mut self.refs, normalize_refs(comment));
    }

    /// a comment after code on the same line
    fn trailing(&mut self, comment: &str) {
        if self.pragma(comment) {
            return;
        }
        if let Some(u) = parse_blueprint_uses(comment) {
            push_new(&mut self.uses, u);
        }
        push_new(&mut self.refs, normalize_refs(comment));
    }
}

/// The annotations of a node whose keyword (`theorem`, `scheme`,
/// `definition`) is on line `first`. For a definiens, `inner_first` is the
/// line of its `func`/`pred`/... keyword (a comment block just above it
/// counts as well) and `inner_lines` the lines from there to its label,
/// whose trailing comments count.
pub fn read_annotations(
    lines: &[Line],
    first: usize,
    inner_first: Option<usize>,
    inner_lines: &[usize],
) -> Annotations {
    let mut a = Acc::default();
    for l in collect_block(lines, first) {
        a.block_line(&l.comment);
    }
    if let Some(f) = inner_first.filter(|&f| f != first) {
        for l in collect_block(lines, f) {
            a.block_line(&l.comment);
        }
    }
    for &ln in inner_lines {
        if ln != first {
            if let Some(l) = lines.get(ln - 1) {
                a.trailing(&l.comment);
            }
        }
    }
    if let Some(l) = lines.get(first - 1) {
        a.trailing(&l.comment);
    }
    let ref_source = if a.pragma {
        "pragma"
    } else if a.refs.is_empty() {
        "none"
    } else {
        "comment"
    };
    Annotations {
        refs: a.refs,
        ref_source,
        work: a.work,
        uses_declared: a.uses,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_references() {
        assert_eq!(
            normalize_refs(" (4.27), Twierdzenie 4.3 i Lemat 7.2; Tw.4.3 (4.27)"),
            vec!["(4.27)", "Tw. 4.3", "Lemat 7.2"]
        );
        assert_eq!(
            normalize_refs("Właściwości 2.1, Wlasciwosc 2.2, Wniosek 1.1, Uwaga 3.3"),
            vec![
                "Właściwość 2.1",
                "Właściwość 2.2",
                "Wniosek 1.1",
                "Uwaga 3.3"
            ]
        );
        // a word boundary is needed before the word
        assert!(normalize_refs("xLemat 1.1 Lemat1.1").is_empty());
    }

    #[test]
    fn reads_pragmas() {
        assert_eq!(
            parse_pragma("$N Kowalski 2001 Tw. 4.3"),
            Some((Some("Kowalski 2001".into()), vec!["Tw. 4.3".into()]))
        );
        assert_eq!(
            parse_pragma("$N Modus Barbara"),
            Some((None, vec!["Modus Barbara".into()]))
        );
        assert_eq!(parse_pragma("$Nx"), None);
        assert_eq!(parse_pragma("$N"), Some((None, vec![])));
        assert_eq!(
            parse_blueprint_uses(" @blueprint uses: (4.11), Tw. 4.3, F15"),
            Some(vec!["(4.11)".into(), "Tw. 4.3".into(), "F15".into()])
        );
        assert_eq!(parse_blueprint_uses(" @blueprint"), None);
    }

    #[test]
    fn attributes_comments_to_items() {
        let src = ":: (1.1)\n\n::$N Smith 2001 Lemat 2.2\n:: @blueprint uses: (1.1)\ntheorem Th1: :: (9.9)\n  x = x;\n";
        let lines = split_lines(src);
        let a = read_annotations(&lines, 5, None, &[]);
        assert_eq!(a.refs, vec!["(1.1)", "Lemat 2.2", "(9.9)"]);
        assert_eq!(a.ref_source, "pragma");
        assert_eq!(a.work.as_deref(), Some("Smith 2001"));
        assert_eq!(a.uses_declared, vec!["(1.1)"]);
        let b = read_annotations(&lines, 6, None, &[]);
        assert_eq!(b.ref_source, "none");
    }
}

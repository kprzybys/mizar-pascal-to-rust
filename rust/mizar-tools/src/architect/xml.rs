// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) 2026 Karol Przybyszewski

//! A small reader of the XML that the verifier writes (`.wsx`, `.msx`):
//! elements with attributes, no text content, no namespaces. The whole
//! document becomes an arena of elements; element 0 is the root.

/// One element: its name, its attributes in order and its children
pub struct Element {
    pub name: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<usize>,
}

/// A parsed document (the root is `els[0]`)
pub struct Doc {
    pub els: Vec<Element>,
}

impl Doc {
    /// The value of the attribute `key` of element `i`
    pub fn attr(&self, i: usize, key: &str) -> Option<&str> {
        self.els[i]
            .attrs
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    /// The attribute `key` of element `i` as a number
    pub fn num(&self, i: usize, key: &str) -> Option<i64> {
        self.attr(i, key).and_then(|v| v.trim().parse().ok())
    }

    pub fn name(&self, i: usize) -> &str {
        &self.els[i].name
    }

    /// The first child of `i` named `name`
    pub fn child(&self, i: usize, name: &str) -> Option<usize> {
        self.els[i]
            .children
            .iter()
            .copied()
            .find(|&c| self.els[c].name == name)
    }

    /// `i` and every element below it, in document order
    pub fn subtree(&self, i: usize) -> Vec<usize> {
        let mut out = Vec::new();
        let mut stack = vec![i];
        while let Some(e) = stack.pop() {
            out.push(e);
            stack.extend(self.els[e].children.iter().rev());
        }
        out
    }

    /// Parses the text of an XML document
    pub fn parse(text: &str) -> Result<Doc, String> {
        let b = text.as_bytes();
        let mut els: Vec<Element> = Vec::new();
        let mut stack: Vec<usize> = Vec::new();
        let mut i = 0;
        while let Some(off) = b[i..].iter().position(|&c| c == b'<') {
            i += off;
            if b[i..].starts_with(b"<?") || b[i..].starts_with(b"<!--") {
                let end = if b[i + 1] == b'?' { "?>" } else { "-->" };
                let e = text[i..]
                    .find(end)
                    .ok_or("unterminated declaration or comment")?;
                i += e + end.len();
                continue;
            }
            if b.get(i + 1) == Some(&b'/') {
                let e = text[i..].find('>').ok_or("unterminated end tag")?;
                let name = text[i + 2..i + e].trim();
                match stack.pop() {
                    Some(top) if els[top].name == name => {}
                    _ => return Err(format!("unexpected </{name}>")),
                }
                i += e + 1;
                continue;
            }
            // a start tag: name, attributes, then '>' or '/>'
            let mut j = i + 1;
            while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' && b[j] != b'/' {
                j += 1;
            }
            let name = text[i + 1..j].to_string();
            let mut attrs = Vec::new();
            let self_closing;
            loop {
                while j < b.len() && b[j].is_ascii_whitespace() {
                    j += 1;
                }
                match b.get(j) {
                    Some(b'>') => {
                        self_closing = false;
                        j += 1;
                        break;
                    }
                    Some(b'/') if b.get(j + 1) == Some(&b'>') => {
                        self_closing = true;
                        j += 2;
                        break;
                    }
                    None => return Err(format!("unterminated <{name}")),
                    _ => {}
                }
                let k0 = j;
                while j < b.len() && b[j] != b'=' && !b[j].is_ascii_whitespace() {
                    j += 1;
                }
                let key = text[k0..j].to_string();
                while j < b.len() && (b[j] == b'=' || b[j].is_ascii_whitespace()) {
                    j += 1;
                }
                let q = *b.get(j).ok_or("attribute without a value")?;
                if q != b'"' && q != b'\'' {
                    return Err(format!("unquoted attribute {key} in <{name}>"));
                }
                let v0 = j + 1;
                let len = b[v0..]
                    .iter()
                    .position(|&c| c == q)
                    .ok_or("unterminated attribute")?;
                attrs.push((key, unescape(&text[v0..v0 + len])));
                j = v0 + len + 1;
            }
            let idx = els.len();
            els.push(Element {
                name,
                attrs,
                children: Vec::new(),
            });
            match stack.last() {
                Some(&p) => els[p].children.push(idx),
                None if idx != 0 => return Err("more than one root element".into()),
                None => {}
            }
            if !self_closing {
                stack.push(idx);
            }
            i = j;
        }
        if els.is_empty() {
            return Err("no element".into());
        }
        if !stack.is_empty() {
            return Err(format!("unclosed <{}>", els[*stack.last().unwrap()].name));
        }
        Ok(Doc { els })
    }
}

/// The character and entity references of an attribute value
fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(p) = rest.find('&') {
        out.push_str(&rest[..p]);
        rest = &rest[p..];
        let Some(semi) = rest.find(';') else { break };
        let ent = &rest[1..semi];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                u32::from_str_radix(&ent[2..], 16)
                    .ok()
                    .and_then(char::from_u32)
            }
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &rest[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_elements_and_entities() {
        let d = Doc::parse(
            "<?xml version=\"1.0\"?>\n<A x=\"1\">\n <B s=\"&#x24;N a&amp;b\"/>\n <C>\n  <D/>\n </C>\n</A>\n",
        )
        .unwrap();
        assert_eq!(d.els.len(), 4);
        assert_eq!(d.name(0), "A");
        assert_eq!(d.num(0, "x"), Some(1));
        assert_eq!(d.attr(1, "s"), Some("$N a&b"));
        assert_eq!(d.subtree(0), vec![0, 1, 2, 3]);
        assert_eq!(d.child(2, "D"), Some(3));
    }

    #[test]
    fn rejects_broken_documents() {
        assert!(Doc::parse("<A><B></A>").is_err());
        assert!(Doc::parse("<A x=1/>").is_err());
        assert!(Doc::parse("<A>").is_err());
    }
}

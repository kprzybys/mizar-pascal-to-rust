// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) 2026 Karol Przybyszewski

//! JSON values written as Python's `json.dumps(v, ensure_ascii=False,
//! indent=2)` writes them, so that the output of the Python MizarArchitect
//! and of this one can be compared byte by byte.

pub enum Json {
    Null,
    Int(i64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn str(s: &str) -> Json {
        Json::Str(s.to_string())
    }

    pub fn opt_str(s: &Option<String>) -> Json {
        s.as_deref().map_or(Json::Null, Json::str)
    }

    pub fn strs(v: &[String]) -> Json {
        Json::Arr(v.iter().map(|s| Json::str(s)).collect())
    }

    /// The text, followed by a newline
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        self.write(0, &mut out);
        out.push('\n');
        out
    }

    fn write(&self, level: usize, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Int(n) => out.push_str(&n.to_string()),
            Json::Str(s) => write_str(s, out),
            Json::Arr(v) if v.is_empty() => out.push_str("[]"),
            Json::Obj(v) if v.is_empty() => out.push_str("{}"),
            Json::Arr(v) => {
                out.push('[');
                for (k, x) in v.iter().enumerate() {
                    out.push_str(if k == 0 { "\n" } else { ",\n" });
                    indent(level + 1, out);
                    x.write(level + 1, out);
                }
                out.push('\n');
                indent(level, out);
                out.push(']');
            }
            Json::Obj(v) => {
                out.push('{');
                for (k, (key, x)) in v.iter().enumerate() {
                    out.push_str(if k == 0 { "\n" } else { ",\n" });
                    indent(level + 1, out);
                    write_str(key, out);
                    out.push_str(": ");
                    x.write(level + 1, out);
                }
                out.push('\n');
                indent(level, out);
                out.push('}');
            }
        }
    }
}

fn indent(level: usize, out: &mut String) {
    for _ in 0..level {
        out.push_str("  ");
    }
}

fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_like_python() {
        let v = Json::Obj(vec![
            ("a".into(), Json::Int(1)),
            ("b".into(), Json::Arr(vec![])),
            ("c".into(), Json::Arr(vec![Json::str("ż\"\n"), Json::Null])),
        ]);
        assert_eq!(
            v.to_text(),
            "{\n  \"a\": 1,\n  \"b\": [],\n  \"c\": [\n    \"ż\\\"\\n\",\n    null\n  ]\n}\n"
        );
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! The options of base/mconsole.pas common to the programs: GetOptions
//! (verifier, exporter and the other article programs) and
//! GetTransfOptions (transfer). The accommodator's own options
//! (InitAccOptions, GetAccOptions, GetMEOptions) are in accom::accdriver.

/// The arguments starting with '-' (ParamStr(j)\[1]='-'), each without its
/// first character
pub fn option_args() -> Vec<String> {
    std::env::args()
        .skip(1)
        .filter(|a| a.starts_with('-'))
        .map(|a| a.chars().skip(1).collect())
        .collect()
}

/// The characters of all the options, in order
pub fn option_chars() -> Vec<char> {
    option_args()
        .into_iter()
        .flat_map(|a| a.chars().collect::<Vec<_>>())
        .collect()
}

/// The switches of GetOptions
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// -q QuietMode
    pub quiet: bool,
    /// -p ParserOnly
    pub parser_only: bool,
    /// -a AnalyzerOnly
    pub analyzer_only: bool,
    /// -c CheckerOnly
    pub checker_only: bool,
    /// -l LongLines
    pub long_lines: bool,
    /// -s StopOnError
    pub stop_on_error: bool,
    /// -u SwitchOffUnifier
    pub switch_off_unifier: bool,
    /// -x AxiomsAllowed (also for an article with the extension .axm)
    pub axioms_allowed: bool,
}

impl Options {
    /// GetOptions for these option arguments (without their '-'): an
    /// unknown character ends its argument (`else break`), the next
    /// arguments are still read
    pub fn parse(args: &[String], article_ext: &str) -> Options {
        let mut o = Options::default();
        for a in args {
            for c in a.chars() {
                match c {
                    'q' => o.quiet = true,
                    'p' => o.parser_only = true,
                    'a' => o.analyzer_only = true,
                    'c' => o.checker_only = true,
                    'l' => o.long_lines = true,
                    's' => o.stop_on_error = true,
                    'u' => o.switch_off_unifier = true,
                    'x' => o.axioms_allowed = true,
                    _ => break,
                }
            }
        }
        if article_ext == ".axm" {
            o.axioms_allowed = true;
        }
        o
    }

    /// GetOptions of the command line (ArticleExt from GetArticleName)
    pub fn get(article_ext: &str) -> Options {
        Options::parse(&option_args(), article_ext)
    }
}

/// GetTransfOptions: PublicLibr when the second argument is "-p", "-P",
/// "/p" or "/P"
pub fn get_transf_options() -> bool {
    let a: Vec<String> = std::env::args().collect();
    transf_option(a.get(2).map(String::as_str))
}

fn transf_option(arg2: Option<&str>) -> bool {
    match arg2.map(str::as_bytes) {
        Some([b'/' | b'-', c]) => c.eq_ignore_ascii_case(&b'P'),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn get_options() {
        let o = Options::parse(&v(&["qs", "lzu", "x"]), ".miz");
        assert!(o.quiet && o.stop_on_error && o.long_lines && o.axioms_allowed);
        assert!(!o.switch_off_unifier, "z ends its argument");
        assert!(Options::parse(&[], ".axm").axioms_allowed);
    }

    #[test]
    fn transf() {
        assert!(transf_option(Some("-p")) && transf_option(Some("/P")));
        assert!(!transf_option(Some("-px")) && !transf_option(Some("p")) && !transf_option(None));
    }
}

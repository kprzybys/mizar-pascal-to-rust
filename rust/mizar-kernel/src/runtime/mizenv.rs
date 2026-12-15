// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! base/mizenv.pas: the names of the article (GetArticleName,
//! GetEnvironName, IsMMLIdentifier), FileExam, EnvFileExam and
//! GetFileTime.

use super::console::draw_message;
use super::monitor::halt;
use mizar_parser::errhan::Errors;

/// The names of the article (MizFileName, ArticleExt, ArticleName,
/// ArticleID, EnvFileName of mizenv) and MizFiles (librenv)
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Article {
    pub miz_file_name: String,
    pub article_ext: String,
    pub article_name: String,
    pub article_id: String,
    pub env_file_name: String,
    /// MizFiles, ending with '/'
    pub mizfiles: String,
}

/// IsMMLIdentifier: letters, digits and '_' only
pub fn is_mml_identifier(s: &str) -> bool {
    s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// GetArticleName (GetMizFileName('.miz')) and GetEnvironName for the
/// arguments of the program: the first argument not starting with '-' is
/// the article (ExtractFileExt: from the last '.' after the last '/'; the
/// extension defaults to `default_ext`), the second one, if any, the
/// environment file name. Without such an argument every name is empty.
/// A name that is not an MML identifier halts: DrawMessage('Only letters,
/// numbers and _ allowed in Mizar file names') and Halt(1).
pub fn get_article_name(mizfiles: String, default_ext: &str) -> Article {
    let names: Vec<String> = std::env::args()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .collect();
    match article_names(&names, mizfiles, default_ext) {
        Some(a) => a,
        None => {
            draw_message(
                "Only letters, numbers and _ allowed in Mizar file names",
                "",
            );
            halt(None, 1)
        }
    }
}

/// The names of `get_article_name` for the arguments not starting with
/// '-'; None for a name that is not an MML identifier
pub fn article_names(names: &[String], mizfiles: String, default_ext: &str) -> Option<Article> {
    let Some(arg) = names.first() else {
        return Some(Article {
            mizfiles,
            ..Article::default()
        });
    };
    let (miz_file_name, article_ext) = match arg.rfind('.') {
        Some(i) if !arg[i..].contains('/') => (arg[..i].to_string(), arg[i..].to_string()),
        _ => (arg.clone(), default_ext.to_string()),
    };
    let article_name = miz_file_name
        .rsplit('/')
        .next()
        .unwrap_or(&miz_file_name)
        .to_string();
    if !is_mml_identifier(&article_name) {
        return None;
    }
    let env_file_name = names
        .get(1)
        .cloned()
        .unwrap_or_else(|| miz_file_name.clone());
    Some(Article {
        article_id: article_name.to_ascii_uppercase(),
        article_name,
        miz_file_name,
        article_ext,
        env_file_name,
        mizfiles,
    })
}

/// DrawIOResult(name, 2) (file not found) and Halt(1)
pub fn file_not_found(name: &str, err: Option<&Errors>) -> ! {
    draw_message("File not found", &format!("Can't open ' {name} '"));
    halt(err, 1)
}

/// FileExam: halt when the file cannot be opened (an empty name: the
/// message "Can't open ' .miz '")
pub fn file_exam(name: &str, err: Option<&Errors>) {
    if name.is_empty() {
        draw_message("Can't open ' .miz '", "");
        halt(err, 1);
    }
    if std::fs::File::open(name).is_err() {
        file_not_found(name, err);
    }
}

/// The contents of a file, halting as FileExam when it cannot be read
pub fn read_exam(name: &str, err: Option<&Errors>) -> Vec<u8> {
    std::fs::read(name).unwrap_or_else(|_| file_not_found(name, err))
}

/// MFileExists (FPC FileExists): anything but a directory, a FIFO or a
/// device too
pub fn file_exists(name: &str) -> bool {
    std::fs::metadata(name).is_ok_and(|m| !m.is_dir())
}

/// EnvFileExam: DrawMessage('Can''t open '' \<env>\<ext> ''') and Halt(1)
/// when the file does not exist
pub fn env_file_exam(env_file_name: &str, ext: &str, err: Option<&Errors>) {
    let name = format!("{env_file_name}{ext}");
    if !file_exists(&name) {
        draw_message(&format!("Can't open ' {name} '"), "");
        halt(err, 1);
    }
}

/// GetFileTime (FileAge: -1 when there is no such file or it is a
/// directory); a LongInt
pub fn file_time(name: &str) -> i32 {
    match std::fs::metadata(name) {
        Ok(m) if !m.is_dir() => {
            use std::os::unix::fs::MetadataExt;
            m.mtime() as i32
        }
        _ => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn n(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn names() {
        let a = article_names(&n(&["dir.x/abc_1"]), "/m/".into(), ".miz").unwrap();
        assert_eq!(
            (a.miz_file_name.as_str(), a.article_ext.as_str()),
            ("dir.x/abc_1", ".miz")
        );
        assert_eq!(
            (a.article_name.as_str(), a.article_id.as_str()),
            ("abc_1", "ABC_1")
        );
        assert_eq!(a.env_file_name, "dir.x/abc_1");
        let a = article_names(&n(&["t.axm", "env"]), "/m/".into(), ".miz").unwrap();
        assert_eq!(
            (
                a.miz_file_name.as_str(),
                a.article_ext.as_str(),
                a.env_file_name.as_str()
            ),
            ("t", ".axm", "env")
        );
        assert!(article_names(&n(&["a-b"]), "/m/".into(), ".miz").is_none());
        assert_eq!(
            article_names(&[], "/m/".into(), ".miz")
                .unwrap()
                .miz_file_name,
            ""
        );
    }
}

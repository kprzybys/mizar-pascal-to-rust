// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of the Mizar parser stage: the parser (base/parser.pas,
//! base/parseraddition.pas, base/syntax.pas, the parser interface of
//! base/mscanner.pas), the article tree of base/abstract_syntax.pas and
//! base/wsmarticle.pas and its .wsx writer (Write_WSMizArticle),
//! reproducing the Pascal output byte for byte.
//!
//! - `syntax`: the kinds of base/syntax.pas (BlockKind, ItemKind, ExpKind)
//! - `mscanner`: token kinds and the scanner interface of base/mscanner.pas
//! - `errhan`: the error file of base/errhan.pas
//! - `pragmas`: base/pragmas.pas (the parser and verifier pragmas)
//! - `parser`: base/parser.pas
//! - `parseraddition`: base/parseraddition.pas (the tree building)
//! - `abstract_syntax`: terms, types, formulas, adjectives, segments
//! - `wsm`: blocks, items and their contents (the wsMizArticle tree)
//! - `wsm_printer`: Print_WSMizArticle and Print_MSMizArticle (the .wsm
//!   and .msm texts of wsmparser, msmprocessor, esmprocessor)
//! - `xml`: the XML output stream and names (xml_inout.pas, xml_dict.pas)
//! - `wsx`: the .wsx writer (OutWSMizFileObj, Write_WSMizArticle)
//! - `xml_parser`: the XML input (xml_parser.pas, input half of xml_inout.pas)
//! - `wsx_reader`: the .wsx reader (InWSMizFileObj, Read_WSMizArticle)
//! - `block_and_item`, `within_expr`, `first_identification`, `mobjects`:
//!   the MSM stage (first identification), the .msx writer and reader
//! - `trans2analyzer`, `inout`, `lexicon`: the transfer stage (.par and
//!   .ref files) and the pragma tables of `pragmas`
//!
//! Strings are byte strings, as in Pascal.

pub mod abstract_syntax;
pub mod block_and_item;
pub mod errhan;
pub mod front;
pub mod first_identification;
pub mod formats;
pub mod fpcnum;
pub mod hooks;
pub mod inout;
pub mod lexicon;
pub mod mobjects;
pub mod mscanner;
pub mod parser;
pub mod parseraddition;
pub mod pragmas;
pub mod syntax;
pub mod trans2analyzer;
pub mod within_expr;
pub mod wsm;
pub mod wsm_printer;
pub mod wsx;
pub mod wsx_reader;
pub mod xml;
pub mod xml_parser;

pub use mizar_scanner::Position;
pub use wsx::{write_ws_miz_article, write_wsx, ScannerNames};
pub use wsx_reader::{read_ws_miz_article, read_wsx};

//! Port of the Mizar parser stage: the parser (base/parser.pas,
//! base/parseraddition.pas, base/syntax.pas, the parser interface of
//! base/mscanner.pas), the article tree of base/abstract_syntax.pas and
//! base/wsmarticle.pas and its .wsx writer (Write_WSMizArticle),
//! reproducing the Pascal output byte for byte.
//!
//! - `syntax`: the kinds of base/syntax.pas (BlockKind, ItemKind, ExpKind)
//! - `mscanner`: token kinds and the scanner interface of base/mscanner.pas
//! - `errhan`: the error file of base/errhan.pas
//! - `pragmas`: the parser pragmas of base/pragmas.pas
//! - `parser`: base/parser.pas
//! - `parseraddition`: base/parseraddition.pas (the tree building)
//! - `abstract_syntax`: terms, types, formulas, adjectives, segments
//! - `wsm`: blocks, items and their contents (the wsMizArticle tree)
//! - `xml`: the XML output stream and names (xml_inout.pas, xml_dict.pas)
//! - `wsx`: the .wsx writer (OutWSMizFileObj, Write_WSMizArticle)
//!
//! Strings are byte strings, as in Pascal.

pub mod abstract_syntax;
pub mod errhan;
pub mod ffi;
pub mod formats;
pub mod mscanner;
pub mod parser;
pub mod parseraddition;
pub mod pragmas;
pub mod syntax;
pub mod wsm;
pub mod wsx;
pub mod xml;

pub use mizar_scanner::Position;
pub use wsx::{write_ws_miz_article, write_wsx, ScannerNames};

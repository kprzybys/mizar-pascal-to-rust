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
//! - `xml_parser`: the XML input (xml_parser.pas, input half of xml_inout.pas)
//! - `wsx_reader`: the .wsx reader (InWSMizFileObj, Read_WSMizArticle)
//!
//! Strings are byte strings, as in Pascal.

pub mod abstract_syntax;
pub mod block_and_item;
pub mod errhan;
pub mod ffi;
pub mod first_identification;
pub mod formats;
pub mod mobjects;
pub mod mscanner;
pub mod parser;
pub mod parseraddition;
pub mod pragmas;
pub mod syntax;
pub mod within_expr;
pub mod wsm;
pub mod wsx;
pub mod wsx_reader;
pub mod xml;
pub mod xml_parser;

pub use mizar_scanner::Position;
pub use wsx::{write_ws_miz_article, write_wsx, ScannerNames};
pub use wsx_reader::{read_ws_miz_article, read_wsx};

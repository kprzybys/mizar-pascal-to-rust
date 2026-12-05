//! Port of the Mizar parser stage (in progress): the article tree of
//! base/abstract_syntax.pas and base/wsmarticle.pas and its .wsx writer
//! (Write_WSMizArticle), reproducing the Pascal output byte for byte.
//!
//! - `syntax`: the kinds of base/syntax.pas (BlockKind, ItemKind, ExpKind)
//! - `mscanner`: the declarations of base/mscanner.pas the tree uses
//! - `abstract_syntax`: terms, types, formulas, adjectives, segments
//! - `wsm`: blocks, items and their contents (the wsMizArticle tree)
//! - `xml`: the XML output stream and names (xml_inout.pas, xml_dict.pas)
//! - `wsx`: the .wsx writer (OutWSMizFileObj, Write_WSMizArticle)
//!
//! Strings are byte strings, as in Pascal.

pub mod abstract_syntax;
pub mod formats;
pub mod mscanner;
pub mod syntax;
pub mod wsm;
pub mod wsx;
pub mod xml;

pub use mizar_scanner::Position;
pub use wsx::{write_ws_miz_article, write_wsx, ScannerNames};

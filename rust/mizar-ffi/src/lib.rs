//! The C interfaces live in the ported crates (`ffi` modules); this crate
//! only bundles them into libmizar_ffi.a for the Pascal programs.

pub use mizar_kernel::ffi as kernel;
pub use mizar_numbers::ffi as numbers;
pub use mizar_parser::ffi as parser;
pub use mizar_scanner::ffi as scanner;

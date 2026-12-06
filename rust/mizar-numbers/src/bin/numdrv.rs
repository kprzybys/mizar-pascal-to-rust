//! Rust counterpart of tests/numbers/numdrv.dpr: reads calls from standard
//! input and writes their results to standard output, one line per call.

use std::io::{self, BufRead, BufWriter, Write};

fn main() {
    let stdin = io::stdin();
    let mut out = BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        let line = line.expect("numdrv: cannot read standard input");
        match mizar_numbers::driver::call(&line) {
            Ok(Some(result)) => writeln!(out, "{}", result).expect("numdrv: cannot write"),
            Ok(None) => {}
            Err(message) => {
                out.flush().ok();
                eprintln!("numdrv: {}", message);
                std::process::exit(2);
            }
        }
    }
}

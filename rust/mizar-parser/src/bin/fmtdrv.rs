//! Test driver for the formats port: reads a .frm file and stores it again
//! (LoadFormats then StoreFormats), for comparison with the Pascal pair.
//!   fmtdrv INPUT.frm OUTPUT.frx
fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let [_, input, output] = args.as_slice() else {
        panic!("usage: fmtdrv INPUT.frm OUTPUT.frx");
    };
    let formats = mizar_parser::formats::Formats::load(&std::fs::read(input)?);
    std::fs::write(output, formats.store())
}

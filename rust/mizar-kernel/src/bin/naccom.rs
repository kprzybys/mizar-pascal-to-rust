//! The Rust naccom (kernel/naccom.dpr): accom with Localization.
//!   naccom [-v -f -p -P -e -h -l -q -s] article [environ]

fn main() {
    mizar_kernel::accom::accdriver::accom(true)
}

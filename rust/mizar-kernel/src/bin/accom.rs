//! The Rust accom (kernel/accom.dpr): see accom::accdriver.
//!   accom [-v -f -p -P -e -h -l -q -s] article [environ]

fn main() {
    mizar_kernel::accom::accdriver::accom(false)
}

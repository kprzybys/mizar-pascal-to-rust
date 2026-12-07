//! The Rust exporter (kernel/exporter.dpr): see verfinit.
//!   exporter [-q -s -l -x] article [environ]

fn main() {
    mizar_kernel::verfinit::msm_export_article()
}

//! The Rust verifier (kernel/verifier.dpr): see verfinit.
//!   verifier [-q -p -a -c -l -s -u -x] article [environ]

fn main() {
    mizar_kernel::verfinit::msm_verify_article("Verifier based on More Strict Mizar Processor")
}

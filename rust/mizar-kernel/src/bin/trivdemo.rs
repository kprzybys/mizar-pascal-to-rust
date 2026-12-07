//! trivdemo (libtools/trivdemo.dpr): Trivial Proofs Detector, a proof or
//! diffuse block whose thesis follows from the references of its own
//! inferences to the outside alone (td_prep). Built without TRIVDEMO, as
//! the Pascal: no .edt.
//!   trivdemo [-options] article [environ]

use mizar_kernel::td_prep::TrivDemo;
use mizar_kernel::verfinit::review_article_in_memory;

fn main() {
    let mut t = TrivDemo::new();
    review_article_in_memory("Trivial Proofs Detector", "Proofs  ", &mut t)
}

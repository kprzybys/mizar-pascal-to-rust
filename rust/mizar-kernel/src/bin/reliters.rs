//! reliters (libtools/reliters.dpr): Irrelevant Iterative Steps Detector,
//! two subsequent steps of an iterative equality combined (itr_prep,
//! gFullChecking true).
//!   reliters [-options] article [environ]

use mizar_kernel::itr_prep::RelIters;
use mizar_kernel::verfinit::review_article;

fn main() {
    let mut t = RelIters::new(true);
    review_article("Irrelevant Iterative Steps Detector", "Checker ", &mut t)
}

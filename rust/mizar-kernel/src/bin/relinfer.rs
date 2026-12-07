//! relinfer (libtools/relinfer.dpr): Irrelevant Inferences Detector, in
//! each inference a linked step or a private reference replaced by its
//! own references (inf_prep).
//!   relinfer [-options] article [environ]

use mizar_kernel::inf_prep::RelInfer;
use mizar_kernel::verfinit::review_article;

fn main() {
    let mut t = RelInfer::new();
    review_article("Irrelevant Inferences Detector", "Checker ", &mut t)
}

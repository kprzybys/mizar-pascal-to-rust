//! chkrprem (libtools/chkrprem.dpr): Irrelevant Premises Detector from the
//! right-hand side, a greedy maximal set of references left out
//! (relpprep::FindRelPrem).
//!   chkrprem [-options] article [environ]

use mizar_kernel::relpprep::{RelPrem, RelPremMode};
use mizar_kernel::verfinit::review_article;

fn main() {
    let mut t = RelPrem::new(RelPremMode::FindRight);
    review_article("Irrelevant Premises Detector (from the right hand side)", "Checker ", &mut t)
}

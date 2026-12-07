//! relprem (usrtools/relprem.dpr): Irrelevant Premises Detector, each
//! reference of a `by` inference left out alone (relpprep::RelevantPremises).
//!   relprem [-options] article [environ]

use mizar_kernel::relpprep::{RelPrem, RelPremMode};
use mizar_kernel::verfinit::review_article;

fn main() {
    let mut t = RelPrem::new(RelPremMode::Relevant);
    review_article("Irrelevant Premises Detector", "Checker ", &mut t)
}

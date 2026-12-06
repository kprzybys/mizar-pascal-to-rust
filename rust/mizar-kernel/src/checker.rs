//! Port of kernel/checker.pas: InferenceChecker, the check of an
//! inference (Reference[1..PremNbr]), up to the equalizer (Equate). The
//! unifier (PreUnification, InitUnifier, Unification, DispUnifier) is
//! step 2b-2: see the continuation point below. The MDEBUG, CHSTAT and
//! MINI_PROFILER blocks are not ported.

use crate::Kernel;

/// The stages of a check, recorded by the trace of the test driver
/// (TraceEvent of tests/checker/tracechk.pas): 'N' the number of
/// disjuncts, then for each 'E' (Contr after Equate), 'C' (EqClassNbr),
/// 'T' (TrmNbr) and, with `trace_fb` (CHKDUMP_TRACEFB=1) and Contr = 0,
/// 'F' (EqFingerprint).
pub type Trace<'a> = &'a mut dyn FnMut(u8, i32);

impl Kernel {
    /// InferenceChecker(Reference, PremNbr, aVarNbr): ChErrNr (sorted,
    /// with duplicates), the errors of the check
    pub fn inference_checker(&mut self, var_nbr: i32, trace: Trace, trace_fb: bool) -> Vec<i32> {
        let mut ch_err_nr: Vec<i32> = Vec::new();
        // ChError
        let mut ch_error = |e: i32| {
            let i = ch_err_nr.partition_point(|&x| x <= e);
            ch_err_nr.insert(i, e);
        };
        self.mark_terms_in_tt_coll();
        let loc_infer_const_nbr = self.tabs.infer_const_def.items.len() as i32;
        self.bound_var_nbr = 0;
        self.pre.const_ovfl = false;
        self.pre.var_nbr = var_nbr;
        self.pre.lat_ovfl = false;

        let normal_form = self.pre_check();

        if self.pre.trivial_error {
            ch_error(1);
        } else if self.pre.lat_ovfl {
            ch_error(8);
        } else {
            trace(b'N', normal_form.count() as i32);
            for eval in &normal_form.items {
                // ItIsChecker:=true/false around the disjunct: ItIsChecker
                // is never read
                self.bound_var_nbr = 0;
                self.equate(eval);
                trace(b'E', self.eq.contr);
                trace(b'C', self.eq.eq_class_nbr);
                trace(b'T', self.eq.trm_nbr);
                if trace_fb && self.eq.contr == 0 {
                    trace(b'F', self.eq_fingerprint());
                }
                if self.eq.contr > 0 {
                    self.disp_eq_class_in_trms();
                } else {
                    // Step 2b-2 continues here: PreUnification (trace 'P'
                    // and, with trace_fb, 'B' NegBas.Count); if Contr > 0
                    // DispEqClassInTrms, else InitUnifier, Unification
                    // (trace 'U'), DispUnifier and ChError(4) for Contr = 0.
                }
                self.disp_equations();
            }
            if self.pre.lat_ovfl {
                ch_error(9);
            }
            if self.eq.trm_ovfl {
                ch_error(14);
            }
        }
        if self.pre.const_ovfl {
            ch_error(11);
        }
        drop(normal_form);
        self.pre.basic = Vec::new();
        for i in var_nbr + 1..=self.pre.var_nbr {
            self.fixed_var[i as usize].typ = None;
        }
        self.tabs.infer_const_def.free_items_from(loc_infer_const_nbr);
        self.remove_terms_from_tt_coll();
        ch_err_nr
    }
}

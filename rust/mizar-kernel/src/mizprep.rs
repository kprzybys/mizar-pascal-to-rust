//! Port of the part of kernel/mizprep.pas that sets up the environment of
//! the checker stage (MizPBlockObj.InitPrepData). The rest (the
//! justification of inferences, ClassicalChecker) is not ported yet.

use crate::inout::ParInStream;
use crate::justhan::refer_nbr_load;
use crate::Kernel;

impl Kernel {
    /// MizPBlockObj.InitPrepData: the reference counts of MizFileName.ref
    /// (SchReferNbr, TheoReferNbr, DefReferNbr), then
    /// StdBlockObj.InitPrepData(false)
    pub fn init_prep_data(&mut self, env_file_name: &str, miz_file_name: &str) {
        let name = format!("{miz_file_name}.ref");
        let buf = std::fs::read(&name).unwrap_or_else(|e| panic!("Can't open {name}: {e}"));
        let mut f = ParInStream::open(buf);
        self.sch_refer_nbr = refer_nbr_load(&mut f);
        self.theo_refer_nbr = refer_nbr_load(&mut f);
        self.def_refer_nbr = refer_nbr_load(&mut f);
        self.std_init_prep_data(env_file_name, false);
    }
}

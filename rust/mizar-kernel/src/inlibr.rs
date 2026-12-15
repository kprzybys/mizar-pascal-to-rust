// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of InConstrNum of kernel/inlibr.pas: the renumbering gTrans and
//! the constructor counts gConstrNbr from EnvFileName.cho.

use crate::enums::ALL_CONSTRUCTORS_KINDS;
use crate::inout::ParInStream;
use crate::Kernel;

impl Kernel {
    /// InConstrNum: for each kind (coMode..coAggregate, the order of the
    /// file) gTrans\[c] is 0 followed by the Current.Nr numbers after the
    /// kind letter, and gConstrNbr\[c] the number after them. (gTrans\[c]
    /// is initialized with the capacity gMaxConstrNbr\[c]+1 and grows.)
    pub fn in_constr_num(&mut self, env_file_name: &str) {
        let name = format!("{env_file_name}.cho");
        let buf = std::fs::read(&name).unwrap_or_else(|e| panic!("Can't open {name}: {e}"));
        let mut f = ParInStream::open(buf);
        for c in ALL_CONSTRUCTORS_KINDS {
            f.in_word();
            let t = &mut self.trans[c.index()];
            t.clear();
            t.push(0);
            for _ in 1..=f.nr {
                t.push(f.in_int());
            }
            self.constr_nbr[c.index()] = f.in_int();
        }
    }
}

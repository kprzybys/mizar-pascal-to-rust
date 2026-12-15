// SPDX-License-Identifier: GPL-3.0-or-later
// Part of mizar-pascal-to-rust, an unofficial Rust port of the Mizar system.
// Copyright (c) Association of Mizar Users (the original Pascal sources)
// Copyright (c) 2026 Karol Przybyszewski (the Rust port)

//! Port of kernel/outlibr.pas: ReadSignatureList.

use crate::inout::ParInStream;
use crate::Kernel;

impl Kernel {
    /// ReadSignatureList: gImpSgnNames, the names of EnvFileName.sgl (a
    /// count, then one name per line)
    pub fn read_signature_list(&mut self, env_file_name: &str) {
        let name = format!("{env_file_name}.sgl");
        let buf = std::fs::read(&name).unwrap_or_else(|e| panic!("Can't open {name}: {e}"));
        let mut f = ParInStream::open(buf);
        let n = f.in_int();
        self.imp_sgn_names = (1..=n).map(|_| f.in_string()).collect();
    }
}

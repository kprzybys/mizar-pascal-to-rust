This repository contains the source code of the Mizar system. 
Mizar is free software: you can redistribute it and/or modify
it under the terms of the GNU General Public License as published by
the Free Software Foundation, either version 3 of the License, or
(at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

Binary distribution for major platforms can be downloaded from the main Mizar website (https://mizar.uwb.edu.pl).
The source code can be compiled with Free Pascal Compiler (https://www.freepascal.org).

The system is being migrated to Rust step by step: parts already ported live
in `rust/` and are linked into the Pascal programs, so the build also needs
Rust (`cargo`, https://www.rust-lang.org). `make` builds the Rust libraries
first (`make rust`), then the Pascal programs. The programs then depend on
the system C library (libc, libm, libgcc_s). This build is set up for Linux.

Tests: `./test.sh` (unit and characterization tests), `cargo test` in `rust/`,
and the MML golden masters in `tests/mml/` (`run_verifier.sh`,
`run_chktest.sh`).

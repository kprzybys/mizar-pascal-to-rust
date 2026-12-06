# mizar-pascal-to-rust

This is a fork of [MizarProject/system](https://github.com/MizarProject/system) (GPL-3.0). The official Mizar checker
is ported from Pascal to Rust one module at a time; every step keeps the Pascal program working through an FFI bridge
and is verified byte for byte against golden masters on the whole MML. The port lives on the branches
`numbers-rust` → `scanner-rust` → `parser-rust` → `msm-rust` → `trans-rust` → `analyzer-rust` → `checker-rust`
(each starts from the previous one); `main` follows upstream. Porting notes: `rust/mizar-kernel/PORTING_NOTES.md` on the branches.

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

## Mizar project family

| Repository | What it is |
|---|---|
| [mizar-workbench](https://github.com/kprzybys/mizar-workbench) | Mizar built from git and checked against the whole MML (`pascal-tests/`), an agent skill for writing Mizar, a cheat sheet, Mizar vs Lean comparisons, formalisations. The other repositories use its Mizar build. |
| [mizar-lean-translator](https://github.com/kprzybys/mizar-lean-translator) | Lean 4 (Mathlib) → Mizar translator in Rust, with automated proving and fidelity tests. |
| [mizar-pascal-to-rust](https://github.com/kprzybys/mizar-pascal-to-rust) | Fork of [MizarProject/system](https://github.com/MizarProject/system): the official checker ported module by module from Pascal to Rust, each step verified byte for byte on the whole MML. |
| [mizar-in-rust](https://github.com/kprzybys/mizar-in-rust) (mir) | Clean-room reimplementation of Mizar in Rust from the documentation only: no Pascal sources, no output of the original programs. |

## Building and tests

The system is being migrated to Rust step by step: parts already ported live
in `rust/` and are linked into the Pascal programs, so the build also needs
Rust (`cargo`, https://www.rust-lang.org). `make` builds the Rust libraries
first (`make rust`), then the Pascal programs. The programs then depend on
the system C library (libc, libm, libgcc_s). This build is set up for Linux.

Tests: `./test.sh` (unit and characterization tests), `cargo test` in `rust/`,
and the MML golden masters in `tests/mml/` (`run_verifier.sh`,
`run_chktest.sh`).

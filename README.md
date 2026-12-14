# mizar-pascal-to-rust

This is a fork of [MizarProject/system](https://github.com/MizarProject/system) (GPL-3.0). The official Mizar checker
was ported from Pascal to Rust one module at a time, each step verified byte for byte against golden masters on the
whole MML. The port is complete: `main` builds every tool in Rust and needs no Free Pascal compiler; the last
Pascal build is the tag `pascal-last`. The per-stage branches
(`numbers-rust` → `scanner-rust` → `parser-rust` → `msm-rust` → `trans-rust` → `analyzer-rust` → `checker-rust` …)
keep the history of the port. Evidence and the known deviations from Pascal: `VERIFICATION.md`. Porting notes: `rust/*/PORTING_NOTES.md`.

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

## Mizar project family

| Repository | What it is |
|---|---|
| [mizar-workbench](https://github.com/kprzybys/mizar-workbench) | Mizar built from git and checked against the whole MML (`pascal-tests/`), an agent skill for writing Mizar, a cheat sheet, Mizar vs Lean comparisons, formalisations. The other repositories use its Mizar build. |
| [mizar-lean-translator](https://github.com/kprzybys/mizar-lean-translator) | Lean 4 (Mathlib) → Mizar translator in Rust, with automated proving and fidelity tests. |
| [mizar-pascal-to-rust](https://github.com/kprzybys/mizar-pascal-to-rust) | Fork of [MizarProject/system](https://github.com/MizarProject/system): the official checker ported module by module from Pascal to Rust, each step verified byte for byte on the whole MML. |
| [mizar-in-rust](https://github.com/kprzybys/mizar-in-rust) (mir) | Clean-room reimplementation of Mizar in Rust from the documentation only: no Pascal sources, no output of the original programs. |

## Building and tests

The default build is Rust only and needs just `cargo` (https://www.rust-lang.org)
and `make`: `make` builds the workspace and copies the binaries into `bin/`.
No Free Pascal compiler is needed. The build is set up for Linux.

The Pascal reference is the official Pascal Mizar 8.2.1 at upstream commit
ed8e3ea, the commit this fork started from (build it with `fpc` and the upstream
Makefile). `make pascal-ref` builds the tag `pascal-last` under `work/pascal-ref`;
those programs already link Rust modules, so they are not pure Pascal. Recorded Pascal
quirks are listed in `PASCAL_QUIRKS.md`: reproduced ones, and not reproduced
ones that no MML article reaches (Pascal crashes, Rust panics). The known differences from
pure Pascal (console progress lines, the error code for a missing input file,
`lisppars` `edge.empty_prf`) and the comparison script `tests/pascal/compare.sh`
are described in `VERIFICATION.md`.

Tests: `./test.sh` (unit and characterization tests, no fpc needed),
`cargo test` in `rust/`, and the golden masters: `tests/envtools/check.sh`
(environment/vocabulary tools), `tests/r6tools/check.sh` (R6 tools) and
`tests/mml/` (`run_verifier.sh`, `run_chktest.sh`). Some golden sets need
their inputs prepared first (`tests/*/prepare_inputs.sh`) and are skipped
when those are missing (look for `SKIPPED` in the output of `./test.sh`).

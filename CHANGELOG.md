# Changelog

All notable changes to this project. Dates are release dates (tags).

## [Unreleased]

## [v1.1.4] - 2026-12-26

A correction of a soundness error in redefinitions (Pascal error 16). The results on the MML are the
same as in v1.1.3.

### Fixed
- Pascal error 16: after a redefinition without a definiens, the compatibility condition of the next
  redefinition in the same block spoke of the argument of the earlier one, so a contradiction could be
  proved. The correction is the one of the Mizar authors (commit 2d06ae7). Tests
  `tests/pascal_errors/redef29.miz` and `redef30.miz`.

## [v1.1.3] - 2026-12-25

A correction in the parser (Pascal error 15: `does not` inside a chain of predicates), and a small
gain in speed. The results on the MML are the same as in v1.1.2.

### Changed
- Fewer copies and allocations in the comparison of numbers, the search of attributes and the
  rounding up of clusters: about 2% fewer cycles of the verifier on usual articles, 7% on
  `number04`, 18% on `xprimet1`. The results on the MML do not change.

### Fixed
- Pascal error 15: `does not` before the second or a later predicate of a chain was lost, so
  `A c= B does not c= A` was read as `A c= B c= A` (a false sentence could be accepted, a true one
  rejected; no contradiction followed). Test `tests/pascal_errors/chain15.miz`. The results on the
  MML do not change.

## [v1.1.2] - 2026-12-24

A correction of a soundness error in flex formulas (Pascal error 14), and faster arithmetic. The
results on the MML are the same as in v1.1.1.

### Added
- `tests/falseproofs/`: a generator of articles with false statements (`gen.py`) and a tool that
  negates steps of MML articles (`neg.py`); a false statement that the verifier accepts is a finding.

### Fixed
- `A & ... & B` with the index under a private functor, in an inner `& ... &`, in an adjective of a
  choice term, or with a private predicate at one end only: the expansion now has the index in all
  these places. Before, a false statement of this form could be proved and a contradiction derived
  with a scheme (Pascal error 14 in `PASCAL_ERRORS.md`; tests `flex26.miz`, `flex27.miz`). The steps of
  `flex15.miz`, rejected before, are accepted.
- A step with a nested `...` over private predicates could take more than 15 minutes in the unifier
  (51 million comparisons of terms, 104 of them different). After 100 000 comparisons in one
  unification the results are remembered: 0.04 s (test `flex28.miz`). The results on the MML are
  the same.

### Changed
- Arithmetic (`mizar-numbers`): `add`, `sub`, `mul`, `diva`, `div_pos`, `mod_pos` and `gcd` compute
  in machine integers when both arguments are canonical integers of at most 17 digits; other
  arguments go the old way on decimal strings. The results are the same strings. The whole MML
  takes about 13 % less time (number04: 471 -> 164 G instructions).

## [v1.1.1] - 2026-12-22

Corrections of errors found by fuzzing. The results on the MML are the same as in v1.1.0.

### Added
- `tests/accom/check.sh`: `accom` on 53 articles, and `accom` with each option and `naccom` on two
  articles, against records of the Pascal programs (`tests/accom/expected/files.txt`); run by `./test.sh`.
- `docs/architect/`: a guide to `architect` with a graph drawn from the test articles,
  the JSON Schema of `cpl-blueprint-graph/1`, and an offline viewer of the graph
  (`viewer.html`).
- `tests/architect/check.sh` validates the JSON against the schema (when `uvx` is
  available) and checks that the picture of the guide is drawn from the recorded graph
  (`tests/architect/expected/graph.dot`).
- `tools/release.sh`: static release archives (musl, profile-guided), with `INSTALL.md`.

### Fixed
- `reserve p,q for Element of q;` gives error 160; the verifier no longer runs for ever or stops with
  error 1216 (Pascal error 13 in `PASCAL_ERRORS.md`).
- A damaged `.ere` file no longer makes the verifier run for ever (error 2223, exit code 99).
- `verifier -c` reports error 7501 wherever an `.xml` file is cut; some cut files were accepted.
- A chain of predicates with a Fraenkel term, such as `A c= B = {x where x is Element of A : x in A & x = x}`,
  no longer stops the parser with error 1216 (Pascal error 12 in `PASCAL_ERRORS.md`).
- In such a chain the arguments are always counted in the previous predicate: a wrong error 153 is gone
  and a missing one is reported (the rest of Pascal error 12).
- An `.eth`, `.esh` or `.xml` file cut in a part that the verifier skips no longer makes it run for ever;
  it gives error 7501 and exit code 98.
- An environment file cut inside a formula or a term no longer overflows the stack of the verifier
  with an empty `.err` file; it gives error 7501 and exit code 98.
- An empty `kind` or `constrkind` attribute in an environment file no longer indexes an
  empty string (`iocorrel.rs`, `prephan.rs`); it stops with the same run-time error as the
  other readers of that attribute (`GetAttr(atKind)[1] of an empty string`). Output for
  valid input is unchanged.

### Changed
- `test.sh` exits with status 1 when a suite reports `SKIPPED`, unless the suite is named in
  `ALLOW_SKIP` (the `minimml` chktest part now reports a missing binary as `SKIPPED`). CI installs
  `uv` for the schema check of `architect` and allows only the suites that need the full library.
- Documentation: the speed statements of `STATUS.md` and `README.md` give the v1.1.0
  figures; `PASCAL_QUIRKS.md` and `rust/mizar-kernel/PORTING_NOTES.md` no longer list
  the corrected Pascal errors 9 and 11 as reproduced; the two "faithful" tags are
  defined in `VERIFICATION.md`.
- `architect --dot`: one frame per article, colors that keep the text legible, the
  number of the result of the paper on the second line, `file:line` in the tooltip.

## [v1.1.0] - 2026-12-18

The first release after the faithful port. Its programs give the same output as
v1.0.0 on the whole MML, and they are about 1.7 times faster.

### Speed

`makeenv` + `verifier` with `make pgo` need about 0.58 of the user cycles and 0.54 of
the instructions of v1.0.0 (geometric mean over the 26 articles of the gate's speed
set; best article 0.42, worst `quatern2` 0.76). The changes, all in the checker:

- Equalizer: tries only the functor clusters whose term head occurs in the class, and
  only the conditional clusters whose type radix and attributes the class has.
- Equalizer: no clone of a cluster or of an instantiation in the round-up loop; skips
  an enlargement of the super cluster that adds nothing; no copy of a cluster
  consequent that `InitAllowedClusters` keeps whole; no instantiation of a cluster
  whose consequent adds nothing to the super cluster.
- Equalizer: finds the classes that a class refers to in one walk of the class
  instead of one walk for every other class.
- Equalizer: `InstantiateAttr` adjusts the instantiated attribute once and compares
  the negation first.
- Prechecker: a signature of bits for each evaluation, so most absorption tests need
  no merge.
- Substitution: the loci are a fixed array copied without an allocation; a failed
  match is undone by emptying places, not by a copy; resetting an empty substitution
  is one OR of the pointers.
- Term collection: the size of a term is kept in its pair instead of being counted
  again in every comparison of a search.
- The global allocator is mimalloc instead of the allocator of libc.

### Added

- `architect`: MizarArchitect in Rust. It builds the graph of theorems
  (`cpl-blueprint-graph/1`) and reads blueprint comments. It is not part of
  Mizar 8.2.1. Tested by `tests/architect/check.sh`, which `./test.sh` runs as
  `architect`.
- The acceptance gate `tests/gate/gate.sh` for changes after v1.0.0. It checks a
  candidate against v1.0.0 (tests, verifier on the MML, chktest, relprem, speed in
  pinned user cycles) and writes a receipt. Its verdict does not depend on the load
  of the host. See `VERIFICATION.md`.
- `CHKTEST_SHARD=k/n` and `RELPREM_SHARD=k/n`: mutate only the inferences on lines
  `l` with `l mod n = k`, so long articles can be split into parts.

### Changed

- Policy: `main` may now deviate from the Pascal verifier when the acceptance gate
  passes. `v1.0.0` stays the faithful version and the baseline of the gate. This
  release does not use that freedom: its output equals v1.0.0.
- README: related projects (mizar-rs, mizar-evo).

### Verification

The full gate on this commit found no difference from v1.0.0; details in
`VERIFICATION.md`, section "Verification of v1.1.0".

## [v1.0.0] - 2026-12-17

The first public release: the Rust port of the Mizar 8.2.1 programs, optimized, with
the same results as Pascal on the whole MML, the corrections of Pascal errors 1–11
(`PASCAL_ERRORS.md`), `make pgo` and the fuzzer.

[Unreleased]: https://github.com/kprzybys/mizar-pascal-to-rust/compare/v1.1.1...main
[v1.1.1]: https://github.com/kprzybys/mizar-pascal-to-rust/compare/v1.1.0...v1.1.1
[v1.1.0]: https://github.com/kprzybys/mizar-pascal-to-rust/compare/v1.0.0...v1.1.0
[v1.0.0]: https://github.com/kprzybys/mizar-pascal-to-rust/releases/tag/v1.0.0

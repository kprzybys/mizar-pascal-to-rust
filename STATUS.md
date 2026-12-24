# Status

State on 2026-12-24 (tag `v1.1.2`; changes in `CHANGELOG.md`).

## Where the port stands

- `main` passes the full MML (1522 articles) with the same results as the Pascal
  Mizar 8.2.1 verifier, apart from the Pascal errors that we fixed on purpose
  (see `PASCAL_ERRORS.md`).
- Added since 2026-12-16: fixes for Pascal errors 6–13, overflow checks in release
  builds, crash handling through `catch_unwind` (Miri clean), tests of damaged
  input files, a fuzzer (`tests/fuzz`) and profile-guided builds (`make pgo`).
- Speed: v1.1.0 needs about 0.54-0.58 of the instructions and cycles of v1.0.0 (about
  1.7 times faster; see below). The safety checks added after the first port cost
  about 6%, PGO gains about 13%.
- How the port was checked: `VERIFICATION.md`.

## Performance and policy after v1.0.0

- The integration of the speed rounds 1-3 (`perf-equalizer`, `perf-round2`,
  `perf-round3`) runs at about 0.54-0.55 of the instructions and 0.54-0.58 of
  the pinned cycles of v1.0.0 (both with `make pgo`). The output on the full MML is identical to
  v1.0.0 (digest of the 1522 `.sha256` files unchanged).
- Policy: `main` may now deviate from the behaviour of the Pascal verifier when
  the acceptance gate passes (`tests/gate/gate.sh`, `VERIFICATION.md`). The tag
  `v1.0.0` stays the faithful version and is the baseline of the gate.
- New tool: `architect`, MizarArchitect in Rust (graph of theorems, blueprint
  comments; not part of Mizar 8.2.1). Test: `tests/architect/check.sh`, run by
  `./test.sh` as `architect`. See the README.

## Pull requests to MizarProject/system

Fixes of the errors found during the port, one PR per error, and one PR for speed (#25):

| PR | Error | State |
|----|-------|-------|
| #12 | 6: scheme constant with an outer bound variable | merged 2026-12-23 |
| #13 | 11: equalizer, swapped commutative term | merged 2026-12-20 |
| #14 | 4: limit of scheme functors (crash) | merged 2026-12-19 |
| #15 | 3: `goto 5` instead of `goto 3` in `EqClassNr` | merged 2026-12-21 |
| #16 | 7: type of a scheme functor at every place | merged 2026-12-22 |
| #17 | 8: private predicates and functors of ended blocks | merged 2026-12-23 |
| #18 | 10: definitions by cases without `otherwise` | merged 2026-12-22 |
| #19 | 9: flex-conjunctions in `defpred` | closed; corrected by the Mizar authors in 2129418 |
| #20 | 5: unifier, expansions of flex-conjunctions | closed 2026-12-23; the Mizar authors compare the expansions in 52eed70 |
| #21 | 14: expansions of flex-conjunctions, index in every place | open since 2026-12-24 |
| #22 | 15: `does not` inside a chain of predicates | open since 2026-12-24 |
| #23 | 12: number of arguments in a chain of predicates | open since 2026-12-24 |
| #24 | 13: reserved variable whose type needs itself | open since 2026-12-24 |
| #25 | no error: machine integers for short numbers (speed) | open since 2026-12-24 |

PRs #21-#25 were checked on the full MML: together on the Mizar sources 6109a90 the verifier gives
the same results as without them (1522 articles), and each one alone on ba7df0c gives the same
results in `relprem`.

With 52eed70 the verifier reports error 4 in 15 articles of the MML (`PASCAL_ERRORS.md`, error 5);
the port accepts them. Errors 1 and 2 are covered by #10 and #11 (both merged), opened by another
contributor.

## Open

1. PRs #21-#25 wait for the Mizar authors. The Pascal code of 21 December 2026 (f239f29) was compared with the
   port: the merged corrections do the same, and small tests differ only where the port corrects
   errors that are still open in Pascal. Both negation fixes of PR #11 are in the port.
2. Pascal error 15 is corrected on `main`, but not in a release yet (v1.1.2 does not have it).
3. Speed: `main` still creates about 1.43× more equivalence classes than
   mizar-rs in the round-up of superclusters. Open question: whether to leave
   the Pascal behaviour there.

TODO (speed, put off on 24 December 2026):
- `mizar-numbers`: a short way for the comparisons (`leq`, `gt`, `compare_int_str`) as for the
  operations; they are what is left of the arithmetic in xprimet1 (about 10 % of its time).
- Count the repeated work in `PreInst::insert_and_absorb_sig` (28 % of xprimet1) and in
  `round_up_cluster` (about 30 % of number04, with its helpers).
- Not planned: numbers kept as numbers instead of strings (small gain, a rebuild of the
  rationals and polynomials), faster code for long numbers (the profile does not show them).

# Status

State on 2026-12-17.

## Where the port stands

- `main` passes the full MML (1522 articles) with the same results as the Pascal
  Mizar 8.2.1 verifier, apart from the Pascal errors that we fixed on purpose
  (see `PASCAL_ERRORS.md`).
- Added since 2026-12-16: fixes for Pascal errors 6–11, overflow checks in release
  builds, crash handling through `catch_unwind` (Miri clean), tests of damaged
  input files, a fuzzer (`tests/fuzz`) and profile-guided builds (`make pgo`).
- Speed: about 1.07× faster than a806d53 on 16 articles (the safety checks cost
  about 6%, PGO gains about 13%).
- How the port was checked: `VERIFICATION.md`.

## Pull requests to MizarProject/system

Fixes of the soundness errors found during the port, one PR per error:

| PR | Error | State |
|----|-------|-------|
| #12 | 6: scheme constant with an outer bound variable | open |
| #13 | 11: equalizer, swapped commutative term | open |
| #14 | 4: limit of scheme functors (crash) | open |
| #15 | 3: `goto 5` instead of `goto 3` in `EqClassNr` | open |
| #16 | 7: type of a scheme functor at every place | open |
| #17 | 8: private predicates and functors of ended blocks | open |
| #18 | 10: definitions by cases without `otherwise` | open |
| #19 | 9: flex-conjunctions in `defpred` | open |
| #20 | 5: unifier, expansions of flex-conjunctions | draft |

#20 breaks EULRPART until `flexary1.the` and `eulrpart.the` in the MML are
regenerated (described in the PR). Errors 1 and 2 are covered by #10 (merged)
and #11 (open), opened by another contributor.

## Open

1. Follow the PRs above; once they are merged, compare the merged Pascal code
   with the Rust port.
2. Check the two negation fixes from PR #11 in the Rust port.
3. Speed: the `opt` branch (equal to main) still creates about 1.43× more
   equivalence classes than mizar-rs in the round-up of superclusters. Open
   question: whether to leave the Pascal behaviour there.
4. Make the repository public (decision of the maintainer).

## Rules for working on this repository

- One test or benchmark run takes at most 5 minutes. The full MML runs in parts
  of at most 5 minutes each.
- Every place where the port deliberately differs from Pascal gets a
  `PASCAL-ERROR <nr>` comment, an entry in `PASCAL_ERRORS.md` and an article in
  `tests/pascal_errors/`.

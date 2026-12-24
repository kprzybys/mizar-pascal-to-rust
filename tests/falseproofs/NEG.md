# neg.py: negated steps of library articles

A sound checker must not accept both a step and its negation from the same
premises, unless the premises contradict each other. `neg.py` negates steps
`[then] [Label:] FORMULA by REFS;` of the library articles, runs the verifier,
and lists the negations that are still accepted.

## Run

    uv run --no-project python tests/falseproofs/neg.py -j 12        # library
    uv run --no-project python tests/falseproofs/neg.py --redo nat_1    # some
    uv run --no-project python tests/falseproofs/neg.py --summary
    uv run --no-project python tests/falseproofs/neg.py --dump nat_1 0  # a copy

Articles with a result in `OUT/res` are not run again without `--redo`.
`-o OUT` (default `~/p2r-falseproofs/neg`), `--bin DIR` (makeenv, verifier),
`--mizfiles DIR`. Output: `OUT/res/ARTICLE.json`, `OUT/candidates.json`,
`OUT/broken.json`.

## What is done for an article

1. Plain run; must be accepted, in at most 120 s (300 s limit for each run).
2. The steps are divided into groups, so that no step in a group uses another
   one of the group (by label or `then`). One copy for each group, with all its
   steps negated. A step is accepted when no error lies between its first token
   and its semicolon. Errors in other places are expected.
3. A second copy has `contradiction by REFS` in place of the accepted steps.
4. Each accepted step is run again alone, and once as `not (FORMULA);` with no
   `then` and no references.

A step with an error other than 1, 4, 8, 9 inside is "odd" (the tool cut the
text at a wrong place, or a syntax error); the copy is run again without it.

## Kinds of accepted negations

- `inconsistent`: `contradiction by REFS` is accepted too.
- `self-refuting`: the formula is refuted with no premises (`x in x`, `2 <= 1`).
- `left`: the rest.
- `unconfirmed`: not accepted when it is the only change.

None of the kinds is an error by itself: nearly all come from proofs by
contradiction. But a kind is not a proof of innocence either: a wrong step of
the checker can show up in each of them, so the records of all are kept.
Look first at those which are not soon followed by `hence contradiction` or
`hence thesis` in a branch that is to be refuted.

## Gaps

- Not covered: `thus`/`hence`, `.=` chains, theorems with a direct `by`,
  `consider`/`reconsider`, schemes (`from`), correctness conditions, steps
  with no `by`, formulas with `thesis` or `contradiction`.
- A wrong inference is found only if the library has a step whose negation
  uses it. A clean result says little about rules the library seldom uses.
- Premises that contradict each other hide errors in the same place.
- Not negated for syntax reasons: 26 "odd" steps, e.g. `DIJK:NextBestEdges`
  taken for a label. Three groups (two of hilb10_7, one of wallace1) run
  longer than 300 s when mutated: 2622 steps with no result.
- No control run was made with a checker known to be unsound.

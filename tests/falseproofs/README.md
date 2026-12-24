# Looking for false proofs that pass

The other tests damage correct proofs. These two tools make statements that are
**known to be false** and look for one that the verifier accepts. Each such case
is an error of soundness. They are run by hand; `./test.sh` does not run them.

## `gen.py`: generated statements

```sh
export MIZFILES=/path/to/mizfiles
make
python3 tests/falseproofs/gen.py SEED ARTICLES bin OUTDIR [JOBS]
```

Every statement is built from numerals, `+`, `*`, private functors and
predicates (`deffunc`, `defpred`), `set`, `A & ... & B`, `A or ... or B` and
quantifiers over a range. Half of the theorems have a variable `k` with
`k <= 3`. So Python computes whether a statement is true (for every `k`).

An article has *facts*, true statements with a label, and *tests*. A test is a
statement with a justification:

| Kind | The test |
|---|---|
| `bare`, `bare-by` | a random statement, alone or with facts |
| `instance`, `range`, `near` | a statement near a fact (one case, other limits, one numeral, relation or definition changed), by that fact |
| `proof-*` | `A & ... & B` or `for` with a proof: the right step, the left formula, a near formula, `thesis` |
| `scheme` | a scheme used with a fact, the conclusion also with other limits or about another definition |
| `shadow` | a definition with the same name in an inner block, the old fact about the new one |

A false test with no error is a **finding**. `OUTDIR/summary.txt` has the counts;
the column of the true tests shows how often a correct step passes.
`OUTDIR/findings.jsonl` lists the findings, and their articles stay in
`OUTDIR/work/`. The same `SEED` gives the same articles.

Not counted: a test that uses a fact with an error in the formula itself
(errors 280 to 289), as Mizar reports no second error for such a step.

Also not counted: a formula `A(lo) & ... & A(hi)` where a sum or product over
the index is another functor at the two ends (`amb` in `gen.py`). Mizar takes as the
index the first place where the two formulas differ. With the usual
environment `k*2` and `4*2` are different functors (the second is the
redefinition for `Element of NAT`; the same holds for `k+k` and `6+6`), so in

```
k*2 <> 3 & ... & 4*2 <> 3
```

the index runs from `k*2` to `4*2` (the formula says `j <> 3` for these `j`),
while in `k+2 <> 3 & ... & 4+2 <> 3` and in `1*2 <> 3 & ... & 4*2 <> 3` it runs
from the first to the second numeral. Pascal and the port agree, and each
formula keeps one reading, so this is not an error of soundness; but the
reading is not what the text suggests. The first runs reported 10 such cases
as findings.

The tool finds Pascal error 14: with the programs of v1.1.1 about 230 findings
in 200 articles (`gen.py t0 200`, first version of the tool), with the
corrected programs none.

Runs of 2026-12-23 with the programs of f83198f (seeds `s1`, `s2`, `s3`, 5000
articles each): about 380 000 false tests, no finding.

With those programs one article in 5000 passed the time limit of 120 s. The step
was a nested `... & ...` over private predicates that have `or ... or` inside:
the unifier compared the same terms 51 million times. With the programs of
v1.1.1 and with Pascal the step takes 0.1 s, because their expansion of such a
formula is the wrong one of Pascal error 14; the same statement written without
private predicates takes more than 90 s in them too. The unifier now remembers
the results of the comparisons (`tests/pascal_errors/flex28.miz`, 0.04 s), and
seed `s1` gives the same counts with no article over the limit.

What it does not make: types other than `Nat`, structures, sets and Fraenkel
terms, `consider` and `reconsider`, definitions and registrations, real numbers.

## `neg.py`: steps of the MML with the statement negated

See [NEG.md](NEG.md).

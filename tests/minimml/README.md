# minimml: the main programs on a small library

This test checks the main programs from end to end without the Mizar library package. It
contains 56 articles of the Mizar Mathematical Library (MML 5.106): `int_1` (integers) and
everything it depends on, from the axioms through set theory and functions to numbers. It
takes about 25 seconds on a 16-core computer and runs as part of `./test.sh` and on GitHub.

## What it does

1. **chain.** The articles are processed in dependency order with `makeenv`, `verifier`,
   `exporter` and `transfer`. Each article imports the library files that the earlier ones
   have just produced. Almost no library files are stored here, so the programs build the
   library themselves. With correct programs all 310 files in the rebuilt `prel/` are
   byte-identical to those of the official Mizar distribution.
2. **mutants.** `mutants.py` makes 164 damaged copies of 14 articles: a removed justification
   or reference, a wrong theorem number, a changed relation, a syntax error, an unknown label.
   Exit codes and error lists must be those of Pascal. Pascal rejects 162 of the copies; in
   the other two the changed statement is still provable.
3. **chktest.** For 7 articles the checker test changes every inference in several ways, and
   the answers of the checker must be those of Pascal.

Three articles of the chain end with exit code 1 in Pascal and in Rust: `hidden`, `tarski_0`
and `tarski_a`. They contain axioms, which the verifier cannot prove.

## The recordings

`expected/chain.txt` and `expected/mutants.txt` were recorded with the pure Pascal Mizar 8.2.1
(upstream commit `ed8e3ea`):

```sh
BIN=/path/to/pascal/bin tests/minimml/check.sh --update
```

`expected/chktest.txt` has the checksums of the full Pascal recording described in
[VERIFICATION.md](../../VERIFICATION.md).

## What it can and cannot find

To test the test, eight bugs were put into a copy of the Rust code, one at a time. Six were
found. The other two (attributes that should be dropped are kept; attributes always match in
one part of the unifier) change no result on these 56 articles. So this test is a quick
safety net. It does not replace the full MML comparison before a change of the checker.

## Files

| Path | Content |
|---|---|
| `articles.txt` | the articles, in dependency order |
| `mutate.txt`, `chktest.txt` | the articles used in parts 2 and 3 |
| `mml/` | the articles, unchanged |
| `lib/`, `prel/` | the library files that the programs cannot produce |

The articles and library files are copyright (c) Association of Mizar Users and are
distributed under the GNU GPL 3.0 or later, or CC BY-SA 3.0 or later. Every article names its
authors and its license at the top.

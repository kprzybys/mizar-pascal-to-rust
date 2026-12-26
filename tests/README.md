# Tests

The port has one rule: **the Rust programs must do what the Pascal programs do**, except for
the known errors of Pascal in [PASCAL_ERRORS.md](../PASCAL_ERRORS.md). So most
tests run a program, record every file it writes, its exit code and its console text, and
compare them with a recording made earlier. Such a recording is called a *golden master*, or
just a *golden*.

There are three levels.

| Level | Command | Time | Needs |
|---|---|---|---|
| 1. Quick, no library | `./test.sh` | about a minute | `make`, Python 3 |
| 2. Quick, all tools | `tests/prepare_all.sh SHARE`, then `./test.sh` | 2 to 5 minutes to prepare, then 1 to 3 minutes | a Mizar package with MML 5.106, Python 3, 4 GB of disk |
| 3. Full MML | `tests/mml/run_verifier.sh`, `tests/mml/run_chktest.sh` | 4 and 26 minutes on a 16-core computer | the same package and, for the second script, a reference recording |

## Level 1: quick tests

`./test.sh` builds the programs (`make`) and runs the soundness tests of the checker, the
scanner and arithmetic tests, 449 cases of the small text tools, and
[minimml](minimml/README.md): the main programs on 56 MML articles that are included here.
A suite that prints `SKIPPED` (a tool or an input is missing, for example `work/` was not prepared,
or `uvx` is not installed for the schema check of `architect`) makes `./test.sh` exit with status 1.
To accept a skip, name the suite in `ALLOW_SKIP`, e.g. `ALLOW_SKIP="envtools wsm" ./test.sh`; allowed
skips are listed at the end under `NOT RUN`. CI allows only the suites that need the full library.

`cargo test` in `rust/` runs the unit tests. Among them are tests of the checker on bare
formulas, without an article or a library. One line of
[`cases.txt`](../rust/mizar-kernel/tests/inference/cases.txt) is one test:

```text
ok   syllogism : P[a]; for x holds P[x] implies Q[x] |- Q[a]
fail syllogism-other-constant : P[a]; for x holds P[x] implies Q[x] |- Q[b]
```

Each line is checked in two ways: by the checker, and by a search for a small model in which
the premises are true and the goal is false. The search shares no code with the checker, so it
can also find errors that the Rust and the Pascal version have in common. The same search
judges what the checker accepts among 4000 random inferences. After a change of `cases.txt`
run `pascal.sh` (in the same directory) with the Pascal programs: it turns the cases into a
Mizar article and compares the verdicts.

## Level 2: all tools

The other cases need articles from the Mizar library, which is not in this repository:

```sh
tests/prepare_all.sh /path/to/mizar/share
./test.sh
```

`SHARE` is the directory of the unpacked Mizar package that contains `mml.lar`, `mml/` and
`prel/`. The script writes only to `work/`, which git ignores. It links the library, computes
the environment of every article, and makes the damaged articles (mutants) that test error
handling. The mutants use a fixed random seed, so everybody gets the same ones.

A complete run ends with `ALL TESTS PASSED` and covers these sets:

| Directory | What is tested | Cases |
|---|---|---:|
| `minimml` | `makeenv`, `verifier`, `exporter`, `transfer` and the checker | 56 articles, 164 mutants |
| `pascal_errors` (run by `minimml`) | errors of Pascal that are corrected in Rust, see [PASCAL_ERRORS.md](../PASCAL_ERRORS.md), and a crash of the parser | 26 articles, 12 damaged files |
| `fuzz` (run by hand) | the programs on randomly damaged articles and files, compared with Pascal, see [fuzz/README.md](fuzz/README.md) | any number |
| `addtools` | `errflag`, `addfmsg`, `remflags`, `chkerr`, `edtfile`, `prune` | 449 |
| `envtools` | `envget`, `irrvoc`, `irrths`, `tokenizer`, `findvoc`, `listvoc`, `checkvoc` | 190 |
| `parsertools` | `absedt`, `chklab`, `inacc`, `refrem`, `renthlab`, `dellink`, `unhereby` | 268 |
| `r6tools` | `constr`, `replthls`, `lisppars`, `msplit`, `commextr`, `createvd`, `mglue` | 213 |
| `review` | `relprem`, `chkrprem`, `relinfer`, `reliters`, `trivdemo` | 285 |
| `wsm` | `wsmparser`, `msmprocessor`, `esmprocessor` | 147 |
| `scanner` | the scanner | 17 |
| `numbers` | arithmetic: 15,641 calls with known results | |
| `architect` | `architect` (not part of Mizar 8.2.1; expected output recorded from Rust, no Pascal) | 2 articles |

`./test.sh` ignores your `MIZFILES` and uses the library in `work/mizfiles`. If you start a
single `tests/*/check.sh` yourself, run `unset MIZFILES` first: the path of the library is written
into some of the compared files.

On a slow or busy computer raise the limit per set (60 seconds): `TEST_TIMEOUT=300 ./test.sh`.

## Level 3: the full MML

**Verifier.** Runs `makeenv` and `verifier` on all 1522 articles and stores the SHA-256 of
every output file.

```sh
export MIZFILES=$PWD/work/mizfiles
tests/mml/run_verifier.sh work/new 16               # 16 parallel processes
tests/mml/compare_verifier.sh work/old work/new
```

`work/old` is an earlier run to compare with, for example one made with the Pascal programs:
`BIN=/path/to/pascal/bin tests/mml/run_verifier.sh work/old`. Use the same `MIZFILES` path
for both runs, because the path is written into some output files.

**Checker test (`chktest`).** The verifier test shows that correct articles are accepted. This
one also asks whether *wrong* inferences are rejected. It takes each inference of the MML,
changes it in several ways and records the answer of the checker: 7.1 million answers in total.

```sh
CHKTEST=rust/target/release/chktest tests/mml/run_chktest.sh work/chk_new 16
python3 tests/mml/compare_chk.py work/chk_old work/chk_new
```

The comparison names the kind of each difference. `fail->ok` is the dangerous one: the new
checker accepts something that the old one rejected.

## Direct comparison with Pascal

If you have the official Pascal programs (built from upstream commit `ed8e3ea`), compare
single articles directly. Speed is measured by the second script:

```sh
PAS=/path/to/pascal/bin tests/pascal/compare.sh xboole_1 funct_1 my_article.miz
tests/pascal/bench.sh pascal=/path/to/pascal/bin rust=bin
```

## What must pass before a merge to `main`

1. `./test.sh` at level 2, with nothing under `NOT RUN`.
2. `cargo test --release` in `rust/`.
3. For changes in `rust/mizar-kernel`, `rust/mizar-parser`, `rust/mizar-scanner` or
   `rust/mizar-numbers`: both full MML tests, with no difference.

The CI on GitHub runs level 1 only, because it has no full library.

## Code coverage

Measured on 2026-12-15, before `minimml` was added: the unit tests (`cargo test`) alone cover 9% of
the lines, and together with the level 2 tests of the tools and the verifier on 6 articles 81%. This is
on purpose. The reference is the Pascal system, so most tests compare whole programs and not
single functions.

## Other directories

- `manifests/`: SHA-256 lists of the full golden masters, which are too big for git
  ([README](manifests/README.md)).
- `harness/`: scripts used during the port to make and compare goldens. They expect those
  full recordings in `work/` and are kept as a record.
- `accom` (also has a `check.sh`, see its README), `analyzer`, `checker`, `chktest`, `exporter`, `msm`, `parser`, `trans`, `transfer`,
  `verifier`: test drivers of the single stages. The `.dpr` files are Pascal and need `fpc`.
- `*/INTERFACE.md`: exact description of the options and files of each tool.

## Test data from the MML

`tests/minimml/` contains 56 unchanged MML articles and a few library files.
Some files under `tests/*/expected/` (mostly `wsm`, `parsertools`, `r6tools` and `review`)
contain text derived from articles of the [Mizar Mathematical Library](https://mizar.uwb.edu.pl),
version 5.106, copyright (c) Association of Mizar Users. The programs under test transformed
the articles, and some articles were shortened or damaged on purpose.

The MML is distributed under the GNU General Public License version 3.0 or later, or the
Creative Commons Attribution-ShareAlike License version 3.0 or later. This repository uses it
under the GPL. The authors of each article are named in the article itself in the MML.

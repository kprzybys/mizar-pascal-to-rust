# How the port was made

This page explains the order of the work and the names used in commit messages, notes and
scripts ("step R3.1", "newbuild17" and so on). You do not need it to use the programs.

## The method

1. **Start from a working system.** The port started from the official Pascal sources, Mizar
   8.2.1, upstream commit `ed8e3ea`.
2. **Record first.** Before a module was ported, the Pascal programs were run on the library
   and on damaged articles, and their output was stored (the *golden masters*).
3. **Replace one module at a time.** Each new Rust module was linked into the Pascal programs.
   The whole system worked at every step, and its output was compared with the recording.
4. **Keep the oddities.** Strange but visible Pascal behaviour was reproduced, not fixed, and
   written down in [PASCAL_QUIRKS.md](../PASCAL_QUIRKS.md).
5. **Remove Pascal last**, then optimize.

Because of step 3, some programs recorded as "Pascal" already contained Rust modules. They are
called *hybrid*. [VERIFICATION.md](../VERIFICATION.md) says which recordings are affected.

## Stages

**The main chain** (4 to 7 December 2026), in this order: test harness, arithmetic
(`numbers`), scanner, parser, MSM (the second syntax tree), transfer to the analyzer,
analyzer, checker, accommodator, and the main programs `verifier`, `exporter`, `transfer`.

**The remaining tools** (7 to 14 December 2026). The letters appear in many file headers:

| Step | Content |
|---|---|
| S0 | fixed copies of the Pascal programs ("oracle kit") and the test harness |
| R1 | proof review: `relprem`, `chkrprem`, `relinfer`, `reliters`, `trivdemo` |
| R2 | text tools: `errflag`, `addfmsg`, `remflags`, `chkerr`, `edtfile`, `prune` |
| R3 | parser-based tools: `absedt`, `chklab`, `inacc`, `refrem`, `renthlab`, `dellink`, `unhereby` |
| R4 | environment and vocabulary tools: `envget`, `irrvoc`, `irrths`, `tokenizer`, `findvoc`, `listvoc`, `checkvoc` |
| R5 | syntax tree tools: `wsmparser`, `msmprocessor`, `esmprocessor` |
| R6 | the rest: `constr`, `replthls`, `lisppars`, `msplit`, `commextr`, `createvd`, `mglue` |
| F | final phase: no Pascal in the build (F1), full MML comparisons (F2 verifier, F3 articles with errors, F4 `chktest`), soundness tests in Rust (F6), documentation (F7) |

In a step such as R3, the number 0 (R3.0) is the recording of the goldens and the following
numbers are the port.

**Optimization** (from 14 December 2026). The main changes are fewer copies of terms and
attributes in the checker, a faster comparison of cases in the prechecker (`weaker_than`),
early exits where the result is already known, and link-time optimization. Each change was
measured and compared with Pascal; changes that did not help were dropped.

## Tags

| Tag | Meaning |
|---|---|
| `pascal-last` | the last commit that still builds Pascal programs; they already use Rust modules |
| `rust-complete` | the first version with no Pascal in the build |
| `rust-faithful-1.0` | the direct port before any optimization; best for reading next to the Pascal code |
| `v1.0.0` | the first public release: optimized, with the corrections of Pascal errors 1–11, `make pgo` and the fuzzer |
| `v1.1.0` | about 1.7× faster than v1.0.0 with the same output on the MML; `architect`; the acceptance gate |
| `v1.1.1` | corrections of errors found by fuzzing (Pascal errors 12 and 13, damaged environment files) |
| `v1.1.2` | correction of Pascal error 14 (false proofs with flex formulas); faster arithmetic on short numbers |
| `v1.1.3` | correction of Pascal error 15 (`does not` inside a chain of predicates); fewer copies in the checker |
| `v1.1.4` | correction of Pascal error 16 (a contradiction through two redefinitions in one block) |

## Names in old notes

- `work/` is a directory outside git with inputs, recordings and old builds. Paths such as
  `work/verifier_golden` or `work/oracle/newbuild17` refer to it.
  [tests/manifests](../tests/manifests/README.md) has the checksums of the recordings.
- `newbuildN` are numbered builds made during the port.
- `pueue` is a job queue program that some scripts can use. It is optional.

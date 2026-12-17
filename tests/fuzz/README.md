# Fuzzing the Mizar programs

`fuzz.py` damages Mizar input and runs the programs on it. It uses only the
Python 3 standard library and seeded random numbers, so the same arguments make
the same cases.

```sh
export MIZFILES=/path/to/mizfiles
make                                   # the programs in bin/
python3 -I tests/fuzz/fuzz.py SEED CASES bin KIND [SUBKIND]
```

`KIND` is one of:

- `a` — articles (`.miz`): small ones from `tests/minimml`, `tests/pascal_errors`
  and `$MIZFILES/mml`. A case gets 1 to 4 damages: tokens deleted, doubled,
  exchanged or taken from another article, a broken bracket, the file cut, odd
  bytes, a very long line or name, very deep nesting, deleted lines. `makeenv`
  and then `verifier` run on it, and the same case runs with the Pascal programs
  (`--pascal`, default `/pascal`) for comparison of the `.err` files.
- `b` — `makeenv` runs on a good article first. Then one of the files it made is
  damaged (bit flip, bytes deleted, cut, NUL bytes, a long line, odd bytes, a
  short line) and `verifier` runs.
- `c` — vocabulary files (`.voc`, read by `checkvoc` in a small `MIZFILES`) and
  `.frm` files (made by `makeenv`, damaged, then read by `verifier`).

Every case runs in its own directory under `$TMPDIR` (default `/tmp`; a case takes about 3 MB, and
those that are not `ok` stay until the end), with a time limit
(`--timeout`, 20 s) and an address-space limit (`--memory`, 1 GB, `RLIMIT_AS`).
Seeds are reproducible. Options: `--keep DIR` keeps the cases that are not
`ok`, `--reduce` shortens a kept input while its classification stays, `--list`
prints every case.

## Classifications

| Name | Meaning |
|---|---|
| `ok` | no signal, no panic; for kind `a` the same `.err` as Pascal |
| `signal-...` | killed by a signal (SEGV, ABRT, ...) |
| `panic` | the `.err` has an error line `... 1216`, or the program printed a Rust panic |
| `no-end` | the time limit was hit |
| `too-much-memory` | the memory limit was hit |
| `EMPTY-ERR-WORST` | exit code 0 and an empty `.err`, where Pascal reports errors |
| `err-differs` | a different `.err` than Pascal (kind `a`) |
| `known-pascal-crash` | Pascal ended with error 1217 (a crash); the port reports it as 1216 or a normal error, the known correction in `CORRECTIONS.md` |
| `known-correction` | Pascal accepted an article of `tests/pascal_errors`; the port rejects it, as `PASCAL_ERRORS.md` describes |

Known differences (the "Deviations" of `VERIFICATION.md` and the corrections in
`CORRECTIONS.md`) have their own names, so they are not reported again.

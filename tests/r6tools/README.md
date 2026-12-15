# R6 tools: how to rerun

Characterization tests of the last seven Pascal programs (`constr`,
`replthls`, `lisppars`, `msplit`, `commextr`, `mglue`, `createvd`) against the
oracle `work/oracle/newbuild17/bin`. Interface: [INTERFACE.md](INTERFACE.md).

```sh
# 1. inputs (from /harness only; work/r6_inputs, ~190 MB)
tests/r6tools/prepare_inputs.sh

# 2. the golden (Pascal), 10 parallel shards, ~1 min; work/r6_golden
BIN=work/oracle/newbuild17/bin OUT=$PWD/work/r6_golden SET=golden PAR=10 \
  tests/r6tools/run_cases.sh

# 3. compare a build against it (a port, or the Pascal oracle again)
BIN=work/oracle/newbuild17/bin tests/r6tools/check.sh golden

# 4. the tracked quick subset (tests/r6tools/expected, no BIN -> repo bin/)
BIN=work/oracle/newbuild17/bin tests/r6tools/check.sh fast
```

`MIZFILES` defaults to `work/mizfiles`. `PAR` is at most 10. The golden is
not committed; `tests/manifests/r6_golden.sha256` pins it. Two runs compared
equal with `tests/review/compare.py` (determinism).

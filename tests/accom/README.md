# accom and naccom

`check.sh` runs `accom` on 53 articles of `tests/minimml` and `accom` with each option and
`naccom` on `tarski` and `xboole_0`, and compares every file they write, the console output and
the exit code with `expected/files.txt` (see the header of `check.sh`).

The expected records are **Pascal goldens**: they are taken from the runs of the Pascal programs
on the whole MML (`work/acc_golden` by `tests/harness/acc_golden.sh`, `work/acc_golden_opts` by
`tests/harness/acc_opts.sh`) and are not made from the Rust programs. The default run of `accom` is
compared with the files of the golden of `makeenv` (the files are the same; only the console of
`makeenv` differs, so the console is compared only for the runs with options). Not covered: the
mutated environments and the edge cases of the start of the programs in `work/acc_golden_opts/edge`;
`run_mml.sh` and `compare.sh` are the manual harness for the whole MML.

`./test.sh` runs it as the suite `accom` (about 20 s, most of it the build of the small library).

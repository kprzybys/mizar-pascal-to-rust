# mizar-pascal-to-rust

The [Mizar](https://mizar.uwb.edu.pl) proof checker, ported from Pascal to Rust.

This is an **unofficial** fork of [MizarProject/system](https://github.com/MizarProject/system),
the official Mizar system. Every program of Mizar 8.2.1 that this fork builds is now
written in Rust. The programs read the same files, take the same options and write the same
output files as the Pascal originals, so they can replace them in existing scripts.

- **Same results.** On the whole Mizar Mathematical Library (MML 5.106, 1522 articles) all
  50,770 output files are byte-identical to those of the Pascal system.
- **Faster.** On 16 demanding MML articles the verifier needs 25 seconds where the official
  Pascal build needs 143 (5.7 times faster), and at most 24 MB of memory instead of 229 MB.
  (Measured on 15 December 2026 with the first port, before v1.0.0; the safety checks added since cost
  about 6%, and `make pgo`, see [below](#a-faster-build), gives about 13%.) Since then v1.1.0 needs
  about 0.54-0.58 of the instructions and cycles of v1.0.0 (about 1.7 times faster, same output;
  see [CHANGELOG.md](CHANGELOG.md)).
- **Simple to build.** You need `cargo`, `make` and a C linker (`gcc`). There is no Pascal
  compiler and there are no third-party crates.

The few known differences from Pascal are listed in [VERIFICATION.md](VERIFICATION.md).

**Errors of the original.** The port follows the Pascal system except where that is known to be
wrong. Eleven errors are corrected here; nine of them let Mizar 8.2.1 accept a false proof. One of
these nine was corrected in the official sources as well, on 16 December 2026.
They are listed for the authors of Mizar in [PASCAL_ERRORS.md](PASCAL_ERRORS.md).

## Quick start

You need Linux, `git`, `make`, `gcc` (Rust uses it as the linker), a recent stable Rust toolchain
(tested with 1.97 and 1.100) and the Mizar library. On Debian or Ubuntu:

```sh
sudo apt install git make gcc curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh    # if you have no Rust
. ~/.cargo/env
```

**1. Build.** The programs are copied to `bin/`.

```sh
git clone https://github.com/kprzybys/mizar-pascal-to-rust
cd mizar-pascal-to-rust
make
```

**2. Get the library.** It is part of the official Mizar package, in the inner archive
`mizshare.tar.gz`. These commands download the package (56 MB) and unpack only the library:

```sh
mkdir -p ~/mizar-package/share
curl -f -o ~/mizar-package/mizar.tar https://mizar.uwb.edu.pl/~softadm/pub/system/i386-linux/mizar-8.1.15_5.106.1517-i386-linux.tar
tar -xf ~/mizar-package/mizar.tar -C ~/mizar-package mizshare.tar.gz
tar -xzf ~/mizar-package/mizshare.tar.gz -C ~/mizar-package/share
```

If you already have Mizar with MML 5.106, use its directory that contains `mml.lar`, `mml/` and
`prel/` instead of `~/mizar-package/share`. Then run:

```sh
scripts/link_mml.sh ~/mizar-package/share ~/mizfiles
export MIZFILES=~/mizfiles
export PATH=$PWD/bin:$PWD/scripts/POSIX:$PATH
```

`link_mml.sh` is needed because Mizar refuses a library whose `mml.ini` names a different
Mizar version. The script links the library and writes a matching `mml.ini`. It does not
change the original package.

**3. Check an article.** Use a separate directory, because Mizar writes about 30 working files
next to the article.

```sh
mkdir -p ~/mizar-test
cd ~/mizar-test
cp $MIZFILES/mml/xboole_1.miz .
mizf xboole_1
```

`mizf` runs `makeenv` (collects what the article imports), then `verifier` (checks it), and
writes any errors into the article as lines starting with `::>`. If there are no such lines,
the article is correct.

The programs still introduce themselves as `Mizar Ver. 8.2.01 (Linux/FPC)`. This is on purpose:
their output is kept identical to the Pascal system.

## A faster build

`make pgo` builds the programs twice: first with counters, which are filled by a run of the test
set `tests/minimml`, then with the compiler using these counts. It takes about five minutes and
needs `llvm-profdata` (`rustup component add llvm-tools`). On 16 MML articles that were not used in
the training the verifier needed 13% less time than after a plain `make` (17 December 2026).
All output files for the whole MML are the same.

## Install

The quick start runs the programs from the source directory, and its `export` lines last only
until you close the terminal. To install the programs permanently, run this in the source
directory after `make` or `make pgo`:

```sh
make install DESTDIR="$HOME/.local/bin"
```

This copies the programs and the helper scripts (`mizf` and others). Without `DESTDIR` they go
to `/usr/local/bin`, which usually needs `sudo make install`.

**If you already have the official Mizar**, choose a different directory from the one it is in.
The programs have the same names, so `make install` would overwrite them without asking.

Then add these lines to `~/.bashrc` (or the startup file of your shell) and open a new terminal:

```sh
export MIZFILES="$HOME/mizfiles"
export PATH="$HOME/.local/bin:$PATH"
```

`~/mizfiles` is the directory made by `link_mml.sh` in step 2. It contains links to the
unpacked Mizar package, so keep that package where it is. The source directory is no longer
needed, except for updating and uninstalling.

To update, run `git pull`, `make` and the same `make install` command again. To uninstall, use
the same `DESTDIR` as before:

```sh
make uninstall DESTDIR="$HOME/.local/bin"
```

This deletes every file in that directory that has the name of a Mizar program or script, so
do not run it on a directory with the official Mizar. The library in `~/mizfiles` stays.

## The programs

| Group | Programs | Purpose |
|---|---|---|
| Checking | `makeenv`, `accom`, `naccom`, `verifier` | prepare the environment of an article and verify it |
| Library | `exporter`, `transfer`, `constr` | export an article to a library and look up what library items use |
| Error reports | `errflag`, `addfmsg`, `remflags`, `chkerr` | put error marks and explanations into the article, or remove them |
| Proof review | `relprem`, `chkrprem`, `relinfer`, `reliters`, `trivdemo` | find unnecessary references, inferences, steps and proofs |
| Article review | `chklab`, `inacc`, `irrvoc`, `irrths` | find unused labels, unused items and unnecessary imports |
| Editing | `absedt`, `dellink`, `renthlab`, `refrem`, `replthls`, `unhereby`, `edtfile`, `prune` | make abstracts, change labels and references, clean up text |
| Vocabularies | `findvoc`, `listvoc`, `checkvoc` | search, list and check vocabularies |
| Other | `envget`, `tokenizer`, `wsmparser`, `msmprocessor`, `esmprocessor`, `lisppars`, `msplit`, `mglue`, `commextr`, `createvd` | export tokens, syntax trees and environments; split and join articles |

A program that is started without arguments usually prints its syntax. The header of each
`rust/*/src/bin/<program>.rs` says what it does and which Pascal file it comes from.

### A program that Mizar 8.2.1 does not have: `architect`

`architect` is not a port of a Pascal program, so it has no counterpart to compare with and
no PASCAL-ERROR markers. It is a Rust version of MizarArchitect (in the cpl-toolkit project,
`scripts/mizar_architect/mizar_architect.py`). It runs `makeenv` and `verifier` on articles and
writes the graph of their theorems, definitions and schemes as JSON in the schema
`cpl-blueprint-graph/1`. A node has a status: `proved`, `error`, `proof_skipped` (`@proof`) or `unchecked`. It
also has the numbers of the results of a paper, taken from `::$N` and other comments. The edges are the
references of `by` and `from`. The structure comes from the syntax tree that the verifier
writes, not from regular expressions. So the theorem and definition numbers count canceled
items (`$CT`, `$CD`). Usage: `architect --help`; test: `tests/architect/check.sh`. A guide
with a drawn example graph, the JSON Schema of the format and an offline viewer:
[docs/architect/](docs/architect/README.md); the viewer is online at
<https://kprzybys.github.io/mizar-pascal-to-rust/architect/viewer.html>.

## Where things are

| Path | Content |
|---|---|
| `rust/mizar-scanner` | the lexical scanner |
| `rust/mizar-parser` | the parser and the syntax trees (WSM, MSM) |
| `rust/mizar-numbers` | exact arithmetic on integers, rationals and complex rationals |
| `rust/mizar-kernel` | accommodator, analyzer, preparator, checker and exporter; the main programs |
| `rust/mizar-tools` | the smaller tools |
| `base/`, `kernel/`, `libtools/`, `usrtools/`, `addtools/` | the Pascal sources, kept for reference and not compiled (2 files were removed and 4 changed during the port; the originals are in [MizarProject/system](https://github.com/MizarProject/system)) |
| `scripts/` | the original helper scripts (`mizf` and others) and `link_mml.sh` |
| `tests/` | the tests, see [tests/README.md](tests/README.md) |

More documentation:

- [STATUS.md](STATUS.md): the state of the port, the pull requests to the official sources, open work.
- [VERIFICATION.md](VERIFICATION.md): how the port was checked, what differs, what was not checked.
- [PASCAL_ERRORS.md](PASCAL_ERRORS.md): errors of the Pascal programs and how to correct them.
- [CORRECTIONS.md](CORRECTIONS.md): errors of the port itself that were corrected.
- [PASCAL_QUIRKS.md](PASCAL_QUIRKS.md): odd behaviour of the Pascal programs and what Rust does with it.
- [CHANGELOG.md](CHANGELOG.md): changes between the releases.
- [docs/architect/](docs/architect/README.md): the guide to `architect`, the program that draws the map of a formalization.
- [docs/PORTING_HISTORY.md](docs/PORTING_HISTORY.md): how the port was made, stage by stage, and the important tags.
- `rust/*/PORTING_NOTES.md`: detailed notes for people who read the Rust and Pascal code side by side.

## Versions: `main` and the faithful port

- **`main`** is the current and fastest version. Its code is optimized, so it no longer
  follows the Pascal line by line, but its output must stay the same. The tag **`v1.0.0`**
  marks the first public release, **`v1.1.3`** the current one (see
  [CHANGELOG.md](CHANGELOG.md)).
- **`rust-faithful-1.0`** (tag) is the direct port, made before any optimization. Use it to
  compare the Rust code with the Pascal code.

A change goes into `main` only after it passes the tests described in
[tests/README.md](tests/README.md). Changes to the checker must also pass the full MML
comparison.

## Testing

The tests need Python 3.

```sh
./test.sh                       # quick tests, with 56 included MML articles
tests/prepare_all.sh SHARE      # once: prepare the inputs of the other tests
./test.sh                       # now all quick tests run
```

## Contributing

Bug reports are welcome. For a wrong result please attach the article, the MML version and,
if you can, the output of the official Pascal system. Mizar is used to check proofs, so
**an article that this port accepts and the Pascal system rejects is the most serious kind
of bug**.

A change of the code must keep two rules:

- Every test or benchmark run takes at most 5 minutes; the full MML runs in parts of at most
  5 minutes each.
- Every place where the port deliberately differs from Pascal gets a `PASCAL-ERROR <nr>`
  comment, an entry in `PASCAL_ERRORS.md` and an article in `tests/pascal_errors/`.

Questions about the Mizar language or the MML belong to the
[Mizar project](https://mizar.uwb.edu.pl).

## Related projects

- [mizar-rs](https://github.com/digama0/mizar-rs) by Mario Carneiro: an independent Mizar proof
  checker in Rust, written anew rather than translated from the Pascal sources; described in
  "Reimplementing Mizar in Rust" (ITP 2023, [arXiv:2304.08391](https://arxiv.org/abs/2304.08391)).
- [mizar-evo](https://github.com/aabaa/mizar-evo): a processor in Rust for a redesigned Mizar
  language, with its own library ([mizar-evo-mml](https://github.com/aabaa/mizar-evo-mml)); it is not
  a port of the existing system.

## Authors and license

Mizar was created by Andrzej Trybulec and is developed by the Mizar project. The original
Pascal sources are copyright (c) Association of Mizar Users. The Rust port was made in
December 2026 by Karol Przybyszewski. Most of the Rust code was written by AI coding agents
(Anthropic's Claude and SubQ's Savant) under the author's direction. That is why the port
relies on comparison with the original programs and not on code review alone.

This is a modified version of the Mizar system. The modifications, made since 4 December
2026, are recorded in the git history.

Mizar is free software: you can redistribute it and/or modify it under the terms of the GNU
General Public License as published by the Free Software Foundation, either version 3 of the
License, or (at your option) any later version. It is distributed in the hope that it will be
useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
FITNESS FOR A PARTICULAR PURPOSE. See [LICENSE](LICENSE) for details.

The tests contain MML articles and data derived from them; see [tests/README.md](tests/README.md#test-data-from-the-mml).

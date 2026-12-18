# Installing the ready programs

This archive holds the Mizar 8.2.1 programs ported to Rust, built for Linux. The
programs are linked statically, so they run on any Linux distribution of this
architecture (no shared libraries are needed). Check the archive first:

```sh
sha256sum -c mizar-rust-*-linux.tar.gz.sha256
```

**1. Unpack and put the programs on the PATH.** `bin/` holds the programs and the
helper scripts (`mizf` and others).

```sh
tar -xzf mizar-rust-*-linux.tar.gz
mkdir -p ~/.local/bin
cp mizar-rust-*-linux/bin/* ~/.local/bin/
```

If you already have the official Mizar in `~/.local/bin`, choose another directory:
the programs have the same names.

**2. Get the library (MML 5.106).** It is part of the official Mizar package:

```sh
mkdir -p ~/mizar-package/share
curl -f -o ~/mizar-package/mizar.tar https://mizar.uwb.edu.pl/~softadm/pub/system/i386-linux/mizar-8.1.15_5.106.1517-i386-linux.tar
tar -xf ~/mizar-package/mizar.tar -C ~/mizar-package mizshare.tar.gz
tar -xzf ~/mizar-package/mizshare.tar.gz -C ~/mizar-package/share
mizar-rust-*-linux/link_mml.sh ~/mizar-package/share ~/mizfiles
```

**3. Set the environment** (add these lines to `~/.bashrc` to keep them):

```sh
export MIZFILES="$HOME/mizfiles"
export PATH="$HOME/.local/bin:$PATH"
```

**4. Check an article**, for example one of the library:

```sh
mkdir -p ~/mizar-test && cd ~/mizar-test
cp "$MIZFILES/mml/xboole_0.miz" .
mizf xboole_0.miz
```

An empty `xboole_0.err` means the article is correct. More in `README.md` and
`CHANGELOG.md`.

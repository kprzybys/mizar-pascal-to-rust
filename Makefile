# Makefile for Mizar 

# Target for installation
DESTDIR=/usr/local/bin
SYS=POSIX

# Directory for sources
MIZSRC=.

# Directories for binaries
FPCBIN=bin

# Directories for object and unit files
FPCOBJ=obj

# Cargo's output directory (cargo itself also honours CARGO_TARGET_DIR)
RUSTDIR=$(MIZSRC)/rust
RUSTTARGET = $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),$(RUSTDIR)/target)
RUSTLIB=$(RUSTTARGET)/release
CARGO = cargo build --release --locked -j 8

# Programs built from Rust (rust/mizar-kernel/src/bin) instead of their
# Pascal source; the lists name the binaries rust_bin copies to $(FPCBIN).
RUST_WSM = wsmparser msmprocessor esmprocessor
RUST_EXE = makeenv accom naccom verifier exporter transfer
RUST_TOOLS = errflag addfmsg remflags chkerr edtfile prune
RUST_REVIEW = relprem chkrprem relinfer reliters trivdemo
RUST_PARSERTOOLS = absedt chklab inacc refrem renthlab dellink unhereby
RUST_ENVTOOLS = envget irrvoc irrths tokenizer
RUST_VOCTOOLS = findvoc listvoc checkvoc
RUST_USRTOOLS = constr
RUST_R6TOOLS = replthls lisppars mglue commextr createvd msplit
# Not a program of Mizar 8.2.1: the graph of theorems (MizarArchitect)
RUST_NEW = architect
PROGRAMS = $(RUST_EXE) $(RUST_TOOLS) $(RUST_REVIEW) $(RUST_PARSERTOOLS) \
	$(RUST_ENVTOOLS) $(RUST_VOCTOOLS) $(RUST_USRTOOLS) $(RUST_R6TOOLS) $(RUST_WSM) \
	$(RUST_NEW)

.PHONY: all pgo print-programs rust rust_bin pascal-ref clean dirs install uninstall
# The default build is Rust only: it needs no fpc.
all: dirs rust rust_bin

rust:
	cd $(RUSTDIR) && $(CARGO)

rust_bin: rust
	cp $(addprefix $(RUSTLIB)/,$(PROGRAMS)) $(FPCBIN)/

# Programs about 13% faster: see tools/pgo.sh (needs llvm-profdata)
pgo: dirs
	tools/pgo.sh

print-programs:
	@echo $(PROGRAMS)

clean:
	rm -rf $(FPCBIN)/*
	cd $(RUSTDIR) && cargo clean

dirs:
	mkdir -p $(FPCBIN)

# The Pascal reference (the oracle of the golden masters) needs fpc and the
# C bridges that linked Pascal to Rust. F1b deleted the bridges from this
# tree, so it is built from the tagged commit `pascal-last` instead (the
# last commit whose full build uses Free Pascal).
PASCAL_REF_TAG ?= pascal-last
PASCAL_REF_DIR ?= work/pascal-ref
pascal-ref:
	rm -rf $(PASCAL_REF_DIR)
	mkdir -p $(PASCAL_REF_DIR)
	git archive $(PASCAL_REF_TAG) | tar -x -C $(PASCAL_REF_DIR)
	$(MAKE) -C $(PASCAL_REF_DIR) CARGO_TARGET_DIR=$(abspath $(PASCAL_REF_DIR))/rust/target

# Copies the built programs and the helper scripts; run `make` first. It does
# not build, so that `sudo make install` does not need cargo.
SCRIPTS = $(notdir $(wildcard scripts/$(SYS)/*))
install:
	@test -x $(FPCBIN)/verifier || { echo "install: run make first"; exit 1; }
	@test -n "$(DESTDIR)" || { echo "install: DESTDIR is empty"; exit 1; }
	mkdir -p "$(DESTDIR)"
	install -m 755 $(addprefix $(FPCBIN)/,$(PROGRAMS)) $(addprefix scripts/$(SYS)/,$(SCRIPTS)) "$(DESTDIR)/"

# Removes the files with the names that install writes, and nothing else.
uninstall:
	@test -n "$(DESTDIR)" || { echo "uninstall: DESTDIR is empty"; exit 1; }
	cd "$(DESTDIR)" && rm -f $(PROGRAMS) $(SCRIPTS)

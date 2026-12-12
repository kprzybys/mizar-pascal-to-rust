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

# Path to Mizar units
MIZ_UNITS =base kernel usrtools libtools addtools 

# Rust libraries linked into the Pascal units (rust/, see base/numbers.pas)
RUSTDIR=$(MIZSRC)/rust
# Cargo's output directory (cargo itself also honours CARGO_TARGET_DIR)
RUSTTARGET = $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),$(RUSTDIR)/target)
RUSTLIB=$(RUSTTARGET)/release
CARGO = cargo build --release --locked -j 8

# Compilers
FPC = fpc -Sdg -FE$(FPCBIN) -FU$(FPCOBJ) -Fl$(RUSTLIB) \
	$(addprefix -Fu$(MIZSRC)/,$(MIZ_UNITS)) 

FPCFLAGS =
#FPCFLAGS = -g -gc -gg -pg 

ADDDPR = $(wildcard $(MIZSRC)/addtools/*.dpr)

BASEDPR = $(wildcard $(MIZSRC)/base/*.dpr)

KERNELDPR = $(wildcard $(MIZSRC)/kernel/*.dpr)

LIBDPR = $(wildcard $(MIZSRC)/libtools/*.dpr)

USRDPR = $(wildcard $(MIZSRC)/usrtools/*.dpr)

# The XML processors (base/*.dpr) built from Rust (rust/mizar-kernel/src/bin)
RUST_WSM = wsmparser msmprocessor esmprocessor
BASE_EXE = $(filter-out $(addprefix $(MIZSRC)/base/,$(RUST_WSM)),$(basename $(BASEDPR)))
# Programs built from Rust (rust/mizar-kernel/src/bin) instead of their
# kernel/*.dpr; the Pascal sources stay as the reference for the tests.
RUST_EXE = makeenv accom naccom verifier exporter transfer
# The same for addtools/*.dpr (rust/mizar-tools/src/bin)
RUST_TOOLS = errflag addfmsg remflags chkerr edtfile prune
# The review tools (libtools/*.dpr, usrtools/*.dpr) built from Rust
# (rust/mizar-kernel/src/bin: they need the kernel's preparator)
RUST_REVIEW = relprem chkrprem relinfer reliters trivdemo
# The parser tools (libtools/*.dpr, usrtools/*.dpr) built from Rust
# (rust/mizar-tools/src/bin, on the Rust parser's hooks)
RUST_PARSERTOOLS = absedt chklab inacc refrem renthlab dellink unhereby
# The environment/vocabulary tools (libtools/*.dpr, usrtools/*.dpr) built
# from Rust (rust/mizar-tools/src/bin)
RUST_ENVTOOLS = envget irrvoc irrths tokenizer
# The vocabulary tools (usrtools/findvoc.dpr, usrtools/listvoc.dpr,
# libtools/checkvoc.dpr) built from Rust (rust/mizar-tools/src/bin)
RUST_VOCTOOLS = findvoc listvoc checkvoc
# The user tools (usrtools/*.dpr) built from Rust (rust/mizar-tools/src/bin)
RUST_USRTOOLS = constr
# The R6 tools built from Rust (rust/mizar-tools/src/bin): replthls
# (libtools), lisppars (usrtools), msplit/commextr/mglue (addtools),
# createvd (libtools)
RUST_R6TOOLS = replthls lisppars mglue commextr createvd msplit

ADD_EXE = $(filter-out $(addprefix $(MIZSRC)/addtools/,$(RUST_TOOLS) $(RUST_R6TOOLS)),$(basename $(ADDDPR)))

KERNEL_EXE = $(filter-out $(addprefix $(MIZSRC)/kernel/,$(RUST_EXE)),$(basename $(KERNELDPR)))
LIB_EXE = $(filter-out $(addprefix $(MIZSRC)/libtools/,$(RUST_REVIEW) $(RUST_PARSERTOOLS) $(RUST_ENVTOOLS) $(RUST_VOCTOOLS) $(RUST_R6TOOLS)),$(basename $(LIBDPR)))
USR_EXE = $(filter-out $(addprefix $(MIZSRC)/usrtools/,$(RUST_REVIEW) $(RUST_PARSERTOOLS) $(RUST_ENVTOOLS) $(RUST_VOCTOOLS) $(RUST_USRTOOLS) $(RUST_R6TOOLS)),$(basename $(USRDPR)))

.PHONY: all rust rust_bin pascal-ref
# The default build is Rust only: it needs no fpc.
all: dirs rust rust_bin

# The Pascal reference build (the oracle for the golden masters): needs fpc.
# It writes to its own bin-pascal/obj-pascal so it does not overwrite the
# Rust binaries in bin/.
pascal-ref: rust
	$(MAKE) FPCBIN=bin-pascal FPCOBJ=obj-pascal dirs fpc_base fpc_kernel fpc_add fpc_lib fpc_usr

rust:
	cd $(RUSTDIR) && $(CARGO)

rust_bin: rust
	cp $(addprefix $(RUSTLIB)/,$(RUST_EXE) $(RUST_TOOLS) $(RUST_REVIEW) $(RUST_PARSERTOOLS) $(RUST_ENVTOOLS) $(RUST_VOCTOOLS) $(RUST_USRTOOLS) $(RUST_R6TOOLS) $(RUST_WSM)) $(FPCBIN)/

clean: fpc_clean
	cd $(RUSTDIR) && cargo clean
fpc_clean: fpc_obj_clean fpc_bin_clean

dirs:
	mkdir -p $(FPCBIN) $(FPCOBJ)

fpc_base: $(addprefix $(FPCBIN)/,$(BASE_EXE))
fpc_kernel: $(addprefix $(FPCBIN)/,$(KERNEL_EXE))
fpc_add: $(addprefix $(FPCBIN)/,$(ADD_EXE))
fpc_lib: $(addprefix $(FPCBIN)/,$(LIB_EXE))
fpc_usr: $(addprefix $(FPCBIN)/,$(USR_EXE))

fpc_obj_clean:
	rm -r -f $(FPCOBJ)/*
fpc_bin_clean:
	rm -r -f $(FPCBIN)/*

# Rules for FPC
$(addprefix $(FPCBIN)/,$(BASE_EXE)): 
	$(FPC) $(FPCFLAGS) $(MIZSRC)/base/$(basename $(@F)).dpr
$(addprefix $(FPCBIN)/,$(KERNEL_EXE)): 
	$(FPC) $(FPCFLAGS) $(MIZSRC)/kernel/$(basename $(@F)).dpr
$(addprefix $(FPCBIN)/,$(ADD_EXE)): 
	$(FPC) $(FPCFLAGS) $(MIZSRC)/addtools/$(basename $(@F)).dpr
$(addprefix $(FPCBIN)/,$(filter-out $(SPECIAL_LIB),$(LIB_EXE))): 
	$(FPC) $(FPCFLAGS) $(MIZSRC)/libtools/$(basename $(@F)).dpr
$(addprefix $(FPCBIN)/,$(USR_EXE)): 
	$(FPC) $(FPCFLAGS) $(MIZSRC)/usrtools/$(basename $(@F)).dpr

install:
	cp bin/* $(DESTDIR)/
	cp scripts/$(SYS)/* $(DESTDIR)/

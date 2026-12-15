#!/usr/bin/env python3
"""Helpers of tests/envtools/prepare_inputs.sh (step R4.0 of docs/PORTING_HISTORY.md).

make_inputs.py vocs MML.VCT OUTDIR
    one <lowercase name>.voc per vocabulary of MML.VCT (its symbol lines as
    they are in mml.vct), plus the edge vocabularies and vocabulary lists
    (x_*.voc, *.VCT, *.lst; listed in OUTDIR/edge.tsv)
make_inputs.py mutate SRC.miz OUT.miz KIND
    SRC.miz with directives added after "environ" (KIND: all, voc, ths, sch,
    vth): irrelevant vocabularies/theorems/schemes for irrvoc and irrths
"""
import os
import sys


def vocs(vct, out):
    os.makedirs(out, exist_ok=True)
    data = open(vct, "rb").read()
    name, lines = None, []
    names = []

    def flush():
        if name is not None:
            with open(os.path.join(out, name.lower() + ".voc"), "wb") as f:
                f.write(b"".join(l + b"\n" for l in lines[1:]))
            names.append(name.lower())

    for l in data.split(b"\n"):
        if l.startswith(b"#"):
            flush()
            name, lines = l[1:].decode(), []
        elif name is not None and l:
            lines.append(l)
    flush()
    edge = {
        # private vocabularies for checkvoc
        "x_bad.voc": b"Oand\nR=\nO:: 30\nVx\nGa b\nKone\nL\xe9t\nM\x01ctl\nOprio 300\nOprio2 -1\nOprio3 x\nRless is_less\nRtwo a b\nVa::b\n"
                     b"  Vtrimmed  \n\nO\nX\nAfoo\nVsp ace\nO+ 64\nO- 63\nMset\nVempty\n",
        "x_empty.voc": b"",
        "x_blank.voc": b"\n\n   \n",
        "x_crlf.voc": b"Ocrlf\r\nVcr\rRlast\r\n",
        "x_mml.voc": b"Mset\nOunion\nO\\/ 62\nR=\nVempty\nGTopStruct\nU\\/\n",
        "x_noext": b"Vnoext_sym\nMset\n",
        "x_dict.voc": b"Vdict_sym\nOunion\n",
        # vocabulary lists (mml.vct format) for -f / the vct argument
        "SMALL.VCT": b"#B\nG0 K0 L0 M1 O1 R0 U0 V0 \nMfoo\nO+ 32\n#A\nG0 K0 L0 M0 O0 R1 U0 V1 \nRbar is_bar\nVbaz\n",
        "LOWER.VCT": b"#low\nG0 K0 L0 M1 O0 R0 U0 V0 \nMlow\n#UP\nG0 K0 L0 M1 O0 R0 U0 V0 \nMup\n",
        "DUP.VCT": b"#A\nG0 K0 L0 M1 O0 R0 U0 V0 \nMa\n#A\nG0 K0 L0 M1 O0 R0 U0 V0 \nMb\n",
        "SHORT.VCT": b"#A\nG0 K0 L0 M3 O0 R0 U0 V0 \nMa\n",
        "BADNUM.VCT": b"#A\nG0 K0 L0 Mx O0 R0 U0 V0 \nMa\n",
        "GARB.VCT": b"#A\nG0 K0 L0 M4 O0 R0 U0 V0 \nMa\n\nV a b\nOx y\n#B\nG0 K0 L0 M0 O0 R0 U0 V0 \n",
        "TRAIL.VCT": b"#A\nG0 K0 L0 M1 O0 R0 U0 V0 \nMa\n\n",
        "CRLF.VCT": b"#A\r\nG0 K0 L0 M1 O1 R0 U0 V0 \r\nMa\r\nO+ 10\r\n",
        "EMPTY.VCT": b"",
        "NOCNT.VCT": b"#A\n",
        "names.lst": b"  xboole_0\n\nTARSKI  \nxboole_0\nnosuch\n",
        "empty.lst": b"",
    }
    for f, b in edge.items():
        with open(os.path.join(out, f), "wb") as fh:
            fh.write(b)
    with open(os.path.join(out, "vocs.txt"), "w") as f:
        f.write("\n".join(names) + "\n")


ADD = {
    "all": b" vocabularies ANALOAF, BINOP_1;\n theorems XREAL_1;\n schemes NAT_1;\n",
    "voc": b" vocabularies ANALOAF;\n",
    "ths": b" theorems XREAL_1, SUBSET_1;\n",
    "sch": b" schemes NAT_1, XBOOLE_0;\n",
    "vth": b" vocabularies ANALOAF;\n theorems XREAL_1;\n",
}


def mutate(src, dst, kind):
    t = open(src, "rb").read()
    i = t.index(b"environ") + len(b"environ")
    j = t.index(b"\n", i) + 1
    open(dst, "wb").write(t[:j] + ADD[kind] + t[j:])


if __name__ == "__main__":
    if sys.argv[1] == "vocs":
        vocs(sys.argv[2], sys.argv[3])
    else:
        mutate(*sys.argv[2:5])

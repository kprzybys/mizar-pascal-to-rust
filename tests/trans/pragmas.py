#!/usr/bin/env python3
"""Makes INPUTS_OUT: links to every article of a prepared parser input
directory (tests/parser/run_mml.sh prepare), plus N copies of random
articles with ::$V-, ::$V+, ::$S-, ::$S+, ::$P- and ::$P+ pragma lines
inserted after `begin`, since the MML has (almost) none. The copies are
named prg_<n>_<article>. Deterministic (fixed seed).
Usage: pragmas.py INPUTS INPUTS_OUT N"""
import os
import random
import re
import sys

SEED = 20261205
PRAGMAS = ['::$V-', '::$V+', '::$S-', '::$S+', '::$P-', '::$P+']


def main():
    inputs, out, n = os.path.abspath(sys.argv[1]), sys.argv[2], int(sys.argv[3])
    os.makedirs(out)
    for f in sorted(os.listdir(inputs)):
        if f.rsplit('.', 1)[-1] in ('miz', 'dct', 'prf', 'frm'):
            os.symlink(os.path.join(inputs, f), os.path.join(out, f))
    rnd = random.Random(SEED)
    articles = sorted(f[:-4] for f in os.listdir(inputs)
                      if f.endswith('.miz') and not f.startswith('mut_'))
    for i in range(n):
        a = rnd.choice(articles)
        lines = open(os.path.join(inputs, a + '.miz'), 'rb').read().split(b'\n')
        start = next(k for k, l in enumerate(lines) if re.match(rb'\s*begin\b', l)) + 1
        for _ in range(rnd.randint(2, 6)):
            k = rnd.randint(start, len(lines))
            lines.insert(k, rnd.choice(PRAGMAS).encode())
        name = f'prg_{i:03d}_{a}'
        open(os.path.join(out, name + '.miz'), 'wb').write(b'\n'.join(lines))
        for e in ('dct', 'prf', 'frm'):
            os.symlink(os.path.join(inputs, f'{a}.{e}'), os.path.join(out, f'{name}.{e}'))
    print(f'linked {len(os.listdir(out)) - 4 * n} files, added {n} articles with pragmas')


if __name__ == '__main__':
    main()

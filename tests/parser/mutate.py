#!/usr/bin/env python3
"""Adds N mutated articles to a prepared parser input directory: each is a
random prepared article with 1 to 3 edits after its first `begin`: a
whitespace-separated word deleted, or a word of the same article inserted.
The environment (and so .dct, .prf, .frm) is unchanged, so the copies are
named mut_<n>_<article> with the original's environment files.
Deterministic (fixed seed).
Usage: mutate.py INPUTS N"""
import os
import random
import re
import shutil
import sys

SEED = 20261205


def main():
    inputs, n = sys.argv[1], int(sys.argv[2])
    rnd = random.Random(SEED)
    articles = sorted(f[:-4] for f in os.listdir(inputs)
                      if f.endswith('.miz') and not f.startswith('mut_'))
    for i in range(n):
        a = rnd.choice(articles)
        text = open(os.path.join(inputs, a + '.miz'), 'rb').read()
        m = re.search(rb'\bbegin\b', text)
        head, body = text[:m.end()], text[m.end():]
        # words with their offsets, comments excluded
        words = [w for w in re.finditer(rb'[^\s]+', body)
                 if not body[:w.start()].rsplit(b'\n', 1)[-1].lstrip().startswith(b'::')
                 and b'::' not in body[body.rfind(b'\n', 0, w.start()) + 1:w.start()]]
        edits = sorted(rnd.sample(words, min(len(words), rnd.randint(1, 3))),
                       key=lambda w: w.start(), reverse=True)
        for w in edits:
            if rnd.random() < 0.5:
                body = body[:w.start()] + body[w.end():]
            else:
                ins = rnd.choice(words).group()
                body = body[:w.start()] + ins + b' ' + body[w.start():]
        name = f'mut_{i:03d}_{a}'
        open(os.path.join(inputs, name + '.miz'), 'wb').write(head + body)
        for e in ('dct', 'prf', 'frm'):
            shutil.copy(os.path.join(inputs, f'{a}.{e}'), os.path.join(inputs, f'{name}.{e}'))
    print(f'mutated {n} articles')


if __name__ == '__main__':
    main()

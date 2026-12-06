#!/usr/bin/env python3
"""Adds N articles with a mutated environ section to an accommodator input
directory: each is a random MML article of INPUTS with 1 to 3 edits between
`environ` and the first `begin` (the article body is kept): a name deleted,
duplicated, moved to another directive, lowercased, made longer than 8
characters, replaced by an unknown name or by another MML article; a whole
directive deleted or duplicated; a `;` or `,` deleted; a stray word
inserted; the names of a directive reversed. The copies are named
env_<n>_<article>. Deterministic (fixed seed).
Usage: mutate_env.py INPUTS N"""
import os
import random
import re
import sys

SEED = 20261206
DIRECTIVES = (b'vocabularies', b'notations', b'constructors', b'registrations',
              b'definitions', b'equalities', b'expansions', b'theorems',
              b'schemes', b'requirements')


def strip_comments(env):
    """The environ text with comments blanked (offsets kept)."""
    return re.sub(rb'::[^\n]*', lambda m: b' ' * len(m.group()), env)


def directives(env):
    """(keyword, start, end, [(name, start, end)]) of each directive."""
    clean = strip_comments(env)
    out = []
    for m in re.finditer(rb'\b(' + b'|'.join(DIRECTIVES) + rb')\b([^;]*);', clean):
        names = [(n.group(), m.start(2) + n.start(), m.start(2) + n.end())
                 for n in re.finditer(rb'[A-Za-z0-9_]+', m.group(2))]
        out.append((m.group(1), m.start(), m.end(), names))
    return out


def mutate(env, rnd, mml):
    ds = directives(env)
    ds_names = [d for d in ds if d[3]]
    kind = rnd.choice(['delete', 'dup', 'move', 'lower', 'long', 'unknown',
                       'other', 'deldir', 'dupdir', 'punct', 'stray', 'reverse'])
    if not ds_names:
        kind = 'stray'
    d = rnd.choice(ds_names) if ds_names else None
    n = rnd.choice(d[3]) if d else None
    if kind == 'delete':
        return env[:n[1]] + env[n[2]:]
    if kind == 'dup':
        return env[:n[2]] + b', ' + n[0] + env[n[2]:]
    if kind == 'move':
        # append the name to another directive (before its `;`), then
        # delete it where it was: the later offset is edited first
        d2 = rnd.choice(ds)
        ins = d2[2] - 1
        if ins > n[1]:
            env = env[:ins] + b', ' + n[0] + env[ins:]
            return env[:n[1]] + env[n[2]:]
        env = env[:n[1]] + env[n[2]:]
        return env[:ins] + b', ' + n[0] + env[ins:]
    if kind == 'lower':
        return env[:n[1]] + n[0].lower() + env[n[2]:]
    if kind == 'long':
        return env[:n[1]] + n[0] + b'ABCDEFGH' + env[n[2]:]
    if kind == 'unknown':
        return env[:n[1]] + b'ZQX%d' % rnd.randint(0, 99) + env[n[2]:]
    if kind == 'other':
        return env[:n[1]] + rnd.choice(mml).upper().encode() + env[n[2]:]
    if kind == 'deldir':
        d = rnd.choice(ds)
        return env[:d[1]] + env[d[2]:]
    if kind == 'dupdir':
        d = rnd.choice(ds)
        return env[:d[2]] + b'\n ' + env[d[1]:d[2]] + env[d[2]:]
    if kind == 'punct':
        clean = strip_comments(env)
        ps = [m.start() for m in re.finditer(rb'[;,]', clean)]
        p = rnd.choice(ps)
        return env[:p] + env[p + 1:]
    if kind == 'stray':
        clean = strip_comments(env)
        ws = [m.start() for m in re.finditer(rb'\s', clean)]
        p = rnd.choice(ws)
        word = rnd.choice([b'of', b'environ', b'theorems', b'XBOOLE_0', b'(', b'1'])
        return env[:p] + b' ' + word + b' ' + env[p:]
    # reverse
    if len(d[3]) < 2:
        return env[:n[1]] + env[n[2]:]
    names = b', '.join(x[0] for x in reversed(d[3]))
    return env[:d[3][0][1]] + names + env[d[3][-1][2]:]


def main():
    inputs, n = sys.argv[1], int(sys.argv[2])
    rnd = random.Random(SEED)
    articles = sorted(f[:-4] for f in os.listdir(inputs)
                      if f.endswith('.miz') and '_' not in f[:4])
    mml = sorted(a for a in articles)
    made = 0
    for i in range(n):
        a = rnd.choice(articles)
        text = open(os.path.join(inputs, a + '.miz'), 'rb').read()
        clean = strip_comments(text)
        e = re.search(rb'\benviron\b', clean)
        b = re.search(rb'\bbegin\b', clean[e.end():])
        if not e or not b:
            continue
        head, env, body = text[:e.end()], text[e.end():e.end() + b.start()], text[e.end() + b.start():]
        for _ in range(rnd.randint(1, 3)):
            env = mutate(env, rnd, mml)
        name = f'env_{i:03d}_{a}'
        with open(os.path.join(inputs, name + '.miz'), 'wb') as f:
            f.write(head + env + body)
        made += 1
    print(f'mutated {made} articles')


if __name__ == '__main__':
    main()

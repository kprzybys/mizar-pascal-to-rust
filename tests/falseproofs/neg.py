#!/usr/bin/env python3
"""Negate justified steps of library articles; report those still accepted.

See NEG.md.  Usage:
  neg.py [-j N] [-o OUTDIR] [--bin DIR] [--mizfiles DIR] [--keep] [ARTICLE ...]
  neg.py --dump ARTICLE GROUP     print one mutated copy
  neg.py --summary                totals over OUTDIR/res/*.json
"""
import argparse, bisect, collections, concurrent.futures as cf
import json, os, re, shutil, subprocess, sys, time

HOME = os.path.expanduser('~')
HERE = os.path.dirname(os.path.abspath(__file__))
WORD = re.compile(r"[A-Za-z0-9_']+")
LABEL = re.compile(r"([A-Za-z0-9_']+)\s*:(?![=:\]>/-])")
REF = re.compile(r"^(?:[A-Za-z0-9_']+|[A-Z0-9_]+\s*:\s*(?:def\s+|sch\s+)?\d+"
                 r"|(?:def\s+)?\d+)$")
SPLIT = {'proof', 'now', 'hereby', 'begin'}       # a new item starts after it
OPEN = {'proof', 'now', 'hereby', 'suppose', 'case', 'definition',
        'registration', 'notation'}
# never inside an eligible segment
BAD = set('''proof now hereby let assume thus hence take consider reconsider
given per cases suppose case theorem definition scheme registration notation
deffunc defpred end reserve from thesis begin environ provided means equals
func pred attr mode struct cluster redefine synonym antonym existence
uniqueness coherence correctness compatibility consistency reducibility
reduce identify commutativity associativity idempotence involutiveness
projectivity reflexivity irreflexivity symmetry asymmetry connectedness
abstractness sethood transitivity canceled exemplification
contradiction when otherwise if'''.split())
BADFIRST = {'set', 'then', 'if', 'and', 'or', 'implies', 'iff', 'such', 'by'}
# codes that say "this step was checked and not accepted"
INFER = {1, 4, 8, 9}
RUN_LIMIT, PLAIN_LIMIT = 300, 120


class Step:
    __slots__ = ('i', 'start', 'end', 'f0', 'f1', 'then', 'label', 'refs',
                 'prev', 'color', 'text')


def blank_comments(t):
    """Comments become spaces, so that offsets stay the same."""
    return re.sub(r'::[^\n]*', lambda m: ' ' * len(m.group()), t)


def segments(code):
    """(start, end) of items: split at ';' and after proof/now/begin."""
    # ';' inside the symbols \; ";" ';' [;] [;]( <; ;> does not end an item
    code = re.sub(r"(?<=[\"'\[]);(?=[\"'\]])|(?<=[\\<]);|;(?=>)", ',', code)
    m = re.search(r'(?<![\w\'])begin(?![\w\'])', code)
    if not m:
        return
    pos = m.end()
    for m in re.compile(r";|(?<![\w'])(?:proof|now|hereby|begin)(?![\w'])"
                        ).finditer(code, pos):
        yield pos, m.end()
        pos = m.end()


def parse(text):
    """Eligible steps with the indices of eligible steps they use."""
    code = blank_comments(text)
    steps, scopes, prev = [], [{}], None
    for s, e in segments(code):
        raw = code[s:e]
        lead = len(raw) - len(raw.lstrip())
        s += lead
        raw = code[s:e]
        words = WORD.findall(raw)
        if not words:
            prev = None
            continue
        opener = words[-1] if not raw.endswith(';') else None
        st = eligible(raw, s, e) if opener is None else None
        # labels and scopes
        lab = LABEL.match(raw[4:].lstrip() if words[0] == 'then' else raw)
        if st:
            st.i = len(steps)
            st.refs = {scopes_get(scopes, r) for r in st.refs} - {None}
            if st.then and prev is not None:
                st.refs.add(prev)
            steps.append(st)
            if st.label:
                scopes[-1][st.label] = st.i
            prev = st.i
            continue
        prev = None
        if words[0] == 'end':
            if len(scopes) > 1:
                scopes.pop()
            continue
        for m in LABEL.finditer(raw):           # any other label hides
            scopes[-1][m.group(1)] = None
        if opener in OPEN:
            scopes.append({})
        elif words[0] in ('suppose', 'case', 'definition', 'registration',
                          'notation'):
            scopes.append({k: None for k in LABEL.findall(raw)})
    return steps


def scopes_get(scopes, r):
    for d in reversed(scopes):
        if r in d:
            return d[r]
    return None


def eligible(raw, s, e):
    if '.=' in raw:
        return None
    body, off, then = raw[:-1], 0, False
    m = re.match(r'then\s+', body)
    if m:
        then, off = True, m.end()
    label = None
    m = LABEL.match(body, off)
    if m:
        label = m.group(1)
        off = m.end()
        off += len(body[off:]) - len(body[off:].lstrip())
    words = WORD.findall(body, off)
    if not words or words[0] in BADFIRST or BAD & set(words):
        return None
    bys = list(re.finditer(r"(?<=\s)by(?=\s)", body))
    if len(bys) != 1 or words.count('by') != 1:
        return None
    f1 = len(body[:bys[0].start()].rstrip())
    if f1 <= off:
        return None
    items = [x.strip() for x in body[bys[0].end():].split(',')]
    if not all(REF.match(x) for x in items):
        return None
    st = Step()
    st.start, st.end, st.f0, st.f1 = s, e - 1, s + off, s + f1
    st.then, st.label = then, label
    st.refs = {x for x in items if re.fullmatch(r"[\w']+", x)
               and not x.isdigit()}
    st.text = ' '.join(raw.split())
    return st


def colour(steps):
    for st in steps:
        used = {steps[r].color for r in st.refs}
        c = 0
        while c in used:
            c += 1
        st.color = c
    return 1 + max((s.color for s in steps), default=-1)


def mutate(text, steps, mode):
    """The mutated text and [(step, first offset, offset of ';')]."""
    out, spans, pos, n = [], [], 0, 0
    for st in steps:
        for a, b, piece in edits(st, mode):
            if a <= st.f0:
                begin = n + (st.start - pos)
            out += [text[pos:a], piece]
            n += a - pos + len(piece)
            pos = b
        spans.append((st, begin, n + st.end - pos))
    out.append(text[pos:])
    return ''.join(out), spans


def edits(st, mode):
    if mode == 'neg':
        return [(st.f0, st.f0, '\nnot (\n'), (st.f1, st.f1, '\n) ')]
    if mode == 'bare':                  # no premises at all
        head = f'{st.label}:' if st.label else ''
        return [(st.start, st.f0, head + '\nnot (\n'), (st.f1, st.end, '\n)')]
    return [(st.f0, st.f1, '\ncontradiction\n')]


def run(ctx, wd, art, text):
    """[(line, col, code)] or a string that says why the run is bad."""
    shutil.rmtree(wd, ignore_errors=True)
    os.makedirs(wd)
    with open(f'{wd}/{art}.miz', 'w', encoding='latin-1', newline='') as f:
        f.write(text)
    env = dict(os.environ, LC_ALL='C', MIZFILES=ctx.mizfiles, TMPDIR=wd)
    try:
        for cmd in (['makeenv', art], ['verifier', '-q', art]):
            p = subprocess.run(['nice', '-n', '19', f'{ctx.bin}/{cmd[0]}']
                               + cmd[1:], cwd=wd, env=env,
                               stdin=subprocess.DEVNULL, text=True,
                               stdout=subprocess.PIPE, errors='replace',
                               stderr=subprocess.STDOUT, timeout=RUN_LIMIT)
            if p.returncode not in (0, 1):
                return f'{cmd[0]} exit {p.returncode}'
        with open(f'{wd}/{art}.err') as f:
            errs = [tuple(map(int, ln.split()[:3])) for ln in f if ln.strip()]
        m = re.search(r'Checker\s*\[\s*(\d+)', p.stdout)
        if not m or 'Time of mizaring' not in p.stdout:
            return 'checker did not finish: %r' % errs[:3]
        return errs
    except subprocess.TimeoutExpired:
        return 'timeout'
    finally:
        if not ctx.keep:
            shutil.rmtree(wd, ignore_errors=True)


def judge(text, spans, errs):
    """{step index: 'accepted' | 'rejected' | 'odd'}, codes outside spans."""
    starts = [0] + [m.end() for m in re.finditer('\n', text)]
    at = [starts[ln - 1] + col - 1 for ln, col, _ in errs]
    begins = [b for _, b, _ in spans]
    inside, outside = collections.defaultdict(set), collections.Counter()
    for off, (_, _, code) in zip(at, errs):
        k = bisect.bisect_right(begins, off) - 1
        if k >= 0 and off <= spans[k][2]:
            inside[k].add(code)
        else:
            outside[code] += 1
    res = {}
    for k, (st, _, _) in enumerate(spans):
        c = inside.get(k)
        res[st.i] = ('accepted' if not c else
                     'odd' if c - INFER else 'rejected')
    return res, outside, {spans[k][0].i: sorted(c)
                          for k, c in inside.items() if c - INFER}


def group_run(ctx, wd, art, text, steps, mode, out):
    """Verdicts for one copy; steps with other errors are taken out once."""
    verdict, todo = {}, steps
    for attempt in range(3):
        if not todo:
            return verdict
        mt, spans = mutate(text, todo, mode)
        errs = run(ctx, wd, art, mt)
        out['runs'] += 1
        if isinstance(errs, str):
            out['broken'].append([mode, len(todo), errs])
            return verdict
        res, outside, odd = judge(mt, spans, errs)
        if not odd:
            for c, n in outside.items():
                out['outside'][str(c)] = out['outside'].get(str(c), 0) + n
            verdict.update(res)
            return verdict
        for i, c in odd.items():
            verdict[i] = 'odd'
            out['odd'].append([i, mode, c])
        todo = [s for s in todo if s.i not in odd]
    out['broken'].append([mode, len(todo), 'odd errors remain'])
    return verdict


def article(ctx, art):
    t0 = time.time()
    path = f'{ctx.mizfiles}/mml/{art}.miz'
    with open(path, encoding='latin-1', newline='') as f:
        text = f.read()
    wd = f'{ctx.out}/tmp/{art}'
    out = dict(article=art, status='ok', runs=0, steps=0, groups=0, broken=[],
               odd=[], outside={}, negated=0, rejected=0, accepted=0,
               inconsistent=0, unconfirmed=0, unresolved=0, candidates=[])
    plain = run(ctx, wd, art, text)
    out['plain_s'] = round(time.time() - t0, 2)
    if plain != [] or out['plain_s'] > PLAIN_LIMIT:
        out['status'] = 'skipped: plain run ' + (
            'slow' if plain == [] else str(plain)[:80])
        return out
    steps = parse(text)
    out['steps'], out['groups'] = len(steps), colour(steps)
    accepted, lines = [], text.split('\n')
    for c in range(out['groups']):
        grp = [s for s in steps if s.color == c]
        v = group_run(ctx, wd, art, text, grp, 'neg', out)
        out['negated'] += sum(x != 'odd' for x in v.values())
        out['rejected'] += sum(x == 'rejected' for x in v.values())
        acc = [s for s in grp if v.get(s.i) == 'accepted']
        out['accepted'] += len(acc)
        w = group_run(ctx, wd, art, text, acc, 'contra', out) if acc else {}
        for s in acc:
            if w.get(s.i) == 'accepted':
                out['inconsistent'] += 1
                accepted.append((s, 'accepted'))
            elif w.get(s.i) != 'rejected':
                out['unresolved'] += 1
                accepted.append((s, 'unresolved'))
            else:
                accepted.append((s, 'rejected'))
    for s, contra in accepted:          # once more, alone in the article
        alone = group_run(ctx, wd, art, text, [s], 'neg', out).get(s.i)
        if alone != 'accepted':
            out['unconfirmed'] += 1
        bare = group_run(ctx, wd, art, text, [s], 'bare', out).get(s.i)
        kind = ('unconfirmed' if alone != 'accepted' else
                'inconsistent' if contra == 'accepted' else
                'self-refuting' if bare == 'accepted' else 'left')
        ln = text.count('\n', 0, s.start) + 1
        out['candidates'].append(dict(
            article=art, line=ln, kind=kind, text=s.text,
            negated_alone=alone, contradiction=contra, no_premises=bare,
            context=lines[max(0, ln - 13):ln + 8]))
    out['seconds'] = round(time.time() - t0, 1)
    return out


def job(a):
    ctx, art = a
    try:
        r = article(ctx, art)
    except Exception as e:
        r = dict(article=art, status=f'tool error: {type(e).__name__}: {e}')
    with open(f'{ctx.out}/res/{art}.json.tmp', 'w') as f:
        json.dump(r, f, indent=1)
    os.replace(f'{ctx.out}/res/{art}.json.tmp', f'{ctx.out}/res/{art}.json')
    return r


def summary(ctx):
    tot, status = collections.Counter(), collections.Counter()
    outside, broken, odd, cands = collections.Counter(), [], [], []
    for fn in sorted(os.listdir(f'{ctx.out}/res')):
        if not fn.endswith('.json'):
            continue
        r = json.load(open(f'{ctx.out}/res/{fn}'))
        status[r['status'][:40]] += 1
        for k, v in r.items():
            if isinstance(v, (int, float)):
                tot[k] += v
        outside.update(r.get('outside', {}))
        broken += [[r['article']] + b for b in r.get('broken', [])]
        odd += [[r['article']] + b for b in r.get('odd', [])]
        cands += r.get('candidates', [])
    print('articles', dict(status))
    print('totals', {k: round(v) for k, v in tot.items()})
    print('codes outside the negated steps', dict(outside.most_common()))
    print('broken copies', len(broken),
          'with steps:', sum(b[2] for b in broken))
    print('odd steps', len(odd),
          collections.Counter(str(o[3]) for o in odd).most_common(8))
    print('accepted negations by kind',
          dict(collections.Counter(c['kind'] for c in cands)))
    with open(f'{ctx.out}/candidates.json', 'w') as f:
        json.dump(cands, f, indent=1)
    with open(f'{ctx.out}/broken.json', 'w') as f:
        json.dump(dict(broken=broken, odd=odd), f)


def main():
    p = argparse.ArgumentParser()
    p.add_argument('-j', type=int, default=12)
    p.add_argument('-o', dest='out', default=f'{HOME}/p2r-falseproofs/neg')
    p.add_argument('--bin', default=f'{HERE}/../../rust/target/release')
    p.add_argument('--mizfiles', default=f'{HOME}/p2r-maxrun/newlib')
    p.add_argument('--keep', action='store_true')
    p.add_argument('--redo', action='store_true')
    p.add_argument('--summary', action='store_true')
    p.add_argument('--dump', nargs=2)
    p.add_argument('articles', nargs='*')
    ctx = p.parse_args()
    ctx.bin = os.path.abspath(ctx.bin)
    os.makedirs(f'{ctx.out}/res', exist_ok=True)
    os.makedirs(f'{ctx.out}/tmp', exist_ok=True)
    if ctx.dump:
        text = open(f'{ctx.mizfiles}/mml/{ctx.dump[0]}.miz',
                    encoding='latin-1', newline='').read()
        steps = parse(text)
        colour(steps)
        sys.stdout.write(mutate(text, [s for s in steps if s.color
                                       == int(ctx.dump[1])], 'neg')[0])
        return
    if not ctx.summary:
        size = {f[:-4]: os.path.getsize(f'{ctx.mizfiles}/mml/{f}')
                for f in os.listdir(f'{ctx.mizfiles}/mml')
                if f.endswith('.miz')}
        arts = ctx.articles or sorted(size, key=size.get)
        if not ctx.redo:
            arts = [a for a in arts
                    if not os.path.exists(f'{ctx.out}/res/{a}.json')]
        with cf.ProcessPoolExecutor(ctx.j) as ex:
            for n, r in enumerate(ex.map(job, [(ctx, a) for a in arts]), 1):
                print(n, len(arts), r['article'], r['status'], r.get('steps'),
                      r.get('groups'), r.get('accepted'), r.get('inconsistent'),
                      sum(c['kind'] == 'left' for c in r.get('candidates', [])),
                      len(r.get('broken', [])),
                      r.get('seconds'), flush=True)
    summary(ctx)


if __name__ == '__main__':
    main()

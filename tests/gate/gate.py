"""Planning and comparisons of the acceptance gate (tests/gate/gate.sh).

Run with `uv run --no-project python gate.py COMMAND ...`; standard library only.

Commands:
  plan OUT MODE          writes OUT/plan.tsv and OUT/parts/<step>.txt
  finalize OUT           compares the results with the v1.0.0 baseline,
                         writes OUT/report.txt and OUT/receipt.json; exit
                         status 0 if the candidate passes every class

Environment (set by gate.sh): ROOT, MIZFILES, GATE_JOBS, GATE_SCALE,
GATE_VER_BASE, GATE_CHK_BASE, GATE_REL_BASE, GATE_CACHE, CAND_SHARDS
(1 if the candidate's chktest and relprem take CHKTEST_SHARD and
RELPREM_SHARD), GATE_SPEED_MAX_REGRESS, GATE_SPEED_MIN_GAIN.
"""
import collections
import hashlib
import heapq
import json
import math
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PART_LIMIT = 230  # simulated seconds per part (the part's timeout is 295 s)
SHARD_TARGET = 60  # estimated seconds per shard (a loaded host takes 3-4 times longer)
ITEM_LIMIT = 250  # an unsharded item estimated above this is not run


def env(name, default=None):
    v = os.environ.get(name, default)
    if v is None:
        sys.exit(f"gate.py: {name} is not set")
    return v


def read_list(path):
    out = []
    with open(path) as f:
        for line in f:
            line = line.split("#", 1)[0].strip()
            if line:
                out.append(line)
    return out


def weights():
    w = {}
    with open(os.path.join(HERE, "weights.tsv")) as f:
        for line in f:
            if line.startswith("#"):
                continue
            a, v, c, r = line.rstrip("\n").split("\t")
            w[a] = (float(v), float(c), float(r))
    return w


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


# ---------------------------------------------------------------- planning

def shard_items(kind, arts, est_of, front_of, shards_ok):
    """[(kind, article, k, n, est)]; long articles split into n shards
    when the candidate supports it, else run whole (or skipped when too long:
    est -1)."""
    items = []
    for a in arts:
        est, front = est_of(a), front_of(a)
        n = 1
        if est > SHARD_TARGET and shards_ok:
            per = max(SHARD_TARGET - front, 15.0)
            n = max(1, math.ceil((est - front) / per))
        for k in range(n):
            e = front + (est - front) / n if n > 1 else est
            items.append((kind, a, k, n, e))
    return items


def pack(items, jobs, scale):
    """Parts: lists of items whose simulated list scheduling on `jobs`
    processes ends within PART_LIMIT seconds (items in descending order)."""
    parts = []
    cur, heap = [], [0.0] * jobs
    for it in sorted(items, key=lambda i: -i[4]):
        e = it[4] * scale
        t = heap[0] + e
        if cur and t > PART_LIMIT:
            parts.append(cur)
            cur, heap = [], [0.0] * jobs
            t = e
        heapq.heapreplace(heap, t)
        cur.append(it)
    if cur:
        parts.append(cur)
    return parts


def rel_base_for(a):
    """'ext' if the external baseline run has relprem results for a,
    'cache' if the gate's own baseline cache has them, else None."""
    base = os.environ.get("GATE_REL_BASE", "")
    if base and os.path.exists(os.path.join(base, "res", a + ".tsv")):
        f = open(os.path.join(base, "res", a + ".tsv")).read().split("\t")
        if f[1] == "0" and f[3] in ("0", "1"):
            return "ext"
    r = read_text(os.path.join(env("GATE_CACHE"), "relbase", "res", a + ".0of1.tsv"))
    if r and r.split("\t")[4] == "0" and r.split("\t")[5] in ("0", "1"):
        return "cache"
    return None


def plan(out, mode):
    w = weights()
    jobs = int(env("GATE_JOBS"))
    scale = float(env("GATE_SCALE"))
    shards_ok = env("CAND_SHARDS") == "1"
    mfiles = env("MIZFILES")
    if mode == "quick":
        ver = read_list(os.path.join(HERE, "quick_verifier.txt"))
        chk = read_list(os.path.join(HERE, "quick_chktest.txt"))
        rel = read_list(os.path.join(HERE, "quick_relprem.txt"))
        spd = read_list(os.path.join(HERE, "quick_speed.txt"))
    else:
        lar = [a for a in read_list(os.path.join(mfiles, "mml.lar"))
               if os.path.exists(os.path.join(mfiles, "mml", a + ".miz"))]
        excl = set(read_list(os.path.join(env("ROOT"), "tests/mml/chktest_exclude.txt")))
        ver = lar
        chk = [a for a in lar if a not in excl]
        rel = lar
        spd = read_list(os.path.join(HERE, "speed.txt"))
    dflt = (5.0, 30.0, 35.0)
    V = lambda a: w.get(a, dflt)[0]
    steps = []  # (step, class, est, items)

    vitems = [("ver", a, 0, 1, V(a)) for a in ver]
    citems = shard_items("chk", chk, lambda a: w.get(a, dflt)[1], V, shards_ok)
    ritems = shard_items("rel", rel, lambda a: w.get(a, dflt)[2], V, shards_ok)
    # baseline fill-in: relprem with the v1.0.0 programs where no baseline
    # exists; they cannot be split, so long ones stay without a baseline
    bitems = [("relbase", a, 0, 1, w.get(a, dflt)[2]) for a in rel
              if rel_base_for(a) is None and w.get(a, dflt)[2] * scale <= ITEM_LIMIT]
    too_long = [it for it in citems + ritems if it[3] == 1 and it[4] * scale > ITEM_LIMIT]
    citems = [it for it in citems if it not in too_long]
    ritems = [it for it in ritems if it not in too_long]

    for cls, prefix, items in (("4", "relbase", bitems), ("2", "ver", vitems),
                               ("3", "chk", citems), ("4", "rel", ritems)):
        for i, p in enumerate(pack(items, jobs, scale)):
            steps.append((f"{prefix}-{i + 1:02d}", cls, p))
    # speed: articles in groups of the number of pinned cores
    ncores = len(cores())
    for i in range(0, len(spd), ncores):
        group = spd[i:i + ncores]
        steps.append((f"spd-{i // ncores + 1:02d}", "5",
                      [("spd", a, 0, 1, 6 * V(a)) for a in group]))

    os.makedirs(os.path.join(out, "parts"), exist_ok=True)
    with open(os.path.join(out, "plan.tsv"), "w") as f:
        f.write("step\tclass\titems\test_seconds\n")
        for t in level1_tests():
            f.write(f"l1-{t}\t1\t0\t{150 if t == 'minimml' else 40}\n")
        for step, cls, items in steps:
            if step.startswith("spd"):
                est = max(i[4] for i in items)
            else:
                heap = [0.0] * jobs
                for it in sorted(items, key=lambda i: -i[4]):
                    heapq.heapreplace(heap, heap[0] + it[4] * scale)
                est = max(heap)
            f.write(f"{step}\t{cls}\t{len(items)}\t{est:.0f}\n")
            with open(os.path.join(out, "parts", step + ".txt"), "w") as g:
                for kind, a, k, n, e in items:
                    g.write(f"{kind} {a} {k} {n}\n")
    with open(os.path.join(out, "not_run.txt"), "w") as f:
        for kind, a, k, n, e in too_long:
            f.write(f"{kind} {a} estimated {e * scale:.0f} s, cannot be split "
                    f"(the candidate has no {kind.upper()}_SHARD)\n")
    print(f"plan: {len(steps)} steps, {len(vitems)} verifier, {len(citems)} chktest, "
          f"{len(ritems)} relprem items, {len(bitems)} relprem baseline items, "
          f"{len(too_long)} too long to run")


def level1_tests():
    """The names of the tests of ./test.sh, one class-1 step each."""
    r = subprocess.run(["sh", os.path.join(env("ROOT"), "test.sh")], env=dict(os.environ, TEST_LIST="1"),
                       capture_output=True, text=True, check=True)
    return r.stdout.split()


TIMEOUT_RC = ("124", "137")  # timeout(1): TERM sent; KILL sent after -k


def timed_out(r):
    return r[4] in TIMEOUT_RC or r[5] in TIMEOUT_RC


def cores():
    spec = env("GATE_SPEED_CORES")
    out = []
    for p in spec.split(","):
        if "-" in p:
            x, y = p.split("-")
            out.extend(range(int(x), int(y) + 1))
        else:
            out.append(int(p))
    return out


# ---------------------------------------------------------------- results

def load_res(d):
    """{(article, k, n): [fields]} from d/res/*.tsv (kind a k n me rc errs secs)."""
    res = {}
    rd = os.path.join(d, "res")
    if not os.path.isdir(rd):
        return res
    for name in os.listdir(rd):
        with open(os.path.join(rd, name)) as f:
            for line in f:
                p = line.rstrip("\n").split("\t")
                res[(p[1], int(p[2]), int(p[3]))] = p
    return res


def planned(out, kind):
    items = collections.defaultdict(set)
    pd = os.path.join(out, "parts")
    for name in sorted(os.listdir(pd)):
        with open(os.path.join(pd, name)) as f:
            for line in f:
                k, a, s, n = line.split()
                if k == kind:
                    items[a].add((int(s), int(n)))
    return items


def load_chk_lines(lines):
    records, seen = {}, collections.Counter()
    for line in lines:
        pos, kind, idx, verdict = line.split()
        key = (pos, kind, idx)
        seen[key] += 1
        records[key + (seen[key],)] = verdict
    return records


def read_text(path):
    try:
        with open(path, encoding="latin-1") as f:
            return f.read()
    except FileNotFoundError:
        return None


def reviewed():
    """Strengthenings accepted after review: {(class, article, key)}."""
    ok = set()
    path = os.path.join(HERE, "reviewed.tsv")
    if os.path.exists(path):
        with open(path) as f:
            for line in f:
                if line.startswith("#") or not line.strip():
                    continue
                p = line.rstrip("\n").split("\t")
                ok.add((p[0], p[1], p[2]))
    return ok


def class_verifier(out, rep):
    arts = planned(out, "ver")
    res = load_res(os.path.join(out, "ver"))
    base = os.environ.get("GATE_VER_BASE", "")
    c = collections.Counter(articles=len(arts))
    for a in sorted(arts):
        r = res.get((a, 0, 1))
        if r is None:
            c["missing"] += 1
            rep.append(f"VER MISSING {a}")
            continue
        _, _, _, _, me, ve, errs, _ = r
        if timed_out(r):
            c["timeouts"] += 1
            rep.append(f"VER TIMEOUT {a}")
            continue
        if (me, ve, errs) != ("0", "0", "0"):
            c["failed"] += 1
            rep.append(f"VER FAILED {a}: makeenv {me}, verifier {ve}, .err lines {errs}")
            continue
        c["ok"] += 1
        bs = os.path.join(base, "sums", a + ".sha256")
        if base and os.path.exists(bs):
            if read_text(bs) != read_text(os.path.join(out, "ver", "sums", a + ".sha256")):
                c["outputs_differ_from_base"] += 1
                rep.append(f"VER OUTPUT FILES DIFFER FROM BASE (information) {a}")
        else:
            c["no_base_sums"] += 1
    passed = c["articles"] > 0 and not c["failed"]
    return dict(c), passed


def class_chktest(out, rep, ok_list):
    arts = planned(out, "chk")
    res = load_res(os.path.join(out, "chk"))
    base = env("GATE_CHK_BASE")
    bres = {}
    with open(os.path.join(base, "results.tsv")) as f:
        for line in f:
            p = line.rstrip("\n").split("\t")
            bres[p[0]] = p
    c = collections.Counter(articles=len(arts))
    strong, weak = [], []
    for a in sorted(arts):
        shards = sorted(arts[a])
        rs = [res.get((a, k, n)) for k, n in shards]
        if any(r is None for r in rs):
            c["incomplete"] += 1
            rep.append(f"CHK MISSING {a}: {sum(r is None for r in rs)} of {len(rs)} runs")
            continue
        if any(timed_out(r) for r in rs):
            c["timeouts"] += 1
            rep.append(f"CHK TIMEOUT {a}")
            continue
        b = bres.get(a)
        if b is None:
            c["no_base"] += 1
            rep.append(f"CHK NO BASELINE {a}")
            continue
        if any((r[4], r[5]) != (b[1], b[2]) for r in rs):
            c["exit_codes_differ"] += 1
            rep.append(f"CHK EXIT CODES DIFFER {a}: base {b[1:3]}, new {[r[4:6] for r in rs]}")
        lines = []
        for k, n in shards:
            t = read_text(os.path.join(out, "chk", "keep", f"{a}.{k}of{n}.chk"))
            lines.extend((t or "").splitlines())
        cn = load_chk_lines(lines)
        cb = load_chk_lines((read_text(os.path.join(base, "keep", a + ".chk")) or "").splitlines())
        eb = read_text(os.path.join(base, "keep", a + ".err"))
        en = read_text(os.path.join(out, "chk", "keep", f"{a}.{shards[0][0]}of{shards[0][1]}.err"))
        if (eb or "") != (en or ""):
            c["err_files_differ"] += 1
            rep.append(f"CHK .err DIFFERS {a}")
        c["records"] += len(cn)
        c["base_records"] += len(cb)
        for k, v in cn.items():
            if k[1] in ("NONIDEMP", "STATELEAK"):
                c["self_checks"] += 1
                rep.append(f"CHK SELF-CHECK {k[1]} {a} {k[0]} {v}")
        for k in cb.keys() | cn.keys():
            if k[1] in ("NONIDEMP", "STATELEAK"):
                continue
            vb, vn = cb.get(k), cn.get(k)
            if vb == vn:
                continue
            key = f"{k[0]} {k[1]} {k[2]} {k[3]}"
            if vb is None or vn is None:
                c["missing_records"] += 1
                rep.append(f"CHK RECORD ONLY IN {'NEW' if vb is None else 'BASE'} {a} {key}")
            elif vb != "ok" and vn == "ok":
                if ("chktest", a, key) in ok_list:
                    c["strengthening_reviewed"] += 1
                else:
                    c["strengthening"] += 1
                    strong.append(f"{a}\t{key}\t{vb} -> ok")
            elif vb == "ok":
                c["weakening"] += 1
                weak.append(f"{a}\t{key}\tok -> {vn}")
            else:
                c["codes_differ"] += 1
                rep.append(f"CHK CODES (information) {a} {key}: {vb} -> {vn}")
    write_list(out, "chktest_strengthening.tsv", strong)
    write_list(out, "chktest_weakening.tsv", weak)
    for s in strong:
        rep.append("CHK STRENGTHENING (review) " + s)
    for s in weak[:50]:
        rep.append("CHK WEAKENING " + s)
    blocking = ("no_base", "exit_codes_differ",
                "err_files_differ", "self_checks", "missing_records", "strengthening")
    passed = c["articles"] > 0 and not any(c[x] for x in blocking)
    return dict(c), passed


def rel_lines(text):
    return [l.strip() for l in (text or "").splitlines() if l.strip()]


def merged_rel(d, a, shards):
    """The relprem .err lines of all shards: the 602/603 reports of each
    shard, and the other lines (errors of the plain check, the same in every
    shard) once."""
    reports, other = [], set()
    for k, n in shards:
        for l in rel_lines(read_text(os.path.join(d, "err", f"{a}.{k}of{n}.err"))):
            if l.split()[-1] in ("602", "603"):
                reports.append(l)
            else:
                other.add(l)
    return reports + sorted(other)


def class_relprem(out, rep, ok_list):
    arts = planned(out, "rel")
    res = load_res(os.path.join(out, "rel"))
    ext = os.environ.get("GATE_REL_BASE", "")
    cache = os.path.join(env("GATE_CACHE"), "relbase")
    cres = load_res(cache)
    c = collections.Counter(articles=len(arts))
    strong, weak = [], []
    for a in sorted(arts):
        shards = sorted(arts[a])
        rs = [res.get((a, k, n)) for k, n in shards]
        if any(r is None for r in rs):
            c["incomplete"] += 1
            rep.append(f"REL MISSING {a}: {sum(r is None for r in rs)} of {len(rs)} runs")
            continue
        if any(timed_out(r) for r in rs):
            c["timeouts"] += 1
            rep.append(f"REL TIMEOUT {a}")
            continue
        if any(r[4] != "0" or r[5] not in ("0", "1") for r in rs):
            c["failed"] += 1
            rep.append(f"REL FAILED {a}: {[r[4:6] for r in rs]}")
            continue
        src = rel_base_for(a)
        if src == "ext":
            bl = rel_lines(read_text(os.path.join(ext, "err", a + ".err")))
        elif src == "cache" and cres.get((a, 0, 1), [""] * 6)[5] in ("0", "1") \
                and cres[(a, 0, 1)][4] == "0":
            bl = rel_lines(read_text(os.path.join(cache, "err", f"{a}.0of1.err")))
        else:
            c["no_base"] += 1
            rep.append(f"REL NO BASELINE (not compared) {a}")
            continue
        c["compared"] += 1
        nl = merged_rel(os.path.join(out, "rel"), a, shards)
        c["reports"] += len(nl)
        c["base_reports"] += len(bl)
        cb, cn = collections.Counter(bl), collections.Counter(nl)
        for l in sorted((cn - cb).elements()):
            if ("relprem", a, l) in ok_list:
                c["strengthening_reviewed"] += 1
            else:
                c["strengthening"] += 1
                strong.append(f"{a}\t{l}")
        for l in sorted((cb - cn).elements()):
            c["weakening"] += 1
            weak.append(f"{a}\t{l}")
    write_list(out, "relprem_strengthening.tsv", strong)
    write_list(out, "relprem_weakening.tsv", weak)
    for s in strong:
        rep.append("REL STRENGTHENING (review) " + s)
    for s in weak[:50]:
        rep.append("REL WEAKENING " + s)
    blocking = ("failed", "strengthening")
    passed = not any(c[x] for x in blocking)
    return dict(c), passed


def class_speed(out, rep):
    arts = planned(out, "spd")
    max_reg = float(env("GATE_SPEED_MAX_REGRESS"))
    min_gain = float(env("GATE_SPEED_MIN_GAIN"))
    rows, c = [], collections.Counter(articles=len(arts))
    for a in sorted(arts):
        t = read_text(os.path.join(out, "spd", a + ".tsv"))
        if not t:
            c["missing"] += 1
            rep.append(f"SPEED MISSING {a}")
            continue
        p = t.split()
        if len(p) < 7 or not all(x.isdigit() for x in p[1:7]) or int(p[1]) == 0:
            c["failed"] += 1
            rep.append(f"SPEED FAILED {a}: {t.strip()}")
            continue
        b, n, bi, ni = int(p[1]), int(p[2]), int(p[5]), int(p[6])
        rows.append((a, b, n, n / b, ni / bi))
    lines = ["article\tbase_cycles\tcand_cycles\tcycles_ratio\tinstructions_ratio"]
    lines += [f"{a}\t{b}\t{n}\t{r:.4f}\t{ri:.4f}" for a, b, n, r, ri in rows]
    write_list(out, "speed.tsv", lines)
    info = dict(c)
    if rows:
        gm = math.exp(sum(math.log(x[3]) for x in rows) / len(rows))
        gmi = math.exp(sum(math.log(x[4]) for x in rows) / len(rows))
        worst = max(rows, key=lambda x: x[3])
        info.update(geomean_cycles_ratio=round(gm, 4), geomean_instructions_ratio=round(gmi, 4),
                    worst_article=worst[0], worst_cycles_ratio=round(worst[3], 4),
                    regressions=sum(x[3] > 1 + max_reg for x in rows))
        for a, b, n, r, ri in rows:
            if r > 1 + max_reg:
                rep.append(f"SPEED REGRESSION {a}: cycles {r:.3f}, instructions {ri:.3f}")
        rep.append(f"SPEED geometric mean of candidate/base cycles {gm:.4f} "
                   f"(pass: <= {1 - min_gain:.3f}), instructions {gmi:.4f}; worst {worst[0]} "
                   f"{worst[3]:.4f} (pass: <= {1 + max_reg:.3f})")
        passed = (not c["failed"] and gm <= 1 - min_gain
                  and info["regressions"] == 0)
    else:
        passed = False
    return info, passed


def write_list(out, name, lines):
    with open(os.path.join(out, name), "w") as f:
        for l in lines:
            f.write(l + "\n")


def finalize(out):
    meta = json.load(open(os.path.join(out, "meta.json")))
    steps = []
    with open(os.path.join(out, "plan.tsv")) as f:
        next(f)
        for line in f:
            step, cls, n, est = line.rstrip("\n").split("\t")
            st = os.path.join(out, "steps", step)
            rc = read_text(st + ".rc")
            cmd = read_text(st + ".cmd")
            steps.append(dict(step=step, cls=cls, items=int(n),
                              command=(cmd or "").strip(),
                              exit_code=None if rc is None else int(rc.split()[0]),
                              seconds=None if rc is None else float(rc.split()[1])))
    pending = [s["step"] for s in steps if s["exit_code"] is None]
    rep = []
    ok_list = reviewed()
    classes = {}
    # class 1: pass, fail, or inconclusive (a timeout)
    l1 = [s for s in steps if s["cls"] == "1"]
    l1_state, l1_skipped = {}, False
    for s in l1:
        log = read_text(os.path.join(out, "steps", s["step"] + ".log")) or ""
        if "NOT RUN (inputs missing" in log:
            l1_skipped = True
        if s["exit_code"] is None:
            continue
        if s["exit_code"] == 0:
            l1_state[s["step"]] = "pass"
        elif str(s["exit_code"]) in TIMEOUT_RC or "TIMEOUT after" in log:
            l1_state[s["step"]] = "timeout"
            rep.append(f"L1 TIMEOUT {s['step']}, see steps/{s['step']}.log")
        else:
            l1_state[s["step"]] = "fail"
            rep.append(f"L1 {s['step']} failed with exit code {s['exit_code']}, see steps/{s['step']}.log")
    l1_pass = "fail" not in l1_state.values()
    if l1_skipped and os.environ.get("GATE_ALLOW_SKIPPED") != "1":
        l1_pass = False
        rep.append("L1 some tests were skipped (inputs missing); see steps/l1-*.log")
    classes["1_level1_minimml"] = dict(passed=l1_pass, inconclusive="timeout" in l1_state.values(),
                                       counts=dict(collections.Counter(l1_state.values())),
                                       steps={s["step"]: s["exit_code"] for s in l1},
                                       skipped_tests=l1_skipped)
    for key, fn in (("2_mml_verifier", lambda: class_verifier(out, rep)),
                    ("3_chktest", lambda: class_chktest(out, rep, ok_list)),
                    ("4_relprem", lambda: class_relprem(out, rep, ok_list)),
                    ("5_speed", lambda: class_speed(out, rep))):
        counts, passed = fn()
        inconc = any(counts.get(x, 0) for x in ("timeouts", "incomplete", "missing"))
        classes[key] = dict(passed=passed, inconclusive=inconc, counts=counts)
    for v in classes.values():
        v["state"] = "FAIL" if not v["passed"] else "INCONCLUSIVE" if v["inconclusive"] else "pass"
    # speed with missing articles says nothing, even when the others are slower
    if classes["5_speed"]["inconclusive"]:
        classes["5_speed"]["state"] = "INCONCLUSIVE"
    for s in steps:
        if s["exit_code"] not in (0, None) and s["cls"] != "1":
            rep.append(f"STEP {s['step']} exit code {s['exit_code']} (see steps/{s['step']}.log)")
    nr = read_text(os.path.join(out, "not_run.txt")) or ""
    for l in nr.splitlines():
        rep.append("NOT RUN " + l)
    cstates = [v["state"] for k, v in classes.items() if not k.startswith("5")]
    sp = classes["5_speed"]["state"]
    correct = "FAIL" not in cstates and "INCONCLUSIVE" not in cstates
    faster = sp == "pass"
    verdict = ("INCOMPLETE" if pending else
               "FAIL" if "FAIL" in cstates else
               "INCONCLUSIVE (timeout)" if "INCONCLUSIVE" in cstates or sp == "INCONCLUSIVE" else
               "PASS" if faster else "FAIL: correct but not faster")
    with open(os.path.join(out, "report.txt"), "w") as f:
        for l in rep:
            f.write(l + "\n")
    files = {}
    for name in sorted(os.listdir(out)):
        p = os.path.join(out, name)
        if os.path.isfile(p) and name not in ("receipt.json",):
            files[name] = sha256(p)
    for sub in ("ver", "chk", "rel", "spd"):
        d = os.path.join(out, sub)
        if not os.path.isdir(d):
            continue
        h = hashlib.sha256()
        for dp, dn, fn in sorted(os.walk(d)):
            dn.sort()
            for n in sorted(fn):
                p = os.path.join(dp, n)
                h.update(os.path.relpath(p, out).encode() + b"\0" + sha256(p).encode() + b"\n")
        files[sub + "/ (tree)"] = h.hexdigest()
    receipt = dict(meta, verdict=verdict, correct=correct, faster=faster,
                   pending_steps=pending, classes=classes, steps=steps, result_files_sha256=files)
    with open(os.path.join(out, "receipt.json"), "w") as f:
        json.dump(receipt, f, indent=1, sort_keys=False)
        f.write("\n")
    print(f"verdict: {verdict}")
    for k, v in classes.items():
        print(f"  {k}: {v['state']} {json.dumps(v['counts'])}")
    if pending:
        print(f"  pending steps: {len(pending)} ({pending[0]} ...)")
    print(f"report: {out}/report.txt ({len(rep)} lines), receipt: {out}/receipt.json")
    sys.exit(0 if verdict == "PASS" else 3 if verdict.startswith("INCONCLUSIVE") else 1)


def retry(out):
    """OUT/retry/<step>.txt for every finished step with something that timed
    out or has no result: the items to run again (class 1: the whole step,
    an empty file)."""
    cache = os.path.join(env("GATE_CACHE"), "relbase")
    res = {k: load_res(os.path.join(out, k)) for k in ("ver", "chk", "rel")}
    res["relbase"] = load_res(cache)
    n = 0
    with open(os.path.join(out, "plan.tsv")) as f:
        next(f)
        for line in f:
            step, cls = line.split("\t")[:2]
            st = os.path.join(out, "steps", step)
            rc = read_text(st + ".rc")
            if rc is None:
                continue  # not run yet: the normal loop runs it
            todo = []
            if cls == "1":
                log = read_text(st + ".log") or ""
                if rc.split()[0] in TIMEOUT_RC or (rc.split()[0] != "0" and "TIMEOUT after" in log):
                    todo = [""]
            else:
                for item in open(os.path.join(out, "parts", step + ".txt")):
                    kind, a, k, nn = item.split()
                    if kind == "spd":
                        bad = not os.path.exists(os.path.join(out, "spd", a + ".tsv"))
                    else:
                        r = res[kind].get((a, int(k), int(nn)))
                        bad = r is None or timed_out(r)
                    if bad:
                        todo.append(item.rstrip("\n"))
            if todo:
                n += 1
                with open(os.path.join(out, "retry", step + ".txt"), "w") as g:
                    for t in todo:
                        if t:
                            g.write(t + "\n")
                print(f"retry: {step}: {'whole step' if todo == [''] else f'{len(todo)} items'}")
    if not n:
        print("retry: nothing timed out")


if __name__ == "__main__":
    cmd = sys.argv[1]
    if cmd == "retry":
        retry(sys.argv[2])
    elif cmd == "plan":
        plan(sys.argv[2], sys.argv[3])
    elif cmd == "finalize":
        finalize(sys.argv[2])
    else:
        sys.exit(__doc__)

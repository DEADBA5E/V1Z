import collections, concurrent.futures, json, os, re, subprocess, sys

vkd3d, naga, src, out = sys.argv[1:5]
os.makedirs(out, exist_ok=True)


def run(cmd, timeout=60):
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return False, "timeout"
    return r.returncode == 0, (r.stderr or r.stdout).strip()


def first_error(text):
    for line in text.splitlines():
        if re.search(r": E\d+:", line):
            return line.strip()
    for line in text.splitlines():
        if "error" in line.lower() or line.startswith("Could not"):
            return line.strip()
    lines = [l for l in text.splitlines() if l.strip()]
    return lines[0].strip() if lines else "unknown"


def classify(msg):
    msg = re.sub(r"^[^:]*:\d+:\d+: ", "", msg)
    msg = re.sub(r"/[^\s:]+", "<path>", msg)
    msg = re.sub(r"\b[0-9a-f]{16}\b", "<hash>", msg)
    msg = re.sub(r"\d+", "N", msg)
    msg = re.sub(r"'[^']*'", "'X'", msg)
    msg = re.sub(r"\"[^\"]*\"", "\"X\"", msg)
    msg = re.sub(r"`[^`]*`", "`X`", msg)
    return msg[:140]


def to_wgsl(spv, wgsl):
    ok, msg = run(["spirv-val", spv])
    if not ok:
        return "spirv-val", first_error(msg)
    ok, msg = run([naga, spv, wgsl])
    if not ok:
        return "naga", first_error(msg) if "error" in msg.lower() else msg.splitlines()[0] if msg else "naga failed"
    return None, None


def one(name):
    base = os.path.join(src, name)
    header = open(base + ".hlsl", encoding="latin-1").readline()
    m = re.search(r"entry=(\w+) profile=(\w+)", header)
    entry, profile = m.group(1), m.group(2)
    kind = "vs" if profile.startswith("vs") else "ps"
    res = {"name": name, "kind": kind, "entry": entry, "profile": profile}
    stem = os.path.join(out, name)

    if not os.path.exists(base + ".d3dbc"):
        err = open(base + ".err", encoding="latin-1").read() if os.path.exists(base + ".err") else "no output"
        res["d3dbc"] = classify(first_error(err))
    else:
        res["d3dbc"] = None
        ok, msg = run([vkd3d, "-x", "d3dbc", "-b", "spirv-binary", base + ".d3dbc", "-o", stem + ".a.spv"])
        if not ok:
            res["a"] = ("d3dbc->spirv", classify(first_error(msg)))
        else:
            stage, msg = to_wgsl(stem + ".a.spv", stem + ".a.wgsl")
            res["a"] = (stage, classify(msg)) if stage else None

    target = "vs_3_0" if kind == "vs" else "ps_3_0"
    hlsl = stem + ".hlsl"
    with open(base + ".hlsl", encoding="latin-1") as f, open(hlsl, "w", encoding="latin-1") as g:
        f.readline()
        g.write(f.read())
    ok, msg = run([vkd3d, "-x", "hlsl", "-b", "spirv-binary", "-p", target, "-e", entry, "--alias-double-as-float", "--allow-half-globals", hlsl, "-o", stem + ".b.spv"])
    if not ok:
        res["b"] = ("hlsl->spirv", classify(first_error(msg)))
    else:
        stage, msg = to_wgsl(stem + ".b.spv", stem + ".b.wgsl")
        res["b"] = (stage, classify(msg)) if stage else None
    os.unlink(hlsl)
    return res


names = sorted(f[:-5] for f in os.listdir(src) if f.endswith(".hlsl"))
with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
    results = list(pool.map(one, names))
json.dump(results, open(os.path.join(out, "results.json"), "w"), indent=0)

for kind in ("ps", "vs"):
    rs = [r for r in results if r["kind"] == kind]
    if not rs:
        continue
    compiled = [r for r in rs if r["d3dbc"] is None]
    a_ok = [r for r in compiled if r.get("a") is None]
    b_ok = [r for r in rs if r["b"] is None]
    print(f"== {kind}: {len(rs)} unique sources")
    print(f"  hlsl->d3dbc (vkd3d in wasm): {len(compiled)}/{len(rs)}")
    print(f"  path A d3dbc->spirv->wgsl: {len(a_ok)}/{len(compiled)} of compiled")
    stages = collections.Counter((r["a"] or (None,))[0] for r in compiled)
    print("   stage results:", dict(stages))
    print(f"  path B hlsl->spirv->wgsl: {len(b_ok)}/{len(rs)}")
    stages = collections.Counter((r["b"] or (None,))[0] for r in rs)
    print("   stage results:", dict(stages))
    for label, key in (("hlsl->d3dbc", "d3dbc"),):
        c = collections.Counter(r[key] for r in rs if r[key])
        for msg, n in c.most_common(12):
            print(f"   {label} {n:6d} {msg}")
    for label in ("a", "b"):
        c = collections.Counter(tuple(r[label]) for r in rs if r.get(label))
        for (stage, msg), n in c.most_common(12):
            print(f"   {label}:{stage} {n:6d} {msg}")

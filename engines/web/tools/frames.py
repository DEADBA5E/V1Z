import json, os, re, sys

exec(open("/Users/noah/src/V1Z-deps/tools/imgdiff.py").read().split("w1, h1, c1")[0])

web, native = sys.argv[1], sys.argv[2]
buckets = {"exact (max diff <= 2)": 0, "near (<1% channels off by >2)": 0, "close (1-10%)": 0, "diverged (>10%)": 0}
rows, failed, ms = [], [], []
for f in sorted(os.listdir(web)):
    if not f.endswith(".png"):
        continue
    n = f[:-4]
    nat = os.path.join(native, n + ".png")
    if not os.path.exists(nat):
        continue
    err = open(os.path.join(web, n + ".err"), errors="replace").read()
    m = re.search(r'\{"status".*\}', err)
    info = json.loads(m.group(0)) if m else {}
    if info.get("gpuErrors"):
        failed.append((n, "gpu errors", info["gpuErrors"]))
    ms.append(info.get("ms", 0))
    w1, h1, c1, a = png(os.path.join(web, f))
    w2, h2, c2, b = png(nat)
    diffs = [abs(a[(i // 3) * c1 + i % 3] - b[(i // 3) * c2 + i % 3]) for i in range(w1 * h1 * 3)]
    over = 100 * sum(1 for d in diffs if d > 2) / len(diffs)
    mx = max(diffs)
    key = "exact (max diff <= 2)" if mx <= 2 else "near (<1% channels off by >2)" if over < 1 else "close (1-10%)" if over < 10 else "diverged (>10%)"
    buckets[key] += 1
    rows.append((n, mx, round(over, 3), sum(diffs) / len(diffs), info.get("stats", {}).get("shaders", 0)))
print(f"compared {len(rows)}")
for k, v in buckets.items():
    print(f"  {k}: {v}")
print("  with WebGPU validation errors:", failed)
ms.sort()
print(f"  headless Chrome time for 120 frames: median {ms[len(ms) // 2]} ms, p90 {ms[int(len(ms) * 0.9)]} ms, max {ms[-1]} ms")
shaders = [r for r in rows if r[4] > 0]
print(f"  presets with translated pixel shaders: {len(shaders)}; of those exact {sum(r[1] <= 2 for r in shaders)}, near {sum(r[1] > 2 and r[2] < 1 for r in shaders)}")
json.dump(rows, open(os.path.join(web, "frames.json"), "w"))
for r in sorted(rows, key=lambda r: -r[2])[:15]:
    print("  ", r)

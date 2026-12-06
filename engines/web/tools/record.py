import concurrent.futures, json, os, subprocess, sys

engine, root, out, presets = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
native = os.environ.get("NATIVE")
if presets and presets[0].startswith("@"):
    presets = open(presets[0][1:]).read().splitlines()
os.makedirs(out, exist_ok=True)
args = ["-frames", os.environ.get("FRAMES", "120"), "-size", "640x360", "-seed", "1", "-audio", "pulse", "-print-state"]


def run(preset):
    name = os.path.splitext(os.path.relpath(preset, os.environ.get("BASE", os.path.dirname(preset))))[0].replace("/", "__")
    base = os.path.join(out, name)
    try:
        r = subprocess.run(["node", engine, "-preset", preset, "-root", root, "-inventory", base + ".json", "-dump-shaders", os.path.join(out, "shaders")] + args,
                           capture_output=True, text=True, errors="replace", timeout=int(os.environ.get("TIMEOUT", "300")))
    except subprocess.TimeoutExpired:
        open(base + ".err", "w").write("timeout\n")
        return {"preset": name, "exit": "timeout"}
    open(base + ".txt", "w").write(r.stdout)
    open(base + ".err", "w").write(r.stderr)
    result = {"preset": name, "exit": r.returncode}
    if native:
        env = dict(os.environ, DXVK_WSI_DRIVER="SDL3", DYLD_FALLBACK_LIBRARY_PATH="/opt/homebrew/lib", DXVK_LOG_LEVEL="none", DXVK_LOG_PATH="none")
        try:
            n = subprocess.run([native, "-preset", preset, "-out", base + ".native.png"] + args, capture_output=True, text=True, env=env, timeout=120)
        except subprocess.TimeoutExpired:
            result["native_exit"] = "timeout"
            result["state_match"] = False
            result["state_lines_differing"] = -1
            return result
        open(base + ".native.txt", "w").write(n.stdout)
        result["native_exit"] = n.returncode
        a, b = r.stdout.splitlines(), n.stdout.splitlines()
        result["state_match"] = a == b
        result["state_lines_differing"] = sum(x != y for x, y in zip(a, b)) + abs(len(a) - len(b))
    return result


os.makedirs(os.path.join(out, "shaders"), exist_ok=True)
with concurrent.futures.ThreadPoolExecutor(int(os.environ.get("JOBS", os.cpu_count()))) as pool:
    results = list(pool.map(run, presets))
json.dump(results, open(os.path.join(out, "results.json"), "w"), indent=1)
ok = [r for r in results if r["exit"] == 0]
print(f"presets {len(results)} ran-ok {len(ok)}")
if native:
    both = [r for r in results if r["exit"] == 0 and r["native_exit"] == 0]
    print(f"both-ok {len(both)} state-exact {sum(r['state_match'] for r in both)}")
    print("exit mismatches", [(r["preset"], r["exit"], r["native_exit"]) for r in results if r["exit"] != r["native_exit"]])
    print("state diffs", [(r["preset"], r["state_lines_differing"]) for r in both if not r["state_match"]])

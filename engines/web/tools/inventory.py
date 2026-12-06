import collections, json, re, sys

header = open(sys.argv[1]).read()
files = sys.argv[2:]


def enum(prefix):
    out = {}
    for name, value in re.findall(r"\b(%s\w+)\s*=\s*(-?\d+|0x[0-9a-fA-F]+)\s*,?" % prefix, header):
        out.setdefault(int(value, 0), name[len(prefix):])
    return out


RS, TSS, SAMP, FMT = enum("D3DRS_"), enum("D3DTSS_"), enum("D3DSAMP_"), enum("D3DFMT_")
BLEND, BLENDOP, TOP, PT = enum("D3DBLEND_"), enum("D3DBLENDOP_"), enum("D3DTOP_"), enum("D3DPT_")
ADDR, FILT, SIO, POOL = enum("D3DTADDRESS_"), enum("D3DTEXF_"), enum("D3DSIO_"), enum("D3DPOOL_")
FMT.update({0x31545844: "DXT1", 0x35545844: "DXT5"})
TS = {2: "VIEW", 3: "PROJECTION", 256: "WORLD", 16: "TEXTURE0", 17: "TEXTURE1"}
RS_VALUES = {"SRCBLEND": BLEND, "DESTBLEND": BLEND, "BLENDOP": BLENDOP, "SRCBLENDALPHA": BLEND, "DESTBLENDALPHA": BLEND, "BLENDOPALPHA": BLENDOP,
             "CULLMODE": {1: "NONE", 2: "CW", 3: "CCW"}, "SHADEMODE": {1: "FLAT", 2: "GOURAUD"}, "FILLMODE": {1: "POINT", 2: "WIREFRAME", 3: "SOLID"}}
TSS_VALUES = {"COLOROP": TOP, "ALPHAOP": TOP}
SAMP_VALUES = {"ADDRESSU": ADDR, "ADDRESSV": ADDR, "ADDRESSW": ADDR, "MAGFILTER": FILT, "MINFILTER": FILT, "MIPFILTER": FILT}


def name(table, v):
    return table.get(int(v), v)


def translate(category, key):
    key = re.sub(r"fmt=(\d+)", lambda m: "fmt=" + name(FMT, m.group(1)), key)
    key = re.sub(r"pool=(\d+)", lambda m: "pool=" + name(POOL, m.group(1)), key)
    key = re.sub(r"src=(\d+) dst=(\d+) op=(\d+)", lambda m: f"{name(BLEND, m.group(1))}*src {name(BLENDOP, m.group(3))} {name(BLEND, m.group(2))}*dst", key)
    key = re.sub(r"(color|alpha)=(\d+)\(", lambda m: f"{m.group(1)}={name(TOP, m.group(2))}(", key)
    key = re.sub(r"addr=(\d+),(\d+),(\d+)", lambda m: "addr=" + "/".join(name(ADDR, g) for g in m.groups()), key)
    key = re.sub(r"filter=(\d+),(\d+),(\d+)", lambda m: "filter=" + "/".join(name(FILT, g) for g in m.groups()), key)
    key = re.sub(r"^(\d+) (UP|indexedUP)", lambda m: f"{name(PT, m.group(1))} {m.group(2)}", key)
    key = re.sub(r"\| (\d+) (UP|indexedUP)", lambda m: f"| {name(PT, m.group(1))} {m.group(2)}", key)
    if category == "renderstate":
        s, v = key.split("=")
        s = name(RS, s)
        return f"{s}={name(RS_VALUES.get(s, {}), v)}"
    if category == "texturestage":
        stage, rest = key.split(":")
        s, v = rest.split("=")
        s = name(TSS, s)
        return f"{stage}:{s}={name(TSS_VALUES.get(s, {}), v)}"
    if category == "samplerstate":
        stage, rest = key.split(":")
        s, v = rest.split("=")
        s = name(SAMP, s)
        return f"{stage}:{s}={name(SAMP_VALUES.get(s, {}), v)}"
    if category == "transform":
        return TS.get(int(key), key)
    if category.endswith("opcodes(unique shaders)") or category.endswith("opcodes(instructions)"):
        m = re.match(r"(\d+)(.*)", key)
        return name(SIO, m.group(1)) + m.group(2)
    return key


merged = collections.defaultdict(collections.Counter)
presence = collections.defaultdict(collections.Counter)
for f in files:
    try:
        data = json.load(open(f))
    except (OSError, ValueError):
        continue
    if not isinstance(data, dict):
        continue
    for category, keys in data.items():
        seen = set()
        for key, n in keys.items():
            k = translate(category, key)
            merged[category][k] += n
            if k not in seen:
                presence[category][k] += 1
                seen.add(k)

print(f"# D3D9 inventory over {len(files)} preset runs\n")
print("count = total calls/draws; presets = number of presets that hit it\n")
for category in sorted(merged):
    keys = merged[category]
    print(f"## {category} ({len(keys)} distinct)\n")
    limit = 400 if category != "draw.full" else 80
    for k, n in keys.most_common(limit):
        print(f"- {n:>10}  presets={presence[category][k]:<4} {k}")
    if len(keys) > limit:
        print(f"- ... {len(keys) - limit} more")
    print()

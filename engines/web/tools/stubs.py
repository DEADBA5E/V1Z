import re, sys

header, interfaces = sys.argv[1], sys.argv[2:]
text = open(header).read()

print("#pragma once")
print("#include <d3d9.h>")
print("void d3d9_unhandled(const char *method);")
for iface in interfaces:
    m = re.search(r"DECLARE_INTERFACE_\(%s,\s*\w+\)\s*\{(.*?)\n\};" % iface, text, re.S)
    body = re.sub(r"\s+", " ", m.group(1))
    print(f"class Stub{iface} : public {iface} {{")
    print("public:")
    for ret, name, args in re.findall(r"STDMETHOD_?\(\s*(?:(\w[\w\s\*]*?)\s*,\s*)?(\w+)\s*\)\s*\((.*?)\)\s*PURE;", body):
        if name in ("QueryInterface", "AddRef", "Release"):
            continue
        ret = ret or "HRESULT"
        args = re.sub(r"^THIS_?\s*", "", args.strip())
        names = []
        for i, a in enumerate(a for a in args.split(",") if a.strip()):
            names.append(re.sub(r"\b\w+\s*$", "", a.strip()) + f" a{i}" if re.search(r"\w\s+\**\s*\w+\s*$|\*\s*\w+\s*$", a.strip()) else a.strip() + f" a{i}")
        sig = ", ".join(names)
        if ret == "HRESULT":
            result = "return D3DERR_INVALIDCALL;"
        elif ret == "void":
            result = "return;"
        else:
            result = f"return ({ret})0;"
        print(f"    {ret} STDMETHODCALLTYPE {name}({sig}) override {{ d3d9_unhandled(\"{(iface[9:] if iface != "IDirect3D9" else "D3D9")}::{name}\"); {result} }}")
    print("};")

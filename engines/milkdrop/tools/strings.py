import re
import sys

rc_path, header_path = sys.argv[1], sys.argv[2]
ids = dict(re.findall(r"^#define\s+(\w+)\s+(\d+)", open(header_path, encoding="latin-1").read(), re.M))
raw = open(rc_path, "rb").read()
try:
    rc = raw.decode("utf-8-sig")
except UnicodeDecodeError:
    rc = raw.decode("cp1252")

entries = []
for block in re.findall(r"^STRINGTABLE\b.*?^BEGIN\s*$(.*?)^END\s*$", rc, re.M | re.S):
    for name, text in re.findall(r'(\w+)\s+"((?:[^"]|"")*)"', block):
        number = ids.get(name, name if name.isdigit() else None)
        if number is None:
            continue
        text = text.replace('""', '\\"')
        entries.append(f'{{{number}, L"{text}"}},')

print("\n".join(entries))

import json
import os
import struct
import sys


def header(path):
    with open(path, "rb") as f:
        d = f.read(16)
        size = struct.unpack("<I", d[4:8])[0]  # pickle: header_size
        jlen = struct.unpack("<I", d[12:16])[0]

        j = json.loads(f.read(jlen).decode("utf-8"))
        return j, 8 + size


def walk(node, prefix=""):
    for name, n in node.get("files", {}).items():
        p = prefix + "/" + name

        if "files" in n:
            yield from walk(n, p)
        else:
            yield p, n


cmd = sys.argv[1]
path = sys.argv[2]
j, base = header(path)

if cmd == "ls":
    for p, n in walk(j):
        if "node_modules" in p and "-a" not in sys.argv:
            continue

        print(n.get("size", 0), "U" if n.get("unpacked") else " ", p)
elif cmd == "x":
    out = sys.argv[3]
    pats = sys.argv[4:]

    with open(path, "rb") as f:
        for p, n in walk(j):
            if n.get("unpacked") or "offset" not in n:
                continue
            if not any(s in p for s in pats):
                continue

            f.seek(base + int(n["offset"]))

            data = f.read(n["size"])
            dst = os.path.join(out, p.lstrip("/"))

            os.makedirs(os.path.dirname(dst), exist_ok=True)
            with open(dst, "wb") as g:
                g.write(data)

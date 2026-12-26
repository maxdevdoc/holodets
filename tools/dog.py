#!/usr/bin/env python3
"""Такса: файл автора -> файл, который читает we-cluster. Правит только JSON внутри .glb.

1. материалы specular-glossiness -> обычные metallic-roughness;
2. в клипах есть не все кости: недостающим дописан неподвижный канал, иначе кость остаётся в позе прошлого клипа;
3. убран посторонний меш (шар) без скелета;
4. в каждом клипе лапы опущены на пол (у автора клипы висят на разной высоте);
5. окрас из tools/fur.py.

  python3 tools/dog.py dachshund.glb fur.png assets-src/dog.glb
"""
import json, struct, sys

src, fur, out = sys.argv[1:]
b = open(src, "rb").read()
n = struct.unpack("<I", b[12:16])[0]
j, data = json.loads(b[20:20 + n]), bytearray(b[28 + n:])

def floats(rows, kind):
    while len(data) % 4:
        data.append(0)
    raw = struct.pack(f"<{sum(map(len, rows))}f", *(v for r in rows for v in r))
    j["bufferViews"].append({"buffer": 0, "byteOffset": len(data), "byteLength": len(raw)})
    data.extend(raw)
    a = {"bufferView": len(j["bufferViews"]) - 1, "componentType": 5126, "count": len(rows), "type": kind}
    if kind == "SCALAR":
        a.update(min=[min(r[0] for r in rows)], max=[max(r[0] for r in rows)])
    j["accessors"].append(a)
    return len(j["accessors"]) - 1

for m in j["materials"]:
    sg = m.get("extensions", {}).pop("KHR_materials_pbrSpecularGlossiness", None)
    if sg:
        m["pbrMetallicRoughness"] = {"metallicFactor": 0.0, "roughnessFactor": 0.62, "baseColorFactor": sg.get("diffuseFactor", [1, 1, 1, 1])}
        if "diffuseTexture" in sg:
            m["pbrMetallicRoughness"]["baseColorTexture"] = sg["diffuseTexture"]
    if not m.get("extensions"):
        m.pop("extensions", None)
# картинка вместо авторской: новый кусок буфера
while len(data) % 4:
    data.append(0)
png = open(fur, "rb").read()
j["bufferViews"].append({"buffer": 0, "byteOffset": len(data), "byteLength": len(png)})
data.extend(png)
j["images"] = [{"bufferView": len(j["bufferViews"]) - 1, "mimeType": "image/png"}]
j["textures"] = j["textures"][:1]

for k in ("extensionsRequired", "extensionsUsed"):
    left = [e for e in j.get(k, []) if "pbrSpecularGlossiness" not in e]
    j.pop(k, None)
    if left:
        j[k] = left

for x in j["nodes"]:
    if "mesh" in x and "skin" not in x:
        del x["mesh"]

j["animations"] = [a for a in j["animations"] if "PoseLib" not in a["name"]]
FLOOR = {"Eating": 0.24, "Idle_1": 0.15, "Idle_2": 0.15, "Jump": 0.24, "Run": 0.2, "Walk": 0.16}
root = j["skins"][0]["joints"][0]

def up_in_parent(node):
    """Мировой вектор вверх в осях родителя кости (там, где живёт её translation)."""
    par = {c: i for i, x in enumerate(j["nodes"]) for c in x.get("children", [])}
    chain, m = [], [[float(a == b) for b in range(3)] for a in range(3)]
    while node in par:
        node = par[node]
        chain.append(j["nodes"][node])
    for x in reversed(chain):
        if "matrix" in x:
            k = x["matrix"]
            l = [[k[c * 4 + r] for c in range(3)] for r in range(3)]
        else:
            a, b_, c, d = x.get("rotation", [0, 0, 0, 1])
            s = x.get("scale", [1, 1, 1])
            q = [[1 - 2 * (b_ * b_ + c * c), 2 * (a * b_ - c * d), 2 * (a * c + b_ * d)], [2 * (a * b_ + c * d), 1 - 2 * (a * a + c * c), 2 * (b_ * c - a * d)], [2 * (a * c - b_ * d), 2 * (b_ * c + a * d), 1 - 2 * (a * a + b_ * b_)]]
            l = [[q[r][k] * s[k] for k in range(3)] for r in range(3)]
        m = [[sum(m[r][k] * l[k][c] for k in range(3)) for c in range(3)] for r in range(3)]
    # m = поворот * общий масштаб: обратная = транспонированная / масштаб^2
    n = sum(m[r][0] ** 2 for r in range(3))
    return [m[1][c] / n for c in range(3)]

up = up_in_parent(root)
rest = {"translation": ([0, 0, 0], "VEC3"), "rotation": ([0, 0, 0, 1], "VEC4"), "scale": ([1, 1, 1], "VEC3")}
for a in j["animations"]:
    a["name"] = a["name"].split("|")[-1]
    end = max(j["accessors"][s["input"]]["max"][0] for s in a["samplers"])
    time = floats([[0.0], [end]], "SCALAR")
    have = {(c["target"]["node"], c["target"]["path"]) for c in a["channels"]}
    assert (root, "translation") not in have
    for node in j["skins"][0]["joints"]:
        for path, (default, kind) in rest.items():
            if (node, path) not in have:
                v = j["nodes"][node].get(path, default)
                if node == root and path == "translation":
                    v = [c - FLOOR[a["name"]] * u for c, u in zip(v, up)]
                a["samplers"].append({"input": time, "output": floats([v, v], kind), "interpolation": "LINEAR"})
                a["channels"].append({"sampler": len(a["samplers"]) - 1, "target": {"node": node, "path": path}})

while len(data) % 4:
    data.append(0)
j["buffers"][0]["byteLength"] = len(data)
head = json.dumps(j, separators=(",", ":")).encode()
head += b" " * (-len(head) % 4)
with open(out, "wb") as f:
    f.write(struct.pack("<4sII", b"glTF", 2, 12 + 8 + len(head) + 8 + len(data)))
    f.write(struct.pack("<I4s", len(head), b"JSON") + head + struct.pack("<I4s", len(data), b"BIN\0") + data)
print(out, 28 + len(head) + len(data), "bytes", [a["name"] for a in j["animations"]])

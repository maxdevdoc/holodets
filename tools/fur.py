"""Окрас таксы: у автора картинка почти чёрная, при лампе не видно подпалин. Светлее, рыжее, с ворсом.

  blender -b --factory-startup -P tools/fur.py -- dachshund.glb fur.png
"""
import json, struct, sys, tempfile
import bpy
import numpy as np

src, out = sys.argv[sys.argv.index("--") + 1:]
b = open(src, "rb").read()
n = struct.unpack("<I", b[12:16])[0]
j = json.loads(b[20:20 + n])
v = j["bufferViews"][j["images"][0]["bufferView"]]
o = 28 + n + v.get("byteOffset", 0)
with tempfile.NamedTemporaryFile(suffix=".png", delete=False) as f:
    f.write(b[o:o + v["byteLength"]])
img = bpy.data.images.load(f.name)
w, h = img.size
a = np.empty(w * h * 4, np.float32)
img.pixels.foreach_get(a)
a = a.reshape(h, w, 4)
c = a[:, :, :3]
eye = (c[:, :, 2] > 0.3)[:, :, None]
tan = np.clip((c[:, :, 0] - 0.02) / 0.2, 0, 1)[:, :, None] ** 0.8
r = np.random.default_rng(4)
fur = r.normal(size=(h, w))
for _ in range(3):  # короткие штрихи
    fur = (fur + np.roll(fur, 1, 0) + np.roll(fur, 2, 0)) / 3
fur = (fur / fur.std())[:, :, None]
black, red = np.array([0.085, 0.07, 0.062]), np.array([0.62, 0.34, 0.14])
col = (black * (1 - tan) + red * tan) * (1 + 0.16 * fur) + np.maximum(c - 0.12, 0) * 0.4
col[: int(h * 0.17), : int(w * 0.2)] = 0.004  # зрачки: левый нижний угол картинки
a[:, :, :3] = np.where(eye, np.clip(c * 1.15, 0, 1), np.clip(col, 0, 1))
res = bpy.data.images.new("fur", w, h)
res.pixels.foreach_set(a.ravel())
res.filepath_raw, res.file_format = out, "PNG"
res.save()

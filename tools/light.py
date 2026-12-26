"""Рассеянный свет кухни, посчитанный заранее: Cycles -> web/assets/kitchen.wegi (формат: docs/formats/wegi.md в движке).

Расстановку пишет сама игра (`?dump=1`, строки DUMP из консоли). Запуск:
  blender -b --factory-startup -P tools/light.py -- <dump.txt> assets-src web/assets/kitchen.wegi [выборок]
"""
import json, math, os, re, struct, sys
import bpy
import numpy as np
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

DUMP, SRC, OUT, *N = sys.argv[sys.argv.index("--") + 1:]
SPP = int(N[0]) if N else 512
LO, HI, GRID = Vector((-27.5, 0.0, -9.0)), Vector((27.5, 13.0, 9.0)), (64, 14, 20)
EYE = Vector((0.5, 5.6, 0.0))
FACE, MIPS, SMALL = 128, 6, 8
WINDOWS = (-19.5, -7.5, 15.5)
C = Matrix(((1, 0, 0, 0), (0, 0, -1, 0), (0, 1, 0, 0), (0, 0, 0, 1)))  # мир игры -> Blender
AXES = [Vector(a) for a in ((1, 0, 0), (-1, 0, 0), (0, 1, 0), (0, -1, 0), (0, 0, 1), (0, 0, -1))]
b3 = lambda v: C.to_3x3() @ Vector(v)

bpy.ops.object.select_all(action="SELECT")
bpy.ops.object.delete()
sc = bpy.context.scene
sc.render.engine = "CYCLES"
pr = bpy.context.preferences.addons["cycles"].preferences
try:
    pr.compute_device_type = "METAL"
    pr.get_devices()
    for d in pr.devices:
        d.use = True
    sc.cycles.device = "GPU"
except Exception as e:
    print("CPU:", e)
sc.cycles.max_bounces = 8
sc.cycles.diffuse_bounces = 6
sc.cycles.caustics_reflective = sc.cycles.caustics_refractive = False
sc.cycles.sample_clamp_indirect = 20000
sc.world = sc.world or bpy.data.worlds.new("w")
sc.world.use_nodes = True
sc.world.node_tree.nodes["Background"].inputs[0].default_value = (0, 0, 0, 1)
sc.view_settings.view_transform = "Standard"

# --- сцена
models, lights = {}, []
for l in open(DUMP):
    m = re.search(r"DUMP mesh (\S+)\.wecl \[(.*?)\]", l)
    if m and m[1] not in ("lamp",):
        name, v = m[1], [float(x) for x in m[2].split(",")]
        M = Matrix([v[i::4] for i in range(4)])
        if name not in models:
            was = set(bpy.data.objects)
            bpy.ops.import_scene.gltf(filepath=f"{SRC}/{name}.glb")
            new = [o for o in bpy.data.objects if o not in was]
            models[name] = [(o.data, o.matrix_world.copy()) for o in new if o.type == "MESH"]
            for o in new:
                bpy.data.objects.remove(o)
        for d, w in models[name]:
            o = bpy.data.objects.new(name, d)
            o.matrix_world = C @ M @ C.inverted() @ w
            sc.collection.objects.link(o)
    m = re.search(r"DUMP light \[(.*?)\] (\S+) \[(.*?)\](?: down (\S+) (\S+))?", l)
    if m and float(m[2]) > 0:
        lights.append(([float(x) for x in m[1].split(",")], float(m[2]), [float(x) for x in m[3].split(",")], m[4] and (float(m[4]), float(m[5]))))
print("LIGHT: meshes", len(sc.collection.objects), "lights", len(lights))
for mat in bpy.data.materials:  # свечение текстур в единицах кадра, не света
    if mat.use_nodes:
        for n in mat.node_tree.nodes:
            if n.type == "BSDF_PRINCIPLED":
                n.inputs["Emission Strength"].default_value = 0.0


def lamp(kind, at, power, colour, cone=None, size=0.25):
    kind = "SPOT" if cone else kind
    d = bpy.data.lights.new("l", kind)
    d.energy, d.color = power, colour
    o = bpy.data.objects.new("l", d)
    sc.collection.objects.link(o)
    o.location = b3(at)
    if kind != "AREA":
        d.shadow_soft_size = size
    if cone:  # смотрит вниз: -Z Blender = -Y игры
        d.spot_size, d.spot_blend = 2 * cone[0], 1 - math.tan(cone[1]) / math.tan(cone[0])
    return o


live = [lamp("POINT", *l) for l in lights]
baked = []
for x in WINDOWS:  # луна и снег за окном
    o = lamp("AREA", (x, 7.6, -9.6), 420_000.0, (0.3, 0.48, 1.0))
    o.data.shape, o.data.size, o.data.size_y = "RECTANGLE", 5.6, 6.6
    o.rotation_euler = (math.pi / 2, 0, 0)
    o.rotation_euler = b3((0, 0, 1)).to_track_quat("-Z", "Y").to_euler()
    baked.append(o)
for at, _, colour, cone in lights:  # абажур просвечивает: потолок и верх стен
    if cone:
        baked.append(lamp("POINT", (at[0], 10.4, at[2]), 260_000.0, colour, size=0.6))
glow = bpy.data.materials.new("glow")
glow.use_nodes = True
p = glow.node_tree.nodes["Principled BSDF"]
p.inputs["Emission Color"].default_value, p.inputs["Emission Strength"].default_value = (1.0, 0.6, 0.27, 1), 900.0
bpy.ops.mesh.primitive_cube_add(size=1, location=b3((30.9, 6, 5)))
bpy.context.object.scale = (0.3, 9, 13)
bpy.context.object.data.materials.append(glow)
scene = [o for o in sc.collection.objects if o.type == "MESH"] + [bpy.context.object]

# --- решётка: на каждую пробу шесть крошечных площадок, свет на них и печём
dims, size = Vector(GRID), HI - LO
P = np.array([[LO[a] + (i[a] + 0.5) * size[a] / GRID[a] for a in range(3)] for i in np.ndindex(*GRID)])
idx = np.array(list(np.ndindex(*GRID)))
W = 512
n = len(P) * 6
H = math.ceil(n / W)
verts, faces, uvs = [], [], []
r = 0.01
for k, ax in enumerate(AXES):
    u = Vector((0, 1, 0)) if abs(ax.y) < 0.5 else Vector((1, 0, 0))
    v = ax.cross(u)
    q = [u * -r + v * -r, u * -r + v * r, u * r + v * r, u * r + v * -r]
    if (q[1] - q[0]).cross(q[2] - q[0]).dot(ax) < 0:
        q.reverse()
    q = np.array([b3(c + ax * r) for c in q])
    B = P[:, [0, 2, 1]] * np.array([1, -1, 1])
    for i in range(len(P)):
        t = k * len(P) + i
        x, y = t % W, t // W
        faces.append(range(len(verts), len(verts) + 4))
        verts.extend(B[i] + q)
        uvs.extend(((x, y), (x + 1, y), (x + 1, y + 1), (x, y + 1)))
me = bpy.data.meshes.new("probes")
me.from_pydata(verts, [], faces)
me.uv_layers.new(name="uv").data.foreach_set("uv", (np.array(uvs, np.float32) / (W, H)).ravel())
probes = bpy.data.objects.new("probes", me)
sc.collection.objects.link(probes)
for a in ("visible_camera", "visible_diffuse", "visible_glossy", "visible_transmission", "visible_shadow"):
    setattr(probes, a, False)
white = bpy.data.materials.new("white")
white.use_nodes = True
me.materials.append(white)
img = bpy.data.images.new("bake", W, H, alpha=False, float_buffer=True)
img.colorspace_settings.name = "Non-Color"
node = white.node_tree.nodes.new("ShaderNodeTexImage")
node.image = img
white.node_tree.nodes.active = node


def bake(passes, on, off):
    for o in on:
        o.hide_render = False
    for o in off:
        o.hide_render = True
    for o in bpy.context.selected_objects:
        o.select_set(False)
    probes.select_set(True)
    bpy.context.view_layer.objects.active = probes
    sc.cycles.samples = SPP
    bpy.ops.object.bake(type="DIFFUSE", pass_filter=passes, margin=0, use_clear=True)
    a = np.empty(W * H * 4, np.float32)
    img.pixels.foreach_get(a)
    return a.reshape(-1, 4)[:n, :3].reshape(6, len(P), 3).copy()


# лампы и свечи игра светит сама: от них только отражённое; окна и коридор целиком
E = bake({"INDIRECT"}, live, baked) + bake({"DIRECT", "INDIRECT"}, baked, live)
print("LIGHT: mean", E.mean((0, 1)), "max", E.max())

# --- пробы внутри вещей: занять свет у соседей
dg = bpy.context.evaluated_depsgraph_get()
rays = [Vector(d).normalized() for d in np.random.default_rng(1).normal(size=(24, 3))]
bad = np.zeros(len(P), bool)
probes.hide_viewport = True
bpy.context.view_layer.update()
dg = bpy.context.evaluated_depsgraph_get()
for i, p in enumerate(P):
    o, back = b3(p), 0
    for d in rays:
        hit, _, nor, *_ = sc.ray_cast(dg, o, d)
        back += hit and nor.dot(d) > 0
    bad[i] = back > 9
print("LIGHT: inside", bad.sum(), "of", len(P))
vol = E.reshape(6, *GRID, 3)
w = (~bad).reshape(GRID).astype(np.float32)
for _ in range(12):
    if w.min() > 0:
        break
    s, c = np.zeros_like(vol), np.zeros(GRID, np.float32)
    for ax in range(3):
        for sh in (1, -1):
            ww = np.roll(w, sh, ax)
            edge = [slice(None)] * 3
            edge[ax] = 0 if sh == 1 else -1
            ww[tuple(edge)] = 0
            s += np.roll(vol, sh, ax + 1) * ww[None, ..., None]
            c += ww
    fill = (w == 0) & (c > 0)
    vol[:, fill] = (s / np.maximum(c, 1e-6)[None, ..., None])[:, fill]
    w[fill] = 1

# --- отражения: круговой снимок и его размытые уровни
for o in live + baked:
    o.hide_render = False
for o in live + baked:
    o.visible_camera = False
probes.hide_render = True
cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
sc.collection.objects.link(cam)
cam.data.type = "PANO"
cam.data.panorama_type = "EQUIRECTANGULAR"
cam.location = b3(EYE)
cam.rotation_euler = (math.pi / 2, 0, 0)  # смотрит в +Y Blender = -Z игры
sc.camera = cam
sc.render.resolution_x, sc.render.resolution_y, sc.render.resolution_percentage = 1024, 512, 100
sc.cycles.samples, sc.cycles.use_denoising = 256, True
sc.render.image_settings.file_format = "OPEN_EXR"
sc.render.filepath = os.path.abspath(OUT) + ".exr"
bpy.ops.render.render(write_still=True)
e = bpy.data.images.load(sc.render.filepath)
pano = np.empty(1024 * 512 * 4, np.float32)
e.pixels.foreach_get(pano)
pano = pano.reshape(512, 1024, 4)[..., :3]
os.remove(sc.render.filepath)


def look(d, img):
    """Яркость в направлении d (мир игры). Строка 0 снимка внизу, середина = -Z, вправо +X."""
    h, w_ = img.shape[:2]
    u = (np.arctan2(d[..., 0], -d[..., 2]) / math.tau + 0.5) * w_ - 0.5
    v = (np.arcsin(np.clip(d[..., 1], -1, 1)) / math.pi + 0.5) * h - 0.5
    x0, y0 = np.floor(u).astype(int), np.floor(v).astype(int)
    fx, fy = (u - x0)[..., None], (v - y0)[..., None]
    g = lambda x, y: img[np.clip(y, 0, h - 1), x % w_]
    return (g(x0, y0) * (1 - fx) + g(x0 + 1, y0) * fx) * (1 - fy) + (g(x0, y0 + 1) * (1 - fx) + g(x0 + 1, y0 + 1) * fx) * fy


def cube_dirs(s):
    t = (np.arange(s) + 0.5) / s * 2 - 1
    v, u = np.meshgrid(t, t, indexing="ij")
    o = np.ones_like(u)
    f = [(o, -v, -u), (-o, -v, u), (u, o, v), (u, -o, -v), (u, -v, o), (-u, -v, -o)]
    d = np.stack([np.stack(x, -1) for x in f])
    d /= np.linalg.norm(d, axis=-1, keepdims=True)
    return d * np.array([1, 1, -1])  # кубы левосторонние: читают с обратным z


def half(i):
    return (i[::2, ::2] + i[1::2, ::2] + i[::2, 1::2] + i[1::2, 1::2]) / 4


def blurred(d, rough, src, count=96):
    if rough == 0:
        return look(d, src)
    a2 = rough ** 4
    k = np.arange(count)
    x1, x2 = (k + 0.5) / count, k * 0.6180339887 % 1
    ct = np.sqrt((1 - x1) / (1 + (a2 - 1) * x1))
    st, ph = np.sqrt(1 - ct * ct), math.tau * x2
    up = np.where(np.abs(d[..., 1:2]) < 0.9, [[0.0, 1.0, 0.0]], [[1.0, 0.0, 0.0]])
    tx = np.cross(up, d)
    tx /= np.linalg.norm(tx, axis=-1, keepdims=True)
    ty = np.cross(d, tx)
    out, tot = np.zeros(d.shape), np.zeros(d.shape[:-1] + (1,))
    for i in range(count):
        h = tx * (st[i] * math.cos(ph[i])) + ty * (st[i] * math.sin(ph[i])) + d * ct[i]
        l = 2 * (h * d).sum(-1, keepdims=True) * h - d
        nl = np.maximum((l * d).sum(-1, keepdims=True), 0)
        out += look(l, src) * nl
        tot += nl
    return out / np.maximum(tot, 1e-6)


def rgb9e5(c):
    c = np.clip(np.asarray(c, np.float64), 0, 65408.0)
    m = np.maximum(c.max(-1), 1e-9)
    ex = np.maximum(-16, np.floor(np.log2(m))) + 16
    den = 2.0 ** (ex - 24)
    up = np.floor(m / den + 0.5) >= 512
    ex, den = ex + up, np.where(up, den * 2, den)
    q = np.floor(c / den[..., None] + 0.5).astype(np.uint32)
    return (q[..., 0] | q[..., 1] << 9 | q[..., 2] << 18 | ex.astype(np.uint32) << 27).astype("<u4")


src = [pano]
for _ in range(4):
    src.append(half(src[-1]))
levels = [rgb9e5(blurred(cube_dirs(FACE >> m), m / (MIPS - 1), src[min(m, 4)])) for m in range(MIPS)]
# у слоя подряд все его уровни
spec = b"".join(levels[m][f].tobytes() for f in range(6) for m in range(MIPS))
# рассеянный куб для обычных материалов: из проб возле глаза
g = [min(int((EYE[a] - LO[a]) / size[a] * GRID[a]), GRID[a] - 1) for a in range(3)]
near = vol[:, g[0], g[1], g[2]]
d = cube_dirs(SMALL)
pick = [np.where(d[..., a] >= 0, 2 * a, 2 * a + 1) for a in range(3)]
diff = sum(near[pick[a]] * (d[..., a] ** 2)[..., None] for a in range(3))
lum = np.array([0.2126, 0.7152, 0.0722])
mean = float((near @ lum).mean())
order = vol.transpose(0, 3, 2, 1, 4)  # ось, z, y, x
with open(OUT, "wb") as f:
    f.write(b"WEGI" + struct.pack("<I10f6I", 1, *LO, *HI, *EYE, mean, *GRID, FACE, MIPS, SMALL))
    f.write(rgb9e5(order).tobytes() + spec + rgb9e5(diff).tobytes())
print("LIGHT: ok", OUT, os.path.getsize(OUT) // 1024, "KB mean", mean, "near", near.round(1).tolist())
np.savez(OUT + ".npz", vol=vol, pano=pano) if os.environ.get("KEEP") else None

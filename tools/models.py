"""Скачанные модели -> assets-src/*.glb: одна вещь = один файл, начало координат снизу посередине, единица мира = 20 см.
Что, чьё и откуда: ASSETS.md. Запуск:

  blender -b --factory-startup -P tools/models.py -- <скачанное> assets-src [имя ...]
"""
import math, os, random, sys
import bpy, bmesh
from mathutils import Matrix, Vector, noise

SRC, OUT, *ONLY = sys.argv[sys.argv.index("--") + 1:]
OUT = os.path.abspath(OUT)
SK = {"soviet": "d16e69b830af41b19489ae7a51bf3671", "fir": "50cef26436b949198ab80e0664de15d4", "mandarin": "63e3afa5aaf84935bb9245d94bb79c7d",
      "gift": "9aadeeb6635440af88606903a06950d8", "glass": "1ea37815fb0145e49487386d6924b341",
      "fridge": "ea1ea4d5847b4550bc58ef4107df6f94", "torte": "d1b442b228e6422f8877bab8f8a6bfec", "knives": "7f6df3818e5544c982e8cbbbbcb6305c"}


def empty():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def meshes():
    return [o for o in bpy.data.objects if o.type == "MESH"]


def load(path):
    """Файл целиком: сетки без родителей, преобразования применены."""
    bpy.ops.import_scene.gltf(filepath=path)
    for o in meshes():
        w = o.matrix_world.copy()
        o.parent = None
        o.data = o.data.copy()
        o.data.transform(w)
        o.matrix_world = Matrix()
        if w.determinant() < 0:
            o.data.flip_normals()
    for o in list(bpy.data.objects):
        if o.type != "MESH":
            bpy.data.objects.remove(o)


def ph(name):
    load(f"{SRC}/ph/{name}/{name}.gltf")


def sk(name):
    load(f"{SRC}/ov/{SK[name]}.glb")


def keep(test):
    for o in meshes():
        if not test(o):
            bpy.data.objects.remove(o)


def bounds(obs=None):
    p = [v.co for o in (obs or meshes()) for v in o.data.vertices]
    return Vector([min(q[i] for q in p) for i in range(3)]), Vector([max(q[i] for q in p) for i in range(3)])


def join():
    obs = meshes()
    bpy.ops.object.select_all(action="DESELECT")
    for o in obs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = obs[0]
    if len(obs) > 1:
        bpy.ops.object.join()
    return bpy.context.view_layer.objects.active


def loose(test):
    """Оставить только те отдельные куски, что проходят проверку (низ, верх, материал)."""
    for o in meshes():
        bpy.ops.object.select_all(action="DESELECT")
        o.select_set(True)
        bpy.context.view_layer.objects.active = o
        bpy.ops.mesh.separate(type="LOOSE")
    for o in meshes():
        if not o.data.vertices or not test(*bounds([o]), o.data.materials[0].name if o.data.materials else ""):
            bpy.data.objects.remove(o)


def thin(tris):
    o = join()
    n = sum(len(p.vertices) - 2 for p in o.data.polygons)
    if n > tris:
        m = o.modifiers.new("d", "DECIMATE")
        m.ratio = tris / n
        bpy.ops.object.modifier_apply(modifier="d")


def matte(name, color, rough=0.5, metal=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    return m


def image(path, colour=True):
    i = bpy.data.images.load(path)
    if not colour:
        i.colorspace_settings.name = "Non-Color"
    return i


def textured(name, stem=None, img=None, tint=None, rough=None):
    """Материал из набора Poly Haven (цвет, нормали, шероховатость) или из готовой картинки."""
    m = matte(name, (1, 1, 1), 0.6 if rough is None else rough)
    t, b = m.node_tree, m.node_tree.nodes["Principled BSDF"]

    def tex(i):
        n = t.nodes.new("ShaderNodeTexImage")
        n.image = i
        return n
    c = tex(img or image(f"{SRC}/ph/tex/{stem}_Diffuse.jpg"))
    if tint:
        px = tint(c.image)
        c.image = px
    t.links.new(c.outputs[0], b.inputs["Base Color"])
    if stem:
        nm = t.nodes.new("ShaderNodeNormalMap")
        t.links.new(tex(image(f"{SRC}/ph/tex/{stem}_nor_gl.jpg", False)).outputs[0], nm.inputs[1])
        t.links.new(nm.outputs[0], b.inputs["Normal"])
        if rough is None:
            s = t.nodes.new("ShaderNodeSeparateColor")
            t.links.new(tex(image(f"{SRC}/ph/tex/{stem}_arm.jpg", False)).outputs[0], s.inputs[0])
            t.links.new(s.outputs[1], b.inputs["Roughness"])
    return m


def remap(low, high):
    """Рисунок картинки в двух новых цветах."""
    def f(img):
        import numpy as np
        w, h = img.size
        a = np.empty(w * h * 4, np.float32)
        img.pixels.foreach_get(a)
        a = a.reshape(-1, 4)
        g = a[:, :3].mean(1)
        lo, hi = np.percentile(g, 3), np.percentile(g, 97)
        g = np.clip((g - lo) / (hi - lo), 0, 1)[:, None]
        a[:, :3] = np.array(low) * (1 - g) + np.array(high) * g
        n = bpy.data.images.new(img.name + "_c", w, h)
        n.pixels.foreach_set(a.ravel())
        n.pack()
        return n
    return f


def grid(name, w, h, nx, ny, f, uv, mat):
    """Лист nx x ny: f(u, v) -> точка, uv(u, v) -> развёртка."""
    b = bmesh.new()
    l = b.loops.layers.uv.new("uv")
    V = [[b.verts.new(f(i / nx, k / ny)) for i in range(nx + 1)] for k in range(ny + 1)]
    for k in range(ny):
        for i in range(nx):
            q = b.faces.new((V[k][i], V[k][i + 1], V[k + 1][i + 1], V[k + 1][i]))
            q.smooth = True
            for lp, (a, c) in zip(q.loops, ((i, k), (i + 1, k), (i + 1, k + 1), (i, k + 1))):
                lp[l].uv = uv(a / nx, c / ny)
    return add(name, b, mat)


def add(name, b, mat):
    me = bpy.data.meshes.new(name)
    b.to_mesh(me)
    b.free()
    me.materials.append(mat)
    o = bpy.data.objects.new(name, me)
    bpy.context.scene.collection.objects.link(o)
    return o


def box(name, lo, hi, mat, bevel=0.0, uv=1.0, hole=False):
    """Ящик с фаской, развёртка в единицах мира (uv повторов на единицу)."""
    b = bmesh.new()
    bmesh.ops.create_cube(b, size=1)
    lo, hi = Vector(lo), Vector(hi)
    for v in b.verts:
        v.co = Vector([lo[i] + (v.co[i] + 0.5) * (hi[i] - lo[i]) for i in range(3)])
    if bevel:
        bmesh.ops.bevel(b, geom=b.edges[:], offset=bevel, segments=3, profile=0.5, affect="EDGES")
    l = b.loops.layers.uv.new("uv")
    for q in b.faces:
        q.smooth = False
        n = q.normal
        k = max(range(3), key=lambda i: abs(n[i]))
        for lp in q.loops:
            c = lp.vert.co
            lp[l].uv = ((c.y, c.z), (c.x, c.z), (c.x, c.y))[k][0] * uv, ((c.y, c.z), (c.x, c.z), (c.x, c.y))[k][1] * uv
    return add(name, b, mat)


def lathe(name, prof, mat, seg=40, at=(0, 0, 0), uv=1.0):
    n = len(prof) - 1
    def f(u, v):
        r, z = prof[round(v * n)]
        a = -math.tau * u
        return Vector(at) + Vector((r * math.cos(a), r * math.sin(a), z))
    return grid(name, 1, 1, seg, n, lambda u, v: f(1 - u, v), lambda u, v: (u * uv, v * uv), mat)


def save(name, scale=1.0, tex=1024, base=True, turn=0.0, centre=False):
    o = join()
    o.data.transform(Matrix.Rotation(math.radians(turn), 4, "Z") @ Matrix.Scale(scale, 4))
    lo, hi = bounds()
    if base:
        o.data.transform(Matrix.Translation(Vector((-(lo.x + hi.x) / 2, -(lo.y + hi.y) / 2, -(lo.z + hi.z) / 2 if centre else -lo.z))))
    o.name = o.data.name = name
    used = {n.image for m in o.data.materials if m and m.use_nodes for n in m.node_tree.nodes if n.type == "TEX_IMAGE" and n.image}
    for i in used:
        k = tex / max(i.size)
        if k < 1:
            i.scale(max(4, int(i.size[0] * k)), max(4, int(i.size[1] * k)))
            i.pack()
    lo, hi = bounds()
    bpy.ops.export_scene.gltf(filepath=f"{OUT}/{name}.glb", export_format="GLB", export_yup=True, export_apply=True, export_animations=False, export_image_format="AUTO" if name == "fir" else "JPEG",
                              export_jpeg_quality=88, export_vertex_color="NONE", export_tangents=False)
    s = hi - lo
    print(f"MODEL {name:14} tris {sum(len(p.vertices) - 2 for p in o.data.polygons):7} size x {s.x:.2f} y {s.z:.2f} z {s.y:.2f}  {os.path.getsize(f'{OUT}/{name}.glb') // 1024} KB")


# ---------------------------------------------------------------- вещи
T = {}


def thing(f):
    T[f.__name__] = f
    return f


def simple(name, source, tris, tex=1024, scale=5.0, turn=0.0, test=None, centre=False):
    def f():
        ph(source)
        if test:
            keep(test)
        thin(tris)
        save(name, scale, tex, turn=turn, centre=centre)
    T[name] = f


has = lambda *w: lambda o: any(x in o.name for x in w)
simple("chair", "dining_chair_02", 14000)
simple("buffet", "vintage_cabinet_01", 40000)
simple("cabinet", "painted_wooden_cabinet_02", 1000)
simple("stove", "electric_stove", 15000)
simple("lamp", "modern_ceiling_lamp_01", 6000, 512)


@thing
def candles():
    # огонь у модели нарисован на карточках: их убрать, в игре горят светящиеся капли
    ph("brass_candleholders")
    keep(has("_02"))
    o = join()
    fl = [k for k, m in enumerate(o.data.materials) if "_fl" in m.name]
    lo, hi = bounds()
    mid = Vector(((lo.x + hi.x) / 2, (lo.y + hi.y) / 2, lo.z))
    b = bmesh.new()
    b.from_mesh(o.data)
    F = [f for f in b.faces if f.material_index in fl]
    P = sorted(tuple(round(c * 5, 3) for c in f.calc_center_median() - mid) for f in F)
    print("FLAME", P[::max(1, len(P) // 8)])
    bmesh.ops.delete(b, geom=F, context="FACES")
    b.to_mesh(o.data)
    b.free()
    o.data.materials.pop(index=fl[0])
    thin(7400)
    save("candles", 5.0, 1024)


def bottle(name, which, tint):
    # стекло непрозрачное: внутри вино, на свету почти чёрное
    def f():
        ph("wine_bottles_01")
        keep(has(which))
        for o in meshes():
            for k, m in enumerate(o.data.materials):
                if "glass" in m.name or "_wine_" in m.name:
                    o.data.materials[k] = matte("glass" if "glass" in m.name else "wine", tint, 0.08)
        thin(8200)
        save(name, 5.0)
    T[name] = f


bottle("champagne", "champagne", (0.012, 0.045, 0.02))
bottle("wine", "bordeaux", (0.03, 0.006, 0.008))
simple("lemon", "lemon", 1500, 512, centre=True)
simple("pomegranate", "food_pomegranate_01", 4000, 512, centre=True)
simple("onion", "yellow_onion", 2500, 512, centre=True)
simple("croissant", "croissant", 2000, 512, centre=True)
simple("carrotcake", "carrot_cake", 9000)
simple("cake", "strawberry_chocolate_cake", 14000)
simple("glasses", "round_spectacles", 6000, 512, centre=True)
simple("fish", "russian_food_cans_01", 652, 512, 8.0, test=has("fish"))
simple("milk", "russian_food_cans_01", 652, 512, 7.0, test=has("cond"))
simple("salt", "russian_food_cans_01", 100, 512, 6.0, test=has("salt"))
simple("teapot", "tea_set_01", 10000, test=has("teapot"))
simple("cup", "tea_set_01", 3500, 512, test=has("cup_small_01"))
simple("plate", "tea_set_01", 3200, 512, 7.0, test=has("large_circular"))
simple("dish", "tea_set_01", 3200, 1024, 11.5, test=has("large_circular"))
simple("saucer", "tea_set_01", 2900, 512, test=has("saucer_circular_03"))
simple("pot", "pot_enamel_01", 8000)


@thing
def clock():
    # стрелки на 23:58
    ph("wall_clock")
    for o in meshes():
        for key, at in (("hours", 359.0), ("minute", 348.0), ("second", 0.0)):
            if key in o.name:
                far = max((v.co for v in o.data.vertices), key=lambda c: c.x ** 2 + c.z ** 2)
                now = math.degrees(math.atan2(far.x, far.z))
                o.data.transform(Matrix.Rotation(math.radians(at - now), 4, "Y"))
    save("clock", 7.0, 512)


def soviet(name, box_, mats, scale=5.0 / 100, tex=1024, centre=False, turn=0.0, tris=9000):
    def f():
        sk("soviet")
        keep(lambda o: any(o.data.materials[0].name == m for m in mats))
        lo, hi = Vector(box_[0]), Vector(box_[1])
        loose(lambda a, b, m: all(a[i] >= lo[i] - 0.2 and b[i] <= hi[i] + 0.2 for i in range(3)))
        thin(tris)
        save(name, scale, tex, centre=centre, turn=turn)
    T[name] = f


PEEL = ("Peel", "Cut_side_1", "Cut_side_2")
soviet("board", ((-43.3, 80.5, 72.7), (-13.2, 105, 85)), ("Kolbasa_cutted", "Kolbasa_peel", "Material.007", "Fanera", "Wood", "Metal_kolbasa") + PEEL, tex=512)
soviet("cucumbers", ((-46.5, 38.7, 72.7), (-15.5, 81.9, 76.4)), ("Plate_material",) + PEEL, tex=512)
soviet("cucumber", ((-31.9, -108.8, 86.6), (-28.6, -98.0, 90.9)), PEEL, 7.0 / 100, 512, True)
soviet("salami", ((-28.4, -105.3, 139.2), (-15.7, -100.7, 144.0)), ("Kolbasa_cutted", "Kolbasa_peel"), 9.0 / 100, 512, True)
soviet("slice", ((-26.8, -62.1, 132.0), (-26.4, -59.4, 134.7)), PEEL, 7.0 / 100, 256, True)


@thing
def mandarin():
    sk("mandarin")
    thin(4000)
    save("mandarin", 0.38 / 9.7, 1024, centre=True)


@thing
def gift():
    sk("gift")
    save("gift", 1.6 / 1.88, 1024)


@thing
def fir():
    sk("fir")
    save("fir", 9.6 / 10.9, 512)


def glass(name, which, height, tris):
    def f():
        sk("glass")
        keep(lambda o: o.name.startswith(which + "_Material_0"))
        lo, hi = bounds()
        for o in meshes():
            o.data.materials.clear()
            o.data.materials.append(matte("glass", (0.9, 0.95, 1.0), 0.05))
        thin(tris)
        save(name, height / (hi.z - lo.z))
    T[name] = f


glass("flute", "Cylinder.005", 1.15, 5000)
glass("tumbler", "Cylinder.004", 0.5, 3000)
glass("decanter", "Cylinder.041", 1.5, 8000)


@thing
def fork():
    # вилка: лист с изгибом, зубцы, скруглённый черенок
    steel = matte("steel", (0.72, 0.72, 0.74), 0.24, 1.0)
    curve = lambda y: 0.05 * math.sin((y + 0.5) * 2.6) ** 2
    def bar(x0, x1, y0, y1, wide=lambda t: 1.0, n=16):
        b = bmesh.new()
        rows = []
        for i in range(n + 1):
            t = i / n
            y, k = y0 + (y1 - y0) * t, wide(t)
            c, h = (x0 + x1) / 2, (x1 - x0) / 2 * k
            rows.append([b.verts.new((c + dx * h, y, curve(y) + dz)) for dx, dz in ((-1, 0.0), (-0.7, 0.014), (0.7, 0.014), (1, 0.0), (0.7, -0.008), (-0.7, -0.008))])
        for a, c in zip(rows, rows[1:]):
            for i in range(6):
                b.faces.new((a[i], a[(i + 1) % 6], c[(i + 1) % 6], c[i])).smooth = True
        b.faces.new(rows[0]); b.faces.new(rows[-1])
        bmesh.ops.recalc_face_normals(b, faces=b.faces[:])
        add("f", b, steel)
    bar(-0.05, 0.05, -0.55, 0.12, lambda t: 0.95 - 0.62 * math.sin(math.pi * min(t * 1.15, 1.0)) ** 0.7)
    bar(-0.085, 0.085, 0.1, 0.27, lambda t: 0.3 + 0.7 * math.sin(t * math.pi / 2))
    for i in range(4):
        x = -0.07 + 0.0467 * i
        bar(x - 0.014, x + 0.014, 0.25, 0.52, lambda t: 1.0 - 0.6 * t ** 4)
    save("fork", 1.0, centre=True)


@thing
def olivier():
    # таз оливье на блюде: в него можно вляпаться. Радиус блюда 1.6, горка 1.3
    sk("soviet")
    keep(lambda o: False)
    r = random.Random(7)
    kinds = [(matte("potato", (0.86, 0.74, 0.42), 0.45), 9), (matte("egg", (0.93, 0.9, 0.8), 0.4), 5), (matte("carrot", (0.85, 0.28, 0.04), 0.4), 5),
             (matte("ham", (0.75, 0.33, 0.3), 0.4), 5), (matte("pickle", (0.33, 0.42, 0.1), 0.35), 3), (matte("pea", (0.28, 0.45, 0.07), 0.3), 6)]
    bag = [k for k, (m, n) in enumerate(kinds) for _ in range(n)]
    B = [bmesh.new() for _ in kinds]
    top = lambda q: 0.1 + 0.62 * max(0.0, 1 - q ** 2.6) ** 0.7
    for _ in range(2100):
        a, q = r.random() * math.tau, math.sqrt(r.random())
        x, y = q * 1.3 * math.cos(a), q * 1.3 * math.sin(a)
        z = top(q) + 0.09 * noise.noise(Vector((x, y, 0)) * 2.4) - 0.05 * r.random()
        k = r.choice(bag)
        M = Matrix.Translation((x, y, z)) @ Matrix.Rotation(r.random() * 6, 4, Vector((r.random() - 0.5, r.random() - 0.5, r.random()))) @ Matrix.Scale(r.uniform(0.85, 1.25), 4)
        if kinds[k][0].name == "pea":
            bmesh.ops.create_icosphere(B[k], subdivisions=2, radius=0.045, matrix=M)
        else:
            t = bmesh.new()
            bmesh.ops.create_cube(t, size=0.095)
            bmesh.ops.bevel(t, geom=t.edges[:], offset=0.013, segments=1, affect="EDGES")
            t.transform(M)
            me = bpy.data.meshes.new("t")
            t.to_mesh(me)
            t.free()
            B[k].from_mesh(me)
    for b, (m, _) in zip(B, kinds):
        for q in b.faces:
            q.smooth = True
        add("salad", b, m)
    n = 14
    lathe("mayo", [(1.32 * k / n, top(k / n) - 0.03) for k in range(n + 1)][::-1], matte("mayo", (0.93, 0.87, 0.66), 0.35))
    lathe("dish", [(0.0, 0.03), (1.2, 0.03), (1.45, 0.13), (1.6, 0.17), (1.6, 0.13), (1.3, 0.0), (0.0, 0.0)], matte("china", (0.82, 0.82, 0.78), 0.12))
    save("olivier")


@thing
def torte():
    # торт с ягодами: сам торт радиусом 1.3, тарелка своя
    sk("torte")
    save("torte", 1.62 / 23.77, 1024)


def zil(name, test, hinge=None):
    """Холодильник: дверца отдельно, петля в начале координат, закрытая смотрит вдоль -X."""
    sk("fridge")
    keep(lambda o: test(o.name))
    o = join()
    if hinge:
        h = Vector(hinge)
        far = max((v.co for v in o.data.vertices), key=lambda c: (Vector((c.x, c.y)) - h).length)
        a = math.atan2(far.y - h.y, far.x - h.x)
        print("DOOR far", tuple(far), "angle", math.degrees(a))
        o.data.transform(Matrix.Rotation(math.pi - a, 4, "Z") @ Matrix.Translation((-h.x, -h.y, 0)))
    # стенки у автора односторонние, а внутрь тоже смотрят
    b = bmesh.new()
    b.from_mesh(o.data)
    d = bmesh.ops.duplicate(b, geom=b.verts[:] + b.edges[:] + b.faces[:])["geom"]
    bmesh.ops.reverse_faces(b, faces=[f for f in d if isinstance(f, bmesh.types.BMFace)])
    b.to_mesh(o.data)
    b.free()
    save(name, 5.6, 1024, base=False)


@thing
def fridge():
    zil("fridge", lambda n: "Milk" not in n and "Plane.019" not in n)


@thing
def fridgedoor():
    zil("fridgedoor", lambda n: "Plane.019" in n, (0.368, -0.509))


@thing
def knife():
    # поварской нож: ручка в начале координат, лезвие вдоль +X, режет вниз
    sk("knives")
    keep(lambda o: o.name.startswith("knife 5"))
    o = join()
    o.data.transform(Matrix.Rotation(-math.pi / 2, 4, "X") @ Matrix.Rotation(-math.pi / 2, 4, "Z") @ Matrix.Translation((0, -0.35, 0)))
    save("knife", 2.3, 512, base=False)


def cubes(name, colour, size):
    def f():
        random.seed(name)
        m = matte(name, colour, 0.38)
        b = bmesh.new()
        bmesh.ops.create_cube(b, size=size)
        bmesh.ops.subdivide_edges(b, edges=b.edges[:], cuts=7, use_grid_fill=True)
        for v in b.verts:
            q = v.co / (size / 2)
            v.co = Vector(math.copysign(min(abs(c), 0.86) + 0.14 * math.tanh(max(abs(c) - 0.86, 0) * 4), c) for c in q) * (size / 2)
            v.co *= 1 - 0.07 * max(0.0, (sum(abs(c) ** 6 for c in q)) - 1.0) / 2
        for v in b.verts:
            v.co += Vector((noise.noise(v.co * 14), noise.noise(v.co * 14 + Vector((9, 0, 0))), noise.noise(v.co * 14 + Vector((0, 9, 0))))) * size * 0.07
        for q in b.faces:
            q.smooth = True
        add(name, b, m)
        save(name, centre=True)
    T[name] = f


cubes("carrot", (0.86, 0.25, 0.03), 0.18)


@thing
def meat():
    # волокна мяса для начинки
    m = matte("meat", (0.2, 0.06, 0.03), 0.5)
    r = random.Random(3)
    b = bmesh.new()
    for i in range(9):
        t = bmesh.new()
        bmesh.ops.create_icosphere(t, subdivisions=3, radius=1)
        s = Vector((0.17 * r.uniform(0.7, 1.1), 0.028 * r.uniform(0.8, 1.3), 0.024))
        o = Vector((r.uniform(-0.03, 0.03), r.uniform(-0.06, 0.06), r.uniform(-0.035, 0.035)))
        for v in t.verts:
            n = noise.noise(v.co * 2.2 + o * 90)
            v.co = Vector(v.co[k] * s[k] for k in range(3)) * (1 + 0.45 * n) + o + Vector((0, 0.02 * math.sin(v.co.x * 2 + i), 0))
        t.transform(Matrix.Rotation(r.uniform(-0.25, 0.25), 4, "Z"))
        me = bpy.data.meshes.new("t"); t.to_mesh(me); t.free(); b.from_mesh(me)
    for q in b.faces:
        q.smooth = True
    add("meat", b, m)
    save("meat", centre=True)


@thing
def ring():
    # кружок варёной моркови с гранёным краем
    m = matte("ring", (0.88, 0.27, 0.03), 0.35)
    prof = [(0.0, 0.018), (0.05, 0.02), (0.11, 0.018), (0.125, 0.008), (0.125, -0.008), (0.11, -0.018), (0.0, -0.018)][::-1]
    o = lathe("ring", prof, m, 48)
    for v in o.data.vertices:
        a = math.atan2(v.co.y, v.co.x)
        k = 1 + 0.07 * math.cos(a * 8) * (v.co.xy.length / 0.125)
        v.co.x *= k; v.co.y *= k
    save("ring", centre=True)


@thing
def parsley():
    # веточка петрушки: стебли и рассечённые листья
    leaf, stem = matte("leaf", (0.06, 0.26, 0.03), 0.5), matte("stem", (0.16, 0.36, 0.07), 0.5)
    b, s = bmesh.new(), bmesh.new()
    r = random.Random(11)
    def blade(M, size):
        pts = []
        for i in range(29):
            a = math.pi * (i / 28 * 1.5 - 0.75)
            k = size * (0.62 + 0.38 * abs(math.cos(a * 2.5))) * (0.82 + 0.18 * abs(math.cos(a * 10)))
            pts.append(b.verts.new(M @ Vector((k * math.sin(a), k * math.cos(a), 0.12 * k * math.cos(a * 5)))))
        c = b.verts.new(M @ Vector((0, 0, 0.0)))
        for p, q in zip(pts, pts[1:]):
            f = b.faces.new((c, q, p)); f.smooth = True
    def stick(a, c, w):
        z = (c - a).to_track_quat("Z", "Y").to_matrix().to_4x4()
        bmesh.ops.create_cone(s, segments=8, radius1=w, radius2=w * 0.7, depth=(c - a).length, matrix=Matrix.Translation((a + c) / 2) @ z)
    for i in range(7):
        a = i * 0.9 + r.random() * 0.4
        l = r.uniform(0.14, 0.24)
        tip = Vector((l * math.cos(a), l * math.sin(a), 0.1 + 0.1 * r.random()))
        stick(Vector(), tip, 0.007)
        for da, t, k in ((0, 1.0, 0.075), (0.9, 0.9, 0.06), (-0.9, 0.9, 0.06), (1.1, 0.65, 0.05), (-1.1, 0.65, 0.05)):
            M = Matrix.Translation(tip * t) @ Matrix.Rotation(a - math.pi / 2 + da, 4, "Z") @ Matrix.Rotation(0.25 - r.random() * 0.4, 4, "X")
            blade(M, k)
    o = add("leaf", b, leaf)
    o.modifiers.new("s", "SOLIDIFY").thickness = 0.006
    bpy.context.view_layer.objects.active = o
    bpy.ops.object.modifier_apply(modifier="s")
    for f in s.faces:
        f.smooth = True
    add("stem", s, stem)
    save("parsley")


@thing
def remote():
    body, key = matte("body", (0.02, 0.02, 0.024), 0.42), matte("key", (0.22, 0.22, 0.24), 0.6)
    red = matte("red", (0.6, 0.03, 0.02), 0.5)
    box("body", (-0.15, -0.48, 0), (0.15, 0.48, 0.11), body, 0.03)
    for y in range(8):
        for x in range(3):
            c = Vector((-0.085 + 0.085 * x, 0.36 - 0.095 * y, 0.112))
            box("key", c - Vector((0.028, 0.026, 0.02)), c + Vector((0.028, 0.026, 0.014)), red if (x, y) == (0, 0) else key, 0.009)
    save("remote", centre=True)


# ---------------------------------------------------------------- стол и комната
LONG, WIDE, HIGH = 21.0, 5.0, 3.75


@thing
def table():
    """Стол и скатерть из набора «Soviet dinner table»: рисунок тот же, форма длиннее, края лежат складками."""
    sk("soviet")
    cloth = [o for o in meshes() if o.data.materials[0].name == "Material.001"][0].data.materials[0]
    img = [n.image for n in cloth.node_tree.nodes if n.type == "TEX_IMAGE"][0]
    print("CLOTH", img.name, img.size[:])
    keep(lambda o: False)
    m = textured("cloth", img=img, rough=0.85)
    lx, ly, r = LONG / 2, WIDE / 2, 0.09
    drop = 1.05
    # обход края: длина вдоль периметра -> точка и нормаль
    per = [(-lx, -ly), (lx, -ly), (lx, ly), (-lx, ly)]
    grid("top", 1, 1, 96, 24, lambda u, v: Vector(((u - 0.5) * 2 * lx, (v - 0.5) * 2 * ly, HIGH + 0.012 * noise.noise(Vector((u * 30, v * 7, 0))))), lambda u, v: (u * LONG / 7.0, v * WIDE / 7.0), m)
    P = 2 * (LONG + WIDE)
    def edge(s):
        s %= P
        for (a, b, n) in ((LONG, (-lx, -ly), (1, 0, 0, -1)), (WIDE, (lx, -ly), (0, 1, 1, 0)), (LONG, (lx, ly), (-1, 0, 0, 1)), (WIDE, (-lx, ly), (0, -1, -1, 0))):
            if s <= a:
                p = Vector((b[0] + n[0] * s, b[1] + n[1] * s))
                c = min(s, a - s)
                return p, Vector((n[2], n[3])), c, s, a
            s -= a
    def skirt(u, v):
        p, n, c, s, a = edge(u * P)
        t = v * drop
        w = min(v * 1.4, 1.0)
        out = 0.03 + 0.11 * w * (0.6 + math.sin(u * P * 2.9 + 1.7 * math.sin(u * P * 0.83)) * 0.75)
        # угол: складка наружу
        k = max(0.0, 1 - c / 0.7)
        out += 0.22 * w * k * k
        along = Vector((-n.y, n.x)) * (0.0 if c > 0.7 else 0.0)
        z = HIGH - r * (1 - math.cos(min(v * 6, 1) * math.pi / 2)) - t - 0.03 * math.sin(u * P * 1.3)
        q = p + n * out * min(v * 5, 1.0) + along
        return Vector((q.x, q.y, z if v > 0 else HIGH))
    def suv(u, v):
        p, n, c, s, a = edge(u * P)
        q = p + n * v * drop
        return (q.x + lx) / 7.0, (q.y + ly) / 7.0
    grid("skirt", 1, 1, 1160, 14, skirt, suv, m).data.flip_normals()
    wood = textured("wood", "herringbone_parquet", rough=0.45, tint=remap((0.09, 0.04, 0.018), (0.2, 0.1, 0.045)))
    box("frame", (-lx + 0.3, -ly + 0.3, HIGH - 0.75), (lx - 0.3, ly - 0.3, HIGH - 0.05), wood, 0.02, 0.4)
    prof = [(0.0, 0.0), (0.13, 0.0), (0.15, 0.06), (0.13, 0.2), (0.17, 0.32), (0.19, 0.42), (0.15, 0.52), (0.13, 0.6), (0.16, 1.1), (0.2, 1.7), (0.21, 2.05), (0.15, 2.2), (0.19, 2.28), (0.19, 2.36), (0.14, 2.44), (0.22, 2.5), (0.22, 3.05)]
    for x in (-lx + 0.7, 0.0, lx - 0.7):
        for y in (-ly + 0.55, ly - 0.55):
            lathe("leg", prof, wood, 28, (x, y, 0))
    save("table", base=False)


RX, RZ, TOP = 27.5, 9.0, 13.0  # половины комнаты и высота
WINDOWS = ((-22.5, -16.5), (-10.5, -4.5), (12.5, 18.5))
DOOR = (3.2, 6.8)  # дверь хозяйки в той же стене
IN = 0.03  # наличник закрывает торец стены: грани не лежат в одной плоскости


def shell(name, test):
    """Стены, пол, окна, шторы; пол отдельной моделью, чтобы только ему дать крупную текстуру."""
    floor = textured("floor", "herringbone_parquet", rough=0.42)
    paper = textured("paper", "floral_jacquard", rough=0.9, tint=remap((0.42, 0.44, 0.3), (0.62, 0.6, 0.42)))
    panel = textured("panel", "painted_plaster_wall", rough=0.6, tint=remap((0.13, 0.27, 0.27), (0.2, 0.36, 0.35)))
    white, trim = matte("white", (0.8, 0.78, 0.72), 0.75), matte("trim", (0.75, 0.7, 0.6), 0.4)
    cloth = textured("curtain", "rough_linen", rough=0.9, tint=remap((0.62, 0.42, 0.2), (0.85, 0.66, 0.38)))
    # в Blender ось Y смотрит в -Z мира
    def slab(n, x0, x1, y0, y1, z0, z1, m, uv, bevel=0.0):
        box(n, (min(x0, x1), min(y0, y1), z0), (max(x0, x1), max(y0, y1), z1), m, bevel, uv)
    slab("floor", -RX, RX + 4, -RZ, RZ, -0.2, 0.0, floor, 0.16)
    slab("ceil", -RX, RX + 4, -RZ, RZ, TOP, TOP + 0.2, white, 0.2)
    def wall(axis, at, out, a0, a1, z0, z1, trim0=0.0, trim1=0.0):
        """Стена от a0 до a1: низ крашеный, верх в обоях. trim0/1: насколько раньше кончаются рейки (там наличник двери)."""
        b0, b1 = a0 + trim0, a1 - trim1
        for lo, hi, m, uv, d in ((z0, min(z1, 4.6), panel, 0.12, 0.0), (max(z0, 4.6), z1, paper, 0.26, 0.0)):
            if hi <= lo:
                continue
            if axis == "x":
                slab("wall", at, at + out * 0.3, a0, a1, lo, hi, m, uv)
            else:
                slab("wall", a0, a1, at, at + out * 0.3, lo, hi, m, uv)
        if z0 < 4.6 < z1 + 0.1:
            t = 0.07
            if axis == "x":
                slab("rail", at - out * t, at, b0, b1, 4.52, 4.72, trim, 1, 0.02)
            else:
                slab("rail", b0, b1, at - out * t, at, 4.52, 4.72, trim, 1, 0.02)
        if z0 == 0:
            if axis == "x":
                slab("plinth", at - out * 0.12, at, b0, b1, 0.0, 0.5, trim, 1, 0.03)
            else:
                slab("plinth", b0, b1, at - out * 0.12, at, 0.0, 0.5, trim, 1, 0.03)
        if z1 == TOP:
            if axis == "x":
                slab("cornice", at - out * 0.3, at, a0, a1, TOP - 0.35, TOP, white, 1, 0.12)
            else:
                slab("cornice", a0, a1, at - out * 0.3, at, TOP - 0.35, TOP, white, 1, 0.12)
    wall("x", -RX, -1, -RZ, RZ, 0, TOP)
    wall("y", -RZ, -1, -RX, RX, 0, TOP)
    # дальняя стена: окна и дверь хозяйки
    holes = sorted((*WINDOWS, DOOR))
    edge = [-RX, *(x for h in holes for x in h), RX]
    for i in range(0, len(edge), 2):
        wall("y", RZ, 1, edge[i], edge[i + 1], 0, TOP, 0.2 * (edge[i] == DOOR[1]), 0.2 * (edge[i + 1] == DOOR[0]))
    wall("y", RZ, 1, *DOOR, 10.0, TOP)
    for x0, x1 in ((DOOR[0] - 0.35, DOOR[0] + IN), (DOOR[1] - IN, DOOR[1] + 0.35)):
        slab("jamb", x0, x1, RZ - 0.1, RZ + 0.35, 0.0, 10.35, white, 1, 0.05)
    slab("jamb", DOOR[0] - 0.34, DOOR[1] + 0.34, RZ - 0.09, RZ + 0.34, 10.0 - IN, 10.34, white, 1, 0.05)
    slab("floor", DOOR[0] - 2, DOOR[1] + 2.5, RZ, RZ + 4, -0.2, 0.0, floor, 0.16)
    for a, b in WINDOWS:
        wall("y", RZ, 1, a, b, 0, 4.0)
        wall("y", RZ, 1, a, b, 11.0, TOP)
        slab("sill", a - 0.3, b + 0.3, RZ - 0.7, RZ + 0.3, 3.95, 4.15, white, 1, 0.04)
        for x0, x1 in ((a, a + 0.25), (b - 0.25, b), ((a + b) / 2 - 0.16, (a + b) / 2 + 0.16)):
            slab("frame", x0, x1, RZ + 0.02, RZ + 0.24, 4.1, 11.0, white, 1, 0.04)
        for z in (4.1, 9.0, 10.75):
            slab("frame", a, b, RZ + 0.04, RZ + 0.22, z, z + 0.25, white, 1, 0.04)
        lathe("rod", [(0.0, a - 1.2), (0.09, a - 1.2), (0.09, b + 1.2), (0.0, b + 1.2)], trim, 16)
        rod = meshes()[-1]
        rod = [o for o in meshes() if o.name.startswith("rod")][-1]
        rod.data.transform(Matrix.Translation((0, RZ - 0.45, 11.7)) @ Matrix.Rotation(math.pi / 2, 4, "Y"))
        for x0, x1 in ((a - 1.0, a + 1.2), (b - 1.2, b + 1.0)):
            def f(u, v, x0=x0, x1=x1):
                fold = math.sin(u * 34 + 1.4 * math.sin(u * 9)) * (0.13 + 0.05 * v)
                return Vector((x0 + (x1 - x0) * u, RZ - 0.45 + fold, 11.7 - v * 9.6))
            o = grid("curtain", 1, 1, 150, 12, f, lambda u, v: (u * 1.0, v * 3.2), cloth)
            o.data.flip_normals()
            s = o.modifiers.new("s", "SOLIDIFY")
            s.thickness = 0.03
            bpy.context.view_layer.objects.active = o
            bpy.ops.object.modifier_apply(modifier="s")
    # стена с дверью: проём z мира 3.2..6.8 -> y Blender -6.8..-3.2
    wall("x", RX, 1, -RZ, -6.8, 0, TOP, 0, 0.2)
    wall("x", RX, 1, -3.2, RZ, 0, TOP, 0.2, 0)
    wall("x", RX, 1, -6.8, -3.2, 10.0, TOP)
    for y0, y1 in ((-7.15, -6.8 + IN), (-3.2 - IN, -2.85)):
        slab("jamb", RX - 0.1, RX + 0.35, y0, y1, 0.0, 10.35, white, 1, 0.05)
    slab("jamb", RX - 0.09, RX + 0.34, -7.14, -2.86, 10.0 - IN, 10.34, white, 1, 0.05)
    keep(test)
    save(name, base=False)


@thing
def room():
    shell("room", lambda o: o.name != "floor")


@thing
def floor():
    shell("floor", lambda o: o.name == "floor")


@thing
def door():
    # полотно двери: петля в начале координат, полотно вдоль -Z мира
    white, brass = matte("white", (0.78, 0.75, 0.68), 0.45), matte("brass", (0.65, 0.42, 0.15), 0.3, 1.0)
    box("leaf", (-0.09, 0.0, 0.05), (0.09, 3.5, 9.95), white, 0.02)
    for z0, z1 in ((0.7, 3.6), (4.6, 9.3)):
        for y0, y1 in ((0.45, 1.6), (1.9, 3.05)):
            for s in (-1, 1):
                # рамка из четырёх реек и филёнка внутри: ни одна грань не лежит на другой
                w = 0.14
                x = lambda d: (min(0.05 * s, s * d), max(0.05 * s, s * d))
                for a, b, c, e, d in ((y0, y1, z0, z0 + w, 0.13), (y0, y1, z1 - w, z1, 0.13), (y0, y0 + w, z0 + 0.02, z1 - 0.02, 0.127), (y1 - w, y1, z0 + 0.02, z1 - 0.02, 0.127), (y0 + 0.26, y1 - 0.26, z0 + 0.26, z1 - 0.26, 0.118)):
                    box("panel", (x(d)[0], a, c), (x(d)[1], b, e), white, 0.02)
    for s in (-1, 1):
        box("plate", (min(0, s * 0.12), 3.12, 4.3), (max(0, s * 0.12), 3.32, 5.3), brass, 0.02)
        o = lathe("knob", [(0.05, 0.1), (0.05, 0.3), (0.13, 0.34), (0.17, 0.44), (0.13, 0.54), (0.0, 0.57)], brass, 24)
        o.data.transform(Matrix.Translation((0, 3.22, 4.9)) @ Matrix.Rotation(s * math.pi / 2, 4, "Y"))
    save("door", base=False)


for name, f in T.items():
    if not ONLY or name in ONLY:
        empty()
        try:
            f()
        except Exception as e:
            import traceback
            traceback.print_exc()
            print("FAILED", name, e)

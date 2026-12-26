"""Щенок: неподвижная модель автора -> скелет, веса и клипы, посчитанные здесь же (походка = обратная кинематика лап).

  blender -b --factory-startup -P tools/puppy.py -- <исходник.glb> assets-src/dog.glb [папка для проверочных кадров]

Модель смотрит в -X, вверх Z, единицы автора: рост 24. Углы в плоскости X-Z, градусы.
"""
import math, os, sys
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

SRC, OUT, *SHOW = sys.argv[sys.argv.index("--") + 1:]
FPS = 30
SCALE = 0.1  # файл сразу в единицах игры
R = math.radians

bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=SRC)
dog = next(o for o in bpy.data.objects if o.type == "MESH")
bpy.context.view_layer.objects.active = dog
dog.select_set(True)
dog.data.transform(dog.matrix_world)
dog.parent = None
dog.matrix_world = Matrix()
for o in list(bpy.data.objects):
    if o != dog:
        bpy.data.objects.remove(o)
bpy.ops.object.mode_set(mode="EDIT")
bpy.ops.mesh.select_all(action="SELECT")
bpy.ops.mesh.remove_doubles(threshold=1e-3)
bpy.ops.object.mode_set(mode="OBJECT")
if dog.data.has_custom_normals:
    bpy.ops.mesh.customdata_custom_splitnormals_clear()
bpy.ops.object.shade_smooth()

# --- кости: имя -> (родитель, начало, конец)
B = {
    "root": (None, (0, 0, 0), (0, 0, 3)),
    "pelvis": ("root", (6.5, 0, 14), (2, 0, 14.3)),
    "belly": ("pelvis", (2, 0, 14.3), (-3, 0, 14)),
    "chest": ("belly", (-3, 0, 14), (-8, 0, 15.2)),
    "neck": ("chest", (-8, 0, 15.2), (-11.5, 0, 19.8)),
    "head": ("neck", (-11.5, 0, 19.8), (-19.5, 0, 20.3)),
    "tail1": ("pelvis", (8.8, 0, 16.2), (11.2, 0, 17.6)),
    "tail2": ("tail1", (11.2, 0, 17.6), (13.6, 0, 19.3)),
    "tail3": ("tail2", (13.6, 0, 19.3), (16.1, 0, 21.7)),
}
for s, y in (("L", 1), ("R", -1)):
    B |= {
        f"ear1{s}": ("head", (-12.9, 2.7 * y, 22.4), (-13.0, 3.4 * y, 20.2)),
        f"ear2{s}": (f"ear1{s}", (-13.0, 3.4 * y, 20.2), (-13.0, 3.3 * y, 17.6)),
        f"fleg1{s}": ("chest", (-6.4, 2.9 * y, 12.7), (-5.3, 2.9 * y, 7.6)),
        f"fleg2{s}": (f"fleg1{s}", (-5.3, 2.9 * y, 7.6), (-6.1, 2.6 * y, 2.9)),
        f"fleg3{s}": (f"fleg2{s}", (-6.1, 2.6 * y, 2.9), (-8.4, 2.6 * y, 0.6)),
        f"hleg1{s}": ("pelvis", (7.4, 2.5 * y, 13.4), (6.2, 2.7 * y, 8.4)),
        f"hleg2{s}": (f"hleg1{s}", (6.2, 2.7 * y, 8.4), (11.0, 2.3 * y, 5.9)),
        f"hleg3{s}": (f"hleg2{s}", (11.0, 2.3 * y, 5.9), (10.4, 2.3 * y, 1.6)),
        f"hleg4{s}": (f"hleg3{s}", (10.4, 2.3 * y, 1.6), (8.2, 2.3 * y, 0.6)),
    }
arm = bpy.data.objects.new("puppy", bpy.data.armatures.new("puppy"))
bpy.context.scene.collection.objects.link(arm)
bpy.context.view_layer.objects.active = arm
bpy.ops.object.mode_set(mode="EDIT")
for n, (p, a, b) in B.items():
    e = arm.data.edit_bones.new(n)
    e.head, e.tail, e.roll = a, b, 0
    e.parent = arm.data.edit_bones[p] if p else None
    e.use_deform = n != "root"
bpy.ops.object.mode_set(mode="OBJECT")
bpy.ops.object.select_all(action="DESELECT")
dog.select_set(True)
arm.select_set(True)
bpy.ops.object.parent_set(type="ARMATURE_AUTO")
V = np.array([v.co for v in dog.data.vertices])
none = sum(1 for v in dog.data.vertices if sum(g.weight for g in v.groups) < 0.01)
print("PUPPY verts", len(V), "без весов", none)
# живот и бока не идут за лапами: выше плеча вес лап мягко сходит на нет
names = [g.name for g in dog.vertex_groups]
for v in dog.data.vertices:
    w = {names[g.group]: g.weight for g in v.groups}
    for n in list(w):
        if n[1:4] == "leg" and n[4] == "1":
            top = B[n][1][2]
            w[n] *= 1 - min(max((v.co.z - top + 1.5) / 3.5, 0), 1)
        if n.startswith(("fleg", "hleg")) and (v.co.y > 0.4 and n[-1] == "R" or v.co.y < -0.4 and n[-1] == "L"):
            w[n] = 0
    if sum(w.values()) < 0.05:
        near = min((b for b in B if b != "root"), key=lambda b: (v.co - (Vector(B[b][1]) + Vector(B[b][2])) / 2).length)
        w[near] = 1.0
    top4 = sorted(w.items(), key=lambda x: -x[1])[:4]
    t = sum(x for _, x in top4)
    for n in w:
        dog.vertex_groups[n].add([v.index], 0, "REPLACE")
    for n, x in top4:
        if n not in names:
            dog.vertex_groups.new(name=n)
            names.append(n)
        dog.vertex_groups[n].add([v.index], x / t, "REPLACE")

rest = {b.name: b.matrix_local.copy() for b in arm.data.bones}
HEAD = {n: Vector(b[1]) for n, b in B.items()}
TAIL = {n: Vector(b[2]) for n, b in B.items()}


def turn(pitch=0.0, yaw=0.0, roll=0.0):
    """pitch > 0 = нос вверх (модель смотрит в -X)."""
    return (Quaternion((0, 0, 1), R(yaw)) @ Quaternion((0, 1, 0), R(pitch)) @ Quaternion((1, 0, 0), R(roll))).to_matrix().to_4x4()


def about(p, m):
    return Matrix.Translation(p) @ m @ Matrix.Translation(-p)


def swing(a, b):
    """Поворот вокруг Y, переводящий направление a в b (плоскость X-Z)."""
    return math.atan2(b.x, b.z) - math.atan2(a.x, a.z)


def pose(lift=0.0, fwd=0.0, pelvis=0.0, belly=0.0, chest=0.0, neck=0.0, head=0.0, yaw=0.0, tilt=0.0, wag=0.0, tail=0.0, ears=0.0, sway=0.0, feet=None):
    """Мир каждой кости как преобразование от покоя. feet: лапа -> (dx, dz, поворот кисти)."""
    W = {"root": Matrix()}
    W["pelvis"] = Matrix.Translation((-fwd, sway, lift)) @ about(HEAD["pelvis"], turn(pelvis))
    W["belly"] = W["pelvis"] @ about(HEAD["belly"], turn(belly))
    W["chest"] = W["belly"] @ about(HEAD["chest"], turn(chest))
    W["neck"] = W["chest"] @ about(HEAD["neck"], turn(neck, yaw * 0.5))
    W["head"] = W["neck"] @ about(HEAD["head"], turn(head, yaw * 0.5, tilt))
    p = W["pelvis"]
    for i, n in enumerate(("tail1", "tail2", "tail3")):
        p = W[n] = p @ about(HEAD[n], turn(-tail * (1, 0.6, 0.4)[i], wag * (1, 0.8, 0.8)[i]))
    for s, y in (("L", 1), ("R", -1)):
        W["ear1" + s] = W["head"] @ about(HEAD["ear1" + s], turn(ears, 0, -y * abs(ears) * 0.5))
        W["ear2" + s] = W["ear1" + s] @ about(HEAD["ear2" + s], turn(ears * 0.8))
        for k, up, chain in (("f", "chest", ("fleg1", "fleg2", "fleg3")), ("h", "pelvis", ("hleg1", "hleg2", "hleg3", "hleg4"))):
            a, b, c = (n + s for n in chain[:3])
            dx, dz, bend = (feet or {}).get(k + s, (0, 0, 0))
            toe = chain[-1] + s
            # опора: пятка пальцев; от неё вверх поднимается кисть (плюсна), повёрнутая на bend
            foot = HEAD[toe] + Vector((dx, 0, dz))
            flat = bend * (0.35 if k == "h" else 1.0)
            joint = foot + turn(-bend).to_3x3() @ (HEAD[c] - HEAD[toe]) if k == "h" else foot
            h = W[up] @ HEAD[a]
            l1, l2 = ((TAIL[x] - HEAD[x]) for x in (a, b))
            l1.y = l2.y = 0
            d = joint - h
            d.y = 0
            L1, L2, D = l1.length, l2.length, min(d.length, l1.length + l2.length - 0.02)
            D = max(D, abs(L1 - L2) + 0.05)
            ang = math.acos(max(-1, min(1, (L1 * L1 + D * D - L2 * L2) / (2 * L1 * D))))
            # локоть смотрит назад (+X), колено вперёд (-X)
            sgn = -1 if k == "f" else 1
            base = math.atan2(d.x, d.z)
            u = Vector((math.sin(base + sgn * ang), 0, math.cos(base + sgn * ang)))
            mid = h + u * L1
            end = h + d.normalized() * D
            side = Matrix.Translation(h - HEAD[a])
            W[a] = side @ about(HEAD[a], Quaternion((0, 1, 0), swing(l1, u)).to_matrix().to_4x4())
            W[b] = Matrix.Translation(W[a] @ HEAD[b] - HEAD[b]) @ about(HEAD[b], Quaternion((0, 1, 0), swing(l2, end - mid)).to_matrix().to_4x4())
            if k == "f":
                W[c] = Matrix.Translation(W[b] @ HEAD[c] - HEAD[c]) @ about(HEAD[c], turn(-flat))
            else:
                W[c] = Matrix.Translation(W[b] @ HEAD[c] - HEAD[c]) @ about(HEAD[c], turn(-bend))
                W[toe] = Matrix.Translation(W[c] @ HEAD[toe] - HEAD[toe]) @ about(HEAD[toe], turn(-flat))
    return W


def smooth(x):
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


def step(ph, stance, reach, high, bend):
    """Лапа по фазе 0..1: опора едет назад (+X), потом перенос вперёд с подъёмом."""
    ph %= 1.0
    if ph < stance:
        return (-reach + 2 * reach * ph / stance, 0.0, 0.0)
    k = (ph - stance) / (1 - stance)
    return (reach - 2 * reach * smooth(k), high * math.sin(math.pi * k) ** 0.8, bend * math.sin(math.pi * min(k * 1.25, 1.0)))


S = lambda x: math.sin(math.tau * x)


def idle(t):
    look = smooth((S(t) + 0.3) * 1.2)
    return pose(lift=-0.25 + 0.12 * S(2 * t), chest=0.8 * S(2 * t), neck=3 + 3 * S(t), head=2 * S(t + 0.2), yaw=16 * look - 8, tilt=5 * S(t + 0.1), wag=16 * S(6 * t), tail=4, ears=2 * S(2 * t + 0.1))


def walk(t):
    f = {"hL": step(t, 0.62, 5.0, 2.4, 38), "fL": step(t + 0.78, 0.62, 4.6, 2.6, 55), "hR": step(t + 0.5, 0.62, 5.0, 2.4, 38), "fR": step(t + 0.28, 0.62, 4.6, 2.6, 55)}
    return pose(lift=-0.7 + 0.22 * S(2 * t), sway=0.35 * S(t), pelvis=1.2 * S(2 * t + 0.2), chest=1.5 * S(2 * t + 0.6), neck=-4 + 3 * S(2 * t + 0.3), head=4 - 2 * S(2 * t + 0.3), wag=14 * S(t + 0.2), tail=2 + 3 * S(2 * t), ears=6 * S(2 * t + 0.5), feet=f)


def run(t):
    # щенячий галоп: задние почти вместе, потом передние
    f = {"hL": step(t, 0.36, 5.4, 3.6, 55), "hR": step(t + 0.10, 0.36, 5.4, 3.6, 55), "fL": step(t + 0.52, 0.36, 5.4, 4.0, 80), "fR": step(t + 0.42, 0.36, 5.4, 4.0, 80)}
    p = S(t + 0.02)
    return pose(lift=-0.6 + 1.0 * S(2 * t - 0.2) + 0.5, pelvis=7 * p, belly=-5 * S(t + 0.12), chest=-5 * S(t + 0.12), neck=-8 - 6 * p, head=8 + 2 * p, wag=5 * S(t), tail=14 + 10 * S(t + 0.4), ears=22 * S(t + 0.35), feet=f)


def jump(t):
    up = math.sin(math.pi * smooth((t - 0.25) / 0.6)) if t > 0.25 else 0.0
    crouch = smooth(t / 0.2) * (1 - smooth((t - 0.2) / 0.12)) + 0.7 * smooth((t - 0.8) / 0.08) * (1 - smooth((t - 0.88) / 0.12))
    a = {k + s: ((-2.5 if k == "f" else 2.0) * up, 6.0 * up, (60 if k == "f" else -10) * up) for k in "fh" for s in "LR"}
    return pose(lift=7 * up - 2.6 * crouch, pelvis=12 * up - 3 * crouch, neck=8 * up, head=6 * up, wag=8 * S(t), tail=10 * up, ears=25 * up, feet=a)


def eat(t):
    b = 0.5 + 0.5 * S(4 * t)
    f = {"fL": (-2.2, 0, 0), "fR": (-1.2, 0, 0)}
    return pose(lift=-1.4, pelvis=-9, belly=-7, chest=-10, neck=-62 + 3 * b, head=-14 + 9 * b, yaw=7 * S(t), tilt=9 * S(2 * t), wag=24 * S(6 * t), tail=10, ears=8 * S(4 * t), feet=f)


def sit(t):
    """Сидит и смотрит на стол голодными глазами."""
    f = {"hL": (-2.6, 0.1, -62), "hR": (-2.6, 0.1, -62), "fL": (1.6, 0, 0), "fR": (1.6, 0, 0)}
    return pose(lift=-8.3, fwd=-0.4, pelvis=30, belly=6, chest=2 + 0.8 * S(2 * t), neck=-14 + 2 * S(t), head=6 + 3 * S(t + 0.1), yaw=5 * S(t + 0.3), tilt=13 * smooth((S(t) - 0.1) * 2), wag=26 * S(5 * t), tail=-28, ears=3 * S(2 * t), feet=f)


CLIPS = {"Idle_1": (idle, 4.0), "Walk": (walk, 0.8), "Run": (run, 0.44), "Jump": (jump, 0.8), "Eating": (eat, 2.0), "Sit": (sit, 4.0)}
arm.animation_data_create()
order = [b.name for b in arm.data.bones]
for name, (fn, sec) in CLIPS.items():
    act = bpy.data.actions.new(name)
    arm.animation_data.action = act
    n = max(round(sec * FPS), 12)
    for i in range(n + 1):
        W = fn(i / n)
        for b in order:
            pb = arm.pose.bones[b]
            pb.rotation_mode = "QUATERNION"
            par = B[b][0]
            want = W[b] @ rest[b]
            have = W[par] @ rest[b] if par else rest[b]
            m = have.inverted() @ want
            pb.matrix_basis = m
            fr = 1 + i * sec * FPS / n
            pb.keyframe_insert("rotation_quaternion", frame=fr)
            pb.keyframe_insert("location", frame=fr)
    tr = arm.animation_data.nla_tracks.new()
    tr.name = name
    st = tr.strips.new(name, 1, act)
    tr.mute = True
    # все отсчёты уже посчитаны
arm.animation_data.action = None

# --- вид: шерсть теплее и светлее, без пластикового блеска
mat = dog.data.materials[0]
mat.name = "fur"
nt = mat.node_tree
bs = next(x for x in nt.nodes if x.type == "BSDF_PRINCIPLED")
link = lambda k: bs.inputs[k].links[0].from_node if bs.inputs[k].links else None
print("PUPPY mat", {i.name: (i.links[0].from_node.type if i.links else None) for i in bs.inputs if i.links})
n = link("Base Color")
while n and n.type != "TEX_IMAGE":
    n = next(l.from_node for i in n.inputs for l in i.links)
im = n.image
px = np.array(im.pixels[:], np.float32).reshape(-1, 4)
c = px[:, :3]
g = c @ np.array([0.3, 0.59, 0.11], np.float32)
warm = np.array([1.10, 1.0, 0.84], np.float32)
k = np.clip((g - 0.16) / 0.25, 0, 1)[:, None]  # нос и глаза не трогать
c2 = np.clip((g[:, None] + (c - g[:, None]) * 1.5) * warm, 0, 1) ** 0.86
px[:, :3] = c * (1 - k) + c2 * k
# чёрный фон развёртки иначе протекает в швы издалека: залить соседним цветом
W, H = im.size
pic, known = px[:, :3].reshape(H, W, 3), (g.reshape(H, W) > 0.02)
# глаз и нос тёмные, но окружены шерстью: фон = только то, что связано с краем картинки
bg = np.zeros((H, W), bool)
bg[0], bg[-1], bg[:, 0], bg[:, -1] = ~known[0], ~known[-1], ~known[:, 0], ~known[:, -1]
while True:
    n2 = bg.copy()
    n2[1:] |= bg[:-1]; n2[:-1] |= bg[1:]; n2[:, 1:] |= bg[:, :-1]; n2[:, :-1] |= bg[:, 1:]
    n2 &= ~known
    if (n2 == bg).all():
        break
    bg = n2
have = ~bg
for _ in range(2):  # кайма шва наполовину чёрная
    e = have.copy()
    e[1:] &= have[:-1]; e[:-1] &= have[1:]; e[:, 1:] &= have[:, :-1]; e[:, :-1] &= have[:, 1:]
    have = e
mean = pic[have].mean(0)
for _ in range(48):
    acc, cnt = np.zeros_like(pic), np.zeros((H, W, 1), np.float32)
    for ax, d in ((0, 1), (0, -1), (1, 1), (1, -1)):
        h = np.roll(have, d, ax)[..., None]
        acc += np.roll(pic, d, ax) * h
        cnt += h
    new = ~have & (cnt[..., 0] > 0)
    pic[new] = (acc / np.maximum(cnt, 1))[new]
    have = have | new
pic[~have] = mean
px[:, :3] = pic.reshape(-1, 3)
im.pixels[:] = px.ravel()
im.update()
im.pack()
for l in list(nt.links):
    if l.to_node == bs and l.to_socket.name in ("Metallic", "Specular Tint", "Specular IOR Level", "Alpha", "Roughness"):
        nt.links.remove(l)
bs.inputs["Metallic"].default_value, bs.inputs["Roughness"].default_value = 0.0, 0.86
nt.links.new(n.outputs[0], bs.inputs["Base Color"])

if SHOW:
    sc = bpy.context.scene
    sc.render.engine = "BLENDER_EEVEE"
    sc.world = bpy.data.worlds.new("w")
    sc.world.use_nodes = True
    sc.world.node_tree.nodes["Background"].inputs[0].default_value = (0.5, 0.5, 0.55, 1)
    sc.view_settings.view_transform = "Standard"
    sc.render.resolution_x, sc.render.resolution_y = 480, 380
    cam = bpy.data.cameras.new("c")
    cam.type, cam.ortho_scale = "ORTHO", 46
    co = bpy.data.objects.new("c", cam)
    sc.collection.objects.link(co)
    sc.camera = co
    d = Vector((-0.55, -1, 0.25)).normalized()
    co.location = Vector((-1, 0, 11)) + d * 80
    co.rotation_euler = (-d).to_track_quat("-Z", "Y").to_euler()
    sun = bpy.data.objects.new("s", bpy.data.lights.new("s", "SUN"))
    sun.data.energy = 2.5
    sun.rotation_euler = (0.6, -0.4, 0)
    sc.collection.objects.link(sun)
    bpy.ops.mesh.primitive_plane_add(size=200)
    floor = bpy.context.object
    os.makedirs(SHOW[0], exist_ok=True)
    for tr in arm.animation_data.nla_tracks:
        for x in arm.animation_data.nla_tracks:
            x.mute = x != tr
        sec = CLIPS[tr.name][1]
        for i in range(6):
            sc.frame_set(1 + round(i / 6 * sec * FPS))
            sc.render.filepath = f"{SHOW[0]}/{list(CLIPS).index(tr.name)}{i}.png"
            bpy.ops.render.render(write_still=True)
    bpy.data.objects.remove(floor)
    for x in arm.animation_data.nla_tracks:
        x.mute = True

# разворот: персонажи движка в файле смотрят в +Z glTF = -Y Blender
bpy.context.scene.frame_set(1)
arm.scale = (SCALE,) * 3
arm.rotation_euler = (0, 0, math.pi / 2)
for x in arm.animation_data.nla_tracks:
    x.mute = False
bpy.ops.object.select_all(action="DESELECT")
dog.select_set(True)
arm.select_set(True)
bpy.context.scene.render.fps = FPS
bpy.ops.export_scene.gltf(filepath=os.path.abspath(OUT), export_format="GLB", use_selection=True, export_animation_mode="NLA_TRACKS", export_image_format="JPEG", export_jpeg_quality=90, export_force_sampling=True, export_optimize_animation_size=False, export_yup=True)
print("PUPPY ok", os.path.getsize(OUT) // 1024, "KB")

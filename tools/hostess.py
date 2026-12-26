"""Хозяйка: Microsoft Rocketbox (MIT), модель и её клипы -> один glb.

  blender -b --factory-startup -P tools/hostess.py -- <папка со скачанным> assets-src/hostess.glb
"""
import os, sys
import bmesh
import bpy
from mathutils import Vector

src, out = sys.argv[sys.argv.index("--") + 1:]
# имя в игре: файл, сколько кадров взять
CLIPS = {"Idle": ("f_idle_breathe_01", 999), "Look": ("f_idle_look_around_01", 999), "Walk": ("f_walk_neutral", 999), "Angry": ("f_gestic_talk_angry_01", 150), "Work": ("f_work_table", 240)}
S = bpy.context.scene
for o in list(bpy.data.objects):
    bpy.data.objects.remove(o)

def load(name):
    old = set(bpy.data.objects)
    bpy.ops.import_scene.fbx(filepath=os.path.join(src, name + ".fbx"), automatic_bone_orientation=False)
    return [o for o in bpy.data.objects if o not in old]

body = load("h")
rig = next(o for o in body if o.type == "ARMATURE")
print("MESH", [(o.name, len(o.data.polygons), [m.name for m in o.data.materials]) for o in body if o.type == "MESH"], "RIG", rig.name, len(rig.data.bones), tuple(rig.scale), S.render.fps)
bpy.data.actions.remove(rig.animation_data.action) if rig.animation_data and rig.animation_data.action else None
rig.animation_data_create()

def img(name, data=False):
    i = bpy.data.images.load(os.path.join(src, name + ".tga"))
    i.scale(1024, 1024)
    if data:
        i.colorspace_settings.name = "Non-Color"
    i.pack()
    return i

for o in body:
    if o.type != "MESH":
        continue
    for m in o.data.materials:
        part = next((p for p in ("head", "body", "opacity") if p in m.name), "body")
        m.use_nodes = True
        t = m.node_tree
        t.nodes.clear()
        b, e = t.nodes.new("ShaderNodeBsdfPrincipled"), t.nodes.new("ShaderNodeOutputMaterial")
        t.links.new(b.outputs[0], e.inputs[0])
        c = t.nodes.new("ShaderNodeTexImage")
        c.image = img(f"t_{part}_color")
        t.links.new(c.outputs[0], b.inputs["Base Color"])
        b.inputs["Metallic"].default_value = 0.0
        b.inputs["Roughness"].default_value = 0.75
        if part == "opacity":
            k = t.nodes.new("ShaderNodeMath")
            k.operation = "GREATER_THAN"
            k.inputs[1].default_value = 0.4
            t.links.new(c.outputs[1], k.inputs[0])
            t.links.new(k.outputs[0], b.inputs["Alpha"])
        else:
            n, f = t.nodes.new("ShaderNodeNormalMap"), t.nodes.new("ShaderNodeTexImage")
            f.image = img(f"t_{part}_normal", True)
            t.links.new(f.outputs[0], n.inputs["Color"])
            t.links.new(n.outputs[0], b.inputs["Normal"])

# фартук: кусок платья спереди, приподнятый над тканью; веса костей остаются
skin = next(o for o in body if o.type == "MESH")
W = skin.matrix_world
cloth = bpy.data.materials.new("apron")
cloth.use_nodes = True
cloth.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.78, 0.72, 0.62, 1)
cloth.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
skin.data.materials.append(cloth)
b = bmesh.new()
b.from_mesh(skin.data)
b.normal_update()
WI = W.inverted()
total = len(b.faces)
dress = [f for f in b.faces if f.material_index == 0]
info = [(f, W @ f.calc_center_median(), (W.to_3x3() @ f.normal).normalized()) for f in dress]
# подол, грудка, пояс: взять с запасом, потом ровно обрезать плоскостями
for z0, z1, x, front, lift in ((0.6, 1.06, 0.17, -0.02, 0.012), (1.04, 1.27, 0.095, -0.02, 0.012), (1.02, 1.065, 9.0, 9.0, 0.017)):
    pick = [f for f, c, n in info if z0 - 0.08 < c.z < z1 + 0.08 and abs(c.x) < min(x + 0.08, 0.26) and n.y < front]
    d = bmesh.ops.duplicate(b, geom=pick)["geom"]
    for co, no in (((0, 0, z0), (0, 0, -1)), ((0, 0, z1), (0, 0, 1)), ((x, 0, 0), (1, 0, 0)), ((-x, 0, 0), (-1, 0, 0))):
        d = [g for g in d if g.is_valid]
        d = bmesh.ops.bisect_plane(b, geom=d, plane_co=WI @ Vector(co), plane_no=(W.to_3x3().transposed() @ Vector(no)).normalized(), clear_outer=True)["geom"]
    d = [g for g in d if g.is_valid]
    k = lift / W.to_scale().x
    for v, n in [(v, v.normal.copy()) for v in d if isinstance(v, bmesh.types.BMVert)]:
        v.co += n * k
    for f in d:
        if isinstance(f, bmesh.types.BMFace):
            f.material_index = len(skin.data.materials) - 1
b.normal_update()
pick = [f for f in b.faces if f.material_index == len(skin.data.materials) - 1]
b.to_mesh(skin.data)
b.free()
print("APRON", len(pick))

# В файлах клипов другая поза покоя, поэтому повороты переносятся через положение кости относительно родителя.
def local(bone):
    return bone.parent.matrix_local.inverted() @ bone.matrix_local if bone.parent else bone.matrix_local

rest = {q.name: local(q).inverted() for q in rig.data.bones}
hips = next(q.name for q in rig.data.bones if q.parent is None or q.name.endswith("Pelvis"))
print("HIPS", hips, [q.name for q in rig.data.bones if not q.parent])
for q in rig.pose.bones:
    q.rotation_mode = "QUATERNION"
for name, (file, most) in CLIPS.items():
    new = load(file)
    a = next(o for o in new if o.type == "ARMATURE")
    lo, hi = map(int, a.animation_data.action.frame_range)
    hi = min(hi, lo + most)
    act = bpy.data.actions.new(name)
    rig.animation_data.action = act
    path = []
    for f in range(lo, hi + 1):
        S.frame_set(f)
        for q in rig.pose.bones:
            p = a.pose.bones.get(q.name)
            if not p:
                continue
            m = rest[q.name] @ (p.parent.matrix.inverted() @ p.matrix if p.parent else p.matrix)
            q.rotation_quaternion = m.to_quaternion()
            q.keyframe_insert("rotation_quaternion", frame=f - lo)
            if q.name == hips:
                path.append((q, m.to_translation()))
    # шаг на месте: ход вперёд делает игра
    drift = path[-1][1] - path[0][1] if name == "Walk" else Vector()
    for i, (q, p) in enumerate(path):
        q.location = p - drift * (i / (len(path) - 1))
        q.keyframe_insert("location", frame=i)
    print("CLIP", name, hi - lo, "drift", tuple(round(x, 2) for x in drift))
    rig.animation_data.action = None
    tr = rig.animation_data.nla_tracks.new()
    tr.name = name
    tr.mute = True
    s = tr.strips.new(name, 0, act)
    s.name = name
    if act.slots:
        s.action_slot = act.slots[0]
    for o in new:
        bpy.data.objects.remove(o)
for t in rig.animation_data.nla_tracks:
    t.mute = False
bpy.ops.object.select_all(action="DESELECT")
for o in body:
    o.select_set(True)
bpy.ops.export_scene.gltf(filepath=out, use_selection=True, export_animation_mode="NLA_TRACKS", export_yup=True, export_image_format="AUTO", export_optimize_animation_size=True)
print("SIZE", os.path.getsize(out))

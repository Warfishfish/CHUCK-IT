"""Build the small Bush Servo shoulder and shelter details in Blender."""
from pathlib import Path
from random import Random
from math import cos, sin, tau
import bpy

output = Path(__file__).resolve().parents[1] / "crates/bbq_app/assets/models/smoko_dusk_details.glb"
rng = Random(4107)
vertices, faces, colours = [], [], []


def add(points, polygons, colour):
    start = len(vertices)
    # Convert game coordinates to Blender Z-up coordinates.
    vertices.extend((x, -z, y) for x, y, z in points)
    for polygon in polygons:
        faces.append(tuple(start + i for i in polygon))
        colours.append(colour)


def stone(x, z, radius):
    height = radius * rng.uniform(0.28, 0.52)
    points = [(x, 0.007 + height, z)]
    turn = rng.random() * tau
    for i in range(6):
        a = turn + tau * i / 6
        r = radius * rng.uniform(0.67, 1.22)
        points.append((x + cos(a) * r, 0.003 + rng.uniform(0.0, height * 0.35), z + sin(a) * r))
    base = rng.uniform(0.14, 0.31)
    add(points, [(0, 1 + (i + 1) % 6, 1 + i) for i in range(6)], (base, base * 0.6, base * 0.40))


def tuft(x, z):
    for _ in range(rng.randint(4, 8)):
        a = rng.random() * tau
        height = rng.uniform(0.07, 0.22)
        dx, dz = cos(a), sin(a)
        px = x + rng.uniform(-0.04, 0.04)
        pz = z + rng.uniform(-0.04, 0.04)
        base = rng.uniform(0.12, 0.23)
        add(
            [(px - dz * 0.013, 0.002, pz + dx * 0.013),
             (px + dz * 0.013, 0.002, pz - dx * 0.013),
             (px + dx * height * 0.4, height, pz + dz * height * 0.4)],
            [(0, 1, 2)], (base, base * 0.76, base * 0.37),
        )


# Small clusters inside the road edge and beside the existing shelter landscaping.
for cx, cz, spread in [
    (11.2, -4.1, 1.3), (9.2, -5.2, 0.9), (13.2, -2.25, 0.9),
    (6.1, 0.3, 0.9), (-9.4, -4.2, 1.0), (6.6, 10.5, 1.2),
    (5.1, 14.8, 1.15), (2.9, 15.6, 1.0), (-4.8, 14.8, 1.3),
    (-5.1, 5.45, 1.0), (4.8, 5.42, 1.0),
]:
    for _ in range(30):
        a = rng.random() * tau
        r = rng.random() ** 0.5 * spread
        x, z = cx + cos(a) * r, cz + sin(a) * r
        if (x * x + (z - 6.5) ** 2) ** 0.5 > 16.26:
            continue
        if rng.random() < 0.18:
            tuft(x, z)
        else:
            stone(x, z, rng.uniform(0.024, 0.12))

context = bpy.context
window = context.window
original = window.scene if window else None
scene = bpy.data.scenes.new("Bush Servo detail export")
mesh = bpy.data.meshes.new("Shoulder aggregate and spinifex")
mesh.from_pydata(vertices, [], faces)
mesh.update()
color = mesh.color_attributes.new(name="BaseColor", type="FLOAT_COLOR", domain="CORNER")
mesh.color_attributes.active_color = color
for polygon, rgb in zip(mesh.polygons, colours):
    for index in polygon.loop_indices:
        color.data[index].color = (*rgb, 1)
material = bpy.data.materials.new("Dust, sandstone and dry grass")
material.use_nodes = True
shader = next(node for node in material.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
shader.inputs["Roughness"].default_value = 0.94
attribute = material.node_tree.nodes.new("ShaderNodeVertexColor")
attribute.layer_name = color.name
material.node_tree.links.new(attribute.outputs["Color"], shader.inputs["Base Color"])
mesh.materials.append(material)
obj = bpy.data.objects.new(mesh.name, mesh)
scene.collection.objects.link(obj)
try:
    if window:
        window.scene = scene
    with context.temp_override(scene=scene):
        bpy.ops.export_scene.gltf(filepath=str(output), export_format="GLB", use_active_scene=True)
    print(f"{output.name}: {len(vertices)} vertices, {len(faces)} triangles, {output.stat().st_size} bytes")
finally:
    if window:
        window.scene = original
    bpy.data.batch_remove(ids=[scene, obj, mesh, material])

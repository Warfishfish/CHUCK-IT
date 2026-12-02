"""Export Bush Servo canopy and shopfront additions from Blender.

Run through Blender with the local baseline assets staged in dist/servo-concept5-detail.
Use merge_dusk_details.py to add the exported pieces to the runtime GLBs.
"""
from collections import defaultdict
from math import cos, floor, sin, sqrt, tau
from pathlib import Path
from random import Random
import json
import struct

import bpy
from mathutils import Vector

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / 'dist/servo-concept5-detail'
rng = Random(50122)


def material(name, rgb, roughness=.84, metal=0., emission=0.):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    shader = next(n for n in mat.node_tree.nodes if n.type == 'BSDF_PRINCIPLED')
    shader.inputs['Base Color'].default_value = (*rgb, 1)
    shader.inputs['Roughness'].default_value = roughness
    shader.inputs['Metallic'].default_value = metal
    if emission:
        shader.inputs['Emission Color'].default_value = (*rgb, 1)
        shader.inputs['Emission Strength'].default_value = emission
    return mat


class Batch:
    def __init__(self, name, materials):
        self.name = name
        self.materials = materials
        self.vertices = []
        self.faces = []
        self.slots = []

    def face(self, points, slot):
        start = len(self.vertices)
        self.vertices.extend(points)
        self.faces.append(tuple(range(start, len(self.vertices))))
        self.slots.append(slot)

    def box(self, center, size, slot):
        x, y, z = center
        dx, dy, dz = (n / 2 for n in size)
        points = [(x+i*dx, y+j*dy, z+k*dz)
                  for k in (-1, 1) for j in (-1, 1) for i in (-1, 1)]
        for strip in [(0,2,3,1),(4,5,7,6),(0,1,5,4),(3,2,6,7),(1,3,7,5),(2,0,4,6)]:
            self.face([points[i] for i in strip], slot)

    def build(self, scene):
        mesh = bpy.data.meshes.new(self.name)
        mesh.from_pydata(self.vertices, [], self.faces)
        mesh.update()
        for mat in self.materials:
            mesh.materials.append(mat)
        for face, slot in zip(mesh.polygons, self.slots):
            face.material_index = slot
        obj = bpy.data.objects.new(self.name, mesh)
        scene.collection.objects.link(obj)


def foliage_points():
    raw = (WORK/'baseline/smoko_landscape.glb').read_bytes()
    size = struct.unpack_from('<I', raw, 12)[0]
    doc = json.loads(raw[20:20+size])
    data = raw[28+size:]
    node = next(n for n in doc['nodes'] if 'mesh' in n)
    assert not set(node) & {'rotation', 'matrix', 'scale'}
    tx, ty, tz = node.get('translation', [0, 0, 0])
    for primitive in doc['meshes'][node['mesh']]['primitives']:
        if not doc['materials'][primitive['material']]['name'].startswith('Gum foliage '):
            continue
        pos = doc['accessors'][primitive['attributes']['POSITION']]
        view = doc['bufferViews'][pos['bufferView']]
        assert pos['componentType'] == 5126 and pos['type'] == 'VEC3'
        offset = view.get('byteOffset',0) + pos.get('byteOffset',0)
        for i in range(pos['count']):
            x, y, z = struct.unpack_from('<3f', data, offset + i*view.get('byteStride',12))
            yield Vector((x+tx, -z-tz, y+ty))


def canopies(scene):
    bins = defaultdict(list)
    for point in foliage_points():
        if point.z < 4.9 or point.xy.length > 44:
            continue
        cell = tuple(floor(n/1.27) for n in point)
        bins[cell].append(point)
    mats = [material(f'Gum foliage dusk {i}', c) for i,c in enumerate([
        (.085,.121,.052),(.147,.190,.075),(.217,.236,.090),
        (.136,.173,.096),(.185,.209,.125)
    ])]
    batch = Batch('Layered eucalyptus sprays', mats)
    for cell, points in sorted(bins.items()):
        if len(points) < 9:
            continue
        centre = sum(points, Vector()) / len(points)
        count = 24 if (8 < abs(centre.x) < 16 and abs(centre.y) < 7) else 11
        for i in range(count):
            a = i*2.399963 + rng.uniform(-.5,.5)
            r = sqrt(rng.random()) * rng.uniform(.42, .92)
            start = centre + Vector((cos(a)*r, sin(a)*r, rng.uniform(-.34,.49)))
            length = rng.uniform(.18,.37)
            direction = a + rng.uniform(-.9,.9)
            along = Vector((cos(direction),sin(direction),-rng.uniform(.45,1.3))).normalized() * length
            cross = Vector((-sin(direction),cos(direction),rng.uniform(-.6,.6))) * length*.19
            middle = start + along*.37 + Vector((0,0,length*.04))
            batch.face((start, middle+cross, start+along, middle-cross),rng.randrange(len(mats)))
    batch.build(scene)
    print('New foliage triangles', len(batch.faces)*2)


def frontage(scene):
    mats = [
        material('Dark galvanised fascia', (.109,.088,.073), .61, .35),
        material('Amber shop lamp', (.97,.59,.22), .54, 0, 1.0),
        material('Old brass screen frame', (.27,.17,.074), .58, .17),
        material('Warm window reflections', (.50,.34,.16), .58, 0, .13),
        material('Weathered ivory kick plate', (.59,.52,.39)),
        material('Old rust red trim', (.235,.080,.045)),
    ]
    batch = Batch('Bush Servo awning and shop window joinery', mats)
    # Shop coordinates are local to the existing servo model.
    for x in [-17.5,-13.8,-10.1,-6.6,-2.6,1.55]:
        batch.box((x,24.40,3.35),(1.26,.21,.090),0)
        batch.box((x,24.375,3.288),(1.14,.137,.060),1)
        for dx in [-.59,.59]:
            batch.box((x+dx,24.40,3.46),(.075,.16,.12),0)
    for x,w in [(-15.8,5.1),(-9.55,5.1),(.15,5.25)]:
        # Frames sit behind the existing sill and stay within the facade depth.
        for dx in [-w*.30,w*.30]:
            batch.box((x+dx,25.09,2.02),(.055,.038,1.69),2)
        for z in [1.67,2.43,2.81]:
            batch.box((x,25.105,z),(w-.13,.025,.033),2)
        batch.box((x,25.148,2.81),(w-.28,.015,.14),3)
        batch.box((x,25.30,.59),(w-.18,.025,.6),5)
        batch.box((x,25.254,.42),(w-.25,.027,.076),4)
    for x in [-5.81,-4.21]:
        batch.box((x,24.995,.68),(.065,.035,1.05),2)
    batch.box((-5.,24.972,.40),(1.62,.047,.43),4)
    batch.box((-5.,24.948,.61),(1.66,.028,.039),2)
    batch.build(scene)


for name, build in [('landscape',canopies),('servo',frontage)]:
    window = bpy.context.window
    previous = window.scene
    scene = bpy.data.scenes.new('Temporary dusk ' + name)
    try:
        window.scene = scene
        build(scene)
        bpy.ops.export_scene.gltf(filepath=str(WORK/f'add-{name}.glb'), export_format='GLB',
                                  use_active_scene=True, export_texcoords=False)
    finally:
        window.scene = previous
        ids = [scene, *scene.objects]
        ids += [o.data for o in scene.objects]
        ids += list({m for o in scene.objects for m in o.data.materials})
        bpy.data.batch_remove(ids=ids)

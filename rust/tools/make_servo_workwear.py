"""Fit low-poly wardrobe details to the existing blob GLBs in Blender.

Stage the source GLBs in dist/servo-workwear/baseline before running. The original
skin, wardrobe morphs, UVs and body hierarchy are retained.
"""
import json
from math import cos, sin, tau
from pathlib import Path
import struct

import bpy
import bmesh
from mathutils import Matrix, Vector

ROOT = Path(__file__).resolve().parents[2]
BASE = ROOT / 'dist/servo-workwear/baseline'
ASSETS = ROOT / 'rust/crates/bbq_app/assets/models'


def load_glb(path):
    raw = path.read_bytes()
    size = struct.unpack_from('<I',raw,12)[0]
    return json.loads(raw[20:20+size]), bytearray(raw[size+28:])


def save_glb(path, doc, blob):
    blob.extend(b'\0'*(-len(blob)%4))
    doc['buffers'][0]['byteLength']=len(blob)
    body=json.dumps(doc,separators=(',',':')).encode()
    body+=b' '*(-len(body)%4)
    path.write_bytes(struct.pack('<4sII',b'glTF',2,28+len(body)+len(blob))
                     + struct.pack('<I4s',len(body),b'JSON') + body
                     + struct.pack('<I4s',len(blob),b'BIN\0') + blob)


def points(doc, blob, accessor):
    assert accessor['componentType']==5126 and accessor['type']=='VEC3'
    def start_at(info):
        return doc['bufferViews'][info['bufferView']].get('byteOffset',0)+info.get('byteOffset',0)
    count=accessor['count']
    positions=[(0.,0.,0.)]*count
    if 'bufferView' in accessor:
        stride=doc['bufferViews'][accessor['bufferView']].get('byteStride',12)
        start=start_at(accessor)
        positions=[struct.unpack_from('<fff',blob,start+i*stride) for i in range(count)]
    if sparse:=accessor.get('sparse'):
        info=sparse['indices']
        code={5121:'B',5123:'H',5125:'I'}[info['componentType']]
        indices=struct.unpack_from('<'+code*sparse['count'],blob,start_at(info))
        start=start_at(sparse['values'])
        for i,j in enumerate(indices):
            positions[j]=struct.unpack_from('<fff',blob,start+i*12)
    return positions


def props(doc, node):
    return [p for p in doc['meshes'][node['mesh']]['primitives']]


def make_material(name, rgb):
    mat=bpy.data.materials.new(name)
    mat.use_nodes=True
    shader=next(node for node in mat.node_tree.nodes if node.type=='BSDF_PRINCIPLED')
    shader.inputs['Base Color'].default_value=(*rgb,1)
    shader.inputs['Roughness'].default_value=.90
    return mat


def tapered_sleeve(bm, start, end, radius, depth, shell, cuff):
    """A single continuous sleeve with a rolled edge and a short inner lip."""
    def blender(v):
        return Vector((v[0], -v[2], v[1]))

    start, end = blender(start), blender(end)
    axis = (end - start).normalized()
    cross = axis.cross(Vector((0., 1., 0.))).normalized()
    front = axis.cross(cross)
    profile = [
        (0., 1.00, shell), (.29, 1.08, shell), (.63, .99, shell),
        (.80, .91, shell), (.86, .96, cuff), (.96, .95, cuff),
        (1., .88, cuff), (.96, .81, cuff), (.83, .80, shell),
    ]
    sides = 24
    rings = []
    for t, size, _ in profile:
        centre = start.lerp(end, t)
        ring = []
        for index in range(sides):
            angle = tau * index / sides
            fold = 1.0 + .045 * sin(angle * 3.0 + t * 4.2) * (1.0 - t)
            offset = cross * (radius * cos(angle)) + front * (depth * sin(angle))
            ring.append(bm.verts.new(centre + offset * size * fold))
        rings.append(ring)
    for row, (first, second) in enumerate(zip(rings, rings[1:])):
        for i in range(sides):
            j = (i + 1) % sides
            face = bm.faces.new((first[i], first[j], second[j], second[i]))
            face.material_index = profile[row][2]
            face.smooth = True


def accessory(scene, name, specs, palette, sleeves=()):
    mesh=bpy.data.meshes.new(name)
    bm=bmesh.new()
    for form, pos, scale, slot, angle in specs:
        mat=Matrix.Translation(Vector((pos[0],-pos[2],pos[1]))) @ Matrix.Rotation(angle,4,'Y')
        mat=mat @ Matrix.Diagonal(Vector((scale[0],scale[2],scale[1],1)))
        if form in ('box', 'soft_box'):
            result=bmesh.ops.create_cube(bm,size=2.,matrix=mat)
        else:
            result=bmesh.ops.create_uvsphere(bm,u_segments=12,v_segments=8,radius=1.,matrix=mat)
        verts=set(result['verts'])
        for f in {f for v in verts for f in v.link_faces}:
            f.material_index=slot
            f.smooth=form!='box'
        if form == 'soft_box':
            edges = {edge for vert in verts for edge in vert.link_edges}
            bevel = bmesh.ops.bevel(bm, geom=list(edges), offset=min(scale) * .70,
                                   segments=3, affect='EDGES', material=slot)
            for face in bevel['faces']:
                face.smooth = True
    for sleeve in sleeves:
        tapered_sleeve(bm, *sleeve)
    bm.normal_update()
    bm.to_mesh(mesh)
    bm.free()
    for mat in palette:
        mesh.materials.append(mat)
    obj=bpy.data.objects.new(name,mesh)
    scene.collection.objects.link(obj)


def add_wardrobe(scene, doc, blob, nodes, palette):
    singlet=nodes['Singlet']
    mesh=props(doc,singlet)[0]
    positions=points(doc,blob,doc['accessors'][mesh['attributes']['POSITION']])
    # Find the surface nearest each panel. The original cloth remains the shirt shell
    # and keeps its belly animation. These details sit high on the more stable chest.
    top=max(y for _,y,_ in positions)
    width=max(abs(x) for x,_,_ in positions)
    def front(x,y):
        nearby=[z for px,py,z in positions if z>0 and abs(x-px)<.065 and abs(y-py)<.085]
        return max(nearby,default=width*.72)
    details=[]
    sleeves=[]
    for side in [-1,1]:
        x=side*width*.34
        y=top-.10
        details.append(('soft_box',(x,y,front(x,y)+.012),(width*.22,.051,.014),1,side*.43))
        x=side*width*.44
        y=top-.236
        z=front(x,y)+.027
        details.extend([
            ('soft_box',(x,y,z),(width*.20,.052,.015),0,side*.10),
            ('soft_box',(x,y+.040,z+.009),(width*.20,.014,.010),1,side*.10),
            ('ball',(x,y+.039,z+.021),(.009,.009,.005),2,0),
        ])
        # Short rolled sleeves remain at the shoulder while the hands swing.
        x=side*width*.84
        y=top-.18
        z=front(x,y)*.57
        sleeves.append(((x-side*.066,y+.045,z),(x+side*.086,y-.065,z),.097,.121,0,3))
    for offset in [.153,.249,.345]:
        y=top-offset
        details.append(('ball',(0.,y,front(0.,y)+.036),(.012,.012,.007),2,0))
    accessory(scene,'WorkwearShirt',details,palette,sleeves)
    for side in ['L','R']:
        foot=nodes['Foot'+side]
        a=doc['accessors'][props(doc,foot)[0]['attributes']['POSITION']]
        rx,ry,rz=[max(abs(low),abs(high)) for low,high in zip(a['min'],a['max'])]
        accessory(scene,'WorkwearBoot'+side,[
            ('ball',(0.,.006,0.),(rx*1.08,ry*1.16,rz*1.07),4,0),
            ('ball',(0.,-ry*.65,0.),(rx*1.12,ry*.36,rz*1.12),5,0),
            ('ball',(0.,ry*.81,-rz*.26),(rx*.83,ry*.41,rz*.61),4,0),
        ],palette)


def append(doc,blob,extra,data,parents):
    assert not any(extra.get(key) for key in ['textures','skins','animations','extensionsUsed'])
    blob.extend(b'\0'*(-len(blob)%4))
    start=len(blob)
    blob.extend(data)
    offset={key:len(doc[key]) for key in ['bufferViews','accessors','materials','meshes','nodes']}
    for view in extra['bufferViews']:
        view['byteOffset']=start+view.get('byteOffset',0)
    for accessor in extra['accessors']:
        if 'bufferView' in accessor:
            accessor['bufferView']+=offset['bufferViews']
        if sparse:=accessor.get('sparse'):
            for kind in ('indices','values'):
                sparse[kind]['bufferView']+=offset['bufferViews']
    for mesh in extra['meshes']:
        for primitive in mesh['primitives']:
            primitive['indices']+=offset['accessors']
            primitive['attributes']={k:v+offset['accessors'] for k,v in primitive['attributes'].items()}
            if 'targets' in primitive:
                primitive['targets']=[{k:v+offset['accessors'] for k,v in target.items()}
                                      for target in primitive['targets']]
            primitive['material']+=offset['materials']
    for index,node in enumerate(extra['nodes']):
        node['mesh']+=offset['meshes']
        parents[node['name']].setdefault('children',[]).append(offset['nodes']+index)
    for key in offset:
        doc[key].extend(extra[key])


def build_workwear(source_dir, output_dir):
    output_dir.mkdir(parents=True,exist_ok=True)
    for source in sorted(source_dir.glob('blob_*.glb')):
        doc,blob=load_glb(source)
        nodes={n['name']:n for n in doc['nodes']}
        window=bpy.context.window
        previous=window.scene
        scene=bpy.data.scenes.new('Temporary Servo Workwear')
        palette=[make_material(name,rgb) for name,rgb in [
            ('Forest canvas',(.104,.152,.074)), ('Canvas collar',(.146,.19,.087)),
            ('Dull brass buttons',(.40,.27,.12)), ('Rolled cotton lining',(.29,.267,.17)),
            ('Dusty boot leather',(.102,.064,.038)), ('Work boot rubber',(.045,.038,.031))
        ]]
        model=output_dir/'details.glb'
        try:
            window.scene=scene
            add_wardrobe(scene,doc,blob,nodes,palette)
            bpy.ops.export_scene.gltf(filepath=str(model),export_format='GLB',use_active_scene=True,export_texcoords=False)
            extra,data=load_glb(model)
            append(doc,blob,extra,data,{'WorkwearShirt':nodes['Body'],'WorkwearBootL':nodes['Body'],'WorkwearBootR':nodes['Body']})
            save_glb(output_dir/source.name,doc,blob)
            print(source.name,'fitted')
        finally:
            window.scene=previous
            bpy.data.batch_remove(ids=[scene,*scene.objects,*[o.data for o in scene.objects],*palette])
            model.unlink(missing_ok=True)


if __name__ == "__main__":
    build_workwear(BASE, ASSETS)

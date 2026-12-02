"""Install the Blender dusk additions and weather the existing embedded timber maps."""
import io
import json
from pathlib import Path
import struct

import numpy as np
from PIL import Image

from compact_glb import compact

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / 'dist/servo-concept5-detail'
ASSETS = ROOT / 'rust/crates/bbq_app/assets/models'


def load(path):
    raw = path.read_bytes()
    size = struct.unpack_from('<I', raw, 12)[0]
    return json.loads(raw[20:20+size]), bytearray(raw[28+size:])


def save(path, doc, blob):
    blob.extend(b'\0' * (-len(blob) % 4))
    doc['buffers'][0]['byteLength'] = len(blob)
    data = json.dumps(doc, separators=(',', ':')).encode()
    data += b' ' * (-len(data) % 4)
    path.write_bytes(struct.pack('<4sII', b'glTF', 2, 28+len(blob)+len(data))
                     + struct.pack('<I4s', len(data), b'JSON') + data
                     + struct.pack('<I4s', len(blob), b'BIN\0') + blob)
    compact(path)


def append(doc, blob, extra, add):
    assert not any(extra.get(key) for key in ['textures', 'skins', 'animations', 'extensionsUsed'])
    blob.extend(b'\0' * (-len(blob) % 4))
    start = len(blob)
    blob.extend(add)
    offset = {key: len(doc[key]) for key in ['bufferViews','accessors','materials','meshes','nodes']}
    for view in extra['bufferViews']:
        view['byteOffset'] = start + view.get('byteOffset',0)
    for accessor in extra['accessors']:
        accessor['bufferView'] += offset['bufferViews']
    for mesh in extra['meshes']:
        for primitive in mesh['primitives']:
            primitive['indices'] += offset['accessors']
            primitive['attributes'] = {name: index + offset['accessors'] for name,index in primitive['attributes'].items()}
            primitive['material'] += offset['materials']
    for node in extra['nodes']:
        assert 'children' not in node
        node['mesh'] += offset['meshes']
    roots = extra['scenes'][extra.get('scene', 0)]['nodes']
    doc['scenes'][doc.get('scene', 0)]['nodes'].extend(i + offset['nodes'] for i in roots)
    for key in offset:
        doc[key].extend(extra[key])


def weather_timber(doc, blob):
    image_ids = set()
    for mat in doc['materials']:
        if not mat.get('name', '').startswith('Sun bleached timber'):
            continue
        pbr = mat['pbrMetallicRoughness']
        image_ids.add(doc['textures'][pbr['baseColorTexture']['index']]['source'])
        pbr['roughnessFactor'] = 0.79
    for idx in sorted(image_ids):
        image = doc['images'][idx]
        old_view = doc['bufferViews'][image['bufferView']]
        start = old_view.get('byteOffset',0)
        png = Image.open(io.BytesIO(blob[start:start+old_view['byteLength']])).convert('RGBA')
        pixels = np.array(png)
        height,width = pixels.shape[:2]
        y,x = np.mgrid[:height,:width]
        x = x / width
        y = y / height
        warped = x + 0.019*np.sin(y*12+idx) + 0.017*np.sin(y*25+x*7)
        streaks = 0.071*np.sin(78*warped+idx) + 0.035*np.sin(170*warped-y*8)
        splits = np.maximum(0,np.sin(101*warped+idx))**14 * (0.12+0.055*np.sin(y*17))
        patina = (0.041*np.sin(x*37-y*7) + 0.025*np.sin(x*61+y*10))
        pixels[:,:,:3] = np.clip(pixels[:,:,:3]*(1+streaks+patina-splits)[...,None],0,255)
        out = io.BytesIO()
        Image.fromarray(pixels).save(out, format='PNG', optimize=True)
        blob.extend(b'\0' * (-len(blob) % 4))
        image['bufferView'] = len(doc['bufferViews'])
        doc['bufferViews'].append({'buffer':0,'byteOffset':len(blob),'byteLength':len(out.getvalue())})
        blob.extend(out.getvalue())


for name in ('landscape','servo','shelter','props'):
    path = ASSETS / f'smoko_{name}.glb'
    doc,blob = load(WORK/'baseline'/path.name)
    if name in ('landscape','servo'):
        extra,addition = load(WORK/f'add-{name}.glb')
        if name == 'landscape':
            for mat in extra['materials']:
                mat['doubleSided'] = True
        append(doc,blob,extra,addition)
    if name == 'servo':
        for mat in doc['materials']:
            if mat['name'].startswith('Servo shaded blue glass'):
                mat['emissiveFactor'] = [0.27,0.116,0.029]
                mat['pbrMetallicRoughness'].update(baseColorFactor=[0.17,0.11,0.065,1],roughnessFactor=0.39)
    if name in ('shelter','props'):
        weather_timber(doc,blob)
    save(path,doc,blob)
    print(path.name, path.stat().st_size)

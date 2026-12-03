"""Fit the three additional Bush Servo outfits to the current character assets.

Stage the last Servo Workwear GLBs in dist/bush-outfits/baseline, then run this
script in Blender. It adds optional meshes to each rig and retains its original
morphs, materials and animation hierarchy.
"""
from pathlib import Path
from runpy import run_path

import bpy

tool = run_path(str(Path(__file__).with_name("make_servo_workwear.py")))
ROOT = tool["ROOT"]
BASE = ROOT / "dist/bush-outfits/baseline"
load = tool["load_glb"]
save = tool["save_glb"]
accessory = tool["accessory"]
points = tool["points"]
props = tool["props"]

PALETTES = {
    "Picnic": [
        ("Weathered brick cotton", (.35, .128, .093)),
        ("Faded rose binding", (.52, .234, .17)),
        ("Khaki canvas shoe", (.44, .34, .22)),
        ("Dusty crepe sole", (.59, .49, .34)),
        ("Rust stitching", (.46, .23, .16)),
    ],
    "RoadCrew": [
        ("Slate blue twill", (.089, .151, .284)),
        ("Blue cuff binding", (.148, .229, .389)),
        ("Dull silver reflective tape", (.61, .66, .65)),
        ("Brown workboot", (.147, .101, .065)),
        ("Oil darkened rubber", (.058, .056, .049)),
    ],
    "DuskRunner": [
        ("Plum ripstop", (.228, .103, .181)),
        ("Dark aubergine ribbing", (.117, .05, .108)),
        ("Gunmetal zip", (.39, .35, .30)),
        ("Taupe trainer", (.37, .30, .23)),
        ("Off-white trainer sole", (.61, .55, .45)),
    ],
}


def fit(scene, doc, blob, nodes):
    shirt = props(doc, nodes["Singlet"])[0]
    cloth = points(doc, blob, doc["accessors"][shirt["attributes"]["POSITION"]])
    top = max(y for _, y, _ in cloth)
    width = max(abs(x) for x, _, _ in cloth)

    def front(x, y):
        z = [pz for px, py, pz in cloth if pz > 0 and abs(px-x) < .063 and abs(py-y) < .075]
        return max(z, default=width*.71)

    for outfit, colours in PALETTES.items():
        palette = [tool["make_material"](name, rgb) for name, rgb in colours]
        patches = []

        def patch(x, y, size, slot, angle=0., lift=.043, form="box"):
            patches.append((form, (x, y, front(x,y)+lift), size, slot, angle))

        if outfit == "Picnic":
            # Bound singlet neckline and a single stitched chest pocket.
            for side in [-1,1]:
                patch(side*width*.25, top-.080, (width*.23,.021,.013), 1, side*.36)
                patch(side*width*.65, top-.125, (.027,.083,.016), 1, side*.44)
            x = width*.385
            patch(x, top-.242, (.069,.064,.020),0,-.1)
            patch(x, top-.193, (.073,.012,.017),4,-.1,.066)
        elif outfit == "RoadCrew":
            for side in [-1,1]:
                patch(side*width*.34, top-.103, (.10,.053,.020),1,side*.48)
                x = side*width*.46
                patch(x,top-.25,(.089,.056,.023),0,side*.10)
                patch(x,top-.209,(.092,.015,.015),1,side*.10,.067)
                sleeve_x = side*width*.84
                y = top-.185
                z = front(sleeve_x,y)*.59
                patches.extend([
                    ("ball",(sleeve_x,y,z),(.119,.125,.14),0,side*.20),
                    ("ball",(sleeve_x+side*.045,y-.076,z),(.096,.033,.128),1,side*.16),
                    ("box",(sleeve_x,y+.091,z+.033),(.086,.013,.078),2,side*.16),
                ])
            for y in [top-.17, top-.285, top-.377]:
                patch(0,y,(.013,.013,.010),2,lift=.063,form="ball")
        else:
            for side in [-1,1]:
                patch(side*width*.36,top-.106,(.102,.049,.026),1,side*.56)
                patch(side*width*.57,top-.284,(.019,.070,.014),1,-side*.44)
                x = side*width*.84
                y = top-.19
                z = front(x,y)*.55
                patches.extend([
                    ("ball",(x,y,z),(.127,.129,.141),0,side*.25),
                    ("ball",(x+side*.047,y-.094,z),(.094,.03,.118),1,side*.20),
                ])
            for y in [top-.177,top-.251,top-.326,top-.400]:
                patch(0,y,(.014,.040,.012),1,lift=.062)
            patch(0,top-.161,(.027,.027,.016),2,lift=.087)
        accessory(scene, outfit+"Top", patches, palette)

        for side in ["L","R"]:
            foot = props(doc,nodes["Foot"+side])[0]
            box = doc["accessors"][foot["attributes"]["POSITION"]]
            rx,ry,rz = [max(abs(lo),abs(hi)) for lo,hi in zip(box["min"],box["max"])]
            upper, sole = {"Picnic":(2,3), "RoadCrew":(3,4), "DuskRunner":(3,4)}[outfit]
            shoes = [
                ("ball",(0,.003,0),(rx*1.08,ry*1.14,rz*1.09),upper,0),
                ("ball",(0,-ry*.67,0),(rx*1.11,ry*.39,rz*1.12),sole,0),
            ]
            if outfit == "RoadCrew":
                shoes += [("ball",(0,ry*.88,-rz*.29),(rx*.82,ry*.48,rz*.62),upper,0)]
            elif outfit == "DuskRunner":
                for iz in [-.10,.10,.30]:
                    shoes += [("box",(0,ry*1.10,rz*iz),(rx*.38,.008,.014),sole,0)]
            else:
                shoes += [("box",(0,ry*.91,rz*.30),(rx*.55,.019,.029),sole,0)]
            accessory(scene, outfit+"Boot"+side, shoes, palette)


for source in sorted(BASE.glob("blob_*.glb")):
    doc,blob = load(source)
    nodes = {n["name"]:n for n in doc["nodes"]}
    window = bpy.context.window
    previous = window.scene
    before_materials = set(bpy.data.materials)
    scene = bpy.data.scenes.new("Temporary Bush Servo outfits")
    try:
        window.scene = scene
        fit(scene,doc,blob,nodes)
        temp = BASE/"outfit-details.glb"
        bpy.ops.export_scene.gltf(filepath=str(temp), export_format="GLB",
                                  use_active_scene=True, export_texcoords=False)
        additions,data = load(temp)
        tool["append"](doc,blob,additions,data,{n["name"]:nodes["Body"] for n in additions["nodes"]})
        save(tool["ASSETS"]/source.name,doc,blob)
        print(source.name, "three outfits fitted")
    finally:
        window.scene = previous
        bpy.data.batch_remove(ids=[scene, *scene.objects, *(obj.data for obj in scene.objects),
                                   *(set(bpy.data.materials)-before_materials)])

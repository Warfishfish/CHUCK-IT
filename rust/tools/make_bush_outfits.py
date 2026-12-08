"""Fit the three additional Bush Servo outfits to the current character assets.

Stage fresh output from make_servo_workwear.py in dist/bush-outfits/baseline,
then run this script in Blender. It adds optional meshes to each rig and retains its original
morphs, materials and animation hierarchy.
"""
from pathlib import Path
from runpy import run_path
from math import atan2, cos, hypot, sin
from struct import pack, unpack_from

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree
from mathutils.geometry import barycentric_transform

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
        ("Oatmeal cotton binding", (.57, .45, .30)),
        ("Khaki canvas shoe", (.44, .34, .22)),
        ("Dusty crepe sole", (.59, .49, .34)),
        ("Rust stitching", (.46, .23, .16)),
    ],
    "RoadCrew": [
        ("Slate blue twill", (.089, .151, .284)),
        ("Ochre safety canvas", (.62, .29, .072)),
        ("Dusty silver reflective tape", (.46, .52, .52)),
        ("Brown workboot", (.147, .101, .065)),
        ("Oil darkened rubber", (.058, .056, .049)),
        ("Turned blue twill cuff", (.118, .184, .305)),
    ],
    "DuskRunner": [
        ("Mulberry ripstop", (.26, .097, .174)),
        ("Dark aubergine ribbing", (.117, .05, .108)),
        ("Gunmetal zip", (.39, .35, .30)),
        ("Taupe trainer", (.37, .30, .23)),
        ("Off-white trainer sole", (.61, .55, .45)),
    ],
}


def cloth_detail(scene, outfit, tree, cloth, triangles, morphs, low, high, palette):
    """Build curved fabric panels on the front of the existing shirt."""
    verts, faces, slots, shades = [], [], [], []
    deltas = [[] for _ in morphs]
    profiles = {}

    def profile(arc):
        if arc not in profiles:
            radial = Vector((sin(arc), 0, cos(arc)))
            depths = []
            for i in range(61):
                y = low + (high - low) * i / 60
                point, _, _, _ = tree.ray_cast(radial * 1.2 + Vector((0, y, 0)), -radial, 1.2)
                if point is not None:
                    depths.append((y, point.dot(radial)))
            if len(depths) < 2:
                raise RuntimeError("Cannot fit cloth at angle " + str(arc))
            profiles[arc] = radial, depths
        return profiles[arc]

    def panel(arcs, lower, upper, slot, lift):
        steps, rows = 20, 6
        start = len(verts)
        for row in range(rows + 1):
            t = row / rows
            for col in range(steps + 1):
                u = col / steps
                arc = arcs[0] + (arcs[1] - arcs[0]) * u
                level = lower(u) * (1 - t) + upper(u) * t
                radial, depths = profile(arc)
                height = depths[0][0] + (depths[-1][0] - depths[0][0]) * level
                origin = radial * 1.2 + Vector((0, height, 0))
                point, _, index, _ = tree.ray_cast(origin, -radial, 1.2)
                if point is None:
                    nearest, _ = min(depths, key=lambda item: abs(item[0] - height))
                    point, _, index, _ = tree.ray_cast(
                        radial * 1.2 + Vector((0, nearest, 0)), -radial, 1.2)
                triangle = triangles[index]
                base = [Vector(cloth[i]) for i in triangle]
                for offsets, target in zip(deltas, morphs):
                    moved = [p + Vector(target[i]) for p, i in zip(base, triangle)]
                    dx, dy, dz = barycentric_transform(point, *base, *moved) - point
                    offsets.append(Vector((dx, -dz, dy)))
                # A broad crease continues across adjacent panels and seams.
                crease = sin(5.5 * arc + 4.1 * level) * (1.0 - level) ** 2
                x, y, z = point + radial * (lift + .011 * crease)
                verts.append((x, -z, y))
                shade = .96 + .04 * crease - .08 * (1.0 - level)
                shades.append((shade, shade, shade, 1.0))
        for row in range(rows):
            for col in range(steps):
                i = start + row * (steps + 1) + col
                faces.append((i, i + 1, i + steps + 2, i + steps + 1))
                slots.append(slot)

    if outfit == "Picnic":
        # Two soft straps and a wide scoop in contrasting cotton tape.
        panel((-1.15, 1.15), lambda u: .65 + .16 * abs(2 * u - 1)**2,
              lambda u: .69 + .16 * abs(2 * u - 1)**2, 1, .023)
        panel((.36, .78), lambda u: .36 + .07 * abs(2 * u - 1),
              lambda u: .60, 0, .034)
        panel((.36, .78), lambda u: .57, lambda u: .60, 4, .039)
    elif outfit == "RoadCrew":
        # A broad ochre shoulder panel and reflective piping read from across the road.
        panel((-1.44, 1.44), lambda u: .60 - .16 * abs(2*u-1)**2,
              lambda u: .88, 1, .035)
        panel((-1.44, 1.44), lambda u: .60 - .16 * abs(2*u-1)**2,
              lambda u: .625 - .16 * abs(2*u-1)**2, 2, .041)
        for a, b in [(-.87, -.24), (.24, .87)]:
            panel((a, b), lambda u: .39 + .04 * abs(2*u-1),
                  lambda u: .59, 0, .047)
    else:
        # Two curved ripstop panels form a low-profile zip jacket.
        panel((-1.48, -.035), lambda u: .37 + .17 * (1-u)**2,
              lambda u: .87, 0, .035)
        panel((.035, 1.48), lambda u: .37 + .17 * u**2,
              lambda u: .87, 0, .035)
        panel((-.046, .046), lambda u: .31, lambda u: .91, 1, .048)
        panel((-.013, .013), lambda u: .34, lambda u: .89, 2, .052)

    if not faces:
        raise RuntimeError("No fabric panels fitted for " + outfit)
    mesh = bpy.data.meshes.new(outfit + "Fabric")
    mesh.from_pydata(verts, [], faces)
    mesh.update()
    shading = mesh.color_attributes.new(name="ClothShade", type="FLOAT_COLOR", domain="POINT")
    for vertex, rgba in zip(shading.data, shades):
        vertex.color = rgba
    mesh.color_attributes.active_color = shading
    for material in palette:
        mesh.materials.append(material)
    for face, slot in zip(mesh.polygons, slots):
        face.material_index = slot
        face.use_smooth = True
    obj = bpy.data.objects.new(outfit + "Fabric", mesh)
    scene.collection.objects.link(obj)
    obj.shape_key_add(name="Basis")
    for name, offsets in zip(("Belly", "Sag"), deltas):
        key = obj.shape_key_add(name=name)
        for vertex, offset in zip(key.data, offsets):
            vertex.co += offset


def shade_skin(doc, blob, nodes):
    """Bake soft chin and hand shading into the rig, retaining runtime skin tint."""
    for name in ("Head", "HandL", "HandR"):
        for primitive in props(doc, nodes[name]):
            attrs = primitive["attributes"]
            if "COLOR_0" in attrs:
                continue
            positions = doc["accessors"][attrs["POSITION"]]
            low, high = positions["min"][1], positions["max"][1]
            colors = bytearray()
            for _, y, _ in points(doc, blob, positions):
                height = (y - low) / (high - low)
                fill = min(height / .68, 1.0)
                shade = (1.0 - fill * fill * (3.0 - 2.0 * fill))
                strength = .22 if name == "Head" else .15
                colors.extend(round(255 * (1.0 - shade * strength * channel))
                              for channel in (1.0, 1.06, 1.12))
                colors.append(255)
            blob.extend(b"\0" * (-len(blob) % 4))
            view = len(doc["bufferViews"])
            doc["bufferViews"].append({"buffer": 0, "byteOffset": len(blob),
                                       "byteLength": len(colors), "target": 34962})
            attrs["COLOR_0"] = len(doc["accessors"])
            doc["accessors"].append({"bufferView": view, "componentType": 5121,
                                     "normalized": True, "count": positions["count"],
                                     "type": "VEC4"})
            blob.extend(colors)


def append_vec3(doc, blob, values):
    blob.extend(b"\0" * (-len(blob) % 4))
    view = len(doc["bufferViews"])
    doc["bufferViews"].append({"buffer": 0, "byteOffset": len(blob), "byteLength": 12 * len(values)})
    axes = list(zip(*values))
    index = len(doc["accessors"])
    doc["accessors"].append({"bufferView": view, "componentType": 5126, "type": "VEC3",
                             "count": len(values), "min": [min(a) for a in axes],
                             "max": [max(a) for a in axes]})
    for value in values:
        blob.extend(pack("<fff", *value))
    return index


def folded_normal(offset, position, normal):
    # Transport the original smooth normal through the fold, including at duplicate seam vertices.
    columns = []
    for axis in range(3):
        lo, hi = list(position), list(position)
        lo[axis] -= .0005
        hi[axis] += .0005
        tangent = (Vector(offset(*hi)) - Vector(offset(*lo))) * 1000
        tangent[axis] += 1
        columns.append(tangent)
    transform = Matrix(columns).inverted_safe()
    return (transform @ Vector(normal)).normalized() - Vector(normal)


def add_sway_target(doc, blob, node, morph_name, offset, shade_folds=False):
    mesh = doc["meshes"][node["mesh"]]
    weights = mesh.setdefault("weights", [])
    names = mesh.setdefault("extras", {}).setdefault("targetNames", [])
    assert morph_name not in names
    for primitive in mesh["primitives"]:
        attrs = primitive["attributes"]
        vertices = points(doc, blob, doc["accessors"][attrs["POSITION"]])
        target = {"POSITION": append_vec3(doc, blob, [offset(*p) for p in vertices])}
        if shade_folds:
            normals = points(doc, blob, doc["accessors"][attrs["NORMAL"]])
            target["NORMAL"] = append_vec3(doc, blob, [
                folded_normal(offset, p, n) for p, n in zip(vertices, normals, strict=True)
            ])
        targets = primitive.setdefault("targets", [])
        assert len(targets) == len(weights)
        targets.append(target)
    names.append(morph_name)
    weights.append(0.0)


def add_drape_folds(doc, blob, nodes):
    # Use the shell bounds for the sewn trim too. Ease the folds in below the fixed seam.
    garments = [(("Singlet", "SingletHem", "PicnicFabric", "RoadCrewFabric", "DuskRunnerFabric"), .067),
                (("Shorts_boardies", "Shorts_boardies_cuff"), .047),
                (("Shorts_budgies", "Shorts_budgies_cuff"), .012)]
    for parts, depth in garments:
        shell = props(doc, nodes[parts[0]])[0]
        bounds = doc["accessors"][shell["attributes"]["POSITION"]]
        low, high = bounds["min"][1], bounds["max"][1]
        for side, label in [(-1, "DrapeLeft"), (1, "DrapeRight")]:
            def fold(x, y, z):
                h = max(0., min(1., (high - y) / (high - low)))
                freedom = max(0., (h - .22) / .78) ** 1.5
                r = max(.001, hypot(x, z))
                a = atan2(x, z)
                bias = .56 + .44 * side * x / r
                ridge = .5 + .5 * cos(4 * a + side * (1.65 * h + .42))
                spread = depth * freedom * bias * (.20 + ridge * ridge)
                drop = depth * freedom * bias * (.25 - .76 * (1 - ridge))
                return (spread * x / r, drop, spread * z / r)

            for name in parts:
                add_sway_target(doc, blob, nodes[name], label, fold, shade_folds=True)
                # Preview and carried models also hang in the relaxed pose.
                mesh = doc["meshes"][nodes[name]["mesh"]]
                mesh["weights"][-1] = .54 if parts[0] == "Singlet" else .58


def add_shorts_sway(doc, blob, nodes):
    for name, looseness in (("Shorts_boardies", 1.0), ("Shorts_budgies", .36)):
        shell = props(doc, nodes[name])[0]
        bounds = doc["accessors"][shell["attributes"]["POSITION"]]
        low, waist = bounds["min"][1], bounds["max"][1]
        width = max(abs(bounds["min"][0]), bounds["max"][0])

        def cuff_freedom(y):
            height = (waist - y) / (waist - low)
            return max(0.0, min(1.0, (height - .18) / .82)) ** 1.6 * looseness

        def cuff_offset(x, y, z):
            # Wrap around the body and lift one side slightly. Both meshes use
            # identical coordinates so the sewn cuff moves with the shell.
            strength = cuff_freedom(y)
            return (.088 * z * strength, .017 * x / width * strength, -.088 * x * strength)

        def cuff_flare(x, y, z, side=0):
            strength = cuff_freedom(y)
            spread, lift = .063, .014
            if side:
                # Blend toward the centre so the outer edge can lift without
                # pulling the opposite cuff across the body.
                outer = max(0.0, min(1.0, 1.6 * side * x / width))
                strength *= outer * outer * (3.0 - 2.0 * outer)
                spread, lift = .045, .022
            radial = spread * strength / max(hypot(x, z), .001)
            return (x * radial, lift * strength, z * radial)

        targets = [
            ("ShortsSway", cuff_offset),
            ("ShortsFlare", cuff_flare),
            ("ShortsOuterLeft", lambda x, y, z: cuff_flare(x, y, z, -1)),
            ("ShortsOuterRight", lambda x, y, z: cuff_flare(x, y, z, 1)),
        ]
        for part in (name, name + "_cuff"):
            names = doc["meshes"][nodes[part]["mesh"]]["extras"]["targetNames"]
            expected = ["Belly", "Sag", *(target for target, _ in targets)]
            assert names == expected[:len(names)], (part, names)
            for target, offset in targets[len(names) - 2:]:
                add_sway_target(doc, blob, nodes[part], target, offset)


def add_loose_hem(doc, blob, nodes):
    # Keep the fitted top, its sewn trim and all fabric panels on one deformation field.
    shirt = props(doc, nodes["Singlet"])[0]
    bounds = doc["accessors"][shirt["attributes"]["POSITION"]]
    low, high = bounds["min"][1], bounds["max"][1]

    def billow(x, y, z):
        free = max(0.0, min(1.0, (high - y) / (high - low))) ** 2.4
        radius = max(.001, hypot(x, z))
        # The back catches more air. Broad uneven folds avoid a balloon-shaped silhouette.
        angle = atan2(x, z)
        wake = (.55 - .42 * z / radius) * (1.0 + .23 * cos(3 * angle + .45))
        lift = free * wake
        return (.064 * lift * x / radius, .039 * lift, .064 * lift * z / radius)

    for name in ("Singlet", "SingletHem", "PicnicFabric", "RoadCrewFabric", "DuskRunnerFabric"):
        add_sway_target(doc, blob, nodes[name], "HemBillow", billow)


def add_sleeve_drag(doc, blob, nodes):
    # Project along the actual shoulder-to-cuff axis. Vertices around a sewn
    # ring then bend together, including the inner lip of the rolled cuff.
    for name, dx, dy in [("WorkwearShirt", .152, -.110),
                         ("RoadCrewTop", .153, -.136),
                         ("DuskRunnerTop", .171, -.183)]:
        node = nodes[name]
        prims = props(doc, node)
        # The cuff is the material shared by the rolled edge and inner lip.
        cuff = next(p for p in prims if doc["materials"][p["material"]]["name"]
                    in ("Rolled cotton lining", "Turned blue twill cuff", "Dark aubergine ribbing"))
        verts = points(doc, blob, doc["accessors"][cuff["attributes"]["POSITION"]])
        length = hypot(dx, dy)
        ax, ay = dx / length, dy / length
        end = max(abs(x) * ax + y * ay for x, y, _ in verts)
        centre_z = (min(z for _, _, z in verts) + max(z for _, _, z in verts)) * .5
        for side, label in [(-1, "LeftSleeveDrag"), (1, "RightSleeveDrag")]:
            def drag(x, y, z):
                if x * side <= 0 or abs(z - centre_z) > .15:
                    return (0., 0., 0.)
                along = (side * x * ax + y * ay - end) / length + 1
                free = max(0., min(1., along)) ** 1.8
                # The trailing lip opens more than the front of the sleeve.
                back = max(0., min(1., .5 - (z - centre_z) / .24))
                return (side * .037 * free, (.012 + .030 * back) * free, -.073 * free)

            add_sway_target(doc, blob, node, label, drag, shade_folds=True)


def add_cloth_sway(doc, blob, nodes):
    """Add signed morph targets whose movement fades out at the sewn edges."""
    shirt = props(doc, nodes["Singlet"])[0]
    bounds = doc["accessors"][shirt["attributes"]["POSITION"]]
    low, high = bounds["min"][1], bounds["max"][1]
    width = max(abs(bounds["min"][0]), bounds["max"][0])

    def hem(x, y, z):
        free = max(0.0, min(1.0, (high - y) / (high - low))) ** 2.5
        # A shallow twist keeps the cloth wrapped around the belly.
        return (.104 * z * free, .024 * x / width * free, -.104 * x * free)

    def sleeve(x, _y, _z):
        edge = (abs(x) - width * .70) / (width * .35 + .075)
        free = max(0.0, min(1.0, edge)) ** 2
        side = 1.0 if x > 0.0 else -1.0
        return (.008 * free, .032 * side * free, .047 * side * free)

    for names, morph_name, offset in [
        (("Singlet", "SingletHem", "PicnicFabric", "RoadCrewFabric", "DuskRunnerFabric"),
         "HemSway", hem),
        (("WorkwearShirt", "RoadCrewTop", "DuskRunnerTop"), "SleeveSway", sleeve),
    ]:
        for name in names:
            add_sway_target(doc, blob, nodes[name], morph_name, offset)
    add_shorts_sway(doc, blob, nodes)
    add_loose_hem(doc, blob, nodes)
    add_drape_folds(doc, blob, nodes)
    add_sleeve_drag(doc, blob, nodes)


def fit(scene, doc, blob, nodes):
    shirt = props(doc, nodes["Singlet"])[0]
    cloth = points(doc, blob, doc["accessors"][shirt["attributes"]["POSITION"]])
    accessor = doc["accessors"][shirt["indices"]]
    view = doc["bufferViews"][accessor["bufferView"]]
    kind = {5123: "H", 5125: "I"}[accessor["componentType"]]
    indices = unpack_from("<" + kind * accessor["count"], blob,
                          view.get("byteOffset", 0) + accessor.get("byteOffset", 0))
    triangles = list(zip(indices[::3], indices[1::3], indices[2::3]))
    morphs = [points(doc, blob, doc["accessors"][target["POSITION"]])
              for target in shirt["targets"]]
    tree = BVHTree.FromPolygons(cloth, triangles, all_triangles=True)
    top = max(y for _, y, _ in cloth)
    bottom = min(y for _, y, _ in cloth)
    width = max(abs(x) for x, _, _ in cloth)

    def front(x, y):
        z = [pz for px, py, pz in cloth if pz > 0 and abs(px-x) < .063 and abs(py-y) < .075]
        return max(z, default=width*.71)

    for outfit, colours in PALETTES.items():
        palette = [tool["make_material"](name, rgb) for name, rgb in colours]
        cloth_detail(scene, outfit, tree, cloth, triangles, morphs, bottom, top, palette)
        patches = []
        sleeves = []

        def patch(x, y, size, slot, angle=0., lift=.043, form="box"):
            patches.append((form, (x, y, front(x,y)+lift), size, slot, angle))

        if outfit == "RoadCrew":
            for side in [-1,1]:
                sleeve_x = side*width*.84
                y = top-.185
                z = front(sleeve_x,y)*.59
                sleeves.append(((sleeve_x-side*.070,y+.053,z),
                                (sleeve_x+side*.083,y-.083,z),.102,.120,0,5))
        elif outfit == "DuskRunner":
            for side in [-1,1]:
                x = side*width*.84
                y = top-.19
                z = front(x,y)*.55
                sleeves.append(((x-side*.074,y+.060,z),
                                (x+side*.097,y-.123,z),.101,.121,0,1))
            patch(0,top-.103,(.009,.018,.008),2,lift=.057,form="ball")
        if patches or sleeves:
            accessory(scene, outfit+"Top", patches, palette, sleeves)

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


def build_outfits(source_dir, output_dir):
    output_dir.mkdir(parents=True, exist_ok=True)
    temp = output_dir / "outfit-details.glb"
    try:
        for source in sorted(source_dir.glob("blob_*.glb")):
            doc, blob = load(source)
            nodes = {node["name"]: node for node in doc["nodes"]}
            window = bpy.context.window
            previous = window.scene
            before_materials = set(bpy.data.materials)
            scene = bpy.data.scenes.new("Temporary Bush Servo outfits")
            try:
                window.scene = scene
                fit(scene, doc, blob, nodes)
                bpy.ops.export_scene.gltf(filepath=str(temp), export_format="GLB",
                                          use_active_scene=True, export_texcoords=False)
                additions, data = load(temp)
                tool["append"](doc, blob, additions, data,
                               {node["name"]: nodes["Body"] for node in additions["nodes"]})
                shade_skin(doc, blob, nodes)
                add_cloth_sway(doc, blob, {node["name"]: node for node in doc["nodes"]})
                save(output_dir / source.name, doc, blob)
                print(source.name, "three outfits fitted")
            finally:
                window.scene = previous
                bpy.data.batch_remove(ids=[scene, *scene.objects, *(obj.data for obj in scene.objects),
                                           *(set(bpy.data.materials) - before_materials)])
    finally:
        temp.unlink(missing_ok=True)


if __name__ == "__main__":
    build_outfits(BASE, tool["ASSETS"])

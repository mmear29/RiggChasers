#!/usr/bin/env python3
"""Toutes les voitures du jeu vues de côté, à la même échelle (un carreau = 1 m),
avec des ébauches si l'on veut. À lancer après chaque nouvelle voiture :

  blender -b -P outils/profils.py -- image.png [ébauche=nom affiché ...]
"""
import glob, json, math, os, sys

ICI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, ICI)
sys.dont_write_bytecode = True
import bpy
import ebauches_vehicules as eb

ASSETS = os.path.join(ICI, "..", "assets")
PIECES = ("capot", "carrosserie", "coffre", "parebrise", "parechoc_ar", "parechoc_av", "porte_d", "porte_g", "vitres")
LARGE, HAUT, COLONNES = 5.6, 2.75, 3


def peinture_du_fichier(nom):
    """matière dont la couleur est celle des sommets (modèles du jeu)"""
    m = bpy.data.materials.new("sommets"); m.use_nodes = True
    n = m.node_tree; a = n.nodes.new("ShaderNodeVertexColor"); a.layer_name = nom
    b = next(x for x in n.nodes if x.type == "BSDF_PRINCIPLED"); b.inputs["Roughness"].default_value = 0.5
    n.links.new(a.outputs["Color"], b.inputs["Base Color"])
    return m


def pave(x0, x1, y0, y1, z0, z1, mat):
    """boîte en mètres, repère du jeu"""
    bpy.ops.mesh.primitive_cube_add(size=1, location=((x0 + x1) / 2, -(z0 + z1) / 2, (y0 + y1) / 2), scale=(x1 - x0, z1 - z0, y1 - y0))
    o = bpy.context.object; o.data.materials.append(mat); return o


def voiture(v, mat):
    objs, w = [], v["wheels"]
    if v["model"]["kind"] == "simple":
        # (la voiture d'origine est faite par le code : ses boîtes suffisent)
        b, t = v["body"], v["roof"]
        objs += [pave(-b["half_width"], b["half_width"], b["bottom"], b["top"], b["front"], b["rear"], mat("gb1")),
                 pave(-0.7, 0.7, b["top"], t["top"], t["front"], t["rear"], mat("vitre")),
                 pave(-.85, .85, .44, .66, b["front"] - .17, b["front"], mat("noir")), pave(-.85, .85, .44, .66, b["rear"], b["rear"] + .17, mat("noir"))]
    else:
        for p in (*PIECES, "roue"):
            avant = set(bpy.data.objects)
            f = f"{ASSETS}/{v['model']['prefix']}_{p}.glb"
            if not os.path.exists(f): continue
            bpy.ops.import_scene.gltf(filepath=f)
            for o in set(bpy.data.objects) - avant:
                if o.type != "MESH": bpy.data.objects.remove(o); continue
                noms = [m.name for m in o.data.materials]
                m = peinture_du_fichier(o.data.color_attributes[0].name)
                for n in range(len(o.data.materials)): o.data.materials[n] = m
                if p == "roue":
                    # (le jeu refait les pneus : on ne garde que la jante)
                    import bmesh
                    bm = bmesh.new(); bm.from_mesh(o.data)
                    bmesh.ops.delete(bm, geom=[f for f in bm.faces if "Chrome" not in noms[f.material_index]], context="FACES"); bm.to_mesh(o.data); bm.free()
                    for z in (w["front_z"], w["rear_z"]):
                        c = o.copy(); bpy.context.scene.collection.objects.link(c); c.location = (-w["x"] - 0.03, -z, w["radius"]); objs.append(c)
                    bpy.data.objects.remove(o)
                else: objs.append(o)
    for z in (w["front_z"], w["rear_z"]):
        bpy.ops.mesh.primitive_cylinder_add(vertices=32, radius=w["radius"], depth=0.28, location=(-w["x"], -z, w["radius"]), rotation=(0, math.pi / 2, 0))
        o = bpy.context.object; o.data.materials.append(mat("noir")); objs.append(o)
        if v["model"]["kind"] == "simple":
            bpy.ops.mesh.primitive_cylinder_add(vertices=24, radius=w["radius"] * .56, depth=0.3, location=(-w["x"], -z, w["radius"]), rotation=(0, math.pi / 2, 0))
            o = bpy.context.object; o.data.materials.append(mat("alu")); objs.append(o)
    if e := v.get("ladder"):
        objs += [pave(-.38, .38, e["y"], e["y"] + .15, e["z"] - e["length"], e["z"], mat("alu")), pave(-.3, .3, e["y"] + .1, e["y"] + .28, e["z"] - e["tip"], e["z"], mat("argent"))]
    return objs


def main(sortie, ebauches):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    try: sc.render.engine = "BLENDER_EEVEE"
    except TypeError: sc.render.engine = "BLENDER_EEVEE_NEXT"
    mat = eb.matieres()
    toutes = []
    for f in glob.glob(f"{ASSETS}/cars/*.json"):
        v = json.load(open(f, encoding="utf-8")); toutes.append((v["name"], voiture(v, mat)))
    for e in ebauches:
        nom, _, titre = e.partition("="); toutes.append((titre or nom, eb.pose(eb.TOUT[nom](), nom, mat)))
    bpy.context.view_layer.update()
    def bornes(objs, axe):
        q = [(o.matrix_world @ v.co)[axe] for o in objs for v in o.data.vertices]
        return min(q), max(q)
    # de la plus longue à la plus courte, nez alignés sur le même trait
    mesures = sorted(((*bornes(o, 1), bornes(o, 2)[1], n, o) for n, o in toutes), key=lambda m: m[0] - m[1])
    lignes = math.ceil(len(mesures) / COLONNES)

    def lumineux(c):
        m = bpy.data.materials.new("trait"); m.use_nodes = True
        n = m.node_tree; e = n.nodes.new("ShaderNodeEmission"); e.inputs[0].default_value = (*c, 1)
        n.links.new(e.outputs[0], next(x for x in n.nodes if x.type == "OUTPUT_MATERIAL").inputs[0]); return m
    trait, sol, encre = lumineux((.50, .55, .61)), lumineux((.13, .15, .18)), lumineux((.015, .02, .03))
    for n, (y0, y1, h, nom, objs) in enumerate(mesures):
        cy, cz = -(n % COLONNES) * LARGE, -(n // COLONNES) * HAUT
        for o in objs: o.location.y += cy - y1; o.location.z += cz
        for m in range(6): pave(3, 3.01, cz, cz + 2, -cy + m - .008, -cy + m + .008, trait)
        for m in range(1, 3): pave(3, 3.01, cz + m - .008, cz + m + .008, -cy, -cy + 5, trait)
        pave(2.98, 3, cz - .03, cz, -cy - .1, -cy + 5.1, sol)
        t = bpy.data.curves.new("t", "FONT"); t.body = f"{nom}   {y1 - y0:.2f} m x {h:.2f} m".replace(".", ","); t.size = 0.24
        o = bpy.data.objects.new("t", t); sc.collection.objects.link(o); o.data.materials.append(encre)
        o.visible_shadow = False; o.location = (-3, cy, cz - .36); o.rotation_euler = (math.pi / 2, 0, -math.pi / 2)
        print(f"PROFIL {nom} : {y1 - y0:.2f} m de long, {h:.2f} m de haut")
    w = bpy.data.worlds.new("w"); sc.world = w; w.use_nodes = True
    f = next(n for n in w.node_tree.nodes if n.type == "BACKGROUND"); f.inputs[0].default_value = (.68, .73, .79, 1); f.inputs[1].default_value = 0.9
    l = bpy.data.lights.new("s", "SUN"); l.energy = 2.0; so = bpy.data.objects.new("s", l); sc.collection.objects.link(so); so.rotation_euler = (math.radians(-25), math.radians(-50), 0)
    sc.view_settings.view_transform = "Standard"
    cam = bpy.data.cameras.new("c"); co = bpy.data.objects.new("c", cam); sc.collection.objects.link(co); sc.camera = co
    cam.type = "ORTHO"; cam.ortho_scale = COLONNES * LARGE
    co.location = (-20, -(COLONNES * LARGE) / 2 + .3, 2.2 - lignes * HAUT / 2); co.rotation_euler = (math.pi / 2, 0, -math.pi / 2)
    sc.render.resolution_x = 1800; sc.render.resolution_y = round(1800 * lignes * HAUT / (COLONNES * LARGE))
    sc.render.filepath = os.path.abspath(sortie); bpy.ops.render.render(write_still=True)


args = sys.argv[sys.argv.index("--") + 1:]
main(args[0], args[1:])

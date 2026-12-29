#!/usr/bin/env python3
"""VOXEL_LORD (JSON) -> voiture jouable de Ring Racers.

Lit les voxels du JSON exporté par le script Blender, remet la voiture à
l'échelle du jeu (voxels de 0,15 m), dans le repère du jeu (Y en haut, avant
vers -Z, sol à y = 0), la redécoupe en pièces (carrosserie, capot, portes,
pare-chocs, pare-brise, vitres), creuse les passages de roues, fabrique une
roue voxel, colore d'après une palette, et écrit :
  assets/models/<id>_<pièce>.glb, assets/models/<id>_roue.glb,
  assets/cars/<id>.json, assets/icons/voiture_<id>.png
"""
import json, math, struct, random, sys, os
import numpy as np

YAW, PITCH = -40, 28
V = 0.15  # taille d'un voxel dans le jeu (VOXEL_SIZE)


# ───────────── couleurs ─────────────
def lin(c):
    c = np.clip(np.array(c, dtype=float), 0, 1)
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


# palette tirée de la photo de référence (sRGB), voir README de l'outil
PAL = {
    "peinture": (0.655, 0.035, 0.129),
    "peinture_sombre": (0.588, 0.008, 0.086),
    "peinture_claire": (0.698, 0.102, 0.176),
    "vitre": (0.376 * 0.55, 0.541 * 0.55, 0.647 * 0.6),
    "chrome": (0.62, 0.64, 0.68),
    "calandre": (0.063, 0.09, 0.122),
    "phare": (0.95, 0.95, 0.88),
    "clignotant": (0.95, 0.55, 0.10),
    "feu_arriere": (0.85, 0.05, 0.05),
    "plaque": (0.83, 0.67, 0.14),
    "pneu": (0.055, 0.071, 0.098),
    "jante": (0.357, 0.447, 0.498),
    "interieur": (0.08, 0.08, 0.09),
}
# matériau glTF de chaque couleur
MAT_OF = {
    "peinture": "Voxel_Peinture", "peinture_sombre": "Voxel_Peinture", "peinture_claire": "Voxel_Peinture",
    "feu_arriere": "Voxel_Peinture", "clignotant": "Voxel_Peinture", "plaque": "Voxel_Peinture",
    "vitre": "Voxel_Vitre", "chrome": "Voxel_Chrome", "jante": "Voxel_Chrome",
    "calandre": "Voxel_Mat", "pneu": "Voxel_Mat", "interieur": "Voxel_Mat", "phare": "Voxel_Feux",
}
MATERIALS = [
    {"doubleSided": True, "name": "Voxel_Peinture", "pbrMetallicRoughness": {"metallicFactor": 0.2, "roughnessFactor": 0.3}},
    {"doubleSided": True, "name": "Voxel_Mat", "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.9}},
    {"doubleSided": True, "name": "Voxel_Vitre", "pbrMetallicRoughness": {"metallicFactor": 0.3, "roughnessFactor": 0.05}},
    {"doubleSided": True, "name": "Voxel_Feux", "emissiveFactor": [1, 1, 1],
     "extensions": {"KHR_materials_emissive_strength": {"emissiveStrength": 4}},
     "pbrMetallicRoughness": {"metallicFactor": 0.0, "roughnessFactor": 0.3}},
    {"doubleSided": True, "name": "Voxel_Chrome", "pbrMetallicRoughness": {"metallicFactor": 0.9, "roughnessFactor": 0.2}},
]
MAT_INDEX = {m["name"]: i for i, m in enumerate(MATERIALS)}

FACES = [  # normale, 4 coins (CCW vu de l'extérieur), dans [0,1]^3
    ((1, 0, 0), [(1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)]),
    ((-1, 0, 0), [(0, 0, 0), (0, 0, 1), (0, 1, 1), (0, 1, 0)]),
    ((0, 1, 0), [(0, 1, 0), (0, 1, 1), (1, 1, 1), (1, 1, 0)]),
    ((0, -1, 0), [(0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)]),
    ((0, 0, 1), [(0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)]),
    ((0, 0, -1), [(0, 0, 0), (0, 1, 0), (1, 1, 0), (1, 0, 0)]),
]


def sans_inutile(gltf):
    """Retire du modèle les matières dont aucune face ne se sert. Le jeu les
    charge toutes, et DirectX 12 n'a de place que pour quelques centaines : trop
    de voitures le feraient planter au lancement."""
    prims = [p for m in gltf["meshes"] for p in m["primitives"]]
    sert = sorted({p["material"] for p in prims if "material" in p})
    gltf["materials"] = [gltf["materials"][i] for i in sert]
    for p in prims:
        if "material" in p:
            p["material"] = sert.index(p["material"])
    if not any("KHR_materials_emissive_strength" in m.get("extensions", {}) for m in gltf["materials"]):
        gltf["extensionsUsed"] = [e for e in gltf.get("extensionsUsed", []) if e != "KHR_materials_emissive_strength"]
        if not gltf["extensionsUsed"]:
            del gltf["extensionsUsed"]
    return gltf


def write_glb(path, voxels, origin_offset=(0.0, 0.0, 0.0), name="piece", faces=()):
    """voxels : liste de (cellule (i,j,k), couleur sRGB, nom de couleur). Chaque
    voxel a ses 6 faces (le jeu arrache les voxels un par un). faces : détails
    plus fins, (quatre coins en mètres, normale, couleur sRGB, nom de couleur)."""
    by_mat, fines = {}, {}
    for coins, n, rgb, cname in faces:
        fines.setdefault(MAT_INDEX[MAT_OF[cname]], []).append((coins, n, rgb))
        by_mat.setdefault(MAT_INDEX[MAT_OF[cname]], [])
    for cell, rgb, cname in voxels:
        by_mat.setdefault(MAT_INDEX[MAT_OF[cname]], []).append((cell, rgb))
    bin_parts, views, accessors, prims = [], [], [], []

    def add_view(data, target):
        off = sum(len(b) for b in bin_parts)
        pad = (-len(data)) % 4
        bin_parts.append(data + b"\0" * pad)
        views.append({"buffer": 0, "byteOffset": off, "byteLength": len(data), "target": target})
        return len(views) - 1

    ox, oy, oz = origin_offset
    for mat, cells in sorted(by_mat.items()):
        pos, nrm, col, idx = [], [], [], []
        for (i, j, k), rgb in cells:
            c = list(lin(rgb)) + [1.0]
            for n, corners in FACES:
                base = len(pos)
                for (a, b, d) in corners:
                    pos.append(((i + a) * V + ox, (j + b) * V + oy, (k + d) * V + oz))
                    nrm.append(n)
                    col.append(c)
                idx += [base, base + 1, base + 2, base, base + 2, base + 3]
        for coins, n, rgb in fines.get(mat, ()):
            base = len(pos)
            for p in coins:
                pos.append(tuple(p)); nrm.append(n); col.append(list(lin(rgb)) + [1.0])
            idx += [base, base + 1, base + 2, base, base + 2, base + 3]
        P = np.array(pos, dtype="<f4"); N = np.array(nrm, dtype="<f4"); C = np.array(col, dtype="<f4"); I = np.array(idx, dtype="<u4")
        vp = add_view(P.tobytes(), 34962); vn = add_view(N.tobytes(), 34962); vc = add_view(C.tobytes(), 34962); vi = add_view(I.tobytes(), 34963)
        a0 = len(accessors)
        accessors += [
            {"bufferView": vp, "componentType": 5126, "count": len(P), "type": "VEC3", "min": P.min(0).tolist(), "max": P.max(0).tolist()},
            {"bufferView": vn, "componentType": 5126, "count": len(N), "type": "VEC3"},
            {"bufferView": vc, "componentType": 5126, "count": len(C), "type": "VEC4"},
            {"bufferView": vi, "componentType": 5125, "count": len(I), "type": "SCALAR"},
        ]
        prims.append({"attributes": {"POSITION": a0, "NORMAL": a0 + 1, "COLOR_0": a0 + 2}, "indices": a0 + 3, "material": mat})
    binary = b"".join(bin_parts)
    gltf = {
        "asset": {"version": "2.0", "generator": "Ring Racers voxlord_to_car"},
        "extensionsUsed": ["KHR_materials_emissive_strength"],
        "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"name": name, "mesh": 0}],
        "meshes": [{"name": name, "primitives": prims}], "materials": MATERIALS,
        "accessors": accessors, "bufferViews": views, "buffers": [{"byteLength": len(binary)}],
    }
    js = json.dumps(sans_inutile(gltf), separators=(",", ":")).encode()
    js += b" " * ((-len(js)) % 4)
    out = struct.pack("<III", 0x46546C67, 2, 12 + 8 + len(js) + 8 + len(binary))
    out += struct.pack("<II", len(js), 0x4E4F534A) + js + struct.pack("<II", len(binary), 0x004E4942) + binary
    open(path, "wb").write(out)


def main(src, out_root, car_id, name, L=3.9, W=1.5, H=1.65, seed=7):
    rnd = random.Random(seed)
    d = json.load(open(src))
    g = np.array([v["grid"] for v in d["voxels"]])
    occ = np.zeros(g.max(0) + 1, dtype=bool)
    occ[g[:, 0], g[:, 1], g[:, 2]] = True
    nw, nl, nh = occ.shape  # largeur (x Blender), longueur (y Blender, avant = petit y), hauteur (z)

    # ── rééchantillonnage sur la grille du jeu (symétrique gauche/droite) ──
    nx, nz, ny = round(W / V), round(L / V), round(H / V)
    x0, z0 = -nx // 2, -nz // 2
    sub = [(a + 0.5) / 3 for a in range(3)]

    def frac(i, j, k):
        hits = 0
        for a in sub:
            for b in sub:
                for c in sub:
                    uw = (i - x0 + a) / nx; ul = (k - z0 + c) / nz; uh = (j + b) / ny
                    si, sj, sk = int(uw * nw), int(ul * nl), int(uh * nh)
                    if 0 <= si < nw and 0 <= sj < nl and 0 <= sk < nh and occ[si, sj, sk]:
                        hits += 1
        return hits / 27

    cells = set()
    for i in range(x0, x0 + nx):
        for j in range(ny):
            for k in range(z0, z0 + nz):
                m = x0 + nx - 1 - (i - x0)  # cellule miroir
                if (frac(i, j, k) + frac(m, j, k)) / 2 >= 0.4:
                    cells.add((i, j, k))

    # ── roues : 2CV, empattement 2,4 m, roues hautes et fines ──
    wr, wx, wz = 0.375, 0.6, 1.2
    bottom = 2  # bas de caisse à 0,30 m
    cells = {c for c in cells if c[1] >= bottom}
    for (i, j, k) in list(cells):
        cx, cy, cz = (i + 0.5) * V, (j + 0.5) * V, (k + 0.5) * V
        for sz in (-wz, wz):
            if abs(cx) > 0.15 and math.hypot(cy - wr, cz - sz) < wr + 0.14:
                cells.discard((i, j, k))
    # seulement la plus grosse pièce d'un seul tenant (pas de voxels qui flottent)
    def biggest(cs):
        cs = set(cs); best = set()
        while cs:
            st = [cs.pop()]; comp = set(st)
            while st:
                c = st.pop()
                for dd in [(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)]:
                    n = (c[0]+dd[0], c[1]+dd[1], c[2]+dd[2])
                    if n in cs:
                        cs.discard(n); comp.add(n); st.append(n)
            if len(comp) > len(best):
                best = comp
        return best
    cells = biggest(cells)

    # ── profil : hauteur du dessus le long de la voiture (au milieu) ──
    def top(k, i=-1):
        ys = [j for (a, j, c) in cells if c == k and a in (-1, 0)]
        return max(ys) if ys else -1
    ks = sorted({c[2] for c in cells})
    kfront, krear = ks[0], ks[-1]
    tops = {k: top(k) for k in ks}
    jroof = max(tops.values())
    jbelt = round(1.05 / V)  # ceinture de caisse (bas des vitres)
    # pare-brise : première tranche où le dessus dépasse nettement la ceinture
    kws = next(k for k in ks if tops[k] >= jbelt + 2)
    kcab_end = max(k for k in ks if tops[k] >= jbelt + 2)
    print(f"voiture {nx}x{ny}x{nz} voxels, {len(cells)} voxels ; pare-brise z={kws * V:.2f} fin cabine z={kcab_end * V:.2f} toit y={(jroof + 1) * V:.2f}")

    def has(c):
        return c in cells
    def exposed(c, d):
        return not has((c[0] + d[0], c[1] + d[1], c[2] + d[2]))

    part, color = {}, {}
    for c in cells:
        i, j, k = c
        part[c] = "carrosserie"
        inner = all(has((i + a, j + b, k + e)) for a, b, e in [(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)])
        color[c] = "interieur" if inner else rnd.choice(["peinture", "peinture", "peinture", "peinture_sombre", "peinture_claire"])
    xs_out = lambda c: exposed(c, (1 if c[0] >= 0 else -1, 0, 0))
    for c in cells:
        i, j, k = c
        x = (i + 0.5) * V
        front_face = exposed(c, (0, 0, -1)); rear_face = exposed(c, (0, 0, 1)); top_face = exposed(c, (0, 1, 0))
        # capot : dessus de l'avant, devant le pare-brise
        if top_face and k < kws and abs(x) < 0.5 and j >= tops.get(k, 0) - 1 and j >= bottom + 3:
            part[c] = "capot"
        # face avant : calandre, phares, clignotants, plaque
        if front_face and k < kws:
            if abs(x) < 0.3 and bottom + 2 <= j <= bottom + 3:
                color[c] = "calandre"
            elif 0.4 < abs(x) < 0.7 and j == bottom + 4:
                color[c] = "phare"
            elif 0.5 < abs(x) and j == bottom + 2:
                color[c] = "clignotant"
            elif abs(x) < 0.3 and j == bottom + 1:
                color[c] = "plaque"
        # cabine : pare-brise, vitres, lunette arrière, toit
        if kws <= k <= kcab_end and jbelt <= j < jroof:
            if front_face and abs(x) < 0.6 and k <= kws + 4 and j >= jbelt:
                part[c], color[c] = "parebrise", "vitre"
            elif xs_out(c) and kws + 1 <= k <= kcab_end - 1 and k != (kws + kcab_end) // 2:
                part[c], color[c] = "vitres", "vitre"
            elif rear_face and abs(x) < 0.5 and k >= kcab_end - 2 and j >= jbelt + 1:
                part[c], color[c] = "vitres", "vitre"
        # portes : flancs sous la ceinture, entre les roues (2 voxels d'épaisseur)
        if kws <= k <= kcab_end - 2 and bottom + 1 <= j < jbelt and abs(x) > 0.5:
            if abs(k * V + V / 2 - wz) > wr + 0.2 and abs(k * V + V / 2 + wz) > wr + 0.2:
                part[c] = "porte_g" if x < 0 else "porte_d"
                if color[c] == "interieur":
                    color[c] = "peinture_sombre"
        # passages de roues : parois sombres
        for sz in (-wz, wz):
            near = math.hypot((j + 0.5) * V - wr, (k + 0.5) * V - sz) < wr + 0.3
            if near and abs(x) <= 0.3 and (exposed(c, (1, 0, 0)) or exposed(c, (-1, 0, 0))):
                color[c] = "interieur"
        # feux arrière
        if rear_face and k >= kcab_end and 0.45 < abs(x) and j == bottom + 3:
            color[c] = "feu_arriere"
    # pare-chocs : une barre chromée devant et derrière, au ras du bas de caisse
    bumpers = {}
    low = [c[2] for c in cells if bottom <= c[1] <= bottom + 1]
    for side, kk in (("parechoc_av", min(low) - 1), ("parechoc_ar", max(low) + 1)):
        near = kk + (1 if side == "parechoc_av" else -1)
        xs_body = [c[0] for c in cells if c[2] in (near, near + (1 if side == "parechoc_av" else -1)) and bottom <= c[1] <= bottom + 2]
        for i in range(min(xs_body), max(xs_body) + 1):
            c = (i, bottom, kk)
            bumpers[c] = side
            color[c] = "chrome"
    for c, p in bumpers.items():
        part[c] = p
        cells.add(c)

    # ── écriture ──
    models = os.path.join(out_root, "models"); cars_dir = os.path.join(out_root, "cars"); icons = os.path.join(out_root, "icons")
    for dd in (models, cars_dir, icons):
        os.makedirs(dd, exist_ok=True)
    PARTS = ["carrosserie", "parebrise", "vitres", "parechoc_av", "parechoc_ar", "capot", "porte_g", "porte_d"]
    parts_json = {}
    for p in PARTS:
        vox = [(c, PAL[color[c]], color[c]) for c in cells if part[c] == p]
        if not vox:
            print("pièce vide :", p); continue
        write_glb(os.path.join(models, f"{car_id}_{p}.glb"), vox)
        a = np.array([c for c, _, _ in vox])
        lo, hi = a.min(0) * V, (a.max(0) + 1) * V
        parts_json[p] = {"center": [round(float(x), 4) for x in (lo + hi) / 2], "half": [round(float(x), 4) for x in (hi - lo) / 2]}
        print(f"  {p:12s} {len(vox):5d} voxels")
    # roue : 5 voxels de diamètre, 2 d'épaisseur, axe selon x, centrée
    wheel = []
    for a in (-1, 0):
        for b in range(-2, 3):
            for e in range(-2, 3):
                if math.hypot(b, e) <= 2.3:
                    hub = math.hypot(b, e) < 1.2 and a == 0
                    wheel.append(((a, b, e), PAL["jante" if hub else "pneu"], "jante" if hub else "pneu"))
    write_glb(os.path.join(models, f"{car_id}_roue.glb"), wheel, origin_offset=(0.0, -V / 2, -V / 2), name=f"{car_id}_roue")
    print(f"  roue         {len(wheel):5d} voxels")

    body_top = max(tops[k] for k in ks if k < kws) + 1
    car = {
        "format": "ring_racers_car", "version": 1, "id": car_id, "name": name, "author": "Ring Racers (généré)",
        "icon": f"icons/voiture_{car_id}.png",
        "model": {"kind": "voxel", "prefix": f"models/{car_id}", "parts": parts_json},
        "wheels": {"radius": wr, "x": wx, "front_z": -wz, "rear_z": wz},
        "body": {"half_width": nx * V / 2, "bottom": bottom * V, "top": round(min(body_top, jbelt) * V, 3), "front": round(kfront * V, 3), "rear": round((krear + 1) * V, 3)},
        "roof": {"half_width": round(nx * V / 2 - 0.15, 3), "top": round((jroof + 1) * V, 3), "front": round(kws * V, 3), "rear": round((kcab_end + 1) * V, 3)},
        "com_y": 0.62,
        "paint": [round(float(x), 3) for x in lin(PAL["peinture"])],
        "rocket_style": 0,
    }
    open(os.path.join(cars_dir, f"{car_id}.json"), "w").write(json.dumps(car, indent=2, ensure_ascii=False))
    render_icon(os.path.join(icons, f"voiture_{car_id}.png"), cells, color, (wr, wx, wz))
    return cells, color, part


def render_icon(path, cells, color, wheels, size=256):
    """Vue 3/4 avant-gauche, avant vers la droite, comme les icônes des autres voitures"""
    from PIL import Image, ImageDraw
    wr, wx, wz = wheels
    vox = [(c, PAL[color[c]]) for c in cells]
    # les 4 roues (5 voxels de diamètre, 2 d'épaisseur, enjoliveur côté extérieur)
    for ii, outer in ((3, False), (4, True), (-4, False), (-5, True)):
        for sz in (-1, 1):
            for b in range(-2, 3):
                for e in range(-2, 3):
                    if math.hypot(b, e) <= 2.3:
                        hub = math.hypot(b, e) < 1.2 and outer
                        vox.append(((ii, 2 + b, round(sz * wz / V - 0.5) + e), PAL["jante" if hub else "pneu"]))
    S = set(c for c, _ in vox)
    yaw, pitch = math.radians(38), math.radians(24)
    def proj(p):
        x, y, z = p
        x2 = x * math.cos(yaw) - z * math.sin(yaw); z2 = x * math.sin(yaw) + z * math.cos(yaw)
        y2 = y * math.cos(pitch) + z2 * math.sin(pitch); z3 = -y * math.sin(pitch) + z2 * math.cos(pitch)
        return x2, y2, z3
    # éclairage doux : dessus clair, flanc moyen, face avant un peu plus sombre
    shade_of = {(0, 1, 0): 1.12, (-1, 0, 0): 0.88, (1, 0, 0): 0.88, (0, 0, -1): 0.74, (0, 0, 1): 0.74, (0, -1, 0): 0.5}
    polys = []
    for (i, j, k), rgb in vox:
        for n, corners in FACES:
            if (i + n[0], j + n[1], k + n[2]) in S:
                continue
            if proj(n)[2] > 0:
                continue
            pts = [proj(((i + a) * V, (j + b) * V, (k + d) * V)) for a, b, d in corners]
            # occlusion ambiante simple : face plus sombre si des voisins l'entourent
            occ = sum(((i + n[0] + dx, j + n[1] + dy, k + n[2] + dz) in S) for dx, dy, dz in
                      [(1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)] if (dx, dy, dz) != tuple(-x for x in n))
            sh = shade_of[n] * (1.0 - 0.05 * occ)
            depth = sum(p[2] for p in pts) / 4
            polys.append((depth, [(p[0], -p[1]) for p in pts], tuple(int(max(0, min(255, c * 255 * sh))) for c in rgb)))
    allp = [q for _, pts, _ in polys for q in pts]
    xs, ys = [p[0] for p in allp], [p[1] for p in allp]
    k = 4  # suréchantillonnage
    sc = (size * 0.74 * k) / (max(xs) - min(xs))
    cx, cy = (max(xs) + min(xs)) / 2, (max(ys) + min(ys)) / 2
    im = Image.new("RGBA", (size * k, size * k), (0, 0, 0, 0)); dr = ImageDraw.Draw(im)
    for _, pts, col in sorted(polys, key=lambda t: -t[0]):
        q = [((x - cx) * sc + size * k / 2, (y - cy) * sc + size * k * 0.52) for x, y in pts]
        dr.polygon(q, fill=col + (255,))
        dr.line(q + [q[0]], fill=tuple(int(c * 0.9) for c in col) + (255,), width=1)
    im.resize((size, size), Image.LANCZOS).save(path)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4])

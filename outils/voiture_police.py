#!/usr/bin/env python3
"""Voiture de police : dessine ses voxels et écrit ses fichiers.

  python outils/voiture_police.py        -> assets/models/police_*.glb,
                                            assets/cars/police.json,
                                            assets/icons/voiture_police.png
Repère du jeu : x vers la droite, y en haut, avant vers -z ; une case = 0,15 m.
"""
import json, math, os, random, struct, sys, zlib
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import voxlord_to_car as outil
from voxlord_to_car import FACES, MAT_OF, PAL, V, write_glb

# couleurs propres à cette voiture (sRGB). La peinture d'origine est le noir :
# c'est elle que remplace le Garage ; le blanc et l'étoile restent.
PAL.update({
    "noir": (0.105, 0.105, 0.118), "noir2": (0.095, 0.095, 0.107), "noir3": (0.118, 0.118, 0.132),
    "blanc": (0.90, 0.91, 0.93), "blanc2": (0.85, 0.86, 0.89),
    "rouge": (0.93, 0.06, 0.08), "bleu": (0.06, 0.20, 0.95), "etoile": (0.95, 0.74, 0.16),
    "moyeu": (0.62, 0.64, 0.68), "dedans": (0.045, 0.05, 0.07),
})
for n in ("noir", "noir2", "noir3", "blanc", "blanc2", "rouge", "bleu", "etoile"):
    MAT_OF[n] = "Voxel_Peinture"
MAT_OF["dedans"] = "Voxel_Mat"
MAT_OF["moyeu"] = "Voxel_Chrome"

RAYON, ROUE_X, ROUE_Z = 0.45, 0.75, 1.35
AVANT, ARRIERE = -13, 12          # première et dernière tranche de la caisse
rnd = random.Random(911)


def dessine():
    """case -> (pièce, couleur)"""
    c = {}
    noir = lambda: rnd.choice(["noir", "noir", "noir2", "noir3"])
    blanc = lambda: rnd.choice(["blanc", "blanc", "blanc2"])
    cote = lambda i: i in (-5, 4)
    # caisse, de y = 0,15 à 0,90 m ; capot et coffre un peu arrondis
    for i in range(-5, 5):
        for j in range(1, 6):
            for k in range(AVANT, ARRIERE + 1):
                if j == 5 and (k <= AVANT or k >= ARRIERE):
                    continue
                if j == 5 and cote(i) and (k <= AVANT + 1 or k >= ARRIERE - 1):
                    continue
                x, y, z = (i + 0.5) * V, (j + 0.5) * V, (k + 0.5) * V
                if abs(x) > 0.5 and any(math.hypot(y - RAYON, z - s) < RAYON + 0.15 for s in (-ROUE_Z, ROUE_Z)):
                    continue  # passage de roue
                c[i, j, k] = ("carrosserie", noir())
    # cabine : pare-brise et lunette inclinés, toit blanc
    for j, (k0, k1) in {6: (-5, 7), 7: (-4, 6), 8: (-3, 5), 9: (-2, 4)}.items():
        for i in range(-4, 4):
            for k in range(k0, k1 + 1):
                bord = i in (-4, 3)
                if j == 9:
                    c[i, j, k] = ("carrosserie", blanc())
                elif k == k0 and not bord:
                    c[i, j, k] = ("parebrise", "vitre")
                elif k == k1 and not bord:
                    c[i, j, k] = ("vitres", "vitre")
                elif bord and k0 < k < k1 and k != 1:
                    c[i, j, k] = ("vitres", "vitre")
                else:
                    c[i, j, k] = ("carrosserie", noir() if bord else "dedans")
    # capot : le dessus de l'avant
    for (i, j, k) in list(c):
        if j == 5 and AVANT < k < -5 and -5 < i < 4:
            c[i, j, k] = ("capot", noir())
    # portes blanches, étoile dorée
    for i in (-5, -4, 3, 4):
        for j in range(2, 6):
            for k in range(-4, 4):
                c[i, j, k] = ("porte_g" if i < 0 else "porte_d", blanc())
    for i in (-5, 4):
        for j, k in ((4, -1), (3, -2), (3, -1), (3, 0), (2, -1)):
            c[i, j, k] = (c[i, j, k][0], "etoile")
    # phares, calandre, feux arrière, plaque
    for i in range(-5, 5):
        if i in (-5, -4, 3, 4):
            c[i, 4, AVANT] = ("carrosserie", "phare")
            c[i, 4, ARRIERE] = ("carrosserie", "feu_arriere")
        elif -3 <= i <= 2:
            for j in (3, 4):
                c[i, j, AVANT] = ("carrosserie", "calandre")
        if i in (-1, 0):
            c[i, 3, ARRIERE] = ("carrosserie", "blanc")
    # pare-chocs ; devant, la barre de poussée
    for i in range(-5, 5):
        for j in (1, 2):
            c[i, j, AVANT - 1] = ("parechoc_av", "calandre")
            c[i, j, ARRIERE + 1] = ("parechoc_ar", "calandre")
    for i in (-3, 2):
        for j in (3, 4):
            c[i, j, AVANT - 1] = ("parechoc_av", "chrome")
    for i in range(-3, 3):
        c[i, 5, AVANT - 1] = ("parechoc_av", "chrome")
    # gyrophares : rouge à gauche, bleu à droite, socle au milieu
    for i in range(-4, 4):
        for k in (0, 1):
            c[i, 10, k] = ("carrosserie", "rouge" if i < -1 else "bleu" if i > 0 else "chrome")
    return c


def png(path, img):
    h, w, _ = img.shape
    raw = b"".join(b"\0" + img[y].tobytes() for y in range(h))
    bloc = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + bloc(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + bloc(b"IDAT", zlib.compress(raw, 9)) + bloc(b"IEND", b""))


def icone(path, cells, size=256, sup=3, roue_z=ROUE_Z, moyeu="moyeu", colonnes=(4, 5), n=6):
    """Même vue de trois quarts que les icônes des autres voitures"""
    vox = {p: PAL[col] for p, (_, col) in cells.items()}
    essieux = roue_z if isinstance(roue_z, tuple) else (-roue_z, roue_z)
    for ii, dehors in [(c, i == max(colonnes)) for i in colonnes for c in (i, -1 - i)]:
        for z in essieux:
            for b in range(n):
                for e in range(n):
                    r = math.hypot(b - (n - 1) / 2, e - (n - 1) / 2)
                    if r <= n / 2 + 0.1:
                        vox[ii, b, round(z / V - n / 2) + e] = PAL[moyeu if r < n * 0.27 and dehors else "pneu"]
    yaw, pitch = math.radians(38), math.radians(24)

    def proj(p):
        x, y, z = p
        a, b = x * math.cos(yaw) - z * math.sin(yaw), x * math.sin(yaw) + z * math.cos(yaw)
        return a, -(y * math.cos(pitch) + b * math.sin(pitch)), -y * math.sin(pitch) + b * math.cos(pitch)

    ombre = {(0, 1, 0): 1.12, (-1, 0, 0): 0.88, (1, 0, 0): 0.88, (0, 0, -1): 0.74, (0, 0, 1): 0.74, (0, -1, 0): 0.5}
    polys = []
    for (i, j, k), rgb in vox.items():
        for n, coins in FACES:
            if (i + n[0], j + n[1], k + n[2]) in vox or proj(n)[2] > 0:
                continue
            pts = [proj(((i + a) * V, (j + b) * V, (k + d) * V)) for a, b, d in coins]
            polys.append((sum(p[2] for p in pts), [(p[0], p[1]) for p in pts], [min(1.0, c * ombre[n]) for c in rgb]))
    pts = np.array([q for _, p, _ in polys for q in p])
    lo, hi = pts.min(0), pts.max(0)
    n = size * sup
    sc = n * 0.74 / (hi - lo)[0]
    img = np.zeros((n, n, 4))
    for _, p, rgb in sorted(polys, key=lambda t: -t[0]):
        q = (np.array(p) - (lo + hi) / 2) * sc + n / 2
        x0, y0 = np.floor(q.min(0)).astype(int); x1, y1 = np.ceil(q.max(0)).astype(int) + 1
        X, Y = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
        d = [(q[(m + 1) % 4][0] - q[m][0]) * (Y - q[m][1]) - (q[(m + 1) % 4][1] - q[m][1]) * (X - q[m][0]) for m in range(4)]
        dans = np.all([v >= -0.5 for v in d], 0) | np.all([v <= 0.5 for v in d], 0)
        img[y0:y1, x0:x1][dans] = [*rgb, 1.0]
    a = img.reshape(size, sup, size, sup, 4).mean((1, 3))
    a[..., :3] /= np.maximum(a[..., 3:], 1e-6)
    png(path, (np.clip(a, 0, 1) * 255 + 0.5).astype(np.uint8))


def main():
    assets = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
    cells = dessine()
    pieces = {}
    for p in ["capot", "carrosserie", "parebrise", "parechoc_ar", "parechoc_av", "porte_d", "porte_g", "vitres"]:
        vox = [(k, PAL[col], col) for k, (piece, col) in sorted(cells.items()) if piece == p]
        write_glb(f"{assets}/models/police_{p}.glb", vox, name=f"police_{p}")
        a = np.array([k for k, _, _ in vox])
        lo, hi = a.min(0) * V, (a.max(0) + 1) * V
        pieces[p] = {"center": [round(float(x), 4) for x in (lo + hi) / 2], "half": [round(float(x), 4) for x in (hi - lo) / 2]}
        print(f"  {p:12s} {len(vox):5d} voxels")
    roue = []
    for a in (-1, 0):
        for b in range(-3, 3):
            for e in range(-3, 3):
                r = math.hypot(b + 0.5, e + 0.5)
                if r <= 3.1:
                    nom = "moyeu" if r < 1.6 else "pneu"
                    roue.append(((a, b, e), PAL[nom], nom))
    write_glb(f"{assets}/models/police_roue.glb", roue, name="police_roue")
    r3 = lambda x: round(x, 3)
    voiture = {
        "format": "ring_racers_car", "version": 1, "id": "police", "name": "Police", "author": "Ring Racers",
        "icon": "icons/voiture_police.png",
        "model": {"kind": "voxel", "prefix": "models/police", "parts": pieces},
        "wheels": {"radius": RAYON, "x": ROUE_X, "front_z": -ROUE_Z, "rear_z": ROUE_Z},
        "body": {"half_width": 0.75, "bottom": 0.15, "top": 0.9, "front": r3((AVANT - 1) * V), "rear": r3((ARRIERE + 2) * V)},
        "roof": {"half_width": 0.6, "top": 1.6, "front": -0.6, "rear": 1.05},
        "com_y": 0.6,
        "paint": [r3(float(x)) for x in outil.lin(PAL["noir"])],
        "rocket_style": 0,
        "hat": [0.0, 1.65, 0.15],
        "lights": {
            "front": {"x": 0.6, "y": 0.675, "z": r3(AVANT * V), "width": 0.3, "height": 0.15},
            "rear": {"x": 0.6, "y": 0.675, "z": r3((ARRIERE + 1) * V), "width": 0.3, "height": 0.15},
        },
        # gyrophare : les deux feux peints au-dessus, qui brillent en jeu
        "beacons": [
            {"center": [-0.375, 1.575, 0.15], "half": [0.225, 0.075, 0.15], "color": [1.0, 0.06, 0.04]},
            {"center": [0.375, 1.575, 0.15], "half": [0.225, 0.075, 0.15], "color": [0.05, 0.2, 1.0]},
        ],
    }
    with open(f"{assets}/cars/police.json", "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(voiture, indent=2, ensure_ascii=False) + "\n")
    icone(f"{assets}/icons/voiture_police.png", cells)


if __name__ == "__main__":
    main()

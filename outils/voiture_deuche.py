#!/usr/bin/env python3
"""Deuche : dessine ses voxels et écrit ses fichiers.

  python outils/voiture_deuche.py        -> assets/models/deuche_*.glb,
                                            assets/cars/deuche.json,
                                            assets/icons/voiture_deuche.png
Repère du jeu : x vers la droite, y en haut, avant vers -z ; une case = 0,15 m.
"""
import json, math, os, random, sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import voiture_police as police
import voxlord_to_car as outil
from voxlord_to_car import MAT_OF, PAL, V, write_glb

# couleurs propres à cette voiture (sRGB). Le Garage repeint tout ce qui est
# rouge, capote comprise ; clignotants, plaques et sièges restent.
PAL.update({
    "r1": (0.80, 0.045, 0.06), "r2": (0.76, 0.04, 0.055), "r3": (0.84, 0.055, 0.07),
    "toile1": (0.56, 0.06, 0.06), "toile2": (0.52, 0.05, 0.055),
    "jaune": (0.96, 0.74, 0.10), "orange": (0.98, 0.58, 0.06),
    "feu": (1.0, 0.10, 0.12), "creme": (0.86, 0.80, 0.66),
    "jante": (0.66, 0.67, 0.68), "dedans": (0.045, 0.05, 0.07),
})
for n in ("feu", "r1", "r2", "r3", "jaune", "orange", "creme"):
    MAT_OF[n] = "Voxel_Peinture"
for n in ("toile1", "toile2", "dedans"):
    MAT_OF[n] = "Voxel_Mat"
# (en métal : c'est à cela que le jeu reconnaît le pneu à refaire)
MAT_OF["jante"] = "Voxel_Chrome"

# (essieu large : avec 0,75 elle montait moins bien sur le camion)
RAYON, ROUE_X, ROUE_Z = 0.45, 0.825, 1.05


class Dessin:
    def __init__(s, seed): s.c, s.r = {}, random.Random(seed)
    def rouge(s): return s.r.choice(["r1", "r1", "r2", "r3"])
    def toile(s): return s.r.choice(["toile1", "toile1", "toile2"])
    def bloc(s, i, j, k, piece, col):
        """un pavé, bornes comprises ; symétrique si i est une liste de deux côtés"""
        for a in range(i[0], i[1] + 1):
            for b in range(j[0], j[1] + 1):
                for d in range(k[0], k[1] + 1):
                    s.c[a, b, d] = (piece, col() if callable(col) else col)
    def deux(s, i, j, k, piece, col):
        """pareil des deux côtés : i compté depuis le milieu (0 = première case)"""
        s.bloc((i[0], i[1]), j, k, piece, col); s.bloc((-1 - i[1], -1 - i[0]), j, k, piece, col)


def aile(d, zr, r, i0, i1, bas, epais, k0, k1):
    """aile ronde au-dessus d'une roue"""
    for k in range(k0, k1 + 1):
        for j in range(bas, 14):
            q = math.hypot((j + .5) * V - r, (k + .5) * V - zr)
            if r + 0.13 <= q < r + 0.13 + epais:
                d.deux((i0, i1), (j, j), (k, k), "carrosserie", d.rouge)


def creuse(d, roues, r, x=0.5):
    for (i, j, k) in list(d.c):
        if abs((i + .5) * V) > x and any(math.hypot((j + .5) * V - r, (k + .5) * V - z) < r + 0.13 for z in roues):
            del d.c[i, j, k]


def cabine(d, prof, vitres, demi, montants, lunette=1):
    """prof : hauteur -> (première, dernière tranche) ; vitres : hauteurs vitrées"""
    for j, (k0, k1) in prof.items():
        w = demi
        for i in range(-w, w):
            for k in range(k0, k1 + 1):
                bord = i in (-w, w - 1)
                if j in vitres:
                    if k == k0 and not bord: v = ("parebrise", "vitre")
                    elif k == k1 and -lunette - 1 <= i <= lunette: v = ("vitres", "vitre")
                    elif bord and k0 < k < k1 and k not in montants: v = ("vitres", "vitre")
                    elif bord or k in (k0, k1): v = ("carrosserie", d.rouge())
                    else: v = ("carrosserie", "dedans")
                else: v = ("carrosserie", d.rouge())
                d.c[i, j, k] = v


def portes(d, demi, j, k):
    for (a, b, e), (p, col) in list(d.c.items()):
        if a in (-demi, demi - 1) and j[0] <= b <= j[1] and k[0] <= e <= k[1] and p == "carrosserie":
            d.c[a, b, e] = ("porte_g" if a < 0 else "porte_d", col)


def dessine():
    """case -> (pièce, couleur)"""
    d, r, z = Dessin(5), RAYON, ROUE_Z
    for j, k1 in {2: 9, 3: 10, 4: 10, 5: 10, 6: 10, 7: 9}.items(): d.bloc((-4, 3), (j, j), (-3, k1), "carrosserie", d.rouge)
    for k in range(-10, -3):
        haut = 8 if k >= -6 else 7 if k >= -9 else 6
        d.bloc((-3, 2), (2, haut - 1), (k, k), "carrosserie", d.rouge)
        d.bloc((-2, 1), (haut, haut), (k, k), "capot", d.rouge)
    cabine(d, {8: (-4, 9), 9: (-4, 8), 10: (-4, 8), 11: (-3, 7), 12: (-2, 5)}, (8, 9, 10), 4, (1, 6, 7))
    # toile du toit roulée à l'arrière : on voit l'intérieur
    for (i, j, k) in list(d.c):
        if -3 <= i <= 2 and ((j >= 11 and -2 <= k <= 6) or (j in (8, 9, 10) and d.c[i, j, k][1] == "dedans") or j == 12): del d.c[i, j, k]
    for (i, j, k) in list(d.c):
        if j == 12: del d.c[i, j, k]
    d.bloc((-3, 2), (7, 7), (-3, 7), "carrosserie", "dedans")
    d.bloc((-3, 2), (12, 12), (4, 6), "carrosserie", d.toile); d.bloc((-3, 2), (11, 11), (4, 6), "carrosserie", d.toile); d.bloc((-3, 2), (13, 13), (5, 5), "carrosserie", d.toile)
    for a, b in ((-3, -2), (1, 2)):      # sièges avant, banquette
        d.bloc((a, b), (8, 10), (1, 1), "carrosserie", "creme"); d.bloc((a, b), (8, 8), (-1, 0), "carrosserie", "creme")
    d.bloc((-3, 2), (8, 9), (4, 4), "carrosserie", "creme")
    d.bloc((-2, -2), (9, 9), (-2, -2), "carrosserie", "calandre")
    creuse(d, (-z, z), r)
    d.deux((3, 3), (7, 7), (-10, -4), "carrosserie", d.rouge)
    aile(d, -z, r, 4, 5, 3, 0.32, -13, -3)
    aile(d, z, r, 3, 5, 3, 0.32, 2, 12)
    portes(d, 4, (3, 7), (-3, 0))
    d.bloc((-2, 1), (3, 5), (-11, -11), "carrosserie", "chrome"); d.bloc((-1, 0), (4, 4), (-11, -11), "carrosserie", "calandre")
    # phares 2 x 2, clignotants au bout des ailes
    d.deux((2, 3), (7, 8), (-11, -11), "carrosserie", "phare"); d.deux((2, 3), (7, 8), (-10, -10), "carrosserie", "chrome")
    d.deux((5, 5), (6, 6), (-12, -12), "carrosserie", "orange")
    d.deux((3, 3), (4, 6), (11, 11), "carrosserie", "feu")
    d.bloc((-5, 4), (2, 2), (-13, -13), "parechoc_av", "chrome"); d.deux((2, 2), (2, 2), (-12, -11), "parechoc_av", "chrome")
    d.bloc((-1, 0), (3, 3), (-13, -13), "parechoc_av", "jaune")
    d.bloc((-5, 4), (2, 2), (11, 11), "parechoc_ar", "chrome"); d.bloc((-1, 0), (4, 4), (11, 11), "carrosserie", "jaune")
    # une rangée de vitres en moins : elle dépassait le 4x4
    return {(i, j - (j > 10), k): v for (i, j, k), v in d.c.items() if j != 10}


def main():
    assets = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
    cells = dessine()
    pieces = {}
    for p in ["capot", "carrosserie", "parebrise", "parechoc_ar", "parechoc_av", "porte_d", "porte_g", "vitres"]:
        vox = [(k, PAL[c], c) for k, (q, c) in sorted(cells.items()) if q == p]
        write_glb(f"{assets}/models/deuche_{p}.glb", vox, name=f"deuche_{p}")
        a = np.array([k for k, _, _ in vox])
        lo, hi = a.min(0) * V, (a.max(0) + 1) * V
        pieces[p] = {"center": [round(float(x), 4) for x in (lo + hi) / 2], "half": [round(float(x), 4) for x in (hi - lo) / 2]}
        print(f"  {p:12s} {len(vox):5d} voxels  {lo.round(2)} {hi.round(2)}")
    roue = [((a, b, e), PAL[c], c) for a in (-1, 0) for b in range(-3, 3) for e in range(-3, 3)
            for q in [math.hypot(b + 0.5, e + 0.5)] if q <= 3.1 for c in ["jante" if q < 1.5 else "pneu"]]
    write_glb(f"{assets}/models/deuche_roue.glb", roue, name="deuche_roue")
    voiture = {
        "format": "ring_racers_car", "version": 1, "id": "deuche", "name": "Deuche", "author": "Ring Racers",
        "icon": "icons/voiture_deuche.png",
        "model": {"kind": "voxel", "prefix": "models/deuche", "parts": pieces},
        "wheels": {"radius": RAYON, "x": ROUE_X, "front_z": -ROUE_Z, "rear_z": ROUE_Z},
        # (au plus large, au plus long et au plus haut : rien ne dépasse)
        "body": {"half_width": 0.9, "bottom": 0.3, "top": 1.35, "front": -1.95, "rear": 1.95},
        "roof": {"half_width": 0.6, "top": 1.95, "front": -0.6, "rear": 1.35},
        "com_y": 0.64,
        "paint": [round(float(x), 3) for x in outil.lin(PAL["r1"])],
        "rocket_style": 0,
        # une sortie de chaque côté de la plaque ; chapeau sur la capote roulée
        "exhaust": {"x": 0.3, "y": 0.53, "z": 1.86, "size": 0.09},
        "hat": [0.0, 1.8, 0.825],
        "lights": {
            "front": {"x": 0.45, "y": 1.2, "z": -1.65, "width": 0.3, "height": 0.3},
            "rear": {"x": 0.525, "y": 0.825, "z": 1.8, "width": 0.15, "height": 0.45},
            "front_off": [0.86, 0.87, 0.84],
        },
    }
    with open(f"{assets}/cars/deuche.json", "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(voiture, indent=2, ensure_ascii=False) + "\n")
    police.icone(f"{assets}/icons/voiture_deuche.png", cells, roue_z=ROUE_Z, moyeu="jante")


if __name__ == "__main__":
    main()

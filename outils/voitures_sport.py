#!/usr/bin/env python3
"""Formule et Hypercar : dessine leurs voxels et écrit leurs fichiers.

  python outils/voitures_sport.py        -> assets/models/formule_*.glb, hypercar_*.glb,
                                            assets/cars/, assets/icons/
Repère du jeu : x vers la droite, y en haut, avant vers -z ; une case = 0,15 m.
Gabarit des autres voitures : 1,8 m de large, 4,65 m de long au plus.
"""
import json, math, os, random, sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import voiture_police as police
import voxlord_to_car as outil
from voxlord_to_car import MAT_OF, PAL, V, write_glb

# (le Garage repeint tout ce qui a la teinte de la caisse, à 28 degrés près :
# les feux restent assez loin de l'orange, et le verre de la formule est gris)
PAL.update({
    "b1": (0.03, 0.22, 0.80), "b2": (0.02, 0.20, 0.74), "b3": (0.05, 0.26, 0.85),
    "o1": (0.97, 0.47, 0.02), "o2": (0.92, 0.43, 0.02), "o3": (1.0, 0.52, 0.05),
    "blanc": (0.90, 0.91, 0.92), "jaune": (0.98, 0.80, 0.05), "feu": (1.0, 0.05, 0.09),
    "noir1": (0.05, 0.055, 0.06), "noir2": (0.075, 0.08, 0.085), "gris": (0.30, 0.31, 0.33),
    "cuir": (0.55, 0.12, 0.08), "or": (0.80, 0.58, 0.18), "acier": (0.34, 0.35, 0.37), "verre": (0.23, 0.255, 0.28),
})
for n in ("b1", "b2", "b3", "o1", "o2", "o3", "blanc", "jaune", "feu"):
    MAT_OF[n] = "Voxel_Peinture"
for n in ("noir1", "noir2", "gris", "cuir"):
    MAT_OF[n] = "Voxel_Mat"
MAT_OF["verre"] = "Voxel_Vitre"
# (jantes en métal : c'est à cela que le jeu reconnaît le pneu à refaire)
MAT_OF["or"] = MAT_OF["acier"] = "Voxel_Chrome"

CAISSE = "carrosserie"


class Dessin:
    def __init__(s, seed, teinte): s.c, s.r, s.t = {}, random.Random(seed), teinte
    def p(s): return s.r.choice([s.t + "1", s.t + "1", s.t + "2", s.t + "3"])
    def n(s): return s.r.choice(["noir1", "noir1", "noir2"])
    def deux(s, i, j, k, piece, col):
        """un pavé et son symétrique, bornes comprises ; i compté depuis le milieu"""
        for a in range(i[0], i[1] + 1):
            for b in range(j[0], j[1] + 1):
                for e in range(k[0], k[1] + 1):
                    c = col() if callable(col) else col
                    s.c[a, b, e] = (piece, c); s.c[-1 - a, b, e] = (piece, c)
    def vide(s, i, j, k):
        for a in range(i[0], i[1] + 1):
            for b in range(j[0], j[1] + 1):
                for e in range(k[0], k[1] + 1):
                    s.c.pop((a, b, e), None); s.c.pop((-1 - a, b, e), None)
    def portes(s):
        """les morceaux « porte » deviennent la porte gauche ou droite"""
        for (a, b, e), (p, c) in list(s.c.items()):
            if p == "porte": s.c[a, b, e] = ("porte_g" if a < 0 else "porte_d", c)


def formule():
    d, C = Dessin(3, "b"), CAISSE
    # fond plat, coque
    d.deux((0, 4), (1, 1), (-4, 3), C, d.n); d.deux((0, 1), (1, 1), (4, 10), C, d.n)
    d.deux((0, 2), (2, 4), (-6, 0), C, d.p)
    # long nez fin qui descend vers l'aileron, bande blanche au milieu
    for k in range(-14, -6):
        haut = 4 if k >= -9 else 3
        d.deux((0, 1 if k >= -12 else 0), (2, haut), (k, k), "capot", d.p)
        d.deux((0, 0), (haut, haut), (k, k), "capot", "blanc")
    d.deux((0, 0), (4, 4), (-6, -5), C, "blanc")
    d.deux((0, 0), (2, 2), (-15, -15), "capot", "phare")
    # aileron avant : deux lames et leurs joues
    d.deux((0, 5), (1, 1), (-16, -14), "parechoc_av", d.n); d.deux((2, 5), (2, 2), (-14, -14), "parechoc_av", d.p)
    d.deux((2, 3), (2, 2), (-14, -14), "parechoc_av", "jaune"); d.deux((5, 5), (1, 3), (-16, -14), "parechoc_av", d.p)
    # habitacle : baquet, volant, arceau
    d.vide((0, 1), (3, 4), (-4, -1)); d.deux((0, 1), (2, 2), (-4, -1), C, d.n)
    d.deux((0, 1), (3, 4), (-1, -1), C, "cuir"); d.deux((0, 0), (4, 4), (-3, -3), C, "gris")
    d.deux((0, 1), (5, 5), (-5, -5), "parebrise", "verre")
    d.deux((0, 0), (5, 6), (-4, -4), C, d.n); d.deux((1, 1), (6, 6), (-4, -4), C, d.n)
    d.deux((2, 2), (6, 6), (-3, 0), C, d.n); d.deux((2, 2), (5, 5), (0, 0), C, d.n)
    # prise d'air et capot moteur qui s'affine
    for k in range(0, 11):
        haut = 7 if k <= 2 else 6 if k <= 5 else 5 if k <= 7 else 4
        d.deux((0, 1), (2, haut - 1), (k, k), C, d.p); d.deux((0, 0), (haut, haut), (k, k), C, "blanc" if k > 2 else d.p)
        if k <= 4: d.deux((2, 2), (2, 4 if k <= 3 else 3), (k, k), C, d.p)
    d.deux((0, 0), (6, 7), (0, 0), C, d.n); d.deux((0, 1), (7, 7), (1, 2), C, "jaune")
    # pontons, entrées d'air noires, ligne jaune
    for k in range(-3, 4):
        w = 4 if k <= 2 else 3
        d.deux((3, w), (2, 4 if k <= 1 else 3), (k, k), "porte", d.p)
        d.deux((w, w), (2, 2), (k, k), "porte", "jaune")
    d.deux((3, 4), (3, 4), (-3, -3), "porte", d.n)
    d.portes()
    d.deux((3, 3), (5, 5), (-4, -4), "vitres", "verre"); d.deux((3, 3), (4, 4), (-4, -4), C, d.n)
    # bras de suspension
    for k in (-10, -8, 8, 10): d.deux((2, 2), (3, 3), (k, k), C, "gris")
    # aileron arrière, feu, échappement
    d.deux((0, 0), (5, 6), (11, 11), "parechoc_ar", d.n)
    d.deux((0, 5), (7, 7), (11, 13), "parechoc_ar", d.n); d.deux((0, 5), (8, 8), (13, 13), "parechoc_ar", d.p); d.deux((1, 3), (8, 8), (13, 13), "parechoc_ar", "jaune")
    d.deux((5, 5), (7, 8), (11, 11), "parechoc_ar", d.p); d.deux((5, 5), (5, 8), (12, 13), "parechoc_ar", d.p)
    d.deux((0, 1), (2, 4), (11, 11), C, d.n); d.deux((0, 0), (4, 4), (12, 12), C, "feu"); d.deux((0, 0), (3, 3), (12, 12), C, "gris")
    return d.c, {
        "name": "Formule", "rayon": 0.45, "essieux": (-1.35, 1.35), "large": 3, "x": 0.75, "jante": "or", "peinture": "b1", "tyre": "slick",
        # (caisse et toit au plus grand, ailerons compris : rien ne dépasse)
        "body": {"half_width": 0.9, "bottom": 0.15, "top": 0.9, "front": -2.4, "rear": 2.1},
        "roof": {"half_width": 0.9, "top": 1.35, "front": -0.6, "rear": 2.1},
        "exhaust": {"x": 0.0, "y": 0.53, "z": 2.0, "size": 0.1}, "hat": [0.0, 1.2, 0.225],
        "avant": (0.075, 0.375, -2.25, 0.15, 0.15), "arriere": (0.075, 0.675, 1.95, 0.15, 0.15),
    }


def hypercar():
    d, C = Dessin(8, "o"), CAISSE
    # (petites roues : l'aile passe au-dessus sans les toucher)
    r, zr = 0.375, (-1.275, 1.425)
    def milieu(k): return 2 if k <= -14 else 3 if k <= -11 else 4 if k <= -7 else 5
    def cote(k):
        if k <= -11: return k + 16          # l'aile monte en escalier depuis le nez, et enveloppe la roue
        return 6 if min(abs((k + .5) * V - z) for z in zr) < 0.5 else 5
    for k in range(-14, 14):
        for i in range(6):
            if k == -14 and i > 3 or k == -13 and i > 4: continue
            haut = milieu(k) if i < 3 else cote(k)
            if -5 <= k <= 2 and i == 5: haut = 4            # taille creusée
            p = "capot" if k < -5 and i < 3 and haut >= 3 else C
            for j in range(1, haut + 1): d.deux((i, i), (j, j), (k, k), p if j == haut else C, d.n if j == 1 else d.p)
    # nez : lame noire, prises d'air, phares
    d.deux((0, 5), (1, 1), (-15, -13), "parechoc_av", d.n); d.deux((2, 3), (2, 2), (-14, -14), "parechoc_av", d.n); d.deux((0, 1), (2, 2), (-15, -15), "parechoc_av", d.p)
    d.deux((3, 4), (3, 3), (-13, -13), C, "phare"); d.deux((3, 4), (2, 2), (-13, -13), C, d.n)
    d.deux((5, 5), (2, 3), (-12, -12), C, d.n)
    d.deux((1, 1), (4, 4), (-10, -7), "capot", d.n)
    # cabine en goutte d'eau
    for j, w, k0, k1 in ((6, 4, -5, 8), (7, 3, -4, 6), (8, 3, -2, 3)):
        for k in range(k0, k1 + 1):
            for i in range(w + 1):
                bord = i == w
                if j == 6 and bord and cote(k) == 6: continue       # (l'aile est déjà là)
                if j == 8: v = (C, d.p())
                elif k <= k0 + 1 and not bord: v = ("parebrise", "vitre")
                elif bord and k0 + 1 <= k <= 2 and k != 1: v = ("vitres", "vitre")
                elif not bord and k > 3: v = ("vitres", "noir1" if k % 2 else "vitre")    # lames du moteur
                elif bord: v = (C, d.p())
                else: v = (C, d.n())
                d.deux((i, i), (j, j), (k, k), *v)
    d.deux((0, 0), (8, 8), (-2, 3), C, d.n)
    d.deux((0, 2), (6, 6), (9, 10), C, "noir1")
    # portes, avec une entaille noire en biais jusqu'à la prise d'air
    for (a, b, e), (p, c) in list(d.c.items()):
        if (a >= 4 or a <= -5) and 2 <= b <= 5 and -4 <= e <= 1 and p == C: d.c[a, b, e] = ("porte", c)
    d.portes()
    for k, j in ((-1, 2), (0, 2), (1, 3), (2, 3)): d.deux((5, 5), (j, j), (k, k), C, d.n)
    d.deux((4, 5), (3, 5), (3, 3), C, d.n)
    d.deux((5, 5), (5, 5), (-4, -4), C, d.n)
    # arrière : bandeau noir, feux en trait, deux sorties, extracteur, aileron
    d.deux((0, 5), (3, 4), (13, 13), C, d.n); d.deux((2, 5), (4, 4), (13, 13), C, "feu"); d.deux((2, 2), (3, 3), (13, 13), C, "feu")
    d.deux((0, 5), (1, 1), (12, 13), "parechoc_ar", d.n)
    for i in (1, 3): d.deux((i, i), (2, 2), (13, 13), "parechoc_ar", d.n)
    d.deux((3, 3), (6, 7), (12, 12), "parechoc_ar", d.n); d.deux((0, 5), (8, 8), (11, 13), "parechoc_ar", d.n); d.deux((5, 5), (7, 8), (11, 13), "parechoc_ar", d.p)
    # passages de roue
    for (a, b, e) in list(d.c):
        if abs((a + .5) * V) > 0.6 and any(math.hypot((b + .5) * V - r, (e + .5) * V - z) < r + 0.13 for z in zr): del d.c[a, b, e]
    return d.c, {
        "name": "Hypercar", "rayon": r, "essieux": zr, "large": 2, "x": 0.825, "jante": "acier", "peinture": "o1", "tyre": "slick",
        "body": {"half_width": 0.9, "bottom": 0.15, "top": 1.05, "front": -2.25, "rear": 2.1},
        "roof": {"half_width": 0.75, "top": 1.35, "front": -0.6, "rear": 2.1},
        "exhaust": {"x": 0.12, "y": 0.53, "z": 2.12, "size": 0.08}, "hat": [0.0, 1.35, 0.15],
        "avant": (0.6, 0.525, -1.95, 0.3, 0.15), "arriere": (0.6, 0.675, 2.1, 0.6, 0.15),
    }


PIECES = ["capot", "carrosserie", "parebrise", "parechoc_ar", "parechoc_av", "porte_d", "porte_g", "vitres"]


def ecrit(assets, ident, cells, g):
    pieces, r, essieux = {}, g["rayon"], g["essieux"]
    # la caisse ne touche aucune roue
    for (i, j, k) in cells:
        dy, dz = (max(abs((c + .5) * V - o) - V / 2, 0) for c, o in ((j, r), (k, essieux[k > 0])))
        assert abs((i + .5) * V) + V / 2 <= g["x"] - g["large"] * V / 2 + 0.01 or math.hypot(dy, dz) >= r + 0.05, (ident, i, j, k)
    for p in PIECES:
        vox = [(k, PAL[c], c) for k, (q, c) in sorted(cells.items()) if q == p]
        write_glb(f"{assets}/models/{ident}_{p}.glb", vox, name=f"{ident}_{p}")
        a = np.array([k for k, _, _ in vox])
        lo, hi = a.min(0) * V, (a.max(0) + 1) * V
        pieces[p] = {"center": [round(float(x), 4) for x in (lo + hi) / 2], "half": [round(float(x), 4) for x in (hi - lo) / 2]}
    w, n = g["large"], round(2 * r / V)
    roue = [((a, b, e), PAL[c], c) for a in range(w) for b in range(n) for e in range(n)
            for q in [math.hypot(b - (n - 1) / 2, e - (n - 1) / 2)] if q <= n / 2 + 0.1 for c in [g["jante"] if q < n * 0.27 else "pneu"]]
    write_glb(f"{assets}/models/{ident}_roue.glb", roue, (-w * V / 2, -r, -r), f"{ident}_roue")
    lampe = lambda t: dict(zip(("x", "y", "z", "width", "height"), t))
    voiture = {
        "format": "ring_racers_car", "version": 1, "id": ident, "name": g["name"], "author": "Ring Racers",
        "icon": f"icons/voiture_{ident}.png",
        "model": {"kind": "voxel", "prefix": f"models/{ident}", "parts": pieces},
        "wheels": {"radius": r, "x": g["x"], "front_z": essieux[0], "rear_z": essieux[1]},
        "body": g["body"], "roof": g["roof"], "com_y": 0.45,
        "paint": [round(float(x), 3) for x in outil.lin(PAL[g["peinture"]])],
        "rocket_style": 0, "exhaust": g["exhaust"], "tyre": g["tyre"], "hat": g["hat"],
        "lights": {"front": lampe(g["avant"]), "rear": lampe(g["arriere"])},
    }
    with open(f"{assets}/cars/{ident}.json", "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(voiture, indent=2, ensure_ascii=False) + "\n")
    police.icone(f"{assets}/icons/voiture_{ident}.png", cells, roue_z=essieux, moyeu=g["jante"], colonnes=range(6 - w, 6), n=n)
    t = np.array(list(cells))
    print(f"{g['name']} : {len(cells)} voxels, largeur, hauteur, longueur (m)", ((t.max(0) + 1 - [t.min(0)[0], 0, t.min(0)[2]]) * V).round(2))


if __name__ == "__main__":
    assets = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
    for ident, dessin in (("formule", formule), ("hypercar", hypercar)):
        ecrit(assets, ident, *dessin())

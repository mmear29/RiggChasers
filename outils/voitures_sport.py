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
import voiture_police  # (ses couleurs)
import voxlord_to_car as outil
from voxlord_to_car import MAT_OF, PAL, V, write_glb

# (le Garage repeint tout ce qui a la teinte de la caisse, à 28 degrés près :
# les feux restent assez loin de l'orange, et le verre de la formule est gris)
PAL.update({
    "b1": (0.03, 0.22, 0.80), "b2": (0.02, 0.20, 0.74), "b3": (0.05, 0.26, 0.85),
    "o1": (0.97, 0.47, 0.02), "o2": (0.92, 0.43, 0.02), "o3": (1.0, 0.52, 0.05),
    "blanc": (0.90, 0.91, 0.92), "jaune": (0.98, 0.80, 0.05), "feu": (1.0, 0.05, 0.09),
    "noir1": (0.05, 0.055, 0.06), "noir2": (0.075, 0.08, 0.085), "gris": (0.30, 0.31, 0.33),
    # (un peu bruns : sinon une voiture noire repeinte repeindrait son coffre)
    "tapis": (0.115, 0.09, 0.08), "fond_coffre": (0.20, 0.155, 0.14),
    "cuir": (0.55, 0.12, 0.08), "or": (0.80, 0.58, 0.18), "acier": (0.34, 0.35, 0.37), "verre": (0.23, 0.255, 0.28),
})
for n in ("b1", "b2", "b3", "o1", "o2", "o3", "blanc", "jaune", "feu"):
    MAT_OF[n] = "Voxel_Peinture"
for n in ("noir1", "noir2", "gris", "cuir", "tapis", "fond_coffre"):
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
        "name": "Formule", "rayon": 0.45, "essieux": (-1.35, 1.35), "large": 3, "x": 0.75, "jante": "or", "rim": "nid_abeille", "peinture": "b1", "tyre": "slick",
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
        "name": "Hypercar", "rayon": r, "essieux": zr, "large": 2, "x": 0.825, "jante": "acier", "rim": "fourches", "peinture": "o1", "tyre": "slick",
        "body": {"half_width": 0.9, "bottom": 0.15, "top": 1.05, "front": -2.25, "rear": 2.1},
        "roof": {"half_width": 0.75, "top": 1.35, "front": -0.6, "rear": 2.1},
        "exhaust": {"x": 0.12, "y": 0.53, "z": 2.12, "size": 0.08}, "hat": [0.0, 1.35, 0.15],
        "avant": (0.6, 0.525, -1.95, 0.3, 0.15), "arriere": (0.6, 0.675, 2.1, 0.6, 0.15),
    }


# (le coffre : seulement les voitures qui en ont un)
PIECES = ["capot", "carrosserie", "coffre", "parebrise", "parechoc_ar", "parechoc_av", "porte_d", "porte_g", "vitres"]


class Traits:
    """Détails plus fins qu'un voxel, dessinés juste devant une face : joints de
    porte, calandre, poignées... Bornes en cases ; coupés à chaque case, pour
    partir avec le voxel qui les porte quand un choc l'arrache."""
    AXES = {"avant": (2, -1), "arriere": (2, 1), "flanc": (0, 1), "dessus": (1, 1)}

    def __init__(s, cells): s.cells, s.faces, s.boites = dict(cells), {}, set()

    def pose(s, piece, axe, signe, plan, a, b, col):
        """un rectangle face à ±axe ; a, b : bornes sur les deux autres axes"""
        autres = [x for x in range(3) if x != axe]
        q = []
        for u, v in ((0, 0), (1, 0), (1, 1), (0, 1)):
            p = [0.0] * 3; p[axe], p[autres[0]], p[autres[1]] = plan, a[u], b[v]; q.append([c * V for c in p])
        n = [0.0] * 3; n[axe] = float(signe)
        # (coins dans le sens où on les voit de dehors)
        if np.dot(np.cross(np.subtract(q[1], q[0]), np.subtract(q[2], q[0])), n) < 0: q.reverse()
        s.faces.setdefault(piece, []).append((q, tuple(n), PAL[col], col))

    def trait(s, face, plan, a, b, col, haut=1, seul=False):
        """a, b : bornes sur (x, y) devant et derrière, (y, z) sur le flanc, (x, z)
        dessus ; plan : bord de la case ; haut : rang au-dessus de la face (4 mm)"""
        axe, signe = s.AXES[face]
        autres = [x for x in range(3) if x != axe]
        cote = [(signe, plan, a, b)]
        if not seul:
            m = lambda r: (-r[1], -r[0])
            cote.append((-signe, -plan, a, b) if axe == 0 else (signe, plan, m(a), b))
        for sg, pl, ra, rb in cote:
            for u in range(math.floor(ra[0]), math.ceil(ra[1])):
                for v in range(math.floor(rb[0]), math.ceil(rb[1])):
                    c = [0] * 3; c[axe], c[autres[0]], c[autres[1]] = (pl if sg < 0 else pl - 1), u, v
                    if tuple(c) not in s.cells: continue
                    # (caché derrière une autre case : inutile)
                    c2 = list(c); c2[axe] += sg
                    if tuple(c2) in s.cells and tuple(c2) not in s.boites: continue
                    s.pose(s.cells[tuple(c)][0], axe, sg, pl + sg * haut * 0.027, (max(u, ra[0]), min(u + 1, ra[1])), (max(v, rb[0]), min(v + 1, rb[1])), col)

    def boite(s, piece, x, y, z, col):
        """petite boîte et son symétrique, dans une seule case vide (plus d'une demi-case de côté)"""
        for q in (x, (-x[1], -x[0])):
            # (les traits se posent aussi dessus)
            case = tuple(math.floor((w[0] + w[1]) / 2) for w in (q, y, z))
            if case not in s.cells: s.boites.add(case)
            s.cells.setdefault(case, (piece, col))
            for axe, (lo, hi) in enumerate((q, y, z)):
                a, b = [w for n, w in enumerate((q, y, z)) if n != axe]
                nom = piece if piece != "porte" else "porte_g" if q[0] < 0 else "porte_d"
                s.pose(nom, axe, -1, lo, a, b, col); s.pose(nom, axe, 1, hi, a, b, col)


def coffre(cells, couvercle, vide):
    """découpe le coffre : `couvercle` devient la pièce qui s'ouvre et se perd,
    `vide` le compartiment dessous. Listes de pavés (x, y, z) en cases, bornes
    comprises, x compté depuis le milieu. Peut se refaire sans rien changer."""
    dans = lambda c, l: any(x[0] <= max(c[0], -1 - c[0]) <= x[1] and y[0] <= c[1] <= y[1] and z[0] <= c[2] <= z[1] for x, y, z in l)
    for c in list(cells):
        if dans(c, couvercle): cells[c] = ("coffre", *cells[c][1:])
        elif dans(c, vide): del cells[c]


def tapis(t, vide):
    """garnit les parois du compartiment, qu'on voit quand le coffre est parti"""
    for x, y, z in vide:
        for i in range(-1 - x[1], x[1] + 1):
            for j in range(y[0], y[1] + 1):
                for k in range(z[0], z[1] + 1):
                    c = (i, j, k)
                    if c in t.cells: continue
                    for axe in range(3):
                        for sg in (-1, 1):
                            v = list(c); v[axe] += sg; v = t.cells.get(tuple(v))
                            if v is None or v[0] == "coffre": continue
                            autres = [w for w in range(3) if w != axe]
                            t.pose(v[0], axe, -sg, c[axe] + (sg > 0) - sg * 0.027, *[(c[w], c[w] + 1) for w in autres], "fond_coffre" if axe == 1 else "tapis")


def jante(r, demi, branches, large, ecart, claire, sombre):
    """Jante à branches, les deux côtés : fond sombre en petites cases (celles du
    pneu que fait le jeu, vehicle/tyres.rs), cercle, branches et moyeu devant"""
    faces, c = [], 0.075
    n = round(r / c)
    def tour(q, x, col):
        for s in (-1, 1):
            p = [(s * x, y, z) for y, z in q]
            if np.dot(np.cross(np.subtract(p[1], p[0]), np.subtract(p[2], p[0])), (s, 0, 0)) < 0: p.reverse()
            faces.append((p, (float(s), 0.0, 0.0), PAL[col], col))
    bord = r * 0.76
    for i in range(-n, n):
        for k in range(-n, n):
            if math.hypot((i + .5) * c, (k + .5) * c) < bord: tour([(i * c, k * c), ((i + 1) * c, k * c), ((i + 1) * c, (k + 1) * c), (i * c, (k + 1) * c)], demi - 0.004, sombre)
    p = lambda a, d: (d * math.sin(a), d * math.cos(a))
    for m in range(24):
        a, b = math.tau * m / 24, math.tau * (m + 1) / 24
        tour([p(a, bord * 0.87), p(a, bord), p(b, bord), p(b, bord * 0.87)], demi + 0.008, claire)
        if m % 3 == 0: tour([(0.0, 0.0), p(a, r * 0.2), p((a + b) / 2 + math.tau / 24, r * 0.2), p(a + math.tau / 8, r * 0.2)], demi + 0.012, claire)
    for m in range(branches):
        for cote in ((-1, 1) if ecart else (0,)):
            a = math.tau * m / branches + 0.3
            q = []
            for u, v in ((0.0, -1), (bord * 0.92, -1), (bord * 0.92, 1), (0.0, 1)):
                w = v * large / 2 + cote * ecart * (0.7 + u / r)
                q.append((u * math.sin(a) + w * math.cos(a), u * math.cos(a) - w * math.sin(a)))
            tour(q, demi + 0.010, claire)
    return faces


def ecrit(assets, ident, cells, g, traits=None):
    """g : gabarit ; `roue` (facultatif) : faces de la jante, voir `jante`"""
    pieces, r, essieux = {}, g["rayon"], g["essieux"]
    fins = traits.faces if traits else {}
    # la caisse ne touche aucune roue
    for (i, j, k) in cells:
        dy, dz = (max(abs((c + .5) * V - o) - V / 2, 0) for c, o in ((j, r), (k, essieux[k > 0])))
        assert abs((i + .5) * V) + V / 2 <= g["x"] - g["large"] * V / 2 + 0.01 or math.hypot(dy, dz) >= r + 0.05, (ident, i, j, k)
    for p in PIECES:
        vox = [(k, PAL[c], c) for k, (q, c) in sorted(cells.items()) if q == p]
        if not vox: continue
        write_glb(f"{assets}/models/{ident}_{p}.glb", vox, name=f"{ident}_{p}", faces=fins.get(p, ()))
        a = np.array([k for k, _, _ in vox])
        lo, hi = a.min(0) * V, (a.max(0) + 1) * V
        pieces[p] = {"center": [round(float(x), 4) for x in (lo + hi) / 2], "half": [round(float(x), 4) for x in (hi - lo) / 2]}
    w, n = g["large"], round(2 * r / V)
    roue = [((a, b, e), PAL[c], c) for a in range(w) for b in range(n) for e in range(n)
            for q in [math.hypot(b - (n - 1) / 2, e - (n - 1) / 2)] if q <= n / 2 + 0.1 for c in [g["jante"] if q < n * 0.27 and "roue" not in g else "pneu"]]
    write_glb(f"{assets}/models/{ident}_roue.glb", roue, (-w * V / 2, -r, -r), f"{ident}_roue", g.get("roue", ()))
    lampe = lambda t: dict(zip(("x", "y", "z", "width", "height"), t))
    voiture = {
        "format": "ring_racers_car", "version": 1, "id": ident, "name": g["name"], "author": "Ring Racers",
        "icon": f"icons/voiture_{ident}.png",
        "model": {"kind": "voxel", "prefix": f"models/{ident}", "parts": pieces},
        "wheels": {"radius": r, "x": g["x"], "front_z": essieux[0], "rear_z": essieux[1]},
        "body": g["body"], "roof": g["roof"], "com_y": 0.45,
        "paint": [round(float(x), 3) for x in outil.lin(PAL[g["peinture"]])],
        "rim": g["rim"], "rocket_style": 0, "exhaust": g["exhaust"], "tyre": g["tyre"], "hat": g["hat"],
        "lights": {"front": lampe(g["avant"]), "rear": lampe(g["arriere"])},
    }
    voiture["lights"].update(g.get("feux", {}))
    with open(f"{assets}/cars/{ident}.json", "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(voiture, indent=2, ensure_ascii=False) + "\n")
    t = np.array(list(cells))
    print(f"{g['name']} : {len(cells)} voxels, largeur, hauteur, longueur (m)", ((t.max(0) + 1 - [t.min(0)[0], 0, t.min(0)[2]]) * V).round(2))


if __name__ == "__main__":
    assets = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
    for ident, dessin in (("formule", formule), ("hypercar", hypercar)):
        ecrit(assets, ident, *dessin())
    import traces
    for ident in ("formule", "hypercar"): traces.trace(ident, assets)

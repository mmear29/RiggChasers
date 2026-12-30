#!/usr/bin/env python3
"""Berline, inspirée de la voiture de l'auteur : dessine ses voxels et ses
détails fins, et écrit ses fichiers.

  python outils/voiture_berline.py       -> assets/models/berline_*.glb, assets/cars/berline.json
Repère du jeu : x vers la droite, y en haut, avant vers -z ; une case = 0,15 m.
Ni nom, ni logo, ni calandre d'une vraie marque.
"""
import math, os, sys

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import voitures_sport as sport
from voxlord_to_car import MAT_OF, PAL, V

PAL.update({
    "s1": (0.635, 0.650, 0.668), "s2": (0.617, 0.632, 0.650), "s3": (0.652, 0.667, 0.685), "ombre": (0.475, 0.487, 0.502),
    # (assez bleutés pour que le Garage ne les prenne pas pour la peinture)
    "lentille": (0.53, 0.68, 0.80), "recul": (0.70, 0.84, 0.95), "ambre": (1.0, 0.55, 0.04),
    "jante_claire": (0.74, 0.76, 0.79), "jante_fond": (0.05, 0.055, 0.06),
})
for n in ("s1", "s2", "s3", "ombre", "lentille", "recul", "ambre"):
    MAT_OF[n] = "Voxel_Peinture"
MAT_OF["jante_claire"] = MAT_OF["jante_fond"] = "Voxel_Chrome"
CAISSE = "carrosserie"


def calandre(f):
    """Entre les phares : une grille large et basse, trois lames chromées (choix de l'auteur)"""
    f("avant", -14, (0, 1.86), (3.42, 4.85), "ombre"); f("avant", -14, (0, 1.76), (3.52, 4.75), "noir1", 2)
    for y in (3.72, 4.06, 4.40): f("avant", -14, (0, 1.76), (y, y + 0.13), "jante_claire", 3)


def antenne(t):
    """Antenne aileron, à l'arrière du toit : (z, hauteur, demi-épaisseur en haut), en cases"""
    t.trait("dessus", 10, (0, 0.34), (4.0, 5.85), "noir1")
    profil = [(4.12, 0.10, 0.10), (4.5, 0.42, 0.13), (5.0, 0.74, 0.12), (5.35, 0.90, 0.10), (5.62, 0.92, 0.08)]
    def face(*coins):
        q = [tuple(c * V for c in p) for p in coins]
        n = sport.np.cross(sport.np.subtract(q[1], q[0]), sport.np.subtract(q[2], q[0])); n = n / sport.np.linalg.norm(n)
        t.faces.setdefault(CAISSE, []).append((q, tuple(float(x) for x in n), PAL["s1"], "s1"))
    bas = 0.24
    for (z0, h0, e0), (z1, h1, e1) in zip(profil, profil[1:]):
        face((bas, 10, z0), (e0, 10 + h0, z0), (e1, 10 + h1, z1), (bas, 10, z1))
        face((-bas, 10, z0), (-bas, 10, z1), (-e1, 10 + h1, z1), (-e0, 10 + h0, z0))
        # (le dessus en deux moitiés : une par case)
        face((0, 10 + h0, z0), (0, 10 + h1, z1), (e1, 10 + h1, z1), (e0, 10 + h0, z0))
        face((-e0, 10 + h0, z0), (-e1, 10 + h1, z1), (0, 10 + h1, z1), (0, 10 + h0, z0))
    (z0, h0, e0), (z1, h1, e1) = profil[0], profil[-1]
    face((-bas, 10, z0), (-e0, 10 + h0, z0), (e0, 10 + h0, z0), (bas, 10, z0))
    face((bas, 10, z1), (e1, 10 + h1, z1), (-e1, 10 + h1, z1), (-bas, 10, z1))


def berline():
    d, C = sport.Dessin(12, "s"), CAISSE
    r, zr = 0.375, (-1.35, 1.2)
    # trois volumes : capot long, ceinture droite, malle haute, habitacle en retrait
    plein = set()
    def b(i, j, k):
        for a in range(i + 1):
            for e in range(k[0], k[1] + 1):
                for h in range(j[0], j[1] + 1): plein.add((a, h, e))
    b(4, (1, 4), (-14, -14)); b(5, (1, 5), (-13, 13)); b(4, (1, 5), (14, 14)); b(4, (6, 6), (9, 14))
    b(4, (6, 6), (-6, 9)); b(4, (7, 7), (-5, 7)); b(4, (8, 8), (-3, 6)); b(4, (9, 9), (-1, 4)); b(3, (9, 9), (-2, 5))
    plein -= {(5, 5, -13), (5, 5, -12)}
    # passages de roue
    avant = set(plein)
    plein = {(a, h, e) for a, h, e in plein if not ((a + .5) * V > 0.6 and any(math.hypot((h + .5) * V - r, (e + .5) * V - z) < r + 0.13 for z in zr))}
    # la peinture dehors, du noir dedans et dessous
    dedans = lambda a, h, e: (a, h, e) in plein or a < 0
    for a, h, e in sorted(plein):
        cache = all(dedans(*q) for q in ((a + 1, h, e), (a - 1, h, e), (a, h + 1, e), (a, h, e + 1), (a, h, e - 1)))
        roue = a == 3 and h <= 4 and (4, h, e) in avant and (4, h, e) not in plein
        d.deux((a, a), (h, h), (e, e), C, d.n if cache or roue else d.p)
    # vitres : la couche du dehors seulement, l'habitacle reste noir derrière
    for j, k in ((6, -6), (7, -5), (7, -4), (8, -3)): d.deux((0, 3), (j, j), (k, k), "parebrise", "vitre")
    for j, k in ((8, 6), (7, 7), (6, 8), (6, 9)): d.deux((0, 3), (j, j), (k, k), "vitres", "vitre")
    for j, k0, k1 in ((6, -4, 6), (7, -3, 5), (8, -1, 4)): d.deux((4, 4), (j, j), (k0, k1), "vitres", "vitre")
    # pièces qui se détachent
    for (a, j, k), (p, c) in list(d.c.items()):
        i = a if a >= 0 else -1 - a
        if k == -14 and j <= 3: d.c[a, j, k] = ("parechoc_av", c)
        if k == 14 and j <= 3: d.c[a, j, k] = ("parechoc_ar", c)
        if j == 5 and -13 <= k <= -7 and i <= 4: d.c[a, j, k] = ("capot", c)
        if i == 5 and 2 <= j <= 5 and -4 <= k <= 2: d.c[a, j, k] = ("porte", c)
    d.portes()
    # la malle : son couvercle descend jusqu'aux pare-chocs, entre les feux
    vide = [((0, 2), (2, 5), (10, 13))]
    sport.coffre(d.c, [((0, 3), (6, 6), (10, 14)), ((0, 2), (4, 5), (14, 14))], vide)
    # feux qui tournent sur l'aile
    d.deux((3, 4), (4, 5), (14, 14), C, "feu"); d.deux((5, 5), (4, 5), (13, 13), C, "feu"); d.deux((5, 5), (4, 4), (-13, -13), C, "lentille")

    t = sport.Traits(d.c)
    sport.tapis(t, vide)
    # au-dessus des roues, l'aile n'a qu'une demi-case d'épaisseur : le pneu a sa place
    for a, h, e in sorted(avant - plein):
        if h == 5: t.boite("capot" if a == 4 and -13 <= e <= -7 else C, (a, a + 1), (5.45, 6), (e, e + 1), d.p())
    f = t.trait
    # flancs : joints de porte, baguette, bas de caisse, poignée, répétiteur, vitres cernées
    for z in (-4.0, 2.88): f("flanc", 6, (1.75, 6), (z, z + 0.12), "noir1")
    f("flanc", 6, (1.75, 1.87), (-4.0, 3.0), "noir1"); f("flanc", 6, (3.0, 3.25), (-5.6, 4.6), "ombre")
    f("flanc", 6, (1.0, 1.2), (-5.6, 4.6), "noir1"); f("flanc", 6, (4.8, 5.1), (1.2, 2.4), "ombre", 2); f("flanc", 6, (4.3, 4.6), (-5.4, -4.8), "ambre")
    f("flanc", 5, (6.0, 6.12), (-4.0, 7.0), "noir1"); f("flanc", 5, (6.0, 9.0), (1.0, 1.35), "noir1", 2)
    t.boite("porte", (5.02, 5.92), (6.03, 6.75), (-3.92, -3.2), "s1"); f("flanc", 6, (4.4, 4.85), (-13.0, -12.3), "ambre")
    # face avant : calandre, doubles phares sous un même verre, pare-chocs sport
    calandre(f)
    antenne(t)
    f("avant", -14, (2.0, 5.0), (3.87, 4.85), "noir1")
    for x in (2.55, 3.85): f("avant", -14, (x - 0.42, x + 0.42), (3.93, 4.77), "lentille", 2)
    f("avant", -14, (4.45, 5.0), (4.4, 4.85), "ambre", 3); f("avant", -14, (0, 5.0), (2.95, 3.05), "noir1")
    f("avant", -14, (0, 2.9), (1.1, 1.95), "noir1"); f("avant", -14, (3.4, 4.7), (1.25, 2.1), "noir1"); f("avant", -14, (3.8, 4.3), (1.43, 1.92), "lentille", 2)
    # capot : son bord, ses deux nervures ; joints du coffre
    f("dessus", 6, (0, 4.9), (-12.95, -12.83), "noir1"); f("dessus", 6, (4.78, 4.9), (-12.95, -6.1), "noir1"); f("dessus", 6, (2.6, 2.78), (-12.8, -6.1), "ombre")
    f("dessus", 7, (0, 4.4), (10.1, 10.2), "noir1"); f("dessus", 7, (4.3, 4.42), (10.1, 14.9), "noir1")
    # arrière : bandes claires des feux, creux de la plaque (vide), joints, réflecteurs, bas noir
    f("arriere", 15, (3.5, 5.0), (4.95, 5.4), "lentille", 7); f("flanc", 6, (4.95, 5.4), (13.0, 14.0), "lentille"); f("arriere", 15, (3.0, 3.5), (4.1, 4.6), "recul", 7)
    f("arriere", 15, (0, 2.95), (4.2, 5.2), "ombre"); f("arriere", 15, (0, 1.9), (5.2, 5.3), "noir1"); f("arriere", 15, (0, 5.0), (3.85, 3.95), "noir1")
    f("arriere", 15, (0, 5.0), (3.0, 3.25), "ombre"); f("arriere", 15, (3.3, 4.5), (1.9, 2.15), "feu"); f("arriere", 15, (0, 3.0), (1.0, 1.55), "noir1")
    f("arriere", 15, (0, 4.6), (6.65, 6.8), "ombre")
    # (ce qui est enfoui à plus de deux cases ne se verra jamais, même abîmé)
    enfoui = lambda a, j, e: all((a + x, j + y, e + z) in d.c for x in range(-2, 3) for y in range(-2, 3) for z in range(-2, 3))
    for p in [p for p in d.c if enfoui(*p)]: del d.c[p]
    return d.c, {
        "name": "Berline", "rayon": r, "essieux": zr, "large": 2, "x": 0.75, "jante": "jante_claire", "rim": "doubles_branches", "peinture": "s1", "tyre": "route",
        "roue": sport.jante(r, 0.15, 5, 0.030, 0.034, "jante_claire", "jante_fond"),
        "body": {"half_width": 0.9, "bottom": 0.15, "top": 1.05, "front": -2.1, "rear": 2.25},
        "roof": {"half_width": 0.75, "top": 1.5, "front": -0.9, "rear": 1.5},
        # sortie double, à gauche seulement
        "exhaust": {"x": 0.06, "y": 0.24, "z": 2.27, "size": 0.05, "center": -0.52}, "hat": [0.0, 1.5, 0.27],
        "avant": (0.48, 0.6525, -2.1, 0.275, 0.08), "arriere": (0.6, 0.75, 2.25, 0.3, 0.3), "feux": {"front_pair": True, "front_off": [0.93, 0.95, 0.98]},
    }, t


if __name__ == "__main__":
    assets = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
    sport.ecrit(assets, "berline", *berline())

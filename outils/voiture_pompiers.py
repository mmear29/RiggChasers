#!/usr/bin/env python3
"""Pompiers : dessine ses voxels et écrit ses fichiers.

  python outils/voiture_pompiers.py      -> assets/models/pompiers_*.glb,
                                            assets/cars/pompiers.json,
                                            assets/icons/voiture_pompiers.png
Repère du jeu : x vers la droite, y en haut, avant vers -z ; une case = 0,15 m.
L'échelle coulissante n'est pas dans les modèles : le jeu la fabrique d'après
« ladder » (src/vehicle/ladder.rs), pour pouvoir la lever et la sortir.
"""
import json, math, os, sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import voiture_police as police
import voitures_sport as sport
from voxlord_to_car import MAT_OF, PAL, V

PAL.update({
    "r1": (0.80, 0.045, 0.045), "r2": (0.75, 0.035, 0.035), "r3": (0.84, 0.06, 0.055),
    "or": (0.90, 0.66, 0.16), "alu": (0.66, 0.68, 0.71), "tuyau": (0.86, 0.79, 0.58), "bleu": (0.05, 0.22, 0.95),
})
for n in ("r1", "r2", "r3", "tuyau", "bleu"):
    MAT_OF[n] = "Voxel_Peinture"
MAT_OF["or"] = MAT_OF["alu"] = "Voxel_Chrome"
CAISSE = "carrosserie"


def pompiers():
    d, C = sport.Dessin(18, "r"), CAISSE
    def b(i, j, k, piece, col):
        i, j, k = [(x, x) if isinstance(x, int) else x for x in (i, j, k)]
        d.deux(i, j, k, piece, col)
    b((0, 4), (1, 2), (-14, 14), C, d.n)
    # capot long (moteur noir dessous), calandre chromée, ailes rondes
    b((0, 2), (3, 5), (-13, -6), C, d.p); b((0, 1), (3, 5), (-12, -6), C, d.n)
    b((0, 2), 6, (-13, -6), "capot", d.p); b((0, 1), 7, (-13, -6), "capot", d.p); b(0, 7, (-13, -6), "capot", "chrome")
    b((0, 2), (2, 6), -14, C, "chrome"); b((0, 1), (3, 5), -14, C, d.n); b(0, (3, 6), -14, C, "chrome")
    for z in (-9, 9):
        for k in range(z - 5, z + 5):
            h = 6 if abs(k + .5 - z) < 2.6 else 5 if abs(k + .5 - z) < 3.7 else 3
            b((3, 5), (2, h), k, C, d.p)
    b(4, (5, 6), -14, C, "phare"); b(4, (5, 6), -13, C, "chrome")
    b((0, 5), 1, -15, "parechoc_av", "chrome")
    # cabine : toit blanc, marchepied, rampe bleue et blanche
    b((0, 4), (3, 10), (-5, 0), C, d.p); b((0, 3), (4, 9), (-4, -1), C, d.n); b((0, 4), 11, (-5, 0), C, "blanc")
    b((0, 3), (7, 9), -5, "parebrise", "vitre"); b(4, (7, 9), (-4, -1), "vitres", "vitre")
    b(4, (3, 6), (-4, -1), "porte", d.p); b(4, 6, -1, "porte", "chrome")
    b((3, 5), 2, (-4, 3), C, "chrome")
    b((3, 5), 12, (-5, -4), C, "bleu"); b((0, 2), 12, (-5, -4), C, "blanc")
    # coffres : filet doré, rideaux gris, main courante chromée
    b((0, 4), (3, 5), (1, 14), C, d.p); b((3, 4), (6, 7), (1, 14), C, d.p)
    b(4, 5, (1, 14), C, "or"); b(4, (6, 7), (1, 3), C, "alu"); b(4, 7, (5, 12), C, "alu"); b(4, 8, (1, 14), C, "chrome")
    # dévidoir derrière la cabine
    for k in range(1, 7):
        for j in range(6, 11):
            r = math.hypot(k + .5 - 4, j + .5 - 8)
            if r < 3:
                b((0, 1), j, k, C, "tuyau" if r > 1.2 else "gris")
                b(2, j, k, C, "chrome" if r < 0.8 else d.p)
    # tourelle de l'échelle, à l'arrière
    b((0, 2), (6, 8), (8, 14), C, d.p); b((0, 3), 9, (9, 14), C, "chrome"); b((0, 2), 10, (11, 14), C, d.p)
    b(3, (10, 12), (11, 13), C, d.p); b(3, 11, 12, C, "chrome")
    b((3, 4), (3, 4), 15, C, "feu"); b(4, (6, 7), 15, C, "bleu"); b((0, 5), 1, 15, "parechoc_ar", "chrome")
    b((0, 2), (6, 7), 14, C, "alu"); b((0, 2), 4, 15, C, "blanc")
    d.portes()
    # passages de roue
    r, zr = 0.45, (-1.35, 1.35)
    for (a, j, e) in list(d.c):
        if abs((a + .5) * V) > 0.6 and any(math.hypot((j + .5) * V - r, (e + .5) * V - z) < r + 0.13 for z in zr): del d.c[a, j, e]
    # (ce qui est enfoui à plus de deux cases ne se verra jamais, même abîmée)
    plein = lambda a, j, e, n: all((a + x, j + y, e + z) in d.c for x in range(-n, n + 1) for y in range(-n, n + 1) for z in range(-n, n + 1))
    for p in [p for p in d.c if plein(*p, 2)]: del d.c[p]
    return d.c, {
        "name": "Pompiers", "rayon": r, "essieux": zr, "large": 2, "x": 0.75, "jante": "chrome", "peinture": "r1", "tyre": "route",
        "body": {"half_width": 0.9, "bottom": 0.15, "top": 1.05, "front": -2.25, "rear": 2.4},
        "roof": {"half_width": 0.75, "top": 1.95, "front": -0.75, "rear": 2.25},
        "exhaust": {"x": 0.33, "y": 0.36, "z": 2.42, "size": 0.075}, "hat": [0.0, 1.95, -0.62],
        "avant": (0.675, 0.9, -2.1, 0.15, 0.3), "arriere": (0.6, 0.6, 2.4, 0.3, 0.3),
    }


if __name__ == "__main__":
    assets = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
    cells, g = pompiers()
    sport.ecrit(assets, "pompiers", cells, g)
    # l'échelle repliée, pour l'icône : le petit tronçon dans le grand
    vue = dict(cells)
    for k in range(-3, 14):
        for i in (0, 1, 2):
            for x in (i, -1 - i):
                if i == 2 and k > 0: vue[x, 11, k] = vue[x, 12, k] = (CAISSE, "alu")
                if i == 1 and k < 13 or i == 0 and k % 2: vue[x, 12, k] = (CAISSE, "chrome")
    police.icone(f"{assets}/icons/voiture_pompiers.png", vue, roue_z=g["essieux"], moyeu="chrome", colonnes=range(4, 6), n=6)
    chemin = f"{assets}/cars/pompiers.json"
    voiture = json.load(open(chemin, encoding="utf-8"))
    feu = lambda x, y, z, a, b, c: {"center": [x, y, z], "half": [a, b, c], "color": [0.05, 0.25, 1.0]}
    voiture["com_y"] = 0.6
    # rampe du toit et feux arrière, qui s'allument en croix
    voiture["beacons"] = [feu(-0.675, 1.875, -0.6, .225, .075, .15), feu(0.675, 1.875, -0.6, .225, .075, .15),
                          feu(0.675, 1.05, 2.325, .075, .15, .075), feu(-0.675, 1.05, 2.325, .075, .15, .075)]
    # échelle : axe (hauteur, z), longueurs repliées, glissement (m), angle (degrés)
    voiture["ladder"] = {"y": 1.65, "z": 2.1, "length": 1.95, "tip": 2.55, "reach": 1.35, "angle": 42.0}
    with open(chemin, "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(voiture, indent=2, ensure_ascii=False) + "\n")

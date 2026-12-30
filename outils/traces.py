#!/usr/bin/env python3
"""Finitions des voitures : coffre (couvercle à part, compartiment vide dessous)
et tracés fins (joints de portes et de capot, poignées, calandre...), ajoutés
aux modèles déjà dans le jeu. La Berline a les siens dans voiture_berline.py.

  python outils/traces.py [police taxi ...] [dossier assets où écrire]
Sans nom : toutes. Sans dossier : écrit dans le jeu. Relancer refait tout à
l'identique ; les outils des voitures (voiture_police.py...) l'appellent à la fin.
Peinture claire : traits foncés ; peinture sombre : traits gris clair.
"""
import json, os, re, struct, sys

sys.dont_write_bytecode = True
ICI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, ICI)
import numpy as np
import voitures_sport as sport
from voxlord_to_car import MAT_OF, PAL, V, write_glb

ASSETS = os.path.join(ICI, "..", "assets")
# un nom de couleur par matière, pour réécrire les voxels tels quels
NOM = {"Voxel_Peinture": "peinture", "Voxel_Mat": "pneu", "Voxel_Vitre": "vitre", "Voxel_Feux": "phare", "Voxel_Chrome": "chrome"}
PAL.update({
    # (sur une peinture sombre, puis sur une claire)
    "clair": (0.80, 0.81, 0.84), "moyen": (0.58, 0.59, 0.62), "fonce": (0.13, 0.13, 0.14),
    "ombre_jaune": (0.60, 0.42, 0.02), "ambre": (1.0, 0.50, 0.04), "creme": (0.93, 0.93, 0.90), "chrome_mat": (0.62, 0.64, 0.68), "rouge_feu": (0.80, 0.03, 0.05),
})
for n in ("clair", "moyen", "ombre_jaune", "ambre", "creme", "rouge_feu"): MAT_OF[n] = "Voxel_Peinture"
MAT_OF["fonce"] = "Voxel_Mat"; MAT_OF["chrome_mat"] = "Voxel_Chrome"


def lit(path):
    """les voxels d'un modèle : (case, couleur sRGB, nom de matière)"""
    if not os.path.exists(path): return []
    b = open(path, "rb").read()
    n = struct.unpack("<I", b[12:16])[0]
    j, d = json.loads(b[20:20 + n]), b[28 + n:]
    def acc(i):
        a = j["accessors"][i]; v = j["bufferViews"][a["bufferView"]]
        c = {"VEC3": 3, "VEC4": 4}[a["type"]]
        return np.frombuffer(d, "<f4", a["count"] * c, v.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, c)
    out = []
    for p in j["meshes"][0]["primitives"]:
        P, C = acc(p["attributes"]["POSITION"]) / V, acc(p["attributes"]["COLOR_0"])
        mat = NOM[j["materials"][p["material"]]["name"]]
        for k in range(0, len(P) - 23, 24):
            q = P[k:k + 24]; lo, hi = q.min(0), q.max(0)
            # (les détails fins, après les voxels, n'ont pas la taille d'une case)
            if not np.allclose(hi - lo, 1, atol=0.01) or not np.allclose(q, np.round(q), atol=0.01): break
            c = C[k][:3]; s = np.where(c <= 0.0031308, c * 12.92, 1.055 * np.clip(c, 0, None) ** (1 / 2.4) - 0.055)
            out.append((tuple(int(x) for x in np.round(lo)), tuple(round(float(x), 4) for x in s), mat))
    return out


def cadre(f, face, plan, a, b, col, e=0.12, **k):
    """les quatre bords d'un rectangle"""
    f(face, plan, a, (b[0], b[0] + e), col, **k); f(face, plan, a, (b[1] - e, b[1]), col, **k)
    f(face, plan, (a[0], a[0] + e), b, col, **k); f(face, plan, (a[1] - e, a[1]), b, col, **k)


LETTRES = {"T": ("###", ".#.", ".#.", ".#.", ".#."), "A": ("###", "#.#", "###", "#.#", "#.#"),
           "X": ("#.#", "#.#", ".#.", "#.#", "#.#"), "I": ("###", ".#.", ".#.", ".#.", "###")}


def ecrit_mot(f, face, plan, mot, milieu, bas, large, haut, col):
    """petites lettres devant (lues depuis l'avant) ou derrière"""
    sens = -1 if face == "avant" else 1
    total = len(mot) * 4 - 1
    for n, l in enumerate(mot):
        for j, rang in enumerate(LETTRES[l]):
            for i, c in enumerate(rang):
                if c == "#":
                    x = sorted(milieu + sens * (n * 4 + i + u - total / 2) * large for u in (0, 1))
                    f(face, plan, x, (bas + (4 - j) * haut, bas + (5 - j) * haut), col, seul=True)


def police(f, t):
    """caisse noire : traits gris clair ; portes blanches : traits foncés"""
    # flancs : tour de la porte, bas de caisse, poignée, répétiteur
    cadre(f, "flanc", 5, (2.06, 5.9), (-3.9, 3.9), "fonce", 0.12); f("flanc", 5, (1.7, 1.87), (-6, 6), "clair")
    f("flanc", 5, (4.95, 5.2), (2.3, 3.4), "fonce"); f("flanc", 5, (4.3, 4.6), (-5.8, -5.1), "ambre")
    # vitres : baguette au pied, montant du milieu
    f("flanc", 4, (6.0, 6.14), (-5.0, 8.0), "clair"); f("flanc", 4, (6.1, 9.0), (1.44, 1.56), "moyen")
    # capot : son bord, ses deux nervures ; coffre
    f("dessus", 6, (0, 3), (-12, -11.83), "clair"); f("dessus", 6, (2.83, 3), (-12, -6), "clair"); f("dessus", 6, (0, 4), (-6.17, -6), "clair")
    f("dessus", 6, (1.55, 1.7), (-11.6, -6.4), "moyen")
    f("dessus", 6, (0, 3), (8.2, 8.37), "clair"); f("dessus", 6, (2.83, 3), (8.2, 12), "clair")
    # face avant : lames de calandre, phares coupés en deux, clignotants, antibrouillards
    for y in (3.25, 3.65, 4.05, 4.45): f("avant", -13, (0, 2.9), (y, y + 0.13), "moyen")
    cadre(f, "avant", -13, (3.0, 5.0), (4.0, 5.0), "chrome_mat", 0.1); f("avant", -13, (3.95, 4.05), (4.0, 5.0), "fonce")
    f("avant", -13, (3.2, 4.8), (3.35, 3.75), "ambre"); f("avant", -14, (3.5, 4.3), (1.35, 1.8), "creme"); f("avant", -14, (0, 5), (2.0, 2.1), "moyen")
    # arrière : contour du coffre, feux de recul, pare-chocs
    f("arriere", 13, (2.83, 3), (3, 5), "clair"); f("arriere", 13, (0, 3), (3.0, 3.15), "clair")
    f("arriere", 13, (3.2, 3.8), (4.15, 4.55), "creme"); f("arriere", 13, (3.95, 4.05), (4.0, 5.0), "fonce"); f("arriere", 14, (0, 5), (2.0, 2.1), "moyen")


def taxi(f, t):
    """peinture jaune : traits foncés"""
    # flancs : tour de la porte, damier souligné, bas de caisse, poignée, répétiteur
    f("flanc", 5, (1.3, 6), (-3, -2.88), "fonce"); f("flanc", 5, (1.3, 6), (3.88, 4), "fonce"); f("flanc", 5, (1.3, 1.42), (-3, 4), "fonce"); f("flanc", 5, (5.88, 6), (-3, 4), "fonce")
    f("flanc", 5, (3.9, 4.0), (-2.88, 3.88), "fonce"); f("flanc", 5, (5.0, 5.1), (-2.88, 3.88), "fonce"); f("flanc", 5, (5.3, 5.58), (2.4, 3.4), "chrome_mat")
    f("flanc", 5, (3.35, 3.7), (-10.9, -10.2), "ambre")
    # vitres : baguette au pied, montants
    f("flanc", 4, (7.0, 7.1), (-4, 7), "fonce"); f("flanc", 4, (7.0, 10.0), (1.0, 1.4), "fonce"); f("flanc", 4, (7.0, 10.0), (4.6, 4.75), "fonce")
    # capot, coffre
    f("dessus", 5, (0, 4), (-10, -9.88), "fonce"); f("dessus", 5, (3.88, 4), (-10, -5), "fonce"); f("dessus", 5, (1.6, 1.76), (-9.7, -5.2), "ombre_jaune")
    f("dessus", 6, (0, 4), (7.15, 7.27), "fonce"); f("dessus", 6, (3.88, 4), (7.15, 11), "fonce")
    # face avant : calandre à lames, phares cernés, clignotants, prise d'air
    f("avant", -11, (0, 1.85), (3.25, 4.75), "fonce")
    for y in (3.45, 3.8, 4.15, 4.5): f("avant", -11, (0, 1.75), (y, y + 0.12), "chrome_mat", 2)
    cadre(f, "avant", -11, (2.0, 4.0), (4.0, 5.0), "fonce", 0.09); f("avant", -11, (2.95, 3.05), (4.0, 5.0), "fonce")
    f("avant", -11, (2.3, 3.7), (3.3, 3.65), "ambre"); f("avant", -11, (0, 2.4), (2.25, 2.7), "fonce"); f("avant", -11, (0, 5), (2.0, 2.09), "fonce")
    # arrière : contour du coffre, feux coupés en deux, plaque blanche sans numéro
    f("arriere", 11, (3.88, 4), (3, 5), "fonce"); f("arriere", 11, (0, 4), (3.0, 3.1), "fonce"); f("arriere", 11, (2.95, 3.05), (5, 6), "fonce")
    f("arriere", 11, (0, 1.2), (3.6, 4.5), "ombre_jaune"); f("arriere", 11, (0, 1.1), (3.7, 4.4), "creme", 2)
    # l'enseigne du toit
    ecrit_mot(f, "avant", 0, "TAXI", 0, 11.08, 0.25, 0.165, "fonce"); ecrit_mot(f, "arriere", 2, "TAXI", 0, 11.08, 0.25, 0.165, "fonce")


def bolide(f, t):
    """rouge à bandes blanches : traits foncés"""
    cadre(f, "flanc", 6, (1.1, 4.95), (-3.95, 4.95), "fonce", 0.11); f("flanc", 6, (4.15, 4.42), (3.1, 4.3), "chrome_mat")
    f("flanc", 4, (6, 7), (0.9, 1.1), "fonce"); f("flanc", 6, (3.35, 3.65), (-13.6, -12.8), "ambre")
    # capot : son bord, deux grilles d'aération ; coffre
    f("dessus", 4, (0, 5), (-12, -11.88), "fonce"); f("dessus", 4, (4.88, 5), (-12, -4), "fonce")
    for z in (-7.6, -7.0, -6.4, -5.8): f("dessus", 4, (2.3, 3.9), (z, z + 0.25), "fonce")
    cadre(f, "dessus", 5, (-4, 4), (6, 12), "fonce")
    # face avant : bouche, phares cernés, prises d'air
    f("avant", -14, (0, 1.75), (2.15, 3.35), "fonce"); cadre(f, "avant", -14, (2.0, 5.0), (3.0, 4.0), "fonce", 0.09)
    f("avant", -14, (2.4, 4.7), (2.15, 2.7), "fonce"); f("avant", -14, (2.55, 3.3), (2.27, 2.58), "ambre", 2)
    # arrière : feux coupés en deux, plaque sans numéro, extracteur
    f("arriere", 14, (3.45, 3.55), (4, 5), "fonce"); f("arriere", 14, (0, 5.9), (3.9, 4.0), "fonce")
    f("arriere", 14, (0, 1.2), (2.9, 3.7), "creme"); f("arriere", 14, (1.7, 5.4), (2.15, 2.75), "fonce")


def quatre_quatre(f, t):
    """vert sombre : traits gris clair"""
    for p in (5, 6): cadre(f, "flanc", p, (3.05, 8.9), (-3.9, 1.95), "moyen", 0.12); f("flanc", p, (6.35, 6.65), (0.6, 1.6), "chrome_mat")
    f("flanc", 6, (6.3, 6.6), (-14.6, -13.9), "ambre")
    # capot : son bord, ses deux nervures
    f("dessus", 7, (0, 5), (-15, -14.86), "moyen"); f("dessus", 7, (4.86, 5), (-15, -6), "moyen"); f("dessus", 7, (2.2, 2.4), (-13.5, -6.6), "moyen")
    # calandre à barres debout, phares cernés
    f("avant", -15, (0, 2.8), (5.15, 6.85), "fonce")
    for x in (0.25, 0.9, 1.55, 2.2): f("avant", -15, (x, x + 0.22), (5.3, 6.7), "chrome_mat", 2)
    cadre(f, "avant", -15, (3.0, 5.0), (6.0, 7.0), "fonce", 0.1); f("avant", -15, (3.3, 4.7), (5.3, 5.65), "ambre")
    # ridelle : son contour, sa poignée ; feux coupés en deux
    cadre(f, "arriere", 15, (-2.9, 2.9), (3.1, 7.9), "moyen", 0.13); f("arriere", 15, (0, 0.8), (6.6, 7.0), "fonce"); f("arriere", 15, (3.95, 4.05), (7, 8), "fonce")
    f("arriere", 15, (0, 1.2), (4.0, 4.8), "creme"); f("arriere", 15, (3.3, 4.6), (4.1, 4.5), "rouge_feu")


def deuche(f, t):
    """rouge vif : traits foncés"""
    cadre(f, "flanc", 4, (3.05, 7.95), (-2.95, 0.95), "fonce", 0.11); f("flanc", 4, (6.6, 6.85), (-2.6, -1.8), "chrome_mat")
    f("flanc", 4, (5.1, 5.2), (-2.84, 0.84), "fonce")
    # capot nervuré, en trois marches
    for y in (7, 8, 9):
        for x in (0.45, 1.1): f("dessus", y, (x, x + 0.12), (-10, -4), "fonce")
        f("dessus", y, (1.88, 2), (-10, -4), "fonce")
    # calandre à lames
    for y in (3.3, 3.8, 4.3, 4.8, 5.3): f("avant", -11, (0, 1.9), (y, y + 0.16), "fonce")
    # portillon du coffre : son contour, sa poignée ; feux coupés en deux
    cadre(f, "arriere", 11, (-3, 3), (4, 7), "fonce"); f("arriere", 11, (0, 0.5), (5.35, 5.65), "chrome_mat")
    f("arriere", 12, (3, 4), (5.45, 5.55), "fonce"); f("arriere", 12, (3.15, 3.85), (4.1, 4.4), "creme")


def formule(f, t):
    """bleu vif, carrosserie en trois morceaux : traits gris clair"""
    # joints du museau, du capot moteur et des pontons
    for y in (3, 4, 5, 6, 7, 8):
        for z in (-12.1, 3.0, 8.0): f("dessus", y, (0, 2.99), (z, z + 0.12), "clair")
    for x in (1, 2, 3):
        for z in (-12.1, 3.0, 8.0): f("flanc", x, (2, 7), (z, z + 0.12), "clair")
    for x in (4, 5):
        cadre(f, "flanc", x, (2.06, 4.95), (-2, 2.9), "clair", 0.1)
        for z in (-0.6, 0.0, 0.6): f("flanc", x, (3.3, 4.6), (z, z + 0.2), "noir1")
    # fentes du capot moteur, volets des ailerons
    for x in (2, 3):
        for z in (4.0, 4.6, 5.2, 5.8): f("flanc", x, (2.6, 3.6), (z, z + 0.25), "noir1")
    f("dessus", 2, (1.0, 4.9), (-15.1, -14.95), "moyen"); f("dessus", 8, (0, 4.95), (12.0, 12.12), "moyen"); f("arriere", 14, (0, 4.9), (8.0, 8.1), "clair")


def hypercar(f, t):
    """orange vif : traits foncés"""
    for x in (5, 6): cadre(f, "flanc", x, (2.06, 5.95), (-3.95, 1.95), "fonce", 0.11)
    for x in (5, 6): f("flanc", x, (4.3, 4.5), (0.4, 1.4), "chrome_mat")
    # malle avant : son bord, marche après marche
    for y in (3, 4, 5, 6): f("dessus", y, (2.88, 3), (-14, -5), "fonce"); f("dessus", y, (0, 3), (-5.6, -5.48), "fonce")
    # museau : prises d'air, phares barrés de noir
    f("avant", -13, (3.0, 5.0), (3.6, 3.72), "fonce"); f("avant", -13, (3.95, 4.05), (3.0, 4.0), "fonce")
    # capot moteur sur les ailes, ouïes
    for y in (6, 7): f("dessus", y, (4.88, 5), (4, 11), "fonce"); f("dessus", y, (5.2, 5.8), (6.0, 6.2), "fonce"); f("dessus", y, (5.2, 5.8), (6.8, 7.0), "fonce"); f("dessus", y, (5.2, 5.8), (7.6, 7.8), "fonce")
    # arrière : bandeau, traits des feux
    f("arriere", 14, (0, 6), (5.0, 5.1), "fonce"); f("arriere", 14, (2.0, 6.0), (4.45, 4.55), "fonce"); f("arriere", 14, (0, 1.3), (5.3, 5.8), "noir1")


def pompiers(f, t):
    """rouge et blanc : traits foncés"""
    for x in (5, 6): cadre(f, "flanc", x, (3.05, 7.9), (-4.0, 0.0), "fonce", 0.11); f("flanc", x, (6.1, 6.4), (-1.2, -0.3), "chrome_mat")
    # rideau du coffre à matériel, sur chaque flanc
    for x in (5, 6):
        for a, b in ((1.15, 3.9),):
            cadre(f, "flanc", x, (4.0, 7.7), (a, b), "fonce", 0.1)
            for y in (4.5, 5.0, 5.5, 6.0, 6.5, 7.0): f("flanc", x, (y, y + 0.08), (a + 0.1, b - 0.1), "fonce")
            f("flanc", x, (4.15, 4.35), ((a + b) / 2 - 0.4, (a + b) / 2 + 0.4), "chrome_mat", 2)
    # capot : ses bords
    for y in (7, 8): f("dessus", y, (2.88, 3), (-13, -5), "fonce"); f("dessus", y, (0, 3), (-13, -12.88), "fonce")
    # calandre : barres debout ; phares et clignotants
    for x in (0.4, 1.0, 1.6, 2.2): f("avant", -14, (x, x + 0.14), (2.3, 6.6), "fonce")
    # arrière : ses deux portes, leurs poignées
    for p in (14, 15, 16): f("arriere", p, (0, 0.06), (3, 8), "fonce"); cadre(f, "arriere", p, (-3.0, 3.0), (3.05, 7.95), "fonce", 0.11); f("arriere", p, (0.25, 0.45), (5.0, 6.0), "chrome_mat")


DESSINS = {"police": police, "taxi": taxi, "bolide": bolide, "4x4": quatre_quatre, "deuche": deuche, "formule": formule, "hypercar": hypercar, "pompiers": pompiers}

# Coffres : le couvercle, puis le compartiment (voir sport.coffre). Ni l'un ni
# l'autre ne touche aux feux, aux ailes, au pot ni au pare-chocs.
COFFRES = {
    "taxi": ([((0, 2), (5, 5), (7, 9)), ((0, 1), (5, 5), (10, 10)), ((0, 2), (3, 4), (10, 10))], [((0, 2), (2, 4), (7, 9))]),
    "police": ([((0, 2), (5, 5), (8, 11)), ((0, 2), (3, 4), (12, 12))], [((0, 1), (2, 4), (8, 11))]),
    "bolide": ([((0, 3), (4, 4), (6, 11))], [((0, 2), (2, 3), (6, 11))]),
    "deuche": ([((0, 2), (4, 6), (10, 10)), ((0, 0), (4, 4), (11, 11))], [((0, 1), (3, 6), (6, 9))]),
}


def ecrit_places(path, pieces):
    """la place de chaque pièce, dans le fichier de la voiture"""
    s = open(path, encoding="utf-8", newline="").read()
    large = re.search(r'"center": \[\s*\n', s)
    r = lambda l: [round(float(x), 4) for x in l]
    l = [(p, r((lo + hi) / 2), r((hi - lo) / 2)) for p, (lo, hi) in sorted(pieces.items())]
    if large:
        bloc = json.dumps({p: {"center": c, "half": h} for p, c, h in l}, indent=2).replace("\n", "\n    ")
    else:
        bloc = "{\n" + ",\n".join(f'      "{p}": {{\n        "center": {json.dumps(c)},\n        "half": {json.dumps(h)}\n      }}' for p, c, h in l) + "\n    }"
    neuf, n = re.subn(r'"parts": \{.*?\n    \}', lambda _: '"parts": ' + bloc, s.replace("\r\n", "\n"), flags=re.S)
    assert n == 1, path
    open(path, "w", encoding="utf-8", newline="").write(neuf.replace("\n", "\r\n") if "\r\n" in s else neuf)


def trace(ident, sortie=ASSETS):
    cells, rgb = {}, {}
    for p in sport.PIECES:
        for c, s, n in lit(f"{sortie}/models/{ident}_{p}.glb"): cells[c], rgb[c] = (p, n), s
    couvercle, vide = COFFRES.get(ident, ((), ()))
    sport.coffre(cells, couvercle, vide)
    t = sport.Traits(cells)
    sport.tapis(t, vide)
    DESSINS[ident](t.trait, t)
    pieces = {}
    for p in sport.PIECES:
        l = sorted(c for c in cells if cells[c][0] == p)
        if not l: continue
        write_glb(f"{sortie}/models/{ident}_{p}.glb", [(c, rgb[c], cells[c][1]) for c in l], name=f"{ident}_{p}", faces=t.faces.get(p, ()))
        a = np.array(l); pieces[p] = (a.min(0) * V, (a.max(0) + 1) * V)
    ecrit_places(f"{sortie}/cars/{ident}.json", pieces)
    print(ident, len(cells), "voxels,", sum(len(l) for l in t.faces.values()), "traits")


if __name__ == "__main__":
    noms = [a for a in sys.argv[1:] if a in DESSINS]
    autre = [a for a in sys.argv[1:] if a not in DESSINS]
    for ident in noms or DESSINS: trace(ident, *autre[:1])

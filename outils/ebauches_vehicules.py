#!/usr/bin/env python3
"""Ébauches de véhicules, deux propositions chacun : le dessin en voxels
seulement (pas encore dans le jeu). Les images sont faites par Blender :

  blender -b -P outils/ebauches_vehicules.py -- <dossier des images> [noms...]

Repère du jeu : x vers la droite, y en haut, avant vers -z ; une case = 0,15 m.
Gabarit des autres voitures : 12 cases de large, 31 de long, 13 de haut au plus.
"""
import math, random, sys

V = 0.15
C = {
    "rouge": (0.72, 0.03, 0.03), "rouge2": (0.62, 0.02, 0.02), "blanc": (0.86, 0.87, 0.88), "creme": (0.86, 0.80, 0.66),
    "noir": (0.02, 0.022, 0.025), "gris": (0.10, 0.105, 0.11), "alu": (0.52, 0.54, 0.56), "alu2": (0.42, 0.44, 0.46),
    "chrome": (0.66, 0.68, 0.71), "vitre": (0.05, 0.13, 0.22), "vitre2": (0.10, 0.22, 0.33), "bleu": (0.02, 0.10, 0.50),
    "fluo": (0.75, 0.88, 0.05), "jaune": (0.95, 0.56, 0.01), "jaune2": (0.90, 0.51, 0.01), "orange": (0.95, 0.24, 0.01),
    "vert": (0.03, 0.27, 0.05), "vert2": (0.025, 0.23, 0.04), "or": (0.95, 0.65, 0.02), "bois": (0.36, 0.17, 0.06),
    "cuir": (0.20, 0.07, 0.03), "inox": (0.45, 0.47, 0.49), "inox2": (0.50, 0.52, 0.54), "tuyau": (0.80, 0.70, 0.45),
    # (ce qui brille)
    "poste": (0.95, 0.60, 0.03), "poste2": (0.91, 0.565, 0.027), "poste3": (0.74, 0.43, 0.02), "disque": (1.0, 0.86, 0.10), "verre": (0.60, 0.66, 0.72), "bande": (0.075, 0.078, 0.085), "plastique": (0.035, 0.037, 0.042),
    "gb1": (0.185, 0.225, 0.285), "gb2": (0.170, 0.208, 0.265), "gb3": (0.095, 0.118, 0.155), "ag1": (0.50, 0.515, 0.53), "ag2": (0.47, 0.485, 0.50), "ag3": (0.26, 0.27, 0.285),
    "argent": (0.74, 0.76, 0.78),
    "G_bleu": (0.02, 0.18, 1.0), "G_phare": (1.0, 0.93, 0.75), "G_feu": (1.0, 0.03, 0.03), "G_cli": (1.0, 0.35, 0.0), "G_cyan": (0.10, 0.75, 1.0),
}


class D:
    def __init__(s, *roues):
        """roues : (place du centre en cases, diamètre en cases, couleur du moyeu[, largeur en cases])"""
        s.texte = None  # (tranche de départ, hauteur du bas en cases, mot) : petites lettres sur les flancs
        s.mobiles, s.recul = [], 1.0  # pièces qui bougent : (cases, axe (hauteur, tranche), angle, glissement) ; recul de la caméra
        s.fins = []  # petites plaques plus fines qu'un voxel : (x0, x1, y0, y1, z0, z1) en cases, couleur
        s.c, s.r, s.roues = {}, random.Random(4), [r if len(r) == 4 else (*r, 2) for r in roues]

    def b(s, i, j, k, col):
        """un pavé et son symétrique, bornes comprises (i compté du milieu)"""
        i, j, k = [(x, x) if isinstance(x, int) else x for x in (i, j, k)]
        for a in range(i[0], i[1] + 1):
            for b in range(j[0], j[1] + 1):
                for e in range(k[0], k[1] + 1):
                    for x in (a, -1 - a):
                        if col is None: s.c.pop((x, b, e), None)
                        else: s.c[x, b, e] = s.r.choice(col) if isinstance(col, tuple) else col

    def fin(s, x0, x1, y0, y1, z0, z1, col, seul=False):
        s.fins.append((x0, x1, y0, y1, z0, z1, col))
        if not seul: s.fins.append((-x1, -x0, y0, y1, z0, z1, col))

    def corps(s, profil, large, col, bas=1):
        """profil : {tranche k: hauteur du dessus}, tenu jusqu'à la suivante"""
        ks = sorted(profil)
        for n, k0 in enumerate(ks[:-1]):
            for k in range(k0, ks[n + 1]):
                s.b((0, large(k) if callable(large) else large), (bas, profil[k0]), k, col)

    def peint(s, quand, col):
        for p in list(s.c):
            x = p[0] if p[0] >= 0 else -1 - p[0]
            if quand(x, p[1], p[2]): s.c[p] = s.r.choice(col) if isinstance(col, tuple) else col

    def passages(s, col="noir", marge=0.45):
        for z, n, _, w in s.roues:
            r = n / 2
            for (x, y, k) in list(s.c):
                a = x if x >= 0 else -1 - x
                d = math.hypot(y + 0.5 - r, k + 0.5 - z)
                if a >= 6 - w and d < r + marge: del s.c[x, y, k]
                elif a == 5 - w and d < r + marge and (x, y + 1, k) in s.c: s.c[x, y, k] = col


# ───────────────────────────── Pompiers ─────────────────────────────

def pompier_a():
    """Fourgon moderne : rideaux gris, échelle sur le toit, bandes fluo"""
    d = D((-9, 6, "alu"), (9, 6, "alu"))
    d.corps({-15: 4, -14: 5, -12: 7, -11: 9, -10: 10, -9: 11, 16: 0}, 5, ("rouge", "rouge", "rouge2"))
    d.peint(lambda i, j, k: i <= 4 and k <= -9 and j >= 6 and k >= -12, "vitre")
    d.peint(lambda i, j, k: i <= 4 and k == -9 and j == 11, "rouge")
    d.peint(lambda i, j, k: i == 5 and -9 <= k <= -5 and 7 <= j <= 9, "vitre")
    d.peint(lambda i, j, k: i == 5 and k == -10 and 7 <= j <= 8, "vitre")
    d.peint(lambda i, j, k: i == 5 and k >= -14 and j == 3, "fluo")
    d.peint(lambda i, j, k: i == 5 and k >= -3 and j == 2, "blanc")
    # rideaux des coffres
    for k0, k1 in ((-3, 2), (4, 13)):
        d.peint(lambda i, j, k: i == 5 and k0 <= k <= k1 and 5 <= j <= 9, "alu")
        d.peint(lambda i, j, k: i == 5 and k0 <= k <= k1 and j in (6, 8), "alu2")
    # arrière : chevrons et vitres
    d.peint(lambda i, j, k: k == 15 and 2 <= j <= 6, "fluo"); d.peint(lambda i, j, k: k == 15 and 2 <= j <= 6 and (i + j) % 4 < 2, "rouge")
    d.peint(lambda i, j, k: k == 15 and 8 <= j <= 9 and 1 <= i <= 3, "vitre")
    d.b(5, (4, 5), 15, "G_feu"); d.b(5, 10, 15, "G_bleu")
    # face avant
    d.b((0, 5), (1, 2), -15, "gris"); d.b((0, 2), 3, -15, "noir"); d.b((4, 5), (3, 4), -15, "G_phare"); d.b((0, 3), 4, -15, "blanc")
    d.passages()
    # gyrophares, échelle
    d.b((3, 5), 12, (-8, -7), "G_bleu"); d.b((0, 2), 12, (-8, -7), "blanc")
    d.b(2, 12, (-4, 14), "alu")
    for k in range(-3, 15, 2): d.b((0, 1), 12, k, "alu")
    return d


def pompier_b():
    """Ancien, à cabine ouverte derrière : dévidoir, échelle en bois, chromes"""
    d = D((-9, 6, "rouge"), (9, 6, "rouge"))
    d.b((0, 4), (1, 2), (-14, 15), "noir")
    # capot long et ailes rondes
    d.b((0, 2), (3, 6), (-13, -6), ("rouge", "rouge", "rouge2")); d.b((0, 1), 7, (-13, -6), "rouge"); d.b((0, 0), 7, (-13, -6), "chrome")
    d.b((0, 2), (2, 6), -14, "chrome"); d.b((0, 1), (3, 5), -14, "noir"); d.b((0, 0), (3, 6), -14, "chrome")
    for z in (-9, 9):
        for k in range(z - 5, z + 5):
            h = 6 if abs(k + .5 - z) < 2.6 else 5 if abs(k + .5 - z) < 3.7 else 3
            d.b((3, 5), (2, h), k, "rouge")
    d.b(4, (5, 6), -14, "G_phare"); d.b(4, (5, 6), -13, "chrome")
    d.b((0, 5), 1, -15, "chrome")
    # cabine
    d.b((0, 4), (3, 10), (-5, 0), ("rouge", "rouge", "rouge2")); d.b((0, 4), 11, (-5, 0), "blanc")
    d.b((0, 3), (7, 9), -5, "vitre"); d.b(4, (7, 9), (-4, -1), "vitre"); d.b((1, 3), (8, 9), 0, "vitre")
    d.b((3, 5), 2, (-4, 3), "chrome")
    # plateau : coffres, dévidoir, échelle sur le côté
    d.b((0, 4), (3, 5), (1, 14), ("rouge", "rouge", "rouge2")); d.b(4, 6, (1, 14), "chrome")
    d.b(4, 5, (1, 14), "or")
    for k in range(3, 9):
        for j in range(6, 12):
            r = math.hypot(k + .5 - 6, j + .5 - 9)
            if r < 3.1: d.b((0, 1), j, k, "tuyau" if r > 1.2 else "gris"); d.b(2, j, k, "rouge" if r > 2.2 or r < 1 else None)
    d.b(2, (6, 8), 6, "chrome")
    d.b((3, 4), 7, (10, 14), "alu"); d.b((0, 2), (6, 8), (11, 14), "rouge2"); d.b((0, 2), 9, (11, 14), "chrome")
    for (j, col) in ((8, "bois"), (10, "bois")): d.b(4, j, (1, 15), col)
    for k in range(2, 15, 2): d.b(4, 9, k, "bois")
    d.b((3, 4), (3, 4), 15, "G_feu"); d.b((0, 5), 1, 15, "chrome")
    d.passages()
    d.b((0, 0), 12, (-4, -3), "G_bleu"); d.b(3, 12, -4, "chrome")
    return d


def pompier_c(leve=0, sort=0):
    """La B avec une échelle coulissante sur tourelle, et les gyrophares de la A"""
    d = D((-9, 6, "rouge"), (9, 6, "rouge")); R = ("rouge", "rouge", "rouge2")
    d.b((0, 4), (1, 2), (-14, 15), "noir")
    # capot long, calandre, ailes rondes (comme la B)
    d.b((0, 2), (3, 6), (-13, -6), R); d.b((0, 1), 7, (-13, -6), "rouge"); d.b((0, 0), 7, (-13, -6), "chrome")
    d.b((0, 2), (2, 6), -14, "chrome"); d.b((0, 1), (3, 5), -14, "noir"); d.b((0, 0), (3, 6), -14, "chrome")
    for z in (-9, 9):
        for k in range(z - 5, z + 5):
            h = 6 if abs(k + .5 - z) < 2.6 else 5 if abs(k + .5 - z) < 3.7 else 3
            d.b((3, 5), (2, h), k, "rouge")
    d.b(4, (5, 6), -14, "G_phare"); d.b(4, (5, 6), -13, "chrome"); d.b((0, 5), 1, -15, "chrome")
    # cabine, rampe lumineuse de la A
    d.b((0, 4), (3, 10), (-5, 0), R); d.b((0, 4), 11, (-5, 0), "blanc")
    d.b((0, 3), (7, 9), -5, "vitre"); d.b(4, (7, 9), (-4, -1), "vitre"); d.b((3, 5), 2, (-4, 3), "chrome")
    d.b((3, 5), 12, (-5, -4), "G_bleu"); d.b((0, 2), 12, (-5, -4), "blanc")
    # coffres : filet doré, rideaux gris, main courante chromée
    d.b((0, 4), (3, 5), (1, 14), R); d.b((3, 4), (6, 7), (1, 14), R); d.b(4, 5, (1, 14), "or"); d.b(4, (6, 7), (1, 3), "alu"); d.b(4, 7, (5, 12), "alu"); d.b(4, 8, (1, 14), "chrome")
    # dévidoir derrière la cabine
    for k in range(1, 7):
        for j in range(6, 11):
            r = math.hypot(k + .5 - 4, j + .5 - 8)
            if r < 3: d.b((0, 1), j, k, "tuyau" if r > 1.2 else "gris"); d.b(2, j, k, "chrome" if r < 0.8 else "rouge" if r > 2 else "rouge2")
    # tourelle à l'arrière
    d.b((0, 2), (6, 8), (8, 14), "rouge2"); d.b((0, 3), 9, (9, 14), "chrome"); d.b((0, 2), 10, (11, 14), "rouge"); d.b(3, (10, 12), (11, 13), "rouge"); d.b(3, 11, 12, "chrome")
    d.b((3, 4), (3, 4), 15, "G_feu"); d.b(4, (6, 7), 15, "G_bleu"); d.b((0, 5), 1, 15, "chrome"); d.b((0, 2), (6, 7), 14, "alu"); d.b((0, 2), 4, 15, "blanc")
    d.passages()
    # échelle en deux tronçons : le petit glisse dans le grand
    grand, petit = D(), D()
    grand.b(2, (11, 12), (1, 13), "alu2"); grand.b((0, 1), 11, (1, 13), "alu2")
    for k in range(2, 13, 2): grand.b((0, 1), 11, k, None)
    petit.b(1, 12, (-3, 12), "chrome")
    for k in range(-3, 13, 2): petit.b(0, 12, k, "chrome")
    d.mobiles = [(grand.c, (11, 14), leve, 0), (petit.c, (11, 14), leve, sort)]
    return d


def pompier_d():
    """La même, échelle levée et sortie"""
    d = pompier_c(42, 9); d.recul = 1.5; return d


def pompier_e():
    """La C raccourcie de trois cases (4,2 m, comme la police) : une au capot, deux aux coffres"""
    d, otees = pompier_c(), (-6, 1, 2)
    def ou(k): return k + 1 if k < -6 else k - 2 if k > 2 else k
    def court(c): return {(i, j, ou(k)): v for (i, j, k), v in c.items() if k not in otees}
    d.c = court(d.c); d.roues = [(-8, *d.roues[0][1:]), (7, *d.roues[1][1:])]
    d.mobiles = [(court(c), (y, z - 2), a, g) for c, (y, z), a, g in d.mobiles]
    # dévidoir refait, un peu plus petit
    d.b((0, 2), (6, 10), (1, 5), None)
    for k in range(1, 6):
        for j in range(6, 11):
            r = math.hypot(k + .5 - 3.5, j + .5 - 8.5)
            if r < 2.6: d.b((0, 1), j, k, "tuyau" if r > 1.2 else "gris"); d.b(2, j, k, "chrome" if r < 0.8 else "rouge" if r > 1.6 else "rouge2")
    return d


# ───────────────────────────── Tracteurs ─────────────────────────────

def tracteur_a():
    """Moderne : cabine vitrée, capot plongeant, grandes roues"""
    d = D((-8, 6, "or"), (6, 9, "or", 2))
    d.b((0, 2), (2, 4), (-12, 9), "gris")
    for k in range(-13, -1):
        h = 6 if k < -11 else 7 if k < -7 else 8
        d.b((0, 2), (4, h), k, ("vert", "vert", "vert2"))
    d.b(2, 6, (-12, -2), "or"); d.b(2, (4, 5), (-9, -4), "noir")
    d.b((0, 2), (4, 5), -13, "noir"); d.b((1, 2), 6, -13, "G_phare"); d.b((0, 2), (2, 3), (-14, -13), "gris")
    # cabine
    d.b((0, 3), (4, 5), (-1, 9), ("vert", "vert2")); d.b((0, 3), (6, 10), (-1, 7), "vitre"); d.b(3, (6, 10), (-1, -1), "noir"); d.b(3, (6, 10), 3, "noir"); d.b(3, (6, 10), 7, "noir")
    d.b((0, 4), 11, (-2, 8), "vert"); d.b((0, 3), 12, (-1, 7), "vert2"); d.b((3, 4), 11, -2, "G_phare"); d.b((3, 4), 11, 8, "G_phare")
    # ailes des roues arrière
    d.b((4, 5), 10, (3, 8), "vert"); d.b((4, 5), 9, 2, "vert"); d.b((4, 5), 9, 9, "vert"); d.b((4, 5), 8, 10, "vert")
    d.b(5, 9, 10, "G_feu"); d.b(5, 10, 8, "G_cli")
    # pot, marchepied, attelage
    d.b(3, (6, 11), -4, "noir"); d.c = {p: v for p, v in d.c.items() if not (p[0] == -4 and p[2] == -4 and p[1] >= 6)}
    d.b(4, 3, (-2, 0), "noir"); d.b(4, 5, (-2, -1), "noir"); d.b((0, 1), (3, 4), (10, 12), "gris"); d.b((0, 2), 3, 12, "gris")
    d.b((3, 3), 3, (-9, -8), "gris")
    d.passages("gris", 0.3)
    return d


def tracteur_b():
    """Ancien, sans cabine : siège à ressort, grand volant, arceau"""
    d = D((-8, 5, "or"), (6, 9, "or", 2))
    d.b((0, 1), (2, 4), (-12, 8), "vert2")
    d.b((0, 1), (4, 7), (-12, -2), ("vert", "vert", "vert2")); d.b((0, 0), 8, (-11, -2), "vert"); d.b(1, 6, (-11, -2), "or")
    d.b((0, 1), (3, 7), -13, "or"); d.b(0, (3, 6), -13, "noir"); d.b(2, (6, 7), -11, "G_phare")
    d.b(1, (4, 5), (-10, -4), "noir"); d.b(2, 4, (-9, -5), "gris")
    d.b((0, 3), 2, -8, "vert2"); d.b((0, 3), 3, (-9, -8), "vert2")
    # essieu arrière, plancher, siège, volant
    d.b((0, 3), (3, 5), (4, 8), "vert2"); d.b((0, 3), 3, (-2, 4), "gris")
    d.b((0, 1), 7, (4, 6), "or"); d.b((0, 1), (8, 9), 7, "or"); d.b(0, 6, 5, "gris")
    d.b(0, (6, 8), -1, "gris"); d.b((0, 1), 9, (-1, 0), "noir"); d.b((0, 0), 9, (-1, 0), None); d.b((0, 0), 9, -1, "noir")
    d.b((3, 5), 10, (3, 8), "vert"); d.b((4, 5), 9, 2, "vert"); d.b((4, 5), 9, 9, "vert"); d.b((4, 5), 8, 10, "vert"); d.b(3, (5, 9), (3, 8), "vert")
    d.b(5, 9, 10, "G_feu")
    # arceau, pot droit, attelage
    d.b(3, (10, 12), 9, "gris"); d.b((0, 3), 12, 9, "gris"); d.b(0, (9, 11), -6, "noir"); d.c.pop((-1, 9, -6), None); d.c.pop((-1, 10, -6), None); d.c.pop((-1, 11, -6), None)
    d.b((0, 1), (2, 3), (9, 12), "gris"); d.b((0, 0), 11, 9, "G_cli")
    d.passages("vert2", 0.3)
    return d


# ───────────────────────────── La Poste ─────────────────────────────

P = ("poste",) * 5 + ("poste2",)


def oiseau(d, k0, j0, large=5):
    """le rond jaune vif et sa flèche bleue, sur le flanc"""
    for j in range(large):
        for k in range(large):
            if math.hypot(j - (large - 1) / 2, k - (large - 1) / 2) < large / 2: d.b(5, j0 + j, k0 + k, "disque")
    m = large // 2
    for j, k in ((m + 1, m), (m + 1, m + 1), (m, m - 1), (m, m), (m - 1, m - 1)): d.b(5, j0 + j, k0 + k, "bleu")


def poste_a():
    """Fidèle à la photo : capot plongeant, grand pare-brise, flanc tôlé"""
    d = D((-9, 5, "alu2"), (8, 5, "alu2"))
    d.corps({-14: 5, -12: 6, -10: 7, -8: 8, -7: 9, -6: 10, -5: 11, -4: 12, 12: 11, 13: 10, 14: 0}, 5, P)
    d.b((4, 5), 12, (-4, 13), None); d.b(5, 11, (-5, 13), None); d.b(5, (3, 5), -14, None); d.b(5, 6, -12, None); d.b(5, 7, -10, None); d.b(5, 10, 13, None)
    # pare-brise et son joint noir
    d.peint(lambda i, j, k: i <= 4 and -8 <= k <= -5 and 8 <= j <= 10, "vitre"); d.peint(lambda i, j, k: i <= 3 and k == -5 and j == 11, "vitre")
    d.peint(lambda i, j, k: i <= 4 and k == -9 and j == 7, "plastique")
    # vitre de la porte, en creux ; rétroviseur dans ce creux
    d.b(5, (8, 10), (-5, -2), None); d.b(5, (8, 9), -6, None); d.b(4, (8, 10), (-5, -2), "vitre"); d.b(4, (8, 9), -6, "vitre"); d.b(5, (8, 9), -6, "plastique")
    # flanc : tôle emboutie, bande grise écrite en blanc, rond, baguette
    d.peint(lambda i, j, k: i == 5 and 1 <= k <= 11 and 8 <= j <= 9, "poste2"); d.peint(lambda i, j, k: i == 5 and 1 <= k <= 11 and j == 10, "poste3")
    d.b(5, (5, 6), (-6, 9), "bande"); d.texte = (-5.1, 5.35, "LA POSTE")
    d.b(5, 3, (-5, 4), "bande"); oiseau(d, 4, 5)
    # face avant : pare-chocs noir, calandre, phares en amande, clignotant
    d.b((0, 5), (1, 3), -14, "plastique"); d.b((0, 4), (1, 3), -15, "plastique"); d.b(5, (1, 3), (-13, -12), "plastique"); d.b((1, 3), 1, -15, "noir")
    d.b((0, 1), 2, -15, "blanc"); d.c[-2, 2, -15] = "bleu"
    d.b((0, 2), 4, -14, "noir"); d.b(0, 4, -14, "chrome")
    d.b((3, 4), 5, -14, "verre"); d.b(3, 4, -14, "G_phare"); d.b(4, 4, -14, "G_cli"); d.b(5, 5, (-13, -12), "verre"); d.b(5, 4, -13, "G_cli"); d.b(5, 6, -12, "verre")
    d.b(0, 6, -11, "disque"); d.b(1, 6, -11, "disque")
    # arrière : deux portes vitrées, feux hauts, pare-chocs
    d.b((1, 3), (7, 9), 13, "vitre"); d.b(0, (5, 10), 13, "poste2"); d.b(1, 6, 13, "plastique"); d.b(5, (5, 9), 13, "G_feu"); d.b(5, 7, 13, "G_cli")
    d.b((0, 5), (1, 2), 13, "plastique"); d.b(5, (1, 3), (11, 13), "plastique"); d.b((0, 5), 2, 14, "plastique"); d.b((0, 1), 4, 13, "blanc"); d.b(5, 6, 11, "noir")
    d.passages("plastique")
    d.b(0, 13 - 1, -3, "noir")
    return d


def poste_b():
    """La même en petite boule : plus courte, joues rondes, gros phares"""
    d = D((-7, 5, "alu2"), (7, 5, "alu2"))
    d.corps({-12: 5, -11: 6, -9: 7, -7: 8, -6: 9, -5: 11, -3: 12, 9: 11, 11: 9, 12: 0}, 5, P)
    # toit et flancs arrondis
    d.b((4, 5), 12, (-3, 12), None); d.b(5, 11, (-5, 12), None); d.b(5, (1, 9), 11, None); d.b(5, 10, (9, 10), None); d.b(4, 11, (9, 10), None); d.b(5, (3, 5), -12, None); d.b(5, 6, (-11, -10), None); d.b(5, 7, (-9, -8), None); d.b(4, 6, -11, None)
    d.peint(lambda i, j, k: i <= 4 and -7 <= k <= -5 and 8 <= j <= 10, "vitre"); d.peint(lambda i, j, k: i <= 3 and k == -5 and j == 11, "vitre"); d.peint(lambda i, j, k: i <= 4 and k == -8 and j == 7, "plastique")
    d.b(5, (8, 10), (-4, -1), None); d.b(5, (8, 9), -5, None); d.b(4, (8, 10), (-4, -1), "vitre"); d.b(4, (8, 9), -5, "vitre"); d.b(5, (8, 9), -5, "plastique")
    d.b(5, (5, 6), (-6, 10), "bande"); d.texte = (-5.1, 5.35, "LA POSTE"); d.b(5, 3, (-4, 3), "bande"); oiseau(d, 4, 5)
    # face avant : gros phares ronds, large sourire noir
    d.b((0, 4), (1, 3), -13, "plastique"); d.b(5, (1, 3), (-12, -10), "plastique"); d.b((0, 2), 2, -13, "noir"); d.b((0, 1), 2, -13, "blanc"); d.c[-2, 2, -13] = "bleu"
    d.b((0, 2), 4, -12, "noir"); d.b(0, 4, -12, "chrome"); d.b((3, 4), (4, 5), -12, "verre"); d.b(3, 4, -12, "G_phare"); d.b((3, 4), 6, -11, "verre"); d.b(5, 5, (-11, -10), "verre"); d.b(5, 4, (-11, -10), "G_cli")
    d.b((0, 1), 6, (-10, -10), "disque")
    # arrière bombé
    d.b((1, 3), (7, 9), 11, "vitre"); d.b(0, (5, 9), 11, "poste2"); d.b(1, 6, 11, "plastique"); d.b(5, (5, 9), 10, "G_feu"); d.b(5, 7, 10, "G_cli"); d.b(4, (5, 7), 11, "G_feu"); d.b((0, 4), (1, 2), 12, "plastique"); d.b((0, 4), (1, 2), 11, "plastique"); d.b(5, (1, 3), (10, 11), "plastique"); d.b((0, 1), 4, 11, "blanc")
    d.passages("plastique")
    d.b(0, 12, -2, "noir")
    return d


# ───────────────────────────── La BMW 320 Cd de l'auteur (2003) ─────────────────────────────

def bmw(t, sport):
    """Coupé trois volumes ; t : teinte de la peinture ; sport : pare-chocs et jantes de la photo grise"""
    T, L = (t + "1",) * 4 + (t + "2",), t + "3"  # L : la même, dans l'ombre (joints, baguettes)
    d = D((-9, 5, "etoile" if sport else "sept"), (8, 5, "etoile" if sport else "sept"))
    f = d.fin
    # trois volumes : capot long, ceinture droite, malle haute ; nez et coins arrondis
    d.corps({-14: 4, -13: 5, 15: 0}, 5, T); d.b((0, 4), 6, (9, 14), T); d.b(5, (1, 6), (-14, -14), None); d.b(5, (1, 6), 14, None); d.b(5, 5, (-13, -12), None)
    # habitacle : tout en vitres, puis montants et toit
    for j, k0, k1 in ((6, -6, 9), (7, -5, 7), (8, -3, 6)): d.b((0, 4), j, (k0, k1), "vitre")
    d.b((0, 4), 9, (-1, 4), T); d.b((0, 3), 9, (-2, 5), T)
    d.b(4, 6, (-6, -5), T); d.b(4, 7, (-5, -4), T); d.b(4, 8, (-3, -2), T)
    d.b(4, 8, (5, 6), T); d.b(4, 7, (6, 7), T); d.b(4, 6, (7, 9), T)
    f(5, 5.04, 6, 9, 1.75, 2.1, "noir"); f(5, 5.05, 5.98, 6.12, -4.4, 7, "noir")
    # flancs : baguette, joints de porte, poignée, répétiteur, rétroviseur
    f(6, 6.06, 3.0, 3.3, -5.9, 5.0, L)
    for z in (-4.6, 2.5): f(6, 6.02, 1.7, 6, z, z + 0.1, "noir")
    f(6, 6.02, 1.7, 1.8, -4.6, 2.6, "noir"); f(6, 6.14, 4.85, 5.1, 0.9, 2.1, L); f(6, 6.05, 4.3, 4.55, -6.0, -5.4, "G_cli")
    f(5.0, 5.95, 6.05, 6.85, -4.3, -3.6, t + "1"); f(5.1, 5.85, 6.15, 6.75, -3.6, -3.55, "vitre2")
    # face avant : double haricot, doubles phares ronds sous verre, plaque
    cadre = "noir" if sport else "argent"
    f(0.12, 1.55, 3.35, 4.75, -14.12, -14, cadre); f(0.27, 1.40, 3.5, 4.6, -14.15, -14, "noir")
    if not sport:
        for x in (0.5, 0.8, 1.1): f(x, x + 0.07, 3.5, 4.6, -14.18, -14, "argent")
    f(2.0, 5.0, 3.85, 4.85, -14.06, -14, "plastique"); d.b(5, 4, -13, "verre")
    for x in (2.55, 3.85):
        f(x - 0.42, x + 0.42, 3.93, 4.77, -14.12, -14, "verre"); f(x - 0.27, x + 0.27, 4.08, 4.62, -14.16, -14, "G_phare")
    f(4.45, 5.0, 4.4, 4.85, -14.14, -14, "G_cli"); f(6, 6.05, 4.4, 4.85, -13, -12.3, "G_cli")
    f(0, 5.0, 2.95, 3.03, -14.03, -14, "noir")
    if sport:
        f(0, 2.9, 1.05, 1.85, -14.05, -14, "noir"); f(3.4, 4.7, 1.25, 2.1, -14.05, -14, "noir"); f(3.8, 4.3, 1.4, 1.9, -14.1, -14, "verre")
        f(3.2, 5.0, 0.8, 1.0, -14.35, -13, t + "1"); f(5.9, 6.15, 0.75, 1.25, -5.8, 4.9, t + "1")
    else:
        f(0, 2.6, 1.2, 1.75, -14.05, -14, "noir"); f(3.5, 4.4, 1.3, 1.95, -14.05, -14, "noir"); f(3.7, 4.2, 1.4, 1.85, -14.1, -14, "verre")
        f(0, 5.0, 2.45, 2.7, -14.1, -14, L)
    f(0, 1.6, 2.0, 2.65, -14.16, -14, "blanc"); f(1.35, 1.6, 2.0, 2.65, -14.18, -14, "bleu", True)
    # capot : deux nervures ; joints de la malle et du capot
    f(2.6, 2.75, 6, 6.05, -13, -6.2, L); f(0, 4.9, 5.98, 6.03, -13.05, -12.95, "noir")
    # arrière : feux qui tournent sur l'aile, bande claire, plaque, réflecteurs, sortie double à gauche
    d.b((3, 4), (4, 5), 14, "G_feu"); d.b(5, (4, 5), 13, "G_feu")
    f(3.6, 5.0, 4.95, 5.4, 15, 15.07, "verre"); f(6, 6.06, 4.95, 5.4, 13, 14, "verre"); f(3.0, 3.6, 4.1, 4.6, 15, 15.07, "blanc")
    f(0, 2.95, 4.2, 5.2, 15, 15.02, L); f(0, 1.75, 4.3, 5.05, 15, 15.1, "blanc"); f(-1.75, -1.5, 4.3, 5.05, 15, 15.12, "bleu", True)
    f(0, 5.0, 3.85, 3.93, 15, 15.03, "noir"); f(0, 5.0, 3.0, 3.25, 15, 15.12, L); f(3.3, 4.5, 1.9, 2.15, 15, 15.06, "G_feu")
    f(0, 4.6, 7.0, 7.35 if sport else 7.12, 14.3, 15.05, t + "1")
    for x in (-3.9, -3.1): f(x, x + 0.6, 0.75, 1.3, 13.5, 15.25, "chrome", True); f(x + .12, x + .48, 0.87, 1.18, 15.2, 15.28, "noir", True)
    if sport: f(0, 3.0, 1.0, 1.5, 15, 15.05, "noir")
    d.passages()
    return d


def bmw_a():
    """Gris-bleu, comme sur la photo de dos : baguettes, calandre chromée, jantes à sept branches"""
    return bmw("gb", False)


def bmw_b():
    """Gris argent, comme sur la photo de face : pare-chocs sport, calandre noire, jantes à branches doubles"""
    return bmw("ag", True)


TOUT = {n: f for n, f in globals().items() if n[-2:] in ("_a", "_b", "_c", "_d", "_e") and callable(f)}
FACES = [((1, 0, 0), ((1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1))), ((-1, 0, 0), ((0, 0, 1), (0, 1, 1), (0, 1, 0), (0, 0, 0))),
         ((0, 1, 0), ((0, 1, 0), (0, 1, 1), (1, 1, 1), (1, 1, 0))), ((0, -1, 0), ((0, 0, 1), (0, 0, 0), (1, 0, 0), (1, 0, 1))),
         ((0, 0, 1), ((1, 0, 1), (1, 1, 1), (0, 1, 1), (0, 0, 1))), ((0, 0, -1), ((0, 0, 0), (0, 1, 0), (1, 1, 0), (1, 0, 0)))]


LETTRES = {"L": "100100100100111", "A": "111101111101101", " ": "0" * 15, "P": "111101111100100", "O": "111101101101111", "S": "111100111001111", "T": "111010010010010", "E": "111100111100111"}


def lettres(texte, c=0.041):
    """le mot en petits carrés, à l'endroit sur les deux flancs (repère de Blender)"""
    k0, j0, mot = texte; f = []; fin = (4 * len(mot) - 1) * c
    for n, l in enumerate(mot):
        for e, v in enumerate(LETTRES[l]):
            if v == "0": continue
            a, h = (4 * n + e % 3) * c, j0 * V + (4 - e // 3) * c
            for s in (-1, 1):
                z = k0 * V + (a if s < 0 else fin - a - c)
                f.append(([(s * 0.905, -y, x) for y, x in ((z, h), (z + c, h), (z + c, h + c), (z, h + c))], "blanc"))
    return f


def matieres():
    """matières de Blender, faites à la demande"""
    import bpy
    mats = {}

    def mat(c):
        if c not in mats:
            m = mats[c] = bpy.data.materials.new(c); m.use_nodes = True
            b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED"); b.inputs["Base Color"].default_value = (*C[c], 1)
            metal = c in ("chrome", "inox", "inox2") or c[:2] in ("gb", "ag")
            b.inputs["Roughness"].default_value = 0.25 if "vitre" in c or c in ("chrome", "alu", "inox", "inox2") else 0.38 if metal else 0.5
            b.inputs["Metallic"].default_value = 0.55 if c in ("chrome", "inox", "inox2") else 0.25 if metal else 0.0
            if c[:2] == "G_": b.inputs["Emission Color"].default_value = (*C[c], 1); b.inputs["Emission Strength"].default_value = 0.8 if c == "G_phare" else 1.2
        return mats[c]
    return mat


def objet(nom, faces, mat):
    """faces : (points, couleur)"""
    import bpy
    me = bpy.data.meshes.new(nom); cols = sorted({c for _, c in faces}); pts = [p for f, _ in faces for p in f]
    me.from_pydata(pts, [], [tuple(range(4 * n, 4 * n + 4)) for n in range(len(faces))])
    for c in cols: me.materials.append(mat(c))
    for p, (_, c) in zip(me.polygons, faces): p.material_index = cols.index(c)
    o = bpy.data.objects.new(nom, me); bpy.context.scene.collection.objects.link(o); return o


def pose(d, nom, mat):
    """le véhicule entier (Blender : avant vers +y, haut vers +z) ; rend ses objets"""
    import bpy
    objs = []
    faces = [([((i + a) * V, -(k + e) * V, (j + b) * V) for a, b, e in q], c) for (i, j, k), c in d.c.items() for n, q in FACES if (i + n[0], j + n[1], k + n[2]) not in d.c]
    for cases, (y0, z0), angle, glisse in d.mobiles:
        assert not set(cases) & set(d.c), nom + " : une pièce mobile traverse la caisse"
        assert angle or (min(k for _, _, k in cases) >= -15 and max(j for _, j, _ in cases) < 13), nom
        s, co_ = math.sin(math.radians(angle)), math.cos(math.radians(angle))
        for (i, j, k), c in cases.items():
            for n, q in FACES:
                if (i + n[0], j + n[1], k + n[2]) in cases: continue
                pts = []
                for a, b, e in q:
                    y, z = j + b - y0, k + e - glisse - z0
                    pts.append(((i + a) * V, -(z0 + z * co_ + y * s) * V, (y0 + y * co_ - z * s) * V))
                faces.append((pts, c))
    for x0, x1, y0, y1, z0, z1, c in d.fins:
        faces += [([((x1 if a else x0) * V, -(z1 if e else z0) * V, (y1 if b else y0) * V) for a, b, e in q], c) for _, q in FACES]
    if d.texte: faces += lettres(d.texte)
    objs.append(objet(nom, faces, mat))
    for z, n, moyeu, large in d.roues:
        r = n * V / 2
        for s in (-1, 1):
            def rond(rr, e, x, c, nb):
                bpy.ops.mesh.primitive_cylinder_add(vertices=nb, radius=rr, depth=e, location=(s * x, -z * V, r), rotation=(0, math.pi / 2, 0))
                o = bpy.context.object; o.data.materials.append(mat(c)); objs.append(o)
            rond(r, large * V, 0.9 - large * V / 2 - 0.005, "noir", 22)
            if moyeu not in ("sept", "etoile"):
                rond(r * 0.56, large * V + 0.02, 0.9 - large * V / 2 - 0.005, moyeu, 8); continue
            # jante à branches : cercle, fond sombre, branches, moyeu
            rond(r * 0.76, 0.02, 0.898, "alu", 24); rond(r * 0.67, 0.02, 0.902, "plastique", 24); rond(r * 0.20, 0.02, 0.912, "alu", 12)
            nb, large_b, ecart = (7, 0.062, 0.0) if moyeu == "sept" else (5, 0.030, 0.034)
            for m in range(nb):
                for cote in ((0,) if not ecart else (-1, 1)):
                    a = math.tau * m / nb + 0.3
                    q = []
                    for u, v in ((0.0, -1), (r * 0.70, -1), (r * 0.70, 1), (0.0, 1)):
                        w = v * large_b / 2 + cote * ecart * (0.7 + u / r)
                        q.append((s * 0.916, -z * V + u * math.cos(a) - w * math.sin(a), r + u * math.sin(a) + w * math.cos(a)))
                    objs.append(objet("branche", [(q, "alu"), (q[::-1], "alu")], mat))
    return objs


def images(dossier, noms):
    import bpy
    from mathutils import Vector
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    try: sc.render.engine = "BLENDER_EEVEE"
    except TypeError: sc.render.engine = "BLENDER_EEVEE_NEXT"
    mat = matieres()
    m = bpy.data.materials.new("sol"); m.use_nodes = True
    next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED").inputs["Base Color"].default_value = (0.36, 0.39, 0.42, 1)
    bpy.ops.mesh.primitive_plane_add(size=400); bpy.context.object.data.materials.append(m)
    l = bpy.data.lights.new("s", "SUN"); l.energy = 2.1; l.angle = 0.05; so = bpy.data.objects.new("s", l); sc.collection.objects.link(so)
    w = bpy.data.worlds.new("w"); sc.world = w; w.use_nodes = True
    f = next(n for n in w.node_tree.nodes if n.type == "BACKGROUND"); f.inputs[0].default_value = (0.75, 0.82, 0.92, 1); f.inputs[1].default_value = 0.55
    sc.view_settings.view_transform = "Standard"
    cam = bpy.data.cameras.new("c"); co = bpy.data.objects.new("c", cam); sc.collection.objects.link(co); sc.camera = co; cam.lens = 62
    sc.render.resolution_x, sc.render.resolution_y = 720, 500
    for nom in noms:
        d = TOUT[nom]()
        ks = [p[2] for p in d.c]; js = [p[1] for p in d.c]; xs = [p[0] for p in d.c]
        print(f"GABARIT {nom} : {max(xs) - min(xs) + 1} x {max(ks) - min(ks) + 1} x {max(js) + 1} cases, {len(d.c)} voxels")
        assert max(xs) - min(xs) < 12 and max(ks) - min(ks) < 31 and max(js) < 13, nom
        objs = pose(d, nom, mat)
        for vue, a in (("av", -38), ("co", -66), ("ar", 142), ("fa", -14), ("do", 164)):
            t = math.radians(a); cible = Vector((0, 0, 0.82 + (d.recul - 1) * 2.4))
            co.location = cible + Vector((math.sin(t) * 9.2, math.cos(t) * 9.2, 1.5 if vue in ("fa", "do") else 3.6)) * d.recul; co.rotation_euler = (cible - co.location).to_track_quat("-Z", "Y").to_euler()
            cam.lens = 88 if vue in ("fa", "do") else 62
            so.rotation_euler = (math.radians(44), 0, math.radians(180 - a - 42))
            sc.render.filepath = f"{dossier}/{nom}_{vue}.png"; bpy.ops.render.render(write_still=True)
        for o in objs: bpy.data.objects.remove(o)


if __name__ == "__main__":
    args = sys.argv[sys.argv.index("--") + 1:]
    images(args[0], args[1:] or list(TOUT))

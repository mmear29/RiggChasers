"""Icônes des objets, en trois styles : autocollant, pixels, pictogramme.

Lancer : python outils/icones_objets.py           (images du HUD : assets/textures/objets/*.png)
         python outils/icones_objets.py dossier   (en plus, un SVG par icône et par style)

Ajouter un objet = ajouter son nom dans COULEURS, puis son dessin dans le style choisi :
- AUTOCOLLANT : liste de (tracé, couleur), dans une case de 64 x 64, du fond vers le dessus.
- PIXELS : des lignes de lettres, une lettre par pixel (voir PALETTE), « . » pour le vide.
- PICTO : (tracé blanc, tracé découpé dans la couleur de la tuile), dans une case de 64 x 64.
Les contours, la tuile et la taille sont ajoutés par le code : ils sont donc toujours les mêmes.
"""
import os
import struct
import sys
import zlib

MARINE = "#14264A"
# couleur, nuance foncée, nuance claire
COULEURS = {
    "booster": ("#2E8BFF", "#1A5FD0", "#8CC4FF"),
    "huile": ("#3C3550", "#221C30", "#A98BFF"),
    "huile_collante": ("#A052FF", "#6A25C4", "#D3ABFF"),
    "huile_multicolore": ("#FF4FA8", "#C04BFF", "#FFFFFF"),
    "roquette": ("#FF3347", "#C4142B", "#FF8C97"),
    "mine": ("#FF9418", "#CC6400", "#FFC57A"),
    "bouclier": ("#12C9B4", "#078C82", "#86F2E4"),
    "fumee": ("#8496B2", "#5C6D8A", "#D5DEEC"),
    "balle": ("#FFFFFF", "#C3CEDD", "#FFFFFF"),
    "fleau": ("#8A96AC", "#525E76", "#DCE4F0"),
    "baril": ("#E8262B", "#A81420", "#FF7A74"),
    "patate": ("#C98F4C", "#96622C", "#EFC07C"),
    # outils du Garage
    "pistolet": ("#FF3347", "#C4142B", "#FF8C97"),
    "pipette": ("#2E8BFF", "#1A5FD0", "#8CC4FF"),
    "annuler": ("#FFFFFF", "#C3CEDD", "#FFFFFF"),
    "retablir": ("#FFFFFF", "#C3CEDD", "#FFFFFF"),
    # exemples d'objets futurs
    "aimant": ("#FF4FA8", "#C41F75", "#FFA6D3"),
    "eclair": ("#FFCB1F", "#D99400", "#FFE88A"),
}
B, G, D, J, O = "#FFFFFF", "#C3CEDD", "#3B4660", "#FFD83D", "#FF8A1F"

AUTOCOLLANT = {
    "booster": (14, [
        ("M20 26 C20 18 26 17 26 12 H38 C38 17 44 18 44 26 V54 Q44 59 39 59 H25 Q20 59 20 54Z", "1"),
        ("M37 12 H38 C38 17 44 18 44 26 V54 Q44 59 39 59 H35 Q39 57 39 52 V27 C39 20 37 18 37 12Z", "2"),
        ("M24 4 H40 V12 H24Z", G),
        ("M35 23 L23 41 H30 L27 54 L41 35 H33.500 L37 23Z", J)]),
    "huile": (0, [
        ("M7 52 C1 43 15 39 23 43 C32 37 44 39 48 43 C61 39 65 50 57 54 C53 62 41 58 32 60 C19 63 8 62 7 52Z", "2"),
        ("M32 2 C38 14 47 21 47 32 A15 15 0 0 1 17 32 C17 21 26 14 32 2Z", "1"),
        ("M23 29 C22 36 26 40 31 41 C26 43 20 39 20 32 C20 28 23 24 25 21 C25 24 23 26 23 29Z", "3")]),
    "roquette": (42, [
        ("M24 47 H40 L36 57 L32 66 L28 57Z", J), ("M28 47 H36 L32 58Z", O),
        ("M22 30 L9 45 V54 L23 47Z M42 30 L55 45 V54 L41 47Z", "2"),
        ("M32 -2 C43 9 45 26 42 49 H22 C19 26 21 9 32 -2Z", B),
        ("M36 3 C44 14 45 30 42 49 H36 C39 30 39 14 36 3Z", G),
        ("M32 -2 C38 4 41.500 11 43 19 H21 C22.500 11 26 4 32 -2Z", "1"),
        ("M32 23 A6 6 0 0 1 32 35 A6 6 0 0 1 32 23Z", "#2E8BFF")]),
    "mine": (0, [
        ("M29 1 H35 V12 H29Z M9 9 L14 5 L22 15 L17 19Z M55 9 L50 5 L42 15 L47 19Z", "1"),
        ("M4 41 C4 32 16 28 32 28 C48 28 60 32 60 41 V48 C60 56 47 61 32 61 C17 61 4 56 4 48Z", D),
        ("M4 41 C4 32 16 28 32 28 C48 28 60 32 60 41 C60 49 47 53 32 53 C17 53 4 49 4 41Z", "#8492AD"),
        ("M20 37 V28 C20 21 44 21 44 28 V37 C44 44 20 44 20 37Z", "#C4142B"),
        ("M20 28 C20 21 44 21 44 28 C44 35 20 35 20 28Z", "#FF4557")]),
    "bouclier": (0, [
        ("M32 3 L57 11 V30 C57 46 46 56 32 62 C18 56 7 46 7 30 V11Z", B),
        ("M32 9 L51 15 V30 C51 43 43 51 32 56 C21 51 13 43 13 30 V15Z", "1"),
        ("M32 9 L51 15 V30 C51 43 43 51 32 56Z", "2"),
        ("M32 18 L35.800 27 L45 27.700 L38 34 L40.200 43 L32 38 L23.800 43 L26 34 L19 27.700 L28.200 27Z", B)]),
    "fumee": (0, [
        ("M20 25 A9 9 0 0 1 19 8 A11 11 0 0 1 37 4 A11 11 0 0 1 55 10 A10 10 0 0 1 57 29 A10 10 0 0 1 43 36 L36 25Z", "3"),
        ("M36 25 C44 27 53 25 60 17 A10 10 0 0 1 57 29 A10 10 0 0 1 43 36 L36 25Z", "#9FB0C9"),
        ("M15 23 H33 V30 H15Z", D),
        ("M10 30 H38 V56 Q38 62 32 62 H16 Q10 62 10 56Z", "#6FA557"), ("M31 30 H38 V56 Q38 62 32 62 H27 Q31 61 31 56Z", "#47753A"),
        ("M10 39 H38 V48 H10Z", J)]),
    "aimant": (28, [
        ("M8 6 H25 V33 A7 7 0 0 0 39 33 V6 H56 V33 A24 24 0 0 1 8 33Z", "1"),
        ("M47 6 H56 V33 A24 24 0 0 1 32 57 V50 A17 17 0 0 0 47 33Z", "2"),
        ("M8 6 H25 V18 H8Z M39 6 H56 V18 H39Z", B)]),
    "eclair": (0, [("M39 1 L10 36 H27 L20 63 L54 25 H36 L46 1Z", "1"), ("M39 1 H46 L36 25 H54 L48 31 H27Z", "3")]),
}

PALETTE = {"G": "#35D46A", "w": B, "g": G, "d": D, "D": "#66748F", "y": J, "o": O, "r": "#FF3347", "R": "#C4142B", "b": "#2E8BFF", "m": "#6FA557", "n": "#47753A"}
PIXELS = {
    "booster": ["....gg....", "...gggg...", "....gg....", "..311112..", ".31111112.", ".311yy112.", ".31yy1112.", ".3yyyyy12.", ".311yy112.", ".31yy1112.", ".31111112.", ".31111112.", "..111122.."],
    "huile": [".....11.....", ".....11.....", "....3112....", "....3112....", "...311112...", "..31111112..", "..31111112..", ".3w11111112.", ".3w11111112.", ".3ww1111122.", "..3w111122..", "...111222..."],
    "huile_collante": [".....11.....", ".....11.....", "....3112....", "...311112...", "..31111112..", ".3w11111112.", ".3ww1111122.", "..3w111122..", "..11222211..", "..1.1.22.2..", "..1...2..2..", "......2....."],
    "huile_multicolore": [".....rr.....", ".....rr.....", "....rroo....", "....rooo....", "...rooyyy...", "..rooyyyyG..", "..ooyyyGGG..", ".owwyyGGGbb.", ".ywwyGGGbbb.", ".ywwGGbbb22.", "..yGGbbb22..", "...Gbbb22..."],
    "roquette": ["....rr....", "...rrrR...", "..rrrrRR..", "..wwwwgg..", "..wbbbgg..", "..wbbbgg..", "..wwwwgg..", "..wwwwgg..", ".rwwwwggR.", "rrwwwwggRR", "rr.gggg.RR", "r..yooy..R", "....yy...."],
    "mine": ["....rrrrrr....", "...rwwrrrrR...", "...rrrrrrRR...", ".DDDRRRRRRDDD.", "DggggggggggDDD", "DDggggggggDDDd", "yyddyyddyyddyy", "yddyyddyyddyyd", ".dddddddddddd.", "...dddddddd..."],
    "bouclier": ["wwwwwwwwwwww", "w3331112222w", "w3311ww1222w", "w3311ww1222w", "w31wwwwww22w", "w31wwwwww22w", "w3311ww1222w", "w3311ww1222w", ".w33111222w.", "..w311122w..", "...w3122w...", "....wwww...."],
    "fumee": ["......wwww....", "....wwwwwwww..", "...wwwwwwwwwww", "...wwwwwwwwwwg", "...wwwwwwwwwwg", "...gwwwwwwwwgg", ".www.gwwwwggD.", "wwwwwg.gggD...", "wwwwwg........", "gwwwgg..www...", ".gggD..wwwwg..", ".......gwwgg..", "........ggD..."],
    "balle": ["....wwwww....", "..wwwdddwww..", ".wwwwdddwwww.", ".wwwwwdwwwwg.", "ddwwwwwwwwwdd", "dddwwdddwwddd", "ddwwdddddwwdd", "wwwwdddddwwgg", "wwwwwdddwwwgg", ".wwwwwwwwwgg.", ".wddwwwwwddg.", "..dddwwwddd..", "....wgggg...."],
    "fleau": ["......w.....g", "..w...1..w.gg", "...1.111.1gg.", "....11111g...", "...3111112...", "..133111122..", "w.1311111122w", "..111111122..", "...11111122..", "....111222...", "...2.122.2...", "..w...2...w..", "......w......"],
    "baril": ["...ggggg....", "..gdddggg...", ".ggggggggg..", ".331111122..", ".311111122..", ".ggggggggg..", ".ddyyddyyd..", ".dyyddyydd..", ".yyddyyddy..", ".ggggggggg..", ".331111122..", ".311111122..", "..ggggggg..."],
    "patate": ["......oy....", ".....yy.o...", ".....d......", "...33111....", "..3311111...", ".331111221..", ".3111111111.", ".3112111111.", ".1111111122.", ".1111121122.", "..11111122..", "...1122222..", ".....222...."],
    "pistolet": ["......dDd.....", ".....33111....", ".....31112....", ".....11122....", "......ggg.....", "1..gwwwwwwgg..", ".1ggwggggggDD.", "1.1gggggggDDD.", ".1....d.gDDd..", "1.....d.gDDd..", ".......dgDDd..", "........gDDd..", "........dddd.."],
    "pipette": ["........ddd.", ".......dDddd", "....dd.ddddd", ".....dddddd.", "....wwddd...", "...wwwgddd..", "..w31gg.dd..", ".w311g......", ".w11g.......", "w11g........", "1gg.........", "1..........."],
    "annuler": ["...w........", "..ww........", ".wwwwwww....", "wwwwwwwwww..", ".wwwwwwwwww.", "..ww...gwwww", "...w.....www", "..........ww", ".........www", "........wwwg", "....gwwwwwg.", "....gwwwgg.."],
    "retablir": ["........w...", "........ww..", "....wwwwwww.", "..wwwwwwwwww", ".wwwwwwwwww.", "wwwwg...ww..", "www.....w...", "ww..........", "www.........", "gwww........", ".gwwwwwg....", "..ggwwwg...."],
    "aimant": ["www....www", "www....www", "www....www", "311....112", "311....112", "311....112", "3111..1112", "3111111122", ".31111122.", "..111122.."],
    "eclair": ["......3111", ".....3111.", "....3111..", "...3111...", "..31111111", ".31111112.", "....3112..", "...3112...", "..3112....", "..312.....", ".32......."],
}

PICTO = {
    "booster": ("M5 12 H20 L37 32 L20 52 H5 L22 32Z M29 12 H42 L59 32 L42 52 H29 L46 32Z", ""),
    "huile": ("M32 4 C40 19 52 27 52 41 A20 20 0 0 1 12 41 C12 27 24 19 32 4Z", "M20 39 C20 48 25 53 32 54 C31 57 16 54 16 41 C16 39 18 36 20 34Z"),
    "roquette": ("M32 0 C42 10 45 22 43 34 L56 47 V57 L41 50 H23 L8 57 V47 L21 34 C19 22 22 10 32 0Z M25 53 H39 L32 66Z", "M32 17 A6.500 6.500 0 0 1 32 30 A6.500 6.500 0 0 1 32 17Z"),
    "mine": ("M20 25 C20 16 44 16 44 25 V29 C54 30 61 35 61 42 V47 C61 55 48 60 32 60 C16 60 3 55 3 47 V42 C3 35 10 30 20 29Z M28 0 H36 V11 H28Z M7 10 L13 5 L20 14 L14 19Z M57 10 L51 5 L44 14 L50 19Z", "M20 32 C26 37 38 37 44 32 V36 C38 41 26 41 20 36Z"),
    "bouclier": ("M32 2 L57 10 V30 C57 46 46 56 32 63 C18 56 7 46 7 30 V10Z", "M27 18 H37 V27 H46 V37 H37 V46 H27 V37 H18 V27 H27Z"),
    "fumee": ("M16 56 A14 14 0 0 1 11 29 A15 15 0 0 1 24 13 A17 17 0 0 1 51 22 A13 13 0 0 1 61 37 A13 13 0 0 1 50 56Z", "M22 36 A8 8 0 0 1 36 32 L32 35 A4 4 0 0 0 26 37Z M38 46 A7 7 0 0 0 50 41 L46 40 A3.500 3.500 0 0 1 40 43Z"),
    "aimant": ("M7 7 H25 V33 A7 7 0 0 0 39 33 V7 H57 V33 A25 25 0 0 1 7 33Z", "M7 18 H25 V22 H7Z M39 18 H57 V22 H39Z"),
    "eclair": ("M39 1 L10 36 H27 L20 63 L54 25 H36 L46 1Z", ""),
}


def _teinte(nom, c):
    return COULEURS[nom][int(c) - 1] if c in "123" else c


def autocollant(nom):
    angle, formes = AUTOCOLLANT[nom]
    tout = " ".join(d for d, _ in formes)
    fond = "".join(f'<path d="{tout}" fill="{c}" stroke="{c}" stroke-width="{e}" stroke-linejoin="round"></path>' for c, e in ((MARINE, 13), (B, 7)))
    return f'<g transform="rotate({angle} 32 32) translate(4.5 4.5) scale(.86)">{fond}' + "".join(f'<path d="{d}" fill="{_teinte(nom, c)}"></path>' for d, c in formes) + "</g>"


def pixels(nom):
    grille = PIXELS[nom]
    h, l = len(grille), max(map(len, grille))
    plein = {(x, y): c for y, ligne in enumerate(grille) for x, c in enumerate(ligne) if c != "."}
    p = 4.0
    ox, oy = 32 - l * p / 2, 32 - h * p / 2
    bord = {(x + a, y + b) for x, y in plein for a in (-1, 0, 1) for b in (-1, 0, 1)} - set(plein)
    couleurs = {}
    for case in bord:
        couleurs.setdefault(MARINE, []).append(case)
    for case, c in plein.items():
        couleurs.setdefault(COULEURS[nom][int(c) - 1] if c in "123" else PALETTE[c], []).append(case)
    return "".join(f'<path shape-rendering="crispEdges" d="{"".join(f"M{ox + x * p:g} {oy + y * p:g}h{p + .1:g}v{p + .1:g}h{-p - .1:g}z" for x, y in sorted(cases))}" fill="{c}"></path>' for c, cases in couleurs.items())


def png(nom, fichier):
    """L'icône en pixels, contour compris, sur une image de 36 x 36 : 2 x 2 points par
    case (pour centrer aussi les dessins qui ont un nombre impair de cases)."""
    grille = PIXELS[nom]
    h, l = len(grille), max(map(len, grille))
    plein = {(x, y): c for y, ligne in enumerate(grille) for x, c in enumerate(ligne) if c != "."}
    bord = {(x + a, y + b) for x, y in plein for a in (-1, 0, 1) for b in (-1, 0, 1)}
    cases = {k: MARINE for k in bord}
    cases.update({k: COULEURS[nom][int(c) - 1] if c in "123" else PALETTE[c] for k, c in plein.items()})
    image = bytearray(36 * 36 * 4)
    for (x, y), c in cases.items():
        for dx in (0, 1):
            for dy in (0, 1):
                i = ((18 - h + y * 2 + dy) * 36 + 18 - l + x * 2 + dx) * 4
                image[i:i + 4] = bytes.fromhex(c[1:]) + b"\xff"
    lignes = b"".join(b"\0" + bytes(image[y * 144:(y + 1) * 144]) for y in range(36))
    bloc = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    with open(fichier, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + bloc(b"IHDR", struct.pack(">IIBBBBB", 36, 36, 8, 6, 0, 0, 0)) + bloc(b"IDAT", zlib.compress(lignes, 9)) + bloc(b"IEND", b""))


def picto(nom):
    base, fonce, clair = COULEURS[nom]
    blanc, coupe = PICTO[nom]
    tuile = "M12 1 H62 Q66 1 65 6 L58 58 Q57 63 52 63 H2 Q-2 63 -1 58 L6 6 Q7 1 12 1Z"
    angle = 38 if nom == "roquette" else 24 if nom == "aimant" else 0
    return (f'<path d="{tuile}" fill="{base}" stroke="{MARINE}" stroke-width="4"></path><path d="M3 34 H61 L58 58 Q57 63 52 63 H2 Q-2 63 -1 58Z" fill="{fonce}" opacity=".55"></path>'
            f'<g transform="rotate({angle} 32 32) translate(9 9) scale(.72)"><path d="{blanc}" fill="{B}" stroke="{MARINE}" stroke-width="5" paint-order="stroke" stroke-linejoin="round"></path><path d="{coupe}" fill="{fonce}"></path></g>')


STYLES = {"autocollant": autocollant, "pixels": pixels, "pictogramme": picto}

if __name__ == "__main__":
    images = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets", "textures", "objets")
    os.makedirs(images, exist_ok=True)
    for nom in PIXELS:
        png(nom, os.path.join(images, nom + ".png"))
    print(f"{len(PIXELS)} images dans assets/textures/objets")
    if len(sys.argv) > 1:
        for style, dessin in STYLES.items():
            os.makedirs(os.path.join(sys.argv[1], style), exist_ok=True)
            # (la balle et les outils du Garage ne sont dessinés qu'en pixels)
            for nom in (n for n in COULEURS if style == "pixels" or n in AUTOCOLLANT):
                with open(os.path.join(sys.argv[1], style, nom + ".svg"), "w", encoding="utf-8") as f:
                    f.write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="-4 -4 72 72" width="256" height="256">{dessin(nom)}</svg>')
        print(f"{len(STYLES) * len(COULEURS)} dessins dans {sys.argv[1]}")

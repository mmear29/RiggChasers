"""Survie 2 en chiffres : lit les parties mesurées par le banc
(BANC_EQUILIBRE, voir src/banc/equilibre.rs) et écrit ce que change chaque
modificateur, avec sa marge d'erreur.

    python outils/equilibre.py tirage dossier     effet de chaque modificateur
    python outils/equilibre.py libre dossier [premier palier, écart]
                                                  or, paliers, durée, achats

Il faut numpy : celui de Python dans Blender convient."""

import glob
import re
import sys
from collections import defaultdict

import numpy as np

sys.stdout.reconfigure(encoding="utf-8")
CAUSES = ["roquette", "mine", "fléau", "bélier", "choc"]
source = open("src/shop/perks.rs", encoding="utf-8").read()
NAMES = re.findall(r'^    p\("([^"]+)"', source, re.M)
FORCES = [1, 2, 2, 3, 4]
MODELS = 10
# (SHOP_TIER_FIRST et SHOP_TIER_STEP des parties mesurées)
FIRST, STEP = [float(v) for v in sys.argv[3:5]] if len(sys.argv) > 4 else [150.0, 75.0]


def games(folder):
    """Chaque partie : (circuit, lignes)"""
    for path in sorted(glob.glob(folder + "/*.txt")):
        lines = open(path, encoding="utf-8", errors="replace").read().splitlines()
        if any(l.startswith("EQ-FIN") for l in lines):
            name = re.split(r"[\\/]", path)[-1]
            yield name.rsplit("_", 1)[0], lines


def cars(lines):
    for l in lines:
        if l.startswith("EQ;"):
            v = l.split(";")
            yield dict(slot=int(v[2]), model=int(v[3]), taken=int(v[4], 16), time=float(v[5]), out=float(v[6]), kills=int(v[7]), deaths=int(v[8]),
                       dealt=[int(x) for x in v[9:14]], lost=int(v[14]), earned=float(v[15]), sold=float(v[16]), visits=int(v[17]), truck=float(v[18]), parked=float(v[19]), lives=int(v[20]))


def regress(x, y):
    """Effet de chaque colonne, et son erreur type (robuste)"""
    inv = np.linalg.pinv(x.T @ x)
    b = inv @ x.T @ y
    e = y - x @ b
    v = inv @ (x * e[:, None] ** 2).T @ x @ inv
    return b, np.sqrt(np.diag(v))


def draw(folder):
    rows, places = [], sorted({c for c, _ in games(folder)})
    n = 0
    for place, lines in games(folder):
        n += 1
        rows += [(place, c) for c in cars(lines)]
    minutes = np.array([c["time"] / 60 for _, c in rows])
    x = np.array([[1.0] + [c["taken"] >> k & 1 for k in range(50)] + [c["model"] == m for m in range(1, MODELS)] + [p == q for q in places[1:]] for p, c in rows], float)
    per = lambda f: np.array([f(c) for _, c in rows], float) / minutes
    out = {
        "éliminations": per(lambda c: c["kills"]), "morts": per(lambda c: c["deaths"]), "infligés": per(lambda c: sum(c["dealt"])), "perdus": per(lambda c: c["lost"]), "or": per(lambda c: c["earned"]),
        **{w: per(lambda c, k=k: c["dealt"][k]) for k, w in enumerate(CAUSES)},
    }
    print(f"{n} parties, {len(rows)} voitures, {minutes.sum():.0f} minutes de voiture")
    print("par minute et par voiture : " + ", ".join(f"{k} {v.mean():.2f}" for k, v in out.items()))
    res = {k: regress(x, v) for k, v in out.items()}
    # (sa branche : ce qu'on attend de lui)
    own = ["roquette", "mine", None, None, None, "bélier", "fléau", "or", "or", None]
    print(f"\n{'':22}{'force':>5}{'élim.':>13}{'morts':>13}{'infligés':>14}{'perdus':>14}{'or':>14}   {'son objet':>14}")
    for k, name in enumerate(NAMES):
        cells = []
        for w, d in (("éliminations", 0), ("morts", 0), ("infligés", 0), ("perdus", 0), ("or", 0), (own[k // 5], 0)):
            if w is None:
                cells.append(f"{'':14}")
                continue
            m, (b, s) = out[w].mean(), res[w]
            star = "*" if abs(b[k + 1]) > 2.6 * s[k + 1] else " "
            cells.append(f"{100 * b[k + 1] / m:+5.0f}% ±{100 * 2 * s[k + 1] / m:3.0f}{star} ")
        print(f"{k:2} {name:19}{FORCES[k % 5]:>5} " + "".join(cells))
    print("(écart en % de la moyenne, ± deux erreurs types ; * : presque sûrement pas le hasard)")


def tier_gold(n, first=FIRST, step=STEP):
    return first * n + step * n * (n - 1) / 2


def free(folder):
    end, by_time, taken, first = defaultdict(list), defaultdict(list), defaultdict(list), []
    winners, losers, bought = [], [], defaultdict(int)
    stay = []
    for place, lines in games(folder):
        over = "terminée" in next(l for l in lines if l.startswith("EQ-FIN"))
        all_ = list(cars(lines))
        end[place].append((all_[0]["time"], over))
        for l in lines:
            if l.startswith("EQ-OR"):
                _, t, g, rest = l.split(";")
                by_time[int(t)].append(([float(a.split(":")[1]) for a in g.split(",")], [int(v) for v in re.findall(r"\d+", rest)]))
            if l.startswith("EQ-PRIS"):
                v = l.split(";")
                bought[int(v[3])] += 1
                taken[(place, id(lines), v[2])].append(float(v[1]))
        best = max(all_, key=lambda c: (c["lives"], c["out"]))
        for c in all_:
            (winners if c is best else losers).append(c)
            stay.append(c["truck"] / max(c["out"], 1))
    for place, e in end.items():
        print(f"{place} : {len(e)} parties, durée " + " ".join(f"{t:.0f}{'' if o else '+'}" for t, o in e) + " s")
    print("\n  s     or gagné : moyenne, médiane, le plus riche | sans or | paliers | voxels au sol, en sac, mines, huiles")
    for t in sorted(by_time):
        gold = np.array(sum((g for g, _ in by_time[t]), []))
        rest = np.array([(r + [0, 0])[:4] for _, r in by_time[t]]).mean(0)
        tiers = [next(n for n in range(60) if tier_gold(n + 1) > g + 0.01) for g in gold]
        print(f"{t:4} {gold.mean():8.0f} {np.median(gold):8.0f} {np.mean([max(g) for g, _ in by_time[t]]):8.0f} {100 * (gold < 1).mean():9.0f} % {np.mean(tiers):8.1f} |" + " ".join(f"{v:6.0f}" for v in rest) + f"   ({len(by_time[t])} parties)")
    mean = lambda who, f: np.mean([f(c) for c in who])
    for label, who in (("gagnants", winners), ("autres", losers)):
        print(f"{label:9}: or {mean(who, lambda c: c['earned']):.0f}, modificateurs {mean(who, lambda c: bin(c['taken']).count('1')):.1f}, éliminations {mean(who, lambda c: c['kills']):.1f}, passages à la station {mean(who, lambda c: c['visits']):.1f}, sur le camion {mean(who, lambda c: c['truck']):.0f} s")
    print("pris le plus : " + ", ".join(f"{NAMES[k]} {n}" for k, n in sorted(bought.items(), key=lambda b: -b[1])[:12]))


{"tirage": draw, "libre": free}[sys.argv[1]](sys.argv[2])

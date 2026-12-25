"""Compare ce que voient l'hôte et le joueur d'une partie en réseau du banc.

python outils/compare_reseau.py hote.txt joueur.txt
(sorties du banc avec BANC_RESEAU=hote et BANC_RESEAU=joueur)
"""
import sys


def points(path):
    lines = open(path, encoding="utf-8", errors="replace")
    return [[float(v) for v in l.split()[1:]] for l in lines if l.startswith("POINT ")]


host, guest = points(sys.argv[1]), points(sys.argv[2])
print(f"{len(host)} points chez l'hôte, {len(guest)} chez le joueur")
gaps, balls, states, k = [], [], 0, 0
for g in guest:
    while k + 1 < len(host) and host[k + 1][0] <= g[0]:
        k += 1
    if k + 1 >= len(host) or host[k][0] > g[0]:
        continue
    a, b = host[k], host[k + 1]
    f = (g[0] - a[0]) / max(b[0] - a[0], 1e-6)
    at = lambda i: a[i] + (b[i] - a[i]) * f
    d = lambda i: ((at(i) - g[i]) ** 2 + (at(i + 1) - g[i + 1]) ** 2) ** 0.5
    gaps.append((d(1), g[0]))
    if a[6] == b[6] == g[6] == 1:
        balls.append(d(4))
    # balle, buts, porteur : identiques à l'une des deux images de l'hôte
    states += all(g[i] in (a[i], b[i]) for i in (6, 7, 8, 11, 12))
t0 = guest[0][0]
for name, v in (("camion", [x for x, t in gaps if t - t0 > 2]), ("balle libre", balls)):
    if v:
        v = sorted(v)
        print(f"{name} : écart moyen {sum(v) / len(v):.2f} m, 95 % sous {v[int(len(v) * 0.95)]:.2f} m, pire {v[-1]:.2f} m")
print("camion, écart à chaque seconde :", " ".join(f"{x:.1f}" for x, _ in gaps[::10]))
print(f"balle, buts, porteur et événement identiques : {100 * states / max(len(gaps), 1):.0f} % du temps")
print("fin : hôte", host[-1][7:12], "| joueur", guest[-1][7:12])

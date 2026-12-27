"""Allège le modèle de la station, sans changer ce qu'on voit.

    python outils/alleger_station.py [entrée.glb] [sortie.glb]

Le modèle sorti de Blender est fait de carrés de 25 cm. On retire ceux du
dessous (contre le sol, jamais vus) et on réunit en un seul rectangle les
carrés voisins de même couleur sur un même plan. À relancer après un nouvel
export de la station (sans effet sur un modèle déjà allégé).

Les lettres de l'enseigne restent en carrés : le jeu les repère une par une
pour les faire scintiller (`sign_faces`, src/world/station_lights.rs).
"""
import json
import struct
import sys
from collections import defaultdict

SRC = sys.argv[1] if len(sys.argv) > 1 else "assets/models/station_essence.glb"
DST = sys.argv[2] if len(sys.argv) > 2 else SRC
KIND = {5126: ("f", 4), 5123: ("H", 2), 5125: ("I", 4)}
SIZE = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}
UNDER = -0.2  # une face tournée vers le bas à cette hauteur est sous le sol

data = open(SRC, "rb").read()
n = struct.unpack("<I", data[12:16])[0]
doc = json.loads(data[20:20 + n])
raw = data[28 + n:]


def read(i):
    a = doc["accessors"][i]
    v = doc["bufferViews"][a["bufferView"]]
    t, b = KIND[a["componentType"]]
    c = SIZE[a["type"]]
    at = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    r = struct.unpack(f"<{a['count'] * c}{t}", raw[at:at + a["count"] * c * b])
    return [r[k:k + c] for k in range(0, len(r), c)]


def letter(lo, hi, color):
    """Même règle que `sign_faces`"""
    x, z = abs(lo[0] + hi[0]) / 2, abs(lo[2] + hi[2]) / 2
    out = (x > 7.26 and z < 5.0) or (5.26 < z < 5.6 and x < 7.0)
    return out and lo[1] >= 4.6 and hi[1] <= 6.6 and min(color[:3]) > 0.6 * 65535


def lighten(prim):
    pos, nor, col = (read(prim["attributes"][k]) for k in ("POSITION", "NORMAL", "COLOR_0"))
    planes, out = defaultdict(dict), []
    for i in range(0, len(pos), 4):
        q, m, c = pos[i:i + 4], tuple(round(v) for v in nor[i]), col[i]
        lo = [min(p[k] for p in q) for k in range(3)]
        hi = [max(p[k] for p in q) for k in range(3)]
        if m == (0, -1, 0) and hi[1] < UNDER:
            continue
        ax = [k for k in range(3) if m[k]]
        flat = len(ax) == 1 and hi[ax[0]] - lo[ax[0]] < 1e-4
        if not flat or letter(lo, hi, c):
            out.append((q, nor[i], c))
            continue
        u, w = [k for k in range(3) if k != ax[0]]
        r = lambda v: round(v * 2000)  # noqa: E731 (au demi-millimètre)
        planes[(m, ax[0], r(lo[ax[0]]), c)][(r(lo[u]), r(lo[w]), r(hi[u]), r(hi[w]))] = True
    for (m, ax, h, c), rects in planes.items():
        rects = list(rects)
        # bout à bout dans un sens puis dans l'autre, jusqu'à ne plus gagner
        while True:
            before = len(rects)
            for a, b, a2, b2 in ((0, 1, 2, 3), (1, 0, 3, 2)):
                rects.sort(key=lambda q: (q[b], q[b2], q[a]))
                done = []
                for q in rects:
                    p = done[-1] if done else None
                    if p and p[b] == q[b] and p[b2] == q[b2] and p[a2] == q[a]:
                        p = list(p)
                        p[a2] = q[a2]
                        done[-1] = tuple(p)
                    else:
                        done.append(q)
                rects = done
            if len(rects) == before:
                break
        u, w = [k for k in range(3) if k != ax]
        for q in rects:
            corners = []
            for s, t in ((0, 1), (2, 1), (2, 3), (0, 3)):
                p = [0.0] * 3
                p[ax], p[u], p[w] = h / 2000, q[s] / 2000, q[t] / 2000
                corners.append(tuple(p))
            out.append((corners, tuple(float(v) for v in m), c))
    return len(pos) // 4, out


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


blob, views, accs = bytearray(), [], []


def write(rows, comp, kind, target, extra=None):
    t, _ = KIND[comp]
    flat = [v for r in rows for v in r]
    while len(blob) % 4:
        blob.append(0)
    views.append({"buffer": 0, "byteOffset": len(blob), "byteLength": len(flat) * KIND[comp][1], "target": target})
    blob.extend(struct.pack(f"<{len(flat)}{t}", *flat))
    accs.append({"bufferView": len(views) - 1, "componentType": comp, "count": len(rows), "type": kind, **(extra or {})})
    return len(accs) - 1


for mesh in doc["meshes"]:
    for prim in mesh["primitives"]:
        before, quads = lighten(prim)
        P, N, C, I = [], [], [], []
        for q, m, c in quads:
            # face visible du côté de sa normale
            e, f = [q[1][k] - q[0][k] for k in range(3)], [q[2][k] - q[0][k] for k in range(3)]
            if sum(a * b for a, b in zip(cross(e, f), m)) < 0:
                q = q[::-1]
            k = len(P)
            P += q
            N += [m] * 4
            C += [c] * 4
            I += [(v,) for v in (k, k + 1, k + 2, k, k + 2, k + 3)]
        box = {"min": [min(p[k] for p in P) for k in range(3)], "max": [max(p[k] for p in P) for k in range(3)]}
        prim["attributes"] = {
            "POSITION": write(P, 5126, "VEC3", 34962, box),
            "NORMAL": write(N, 5126, "VEC3", 34962),
            "COLOR_0": write(C, 5123, "VEC4", 34962, {"normalized": True}),
        }
        prim["indices"] = write(I, 5125, "SCALAR", 34963)
        print(f"{doc['materials'][prim['material']]['name']} : {before} faces -> {len(quads)}")

for m in doc["materials"]:
    m["doubleSided"] = False
doc["bufferViews"], doc["accessors"] = views, accs
while len(blob) % 4:
    blob.append(0)
doc["buffers"] = [{"byteLength": len(blob)}]
text = json.dumps(doc, separators=(",", ":")).encode()
text += b" " * (-len(text) % 4)
with open(DST, "wb") as f:
    f.write(struct.pack("<4sII", b"glTF", 2, 28 + len(text) + len(blob)))
    f.write(struct.pack("<I4s", len(text), b"JSON") + text + struct.pack("<I4s", len(blob), b"BIN\0") + blob)
print(f"{len(data) // 1024} Ko -> {(28 + len(text) + len(blob)) // 1024} Ko")

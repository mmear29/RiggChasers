"""Réunit les quatre explosions vues d'en haut (outils/fumees.rs, « dessus »)
dans une seule planche, un quart chacune, et la compresse.

    python outils/volutes_dessus.py explosion.png gerbe.png chapelet.png couronne.png volutes_dessus.png

Il faut numpy (celui de Python dans Blender convient). Une planche de 8 x 8
images de 128 pixels par explosion : même côté que les autres planches une fois
réunies. L'ordre est celui de `SHEETS` (src/fx/volutes.rs).
"""
import os
import struct
import sys
import zlib

import numpy as np

sys.dont_write_bytecode = True
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import png_compresse


def lire(chemin):
    d = open(chemin, "rb").read()
    w, h = struct.unpack(">II", d[16:24])
    pos, brut = 8, b""
    while pos < len(d):
        n = struct.unpack(">I", d[pos:pos + 4])[0]
        if d[pos + 4:pos + 8] == b"IDAT":
            brut += d[pos + 8:pos + 8 + n]
        pos += 12 + n
    p = np.frombuffer(zlib.decompress(brut), np.uint8).reshape(h, w * 4 + 1)[:, 1:].reshape(h, w, 4).copy()
    # (vue d'en haut, la fumée s'étale jusqu'aux bords de la boîte : on
    # l'arrondit, sinon l'explosion finit en carré)
    t = w // 8
    a = (np.arange(t) + 0.5) / t - 0.5
    k = np.clip((0.5 - np.hypot(a[:, None], a[None, :])) / 0.10, 0, 1)
    p[..., 3] = (p[..., 3] * np.tile(k * k * (3 - 2 * k), (8, 8)) + 0.5).astype(np.uint8)
    return p


def main(*fichiers):
    a, b, c, d = map(lire, fichiers[:4])
    tout = np.vstack([np.hstack([a, b]), np.hstack([c, d])])
    h, w, _ = tout.shape
    lignes = np.hstack([np.zeros((h, 1), np.uint8), tout.reshape(h, w * 4)]).tobytes()
    morceau = lambda nom, x: struct.pack(">I", len(x)) + nom + x + struct.pack(">I", zlib.crc32(nom + x))
    with open(fichiers[4], "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + morceau(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)) + morceau(b"IDAT", zlib.compress(lignes, 1)) + morceau(b"IEND", b""))
    png_compresse.main(fichiers[4], fichiers[4])


if __name__ == "__main__":
    main(*sys.argv[1:6])

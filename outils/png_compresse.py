"""Compresse un PNG RVBA écrit sans compression par outils/fumees.rs.

    python outils/png_compresse.py entree.png sortie.png

Chaque ligne prend le filtre PNG (aucun, gauche, haut) qui se compresse le
mieux. Les pixels ne changent pas.
"""
import struct
import sys
import zlib


def main(src, dst):
    d = open(src, "rb").read()
    w, h = struct.unpack(">II", d[16:24])
    pos, raw = 8, b""
    while pos < len(d):
        n = struct.unpack(">I", d[pos:pos + 4])[0]
        if d[pos + 4:pos + 8] == b"IDAT":
            raw += d[pos + 8:pos + 8 + n]
        pos += 12 + n
    raw, s = zlib.decompress(raw), w * 4 + 1
    out, up = bytearray(), bytes(w * 4)
    for y in range(h):
        row = raw[y * s + 1:(y + 1) * s]
        left = bytes(4) + row[:-4]
        tries = [row, bytes((a - b) & 255 for a, b in zip(row, left)), bytes((a - b) & 255 for a, b in zip(row, up))]
        k = min(range(3), key=lambda i: sum(min(v, 256 - v) for v in tries[i]))
        out.append(k)
        out += tries[k]
        up = row

    def chunk(name, data):
        return struct.pack(">I", len(data)) + name + data + struct.pack(">I", zlib.crc32(name + data))

    head = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    open(dst, "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(bytes(out), 9)) + chunk(b"IEND", b""))


if __name__ == "__main__":
    main(*sys.argv[1:3])

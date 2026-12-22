// Dessine les ciels du jeu (panoramas à 360° en voxels) : un cube de 6 faces,
// empilées de haut en bas (+X -X +Y -Y +Z -Z), au format PPM.
//
//   gcc -O3 -march=native -ffast-math -fopenmp ciels.c -o ciels -lm
//   ./ciels jour|couchant|nuit taille sortie.ppm        (puis conversion en PNG)
//
// L'astre (soleil, lune) est peint plein « sud » (azimut 0) : le jeu tourne le
// ciel pour l'aligner sur la vraie direction de la lumière.
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef struct { float x, y, z; } V;
static inline V v(float x, float y, float z) { return (V){x, y, z}; }
static inline V add(V a, V b) { return v(a.x + b.x, a.y + b.y, a.z + b.z); }
static inline V mul(V a, float k) { return v(a.x * k, a.y * k, a.z * k); }
static inline float dot(V a, V b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
static inline V norm(V a) { return mul(a, 1.f / sqrtf(dot(a, a))); }
static inline V mix(V a, V b, float t) { return add(mul(a, 1 - t), mul(b, t)); }
static inline float cl(float x) { return x < 0 ? 0 : x > 1 ? 1 : x; }
static inline float ss(float a, float b, float x) { float t = cl((x - a) / (b - a)); return t * t * (3 - 2 * t); }
static V rgb(int h) { return v(((h >> 16) & 255) / 255.f, ((h >> 8) & 255) / 255.f, (h & 255) / 255.f); }
static inline uint32_t hsh(int x, int y, int z) {
    uint32_t h = (uint32_t)x * 374761393u + (uint32_t)y * 668265263u + (uint32_t)z * 2147483647u + 1013904223u;
    h = (h ^ (h >> 13)) * 1274126177u; h ^= h >> 16; h *= 2654435761u; return h ^ (h >> 15);
}
static inline float rnd(int x, int y, int z) { return (hsh(x, y, z) & 0xffffff) / 16777216.f; }
static float noise(float x, float y, float z) {
    int i = floorf(x), j = floorf(y), k = floorf(z);
    float a = x - i, b = y - j, c = z - k, s = 0;
    a = a * a * (3 - 2 * a); b = b * b * (3 - 2 * b); c = c * c * (3 - 2 * c);
    for (int n = 0; n < 8; n++)
        s += rnd(i + (n & 1), j + ((n >> 1) & 1), k + (n >> 2)) * ((n & 1) ? a : 1 - a) * ((n & 2) ? b : 1 - b) * ((n & 4) ? c : 1 - c);
    return s;
}
static float fbm(float x, float y, float z, int o) {
    float s = 0, a = .5f, t = 0;
    while (o--) { s += a * noise(x, y, z); t += a; a *= .5f; x = x * 2 + 17; y = y * 2 + 5; z = z * 2 + 31; }
    return s / t;
}

enum { JOUR, COUCHANT, NUIT };
static int sky;
static V sun;            // direction de l'astre
static float sun_el;     // sa hauteur (degrés)
#define DEG 0.017453293f

// ── nuages : grille de cubes ──
#define CN 420
#define CH 7
static unsigned char cloud[CH][CN][CN];
static float cbase, ccell;
// ── relief / ville : hauteur de chaque colonne ──
#define HN 520
static float hmap[HN][HN];
static int hid[HN][HN];
static float hcell, hmax;

static void build(void) {
    cbase = sky == JOUR ? 230 : sky == COUCHANT ? 260 : 330;
    ccell = sky == JOUR ? 17 : 20;
    for (int k = 0; k < CH; k++) for (int j = 0; j < CN; j++) for (int i = 0; i < CN; i++) {
        float x = i * ccell, z = j * ccell, d;
        if (sky == JOUR) {
            float big = fbm(x / 330, 3.3f, z / 330, 2);
            d = big * .72f + fbm(x / 95, k * .55f, z / 95, 3) * .5f - .69f - .035f * k * (k > 1) - (k == 0) * .01f;
            if (k > 5) d = -1;
        } else if (sky == COUCHANT) {   // bancs allongés
            float big = fbm(x / 900, 7.7f, z / 210, 2);
            d = big * .8f + fbm(x / 260, k * .8f, z / 70, 3) * .45f - .72f - .07f * k;
            if (k > 2) d = -1;
        } else {
            d = fbm(x / 420, 1.7f, z / 420, 2) * .75f + fbm(x / 120, k * .7f, z / 120, 3) * .5f - .755f - .06f * k;
            if (k > 2) d = -1;
        }
        cloud[k][j][i] = d > 0;
    }
    hcell = sky == NUIT ? 13 : sky == COUCHANT ? 14 : 20; hmax = 0;
    for (int j = 0; j < HN; j++) for (int i = 0; i < HN; i++) {
        float x = (i - HN / 2 + .5f) * hcell, z = (j - HN / 2 + .5f) * hcell, r = sqrtf(x * x + z * z), h = 0;
        int id = 0;
        if (sky == JOUR) {            // collines, puis montagnes enneigées
            float hills = fbm(x / 420, 0, z / 420, 4) * 260 - 100;
            h = fmaxf(0, hills) * .62f * ss(1000, 1700, r);
            // quelques massifs isolés : (azimut, distance, largeur, hauteur)
            static const float pk[13][4] = {{20, 3000, 620, 520}, {38, 3500, 800, 900}, {58, 3300, 560, 560}, {97, 3800, 620, 520}, {140, 3300, 700, 760}, {156, 3700, 900, 1080},
                {176, 3300, 600, 600}, {212, 3900, 700, 620}, {248, 3400, 640, 640}, {264, 3800, 880, 980}, {284, 3200, 540, 470}, {322, 3900, 700, 700}, {338, 3500, 520, 420}};
            for (int k = 0; k < 13; k++) {
                float A = pk[k][0] * DEG, q = 1 - hypotf(x - sinf(A) * pk[k][1], z - cosf(A) * pk[k][1]) / pk[k][2];
                if (q > 0) h = fmaxf(h, powf(q, 1.15f) * 1.45f * pk[k][3] * (.62f + .75f * fbm(x / 230, 3, z / 230, 4)));
            }
        } else if (sky == COUCHANT) { // plateaux façon canyon
            float n = fbm(x / 330 + 40, 2, z / 330 + 11, 4), t = fbm(x / 90, 9, z / 90, 2) * .05f;
            float a = ss(.50f, .535f, n + t) * 120 + ss(.585f, .61f, n + t) * 110 + ss(.66f, .68f, n + t) * 90;
            h = (a + fbm(x / 120, 5, z / 120, 3) * 34 - 6) * .52f * ss(760, 1000, r) * (1 - .72f * expf(-powf(atan2f(x, z) / .30f, 2)));
        } else {                      // ville : pâtés de maisons de 7 cases, rue d'1 case
            int bi = floorf(i / 7.f), bj = floorf(j / 7.f), li = i - bi * 7, lj = j - bj * 7;
            if (li < 6 && lj < 6 && r > 520 && r < 2700) {
                int split = rnd(bi, bj, 5) < .7f, q = split ? (li / 3) + 2 * (lj / 3) : 0;
                float az = atan2f(x, z);
                float down = powf(.5f + .5f * cosf(az - 2.5f), 3) + .8f * powf(.5f + .5f * cosf(az + 1.35f), 8);
                id = 1 + (hsh(bi, bj, 20 + q) & 0xffffff);
                float a = rnd(bi, bj, 40 + q);
                h = 14 + 48 * a + down * (40 + 480 * a * a * a) * ss(560, 1100, r);
                if (rnd(bi, bj, 60 + q) < .12f) h = 0;
                // étages en retrait sur les plus hautes tours
                if (h > 170 && split) { int e = li % 3 == 1 && lj % 3 == 1; h = e ? h : h * .82f; }
            }
        }
        h = h <= 0 ? 0 : ceilf(h / hcell) * hcell;
        hmap[j][i] = h; hid[j][i] = id; if (h > hmax) hmax = h;
    }
}

static V gradient(V d) {
    float e = asinf(d.y < -1 ? -1 : d.y > 1 ? 1 : d.y) / 1.5708f, a = dot(norm(v(d.x, 0, d.z + 1e-5f)), v(0, 0, 1));
    if (sky == JOUR) {
        V c = mix(rgb(0xc9ecfb), rgb(0x6fc0f2), ss(0, .22f, e));
        c = mix(c, rgb(0x2f8be0), ss(.15f, .62f, e));
        return mix(c, rgb(0x1f6fcb), ss(.5f, 1, e));
    }
    if (sky == COUCHANT) {
        float w = .5f + .5f * a; // vers le soleil
        V hor = mix(rgb(0xf08a7c), rgb(0xffd061), ss(.35f, 1, w));
        V low = mix(rgb(0xc85c93), rgb(0xff8a3d), ss(.3f, 1, w));
        V midc = mix(rgb(0x7a4aa0), rgb(0xe0567a), ss(.3f, 1, w));
        V c = mix(hor, low, ss(0, .13f, e)); c = mix(c, midc, ss(.10f, .33f, e));
        c = mix(c, rgb(0x553a96), ss(.28f, .6f, e)); return mix(c, rgb(0x2c2a72), ss(.55f, 1, e));
    }
    V c = mix(rgb(0x7a4a9c), rgb(0x3b3f8f), ss(0, .14f, e));
    c = mix(c, rgb(0x1c2563), ss(.10f, .42f, e)); return mix(c, rgb(0x0d1238), ss(.4f, 1, e));
}

// astre pixelisé : case (i, j) dans le plan face à lui
static int astre(V d, float radius_deg, int cells, float *pi, float *pj) {
    float c = dot(d, sun); if (c < .5f) return 0;
    V r = norm(v(sun.z, 0, -sun.x)), u = v(sun.y * r.z - 0 * sun.z, sun.z * r.x - sun.x * r.z, 0 - sun.y * r.x);
    if (u.y < 0) u = mul(u, -1);
    float s = tanf(radius_deg * DEG) / cells;
    float i = floorf(dot(d, r) / c / s) + .5f, j = floorf(dot(d, u) / c / s) + .5f;
    *pi = i / cells; *pj = j / cells;
    return i * i + j * j < cells * cells + .5f;
}

static V backdrop(V d) {
    V c = gradient(d);
    float g = acosf(fminf(1, dot(d, sun))) / DEG, i, j;
    if (sky == JOUR) {
        c = mix(c, v(1, 1, .93f), .55f * expf(-g / 7));
        if (astre(d, 6.2f, 8, &i, &j)) c = rgb(0xfff0a6);
        if (astre(d, 5.0f, 6, &i, &j)) c = rgb(0xfffbe6);
    } else if (sky == COUCHANT) {
        c = mix(c, rgb(0xffe08a), .75f * expf(-g / 13));
        if (astre(d, 10.f, 13, &i, &j)) c = mix(rgb(0xff7a4a), rgb(0xffe98c), ss(-1, .55f, j));
    } else {
        // voie lactée et étoiles carrées
        V n = norm(v(.55f, .5f, -.35f)); float band = expf(-powf(dot(d, n) / .2f, 2));
        float m = fbm(d.x * 5 + 9, d.y * 5, d.z * 5, 4);
        c = add(c, mul(rgb(0x6a62c0), band * ss(.42f, .75f, m) * .55f * ss(.05f, .3f, d.y)));
        c = mix(c, rgb(0x9fb4ff), .35f * expf(-g / 9));
        float ax = fabsf(d.x), ay = fabsf(d.y), az = fabsf(d.z), M = fmaxf(ax, fmaxf(ay, az));
        int f = ax == M ? (d.x > 0) : ay == M ? 2 + (d.y > 0) : 4 + (d.z > 0);
        float p = f < 2 ? d.y : d.x, q = f < 2 || f > 3 ? (f < 2 ? d.z : d.y) : d.z;
        for (int L = 0; L < 2; L++) {
            float G = L ? 24 : 48, x = p / M * G, y = q / M * G; int X = floorf(x), Y = floorf(y);
            float R = rnd(X, Y, 100 + f + 10 * L);
            if (R < (L ? .07f : .07f + .20f * band)) {
                float w = L ? .13f : .17f, ox = .2f + .6f * rnd(X, Y, 200 + f), oy = .2f + .6f * rnd(X, Y, 300 + f);
                float fx = fabsf(x - X - ox), fy = fabsf(y - Y - oy);
                int hit = L ? (fx < w * .45f && fy < w * 1.3f) || (fy < w * .45f && fx < w * 1.3f) : fx < w && fy < w;
                if (hit) {
                    float t = rnd(X, Y, 400 + f), b = (L ? 1 : .35f + .65f * rnd(X, Y, 500 + f)) * ss(.02f, .2f, d.y);
                    c = mix(c, t < .2f ? rgb(0xffd9a8) : t < .45f ? rgb(0xa9c8ff) : rgb(0xffffff), b);
                }
            }
        }
        if (astre(d, 7.5f, 11, &i, &j)) {
            c = rgb(0xf4f1dc);
            static const float cr[6][3] = {{-.35f, .3f, .24f}, {.3f, .45f, .16f}, {.2f, -.15f, .28f}, {-.45f, -.35f, .17f}, {.55f, .05f, .12f}, {-.05f, -.65f, .15f}};
            for (int k = 0; k < 6; k++) if (hypotf(i - cr[k][0], j - cr[k][1]) < cr[k][2]) c = rgb(0xd3cfbd);
            if (i * .8f - j * .6f > .72f) c = rgb(0xd9d5c4);
        }
    }
    return c;
}

// nuages par-dessus `c`
static V clouds(V d, V c) {
    if (d.y < .025f) return c;
    float t0 = cbase / d.y, t1 = (cbase + CH * ccell) / d.y;
    float x = d.x * t0 / ccell + CN / 2 + .137f, z = d.z * t0 / ccell + CN / 2 + .291f, y = 0;
    float dx = d.x, dy = d.y, dz = d.z;
    int i = floorf(x), j = floorf(z), k = 0, ax = 1;
    int si = dx > 0 ? 1 : -1, sj = dz > 0 ? 1 : -1;
    float ix = fabsf(1 / (dx + 1e-9f)), iy = 1 / dy, iz = fabsf(1 / (dz + 1e-9f));
    float tx = (dx > 0 ? i + 1 - x : x - i) * ix, ty = iy, tz = (dz > 0 ? j + 1 - z : z - j) * iz, t = 0; (void)y; (void)t1;
    while (k < CH && i >= 0 && j >= 0 && i < CN && j < CN) {
        if (cloud[k][j][i]) {
            V n = ax == 0 ? v(-si, 0, 0) : ax == 1 ? v(0, -1, 0) : v(0, 0, -sj);
            float dist = t0 + t * ccell, l = dot(n, sun), hk = k / 5.f, w = rnd(i, j, k) * .03f;
            // épaisseur au-dessus : le dessous des gros nuages est plus sombre
            int th = 0; for (int m = k; m < CH && cloud[m][j][i]; m++) th++;
            V col;
            if (sky == JOUR) {
                col = ax == 1 ? mix(rgb(0xe6f1fb), rgb(0xa9c4e2), cl((th - 1) / 4.f)) : mix(rgb(0xd3e3f4), rgb(0xffffff), cl(.45f + l * .8f + hk * .5f));
            } else if (sky == COUCHANT) {
                float to = .5f + .5f * dot(norm(v(d.x, 0, d.z)), v(0, 0, 1));
                V lit = mix(rgb(0xff9f8e), rgb(0xffd27a), to), sh = mix(rgb(0x8a5aa8), rgb(0xd2607c), to);
                col = ax == 1 ? mix(lit, sh, .25f + .2f * th) : mix(sh, lit, cl(.35f + l));
            } else col = ax == 1 ? rgb(0x39407f) : mix(rgb(0x2f3672), rgb(0x7d88cf), cl(.2f + l));
            col = add(col, v(w - .015f, w - .015f, w - .015f));
            float fade = expf(-powf(dist / (sky == JOUR ? 3300 : 4200), 2.f)) * ss(.025f, .07f, d.y);
            return mix(c, col, fade * (sky == NUIT ? .85f : 1));
        }
        if (tx < ty && tx < tz) { t = tx; tx += ix; i += si; ax = 0; }
        else if (ty < tz) { t = ty; ty += iy; k++; ax = 1; }
        else { t = tz; tz += iz; j += sj; ax = 2; }
    }
    return c;
}

static V land(V d, V back, int *hitp) {
    const float EYE = 3; *hitp = 0;
    float lim = HN / 2 * hcell;
    if (d.y > .45f) return back;
    float hl = sqrtf(d.x * d.x + d.z * d.z), ux = d.x / hl, uz = d.z / hl, sl = d.y / hl;
    float x = HN / 2 + .013f, z = HN / 2 + .017f;
    int i = x, j = z, si = ux > 0 ? 1 : -1, sj = uz > 0 ? 1 : -1, ax = 0;
    float ix = fabsf(1 / (ux + 1e-9f)), iz = fabsf(1 / (uz + 1e-9f));
    float tx = (ux > 0 ? i + 1 - x : x - i) * ix, tz = (uz > 0 ? j + 1 - z : z - j) * iz, t = 0;
    V hor = gradient(v(d.x, .012f, d.z));
    while (i >= 0 && j >= 0 && i < HN && j < HN) {
        float h = hmap[j][i], tn = fminf(tx, tz), y0 = EYE + sl * t * hcell, y1 = EYE + sl * tn * hcell;
        if (y0 > hmax && sl > 0) break;
        if (y0 < 0) break; // sol
        if (h > 0 && fminf(y0, y1) < h) {
            int top = y0 >= h; float y = top ? h : y0, r = top ? (h - EYE) / sl : t * hcell;
            if (y < 0) y = 0;
            V n = top ? v(0, 1, 0) : ax ? v(0, 0, -sj) : v(-si, 0, 0);
            float l = dot(n, sun), w = rnd(i, j, (int)(y / hcell - .01f)) - .5f; V c;
            if (sky == JOUR) {
                float lay = y / hcell;
                V g = top || h - y < hcell * .45f ? rgb(0x63b944) : rgb(0x55a13c);
                c = mix(g, rgb(0x8d8b86), ss(6, 9, lay + w * 3)); if (lay + w * 3 > 17) c = rgb(0xf6faff);
                c = mul(c, .72f + .34f * cl(l + .25f * (n.y > .5f)) + w * .07f);
                c = mix(hor, c, expf(-powf(r / 5200, 1.7f)) * .95f);
            } else if (sky == COUCHANT) {
                int s = (int)(y / hcell + .01f);
                V st[5] = {rgb(0xb5533c), rgb(0xd9713f), rgb(0xa3443f), rgb(0xe58a4a), rgb(0xc2603f)};
                c = st[(s * 7 + s / 3) % 5]; if (top) c = rgb(0xe08a50);
                c = mul(c, .62f + .62f * cl(l) + w * .08f); c = mix(c, rgb(0x6a3a80), .38f * (1 - cl(l * 2)));
                c = mix(hor, c, expf(-powf(r / 2700, 1.5f)) * .93f);
            } else {
                int id = hid[j][i]; float hx = (ax ? ux : uz) * r + (ax ? HN / 2 * hcell : HN / 2 * hcell);
                c = mix(rgb(0x1d2352), rgb(0x2c2f66), (id & 255) / 255.f); c = mul(c, .8f + .5f * cl(l) + (top ? .1f : 0));
                float P = hcell / 2, a = hx / P, b = y / P, fa = a - floorf(a), fb = b - floorf(b);
                float e = 0;
                if (!top && y > P && h - y > P * .8f && fa > .22f && fa < .8f && fb > .22f && fb < .78f
                    && rnd((int)a, (int)b, id & 0xffff) < .16f + .34f * ((id >> 8) & 255) / 255.f) {
                    float k = rnd(id, 7, 7); e = 1;
                    c = k < .62f ? rgb(0xffcf73) : k < .8f ? rgb(0xfff0cf) : k < .91f ? rgb(0x7fe3ff) : rgb(0xff7fc4);
                    c = mul(c, .75f + .25f * rnd((int)a, (int)b, 9));
                }
                // enseigne néon au sommet de quelques tours
                if (!top && h > 90 && h - y < P * .7f && (id >> 16 & 15) < 5) { static const int nc[3] = {0xff4fb0, 0x3fe6ff, 0xffb53d}; c = rgb(nc[id % 3]); e = 1; }
                c = mix(hor, c, expf(-powf(r / (e ? 3400 : 2300), 1.6f)));
            }
            *hitp = 1; return c;
        }
        if (tx < tz) { t = tx; tx += ix; i += si; ax = 0; } else { t = tz; tz += iz; j += sj; ax = 1; }
        if (t * hcell > lim) break;
    }
    return back;
}

static V shade(V d) {
    V c = backdrop(d.y < .002f ? norm(v(d.x, .002f, d.z)) : d);
    c = clouds(d, c); int hit; c = land(d, c, &hit);
    if (d.y < 0 && !hit) { // sous l'horizon : le sol du jeu le cache presque partout
        V g = sky == JOUR ? rgb(0x79c06a) : sky == COUCHANT ? rgb(0xa8744f) : rgb(0x232a55);
        c = g;
    }
    return c;
}

int main(int n, char **a) {
    if (n < 4) return 1;
    sky = !strcmp(a[1], "jour") ? JOUR : !strcmp(a[1], "couchant") ? COUCHANT : NUIT;
    int S = atoi(a[2]); const int AA = 3;
    sun_el = sky == JOUR ? 59.f : sky == COUCHANT ? 13.f : 33.f;
    sun = v(0, sinf(sun_el * DEG), cosf(sun_el * DEG)); build();
    unsigned char *o = malloc((size_t)S * S * 18);
    for (int f = 0; f < 6; f++)
#pragma omp parallel for schedule(dynamic, 8)
        for (int y = 0; y < S; y++) for (int x = 0; x < S; x++) {
            V s = v(0, 0, 0);
            for (int k = 0; k < AA * AA; k++) {
                float p = 2 * (x + (k % AA + .5f) / AA) / S - 1, q = 2 * (y + (k / AA + .5f) / AA) / S - 1;
                V c = f == 0 ? v(1, -q, -p) : f == 1 ? v(-1, -q, p) : f == 2 ? v(p, 1, q) : f == 3 ? v(p, -1, -q) : f == 4 ? v(p, -q, 1) : v(-p, -q, -1);
                c.z = -c.z; s = add(s, shade(norm(c)));
            }
            s = mul(s, 1.f / (AA * AA)); float dt = (rnd(x, y, f) - .5f) / 255; // casse les bandes du dégradé
            unsigned char *p = o + 3 * ((size_t)(f * S + y) * S + x);
            p[0] = cl(s.x + dt) * 255 + .5f; p[1] = cl(s.y + dt) * 255 + .5f; p[2] = cl(s.z + dt) * 255 + .5f;
        }
    FILE *F = fopen(a[3], "wb"); fprintf(F, "P6\n%d %d\n255\n", S, S * 6); fwrite(o, 1, (size_t)S * S * 18, F); fclose(F);
    return 0;
}

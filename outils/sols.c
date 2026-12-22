// Dessine les textures de détail du sol (raccordables), empilées de haut en
// bas : asphalte, terre, boue, herbe. Chaque pixel :
//   R, V : normale (x, z)   B : hauteur (0 creux .. 1 bosse)   A : clarté (0,5 = neutre)
// La couleur vient du jeu (réglages GROUND_*) ; la texture ne fait que la
// moduler. L'asphalte reprend les mesures d'une photo d'enrobé : pierres
// serrées aux facettes planes, creux presque noirs, fort contraste.
//
//   gcc -O3 -march=native -ffast-math -fopenmp sols.c -o sols -lm
//   ./sols 1024 sortie.pam      (puis conversion en PNG : assets/textures/sol.png)
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
static int S;
static inline float cl(float x) { return x < 0 ? 0 : x > 1 ? 1 : x; }
static inline float ss(float a, float b, float x) { float t = cl((x - a) / (b - a)); return t * t * (3 - 2 * t); }
static inline uint32_t hsh(int x, int y, int z) {
    uint32_t h = (uint32_t)x * 374761393u + (uint32_t)y * 668265263u + (uint32_t)z * 2147483647u + 1013904223u;
    h = (h ^ (h >> 13)) * 1274126177u; h ^= h >> 16; h *= 2654435761u; return h ^ (h >> 15);
}
static inline float rnd(int x, int y, int z) { return (hsh(x, y, z) & 0xffffff) / 16777216.f; }
static inline int md(int a, int n) { a %= n; return a < 0 ? a + n : a; }
// bruit raccordable : `n` cases sur la largeur ; x, y dans [0, 1)
static float noise(float x, float y, int n, int z) {
    x *= n; y *= n; int i = floorf(x), j = floorf(y); float a = x - i, b = y - j; a = a * a * (3 - 2 * a); b = b * b * (3 - 2 * b);
    float v00 = rnd(md(i, n), md(j, n), z), v10 = rnd(md(i + 1, n), md(j, n), z), v01 = rnd(md(i, n), md(j + 1, n), z), v11 = rnd(md(i + 1, n), md(j + 1, n), z);
    return (v00 * (1 - a) + v10 * a) * (1 - b) + (v01 * (1 - a) + v11 * a) * b;
}
static float fbm(float x, float y, int n, int o, int z) { float s = 0, a = .5f, t = 0; while (o--) { s += a * noise(x, y, n, z++); t += a; a *= .5f; n *= 2; } return s / t; }
static float *H, *L;
// paquets ronds semés au hasard (raccordables) : hauteur du plus haut en ce point
static float bosses(float x, float y, int n, int z, float part, float rmin, float rmax, float plat, float rug, int *id) {
    x *= n; y *= n; int i = floorf(x), j = floorf(y); float h = 0; *id = -1;
    for (int b = -2; b <= 2; b++) for (int a = -2; a <= 2; a++) {
        int I = md(i + a, n), J = md(j + b, n); if (rnd(I, J, z) > part) continue;
        float px = x - (i + a + rnd(I, J, z + 1)), py = y - (j + b + rnd(I, J, z + 2)), R = rmin + (rmax - rmin) * rnd(I, J, z + 3);
        float t = 6.2832f * rnd(I, J, z + 4), c = cosf(t), s = sinf(t), e = .72f + .5f * rnd(I, J, z + 5);
        float u = px * c + py * s, w = (py * c - px * s) * e;
        // contour anguleux et irrégulier
        float an = atan2f(w, u), r = sqrtf(u * u + w * w) * (1 + rug * (sinf(an * 3 + t * 5) * .5f + sinf(an * 5 + t * 9) * .4f));
        float q = 1 - (r / R) * (r / R); if (q <= 0) continue;
        float v = powf(q, plat) * (.62f + .38f * rnd(I, J, z + 6)) * (1 + .45f * ((rnd(I, J, z + 7) - .5f) * u + (rnd(I, J, z + 8) - .5f) * w) / R);
        if (v > h) { h = v; *id = J * n + I; }
    }
    return h;
}
static void asphalte(int px, int py, float x, float y) {
    float wx = x + .009f * (noise(x, y, 75, 3) - .5f) + .004f * (noise(x, y, 170, 5) - .5f), wy = y + .009f * (noise(x, y, 75, 4) - .5f) + .004f * (noise(x, y, 170, 6) - .5f);
    int a, b, c; // gros gravier, moyen, puis le petit qui remplit les trous
    float h1 = bosses(wx, wy, 46, 500, .80f, .42f, .74f, .34f, .16f, &a), h2 = .80f * bosses(wx, wy, 70, 520, .85f, .38f, .66f, .36f, .18f, &b), h3 = .50f * bosses(wx, wy, 120, 540, .8f, .4f, .7f, .4f, .2f, &c);
    float h = h1; int id = a, k = 0; if (h2 > h) h = h2, id = b, k = 1; if (h3 > h) h = h3, id = c, k = 2;
    float rough = fbm(x, y, 150, 3, 50) - .5f; h = cl(h * .92f + .26f * rough * (h > .02f));
    float l = .36f + .26f * rnd(id, 4, k) + .34f * rough; if (rnd(id, 5, k) < .06f) l += .20f; // quelques pierres claires
    // éclats minéraux
    float gl = noise(x, y, 400, 8) * noise(x, y, 210, 9); l += .9f * ss(.62f, .85f, gl);
    H[py * S + px] = h; L[py * S + px] = fmaxf(.03f, l * (.10f + .90f * ss(.12f, .60f, h)));
}
static void terre(int px, int py, float x, float y) {
    float wx = x + .03f * (noise(x, y, 9, 3) - .5f) + .008f * (noise(x, y, 40, 5) - .5f), wy = y + .03f * (noise(x, y, 9, 4) - .5f) + .008f * (noise(x, y, 40, 6) - .5f);
    float h = .06f + .40f * fbm(wx, wy, 7, 5, 200), l = .40f + .24f * fbm(x, y, 12, 5, 220); int id;
    float m = bosses(wx, wy, 17, 230, .6f, .25f, .7f, .7f, .16f, &id); h += .26f * m * (.6f + .8f * fbm(x, y, 45, 3, 240));   // mottes
    m = bosses(wx, wy, 44, 280, .55f, .2f, .6f, .6f, .16f, &id); h += .15f * m;                                                // miettes
    m = bosses(wx, wy, 38, 260, .10f, .22f, .5f, .4f, .14f, &id); if (m > 0) { h = fmaxf(h, .34f + .40f * m); l = .50f + .26f * rnd(id, 2, 11); } // cailloux
    h += .16f * (fbm(x, y, 100, 3, 270) - .5f);
    H[py * S + px] = cl(h); L[py * S + px] = l * (.55f + .85f * cl(h));
}
static void boue(int px, int py, float x, float y) {
    float wx = x + .07f * (fbm(x, y, 5, 3, 300) - .5f), wy = y + .07f * (fbm(x, y, 5, 3, 310) - .5f); int id;
    float r1 = 1 - fabsf(2 * fbm(wx, wy, 8, 4, 320) - 1), r2 = 1 - fabsf(2 * fbm(wx, wy, 19, 3, 340) - 1), base = fbm(x, y, 4, 3, 350);
    float h = .50f * ss(.45f, 1, r1) * (.5f + base) + .22f * ss(.5f, 1, r2) + .12f * base;
    h += .30f * bosses(wx, wy, 10, 360, .55f, .3f, .85f, .9f, .12f, &id) + .10f * bosses(wx, wy, 30, 370, .4f, .3f, .7f, .9f, .12f, &id);
    h += .05f * (fbm(x, y, 80, 3, 380) - .5f); h = 1 - expf(-1.35f * fmaxf(h, 0)); // (arrondi : jamais écrêté)
    H[py * S + px] = h; L[py * S + px] = (.36f + .22f * fbm(x, y, 9, 4, 390)) * (.65f + .7f * h);
}
static void herbe(void) {
    #pragma omp parallel for
    for (int i = 0; i < S * S; i++) { float x = (i % S + .5f) / S, y = (i / S + .5f) / S; H[i] = .12f * fbm(x, y, 8, 3, 400); L[i] = .20f + .10f * fbm(x, y, 20, 3, 410); }
    int n = 26000 * (S / 1024.f) * (S / 1024.f);
    for (int k = 0; k < n; k++) {                 // brins : du plus bas au plus haut
        float u = rnd(k, 1, 77), v = rnd(k, 2, 77), z = (float)k / n, ang = 6.2832f * rnd(k, 3, 77), len = S / 1024.f * (16 + 22 * rnd(k, 4, 77)), cv = 1.4f * (rnd(k, 5, 77) - .5f);
        float X = u * S, Y = v * S, lum = .30f + .30f * z + .16f * rnd(k, 6, 77);
        for (float t = 0; t < 1; t += .6f / len) {
            float a = ang + cv * t; X += cosf(a) * .6f; Y += sinf(a) * .6f; float w = (S / 1024.f) * 2.1f * (1 - t) + .4f;
            for (int j = -3; j <= 3; j++) for (int i = -3; i <= 3; i++) {
                float d = sqrtf(i * i + j * j); if (d > w) continue;
                int q = md((int)Y + j, S) * S + md((int)X + i, S); float h = .22f + .55f * z + .22f * t - .08f * d / w;
                if (h > H[q]) { H[q] = h; L[q] = lum * (.75f + .4f * t); }
            }
        }
    }
}
int main(int n, char **a) {
    if (n < 3) return 1;
    S = atoi(a[1]); FILE *F = fopen(a[2], "wb");
    fprintf(F, "P7\nWIDTH %d\nHEIGHT %d\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", S, S * 4);
    // profondeur (m) des creux sur un carreau de 1,6 m : les mêmes que dans world/surface.rs
    const float depth[4] = {.022f, .035f, .045f, .03f};
    unsigned char *o = malloc((size_t)S * S * 4); H = malloc(sizeof(float) * S * S); L = malloc(sizeof(float) * S * S);
    for (int k = 0; k < 4; k++) {
        if (k == 3) herbe();
        else {
            #pragma omp parallel for schedule(dynamic, 16)
            for (int y = 0; y < S; y++) for (int x = 0; x < S; x++) (k == 0 ? asphalte : k == 1 ? terre : boue)(x, y, (x + .5f) / S, (y + .5f) / S);
        }
        double m = 0; for (int i = 0; i < S * S; i++) m += L[i];
        float g = .5f / (m / (S * S)); int warn = 0;
        for (int y = 0; y < S; y++) for (int x = 0; x < S; x++) {
            int i = y * S + x; float q = depth[k] * S / 1.6f / 2;
            float gx = (cl(H[y * S + md(x + 1, S)]) - cl(H[y * S + md(x - 1, S)])) * q, gy = (cl(H[md(y + 1, S) * S + x]) - cl(H[md(y - 1, S) * S + x])) * q;
            float l = 1 / sqrtf(gx * gx + gy * gy + 1);
            o[4 * i] = (.5f - .5f * gx * l) * 255 + .5f; o[4 * i + 1] = (.5f - .5f * gy * l) * 255 + .5f; o[4 * i + 2] = cl(H[i]) * 255 + .5f; o[4 * i + 3] = cl(L[i] * g) * 255 + .5f; warn += L[i] * g > 1;
        }
        fprintf(stderr, "couche %d : clarte x%.2f, %.2f %% satures\n", k, g, 100.f * warn / S / S);
        fwrite(o, 1, (size_t)S * S * 4, F);
    }
    fclose(F); return 0;
}

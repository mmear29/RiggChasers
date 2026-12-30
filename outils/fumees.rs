// Simule des bouffées de fumée, des explosions et des flammes d'échappement
// (vrai calcul de fluide en 3D), une fois pour toutes, et range chaque
// simulation dans une planche de 8 x 8 images. Le jeu ne fait que les
// afficher (src/fx/volutes.rs).
//
// Chaque pixel :
//   R : écart de lumière droite - gauche (0,5 = aucun)
//   V : lumière reçue d'en haut   B : chaleur (feu)   A : opacité
//
//   rustc --edition 2021 -O -C target-cpu=native outils/fumees.rs -o fumees.exe
//   ./fumees.exe explosion 160 256 explosion.png [apercu.png]
//   ./fumees.exe bouffee   120 256 bouffee.png   [apercu.png]
//   Autres explosions : gerbe (éclats enflammés), chapelet (détonations
//   en série), couronne (colonne et anneau au sol).
//   Flammes en boucle, moitié moins larges que hautes : jet_droit,
//   jet_fou, jet_pulse.
//   (160 : finesse du calcul, 256 : taille d'une image)
//   ./fumees.exe explosion 160 128 explosion_dessus.png apercu.png dessus
//   La même explosion, photographiée d'en haut (« lumière d'en haut » devient
//   celle du haut de l'image). Les quatre sont réunies dans une seule planche,
//   volutes_dessus.png, par outils/volutes_dessus.py.
//
// Les PNG écrits ne sont pas compressés : les passer ensuite dans
// outils/png_compresse.py, puis les ranger dans assets/textures/volutes_*.png
use std::io::Write;

#[derive(Clone, Copy)]
struct P(*mut f32);
unsafe impl Send for P {}
unsafe impl Sync for P {}

fn threads() -> usize {
    std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(1).max(1)
}
/// Remplit `out` tranche par tranche (k), en parallèle
fn slabs(out: &mut [f32], size: usize, f: impl Fn(usize, &mut [f32]) + Sync) {
    let n = out.len() / size;
    let per = n.div_ceil(threads());
    std::thread::scope(|s| {
        for (c, part) in out.chunks_mut(per * size).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (i, slab) in part.chunks_mut(size).enumerate() {
                    f(c * per + i, slab);
                }
            });
        }
    });
}

fn hash(x: i32, y: i32, z: i32, w: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ (z as u32).wrapping_mul(2147483647) ^ (w as u32).wrapping_mul(1013904223);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^= h >> 16;
    h = h.wrapping_mul(2654435761);
    ((h ^ (h >> 15)) & 0xffffff) as f32 / 16777216.0
}
fn noise(x: f32, y: f32, z: f32, w: i32) -> f32 {
    let (i, j, k) = (x.floor(), y.floor(), z.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (a, b, c) = (s(x - i), s(y - j), s(z - k));
    let (i, j, k) = (i as i32, j as i32, k as i32);
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let row = |j, k| l(hash(i, j, k, w), hash(i + 1, j, k, w), a);
    l(l(row(j, k), row(j + 1, k), b), l(row(j, k + 1), row(j + 1, k + 1), b), c)
}
fn fbm(p: [f32; 3], mut f: f32, oct: i32, w: i32) -> f32 {
    let (mut s, mut a, mut t) = (0.0, 0.5, 0.0);
    for o in 0..oct {
        s += a * noise(p[0] * f, p[1] * f, p[2] * f, w + o);
        t += a;
        a *= 0.55;
        f *= 2.03;
    }
    s / t
}
/// Tourbillons sans source (rotationnel d'un bruit), environ -1..1
fn swirl(p: [f32; 3], f: f32, w: i32) -> [f32; 3] {
    let e = 0.25 / f;
    let d = |c: i32, a: usize| {
        let (mut q, mut r) = (p, p);
        q[a] += e;
        r[a] -= e;
        (fbm(q, f, 3, w + c * 17) - fbm(r, f, 3, w + c * 17)) * 3.0
    };
    [d(2, 1) - d(1, 2), d(0, 2) - d(2, 0), d(1, 0) - d(0, 1)]
}

struct Sim {
    n: usize,
    /// Vitesses sur les faces (en largeurs de boîte par seconde)
    v: [Vec<f32>; 3],
    /// Fumée, chaleur
    dens: Vec<f32>,
    heat: Vec<f32>,
    p: Vec<f32>,
    /// Sol dur en bas
    floor: bool,
}

fn sample(a: &[f32], n: usize, x: f32, y: f32, z: f32) -> (f32, f32, f32) {
    let m = n as f32 - 1.001;
    let (x, y, z) = (x.clamp(0.0, m), y.clamp(0.0, m), z.clamp(0.0, m));
    let (i, j, k) = (x as usize, y as usize, z as usize);
    let (fx, fy, fz) = (x - i as f32, y - j as f32, z - k as f32);
    let o = i + n * (j + n * k);
    let (mut lo, mut hi) = (f32::MAX, f32::MIN);
    let mut c = |q: usize| {
        let v = unsafe { *a.get_unchecked(q) };
        lo = lo.min(v);
        hi = hi.max(v);
        v
    };
    let (n1, n2) = (n, n * n);
    let r0 = c(o) * (1.0 - fx) + c(o + 1) * fx;
    let r1 = c(o + n1) * (1.0 - fx) + c(o + n1 + 1) * fx;
    let r2 = c(o + n2) * (1.0 - fx) + c(o + n2 + 1) * fx;
    let r3 = c(o + n1 + n2) * (1.0 - fx) + c(o + n1 + n2 + 1) * fx;
    ((r0 * (1.0 - fy) + r1 * fy) * (1.0 - fz) + (r2 * (1.0 - fy) + r3 * fy) * fz, lo, hi)
}

impl Sim {
    fn new(n: usize, floor: bool) -> Self {
        let z = || vec![0.0; n * n * n];
        Sim { n, v: [z(), z(), z()], dens: z(), heat: z(), p: z(), floor }
    }
    /// Vitesse (cases par seconde) au point (cases ; les centres sont entiers)
    fn vel(&self, x: f32, y: f32, z: f32) -> [f32; 3] {
        let n = self.n;
        let s = n as f32;
        [sample(&self.v[0], n, x + 0.5, y, z).0 * s, sample(&self.v[1], n, x, y + 0.5, z).0 * s, sample(&self.v[2], n, x, y, z + 0.5).0 * s]
    }
    fn carry(&self, a: &[f32], off: [f32; 3], dt: f32, sharp: bool) -> Vec<f32> {
        let n = self.n;
        let back = |x: f32, y: f32, z: f32, dt: f32| {
            let v = self.vel(x, y, z);
            let w = self.vel(x - v[0] * dt * 0.5, y - v[1] * dt * 0.5, z - v[2] * dt * 0.5);
            [x - w[0] * dt, y - w[1] * dt, z - w[2] * dt]
        };
        let mut out = vec![0.0; a.len()];
        let at = |i: usize, j: usize, k: usize| (i as f32 - off[0], j as f32 - off[1], k as f32 - off[2]);
        slabs(&mut out, n * n, |k, slab| {
            for j in 0..n {
                for i in 0..n {
                    let (x, y, z) = at(i, j, k);
                    let q = back(x, y, z, dt);
                    slab[i + n * j] = sample(a, n, q[0] + off[0], q[1] + off[1], q[2] + off[2]).0;
                }
            }
        });
        if !sharp {
            return out;
        }
        // aller-retour : l'erreur mesurée est retirée, les détails restent nets
        let first = out;
        let mut out = vec![0.0; a.len()];
        slabs(&mut out, n * n, |k, slab| {
            for j in 0..n {
                for i in 0..n {
                    let (x, y, z) = at(i, j, k);
                    let o = i + n * (j + n * k);
                    let f = back(x, y, z, -dt);
                    let again = sample(&first, n, f[0] + off[0], f[1] + off[1], f[2] + off[2]).0;
                    let q = back(x, y, z, dt);
                    let (_, lo, hi) = sample(a, n, q[0] + off[0], q[1] + off[1], q[2] + off[2]);
                    slab[i + n * j] = (first[o] + 0.5 * (a[o] - again)).clamp(lo, hi);
                }
            }
        });
        out
    }
    fn center_vel(&self, o: usize, i: usize, j: usize, k: usize) -> [f32; 3] {
        let n = self.n;
        let up = |c: usize, a: usize, step: usize| 0.5 * (self.v[c][o] + if a + 1 < n { self.v[c][o + step] } else { self.v[c][o] });
        [up(0, i, 1), up(1, j, n), up(2, k, n * n)]
    }
    /// Un pas : `lift` montée de l'air chaud, `curl` tourbillons renforcés,
    /// `source` gonflement (par seconde) en chaque point
    fn step(&mut self, dt: f32, lift: f32, curl: f32, drag: f32, source: impl Fn([f32; 3]) -> f32 + Sync) {
        let n = self.n;
        let nn = n * n;
        let h = 1.0 / n as f32;
        // tourbillons
        let mut w: [Vec<f32>; 4] = std::array::from_fn(|_| vec![0.0; nn * n]);
        let cv: [Vec<f32>; 3] = std::array::from_fn(|c| {
            let mut a = vec![0.0; nn * n];
            slabs(&mut a, nn, |k, s| {
                for j in 0..n { for i in 0..n { s[i + n * j] = self.center_vel(i + n * (j + n * k), i, j, k)[c]; } }
            });
            a
        });
        let steps = [1, n, nn];
        for c in 0..3 {
            let (a, b) = ((c + 1) % 3, (c + 2) % 3);
            slabs(&mut w[c], nn, |k, s| {
                if k == 0 || k == n - 1 { return; }
                for j in 1..n - 1 { for i in 1..n - 1 {
                    let o = i + n * (j + n * k);
                    s[i + n * j] = (cv[b][o + steps[a]] - cv[b][o - steps[a]] - cv[a][o + steps[b]] + cv[a][o - steps[b]]) * 0.5 / h;
                } }
            });
        }
        let (w3, wm) = w.split_at_mut(3);
        slabs(&mut wm[0], nn, |k, s| {
            for (q, x) in s.iter_mut().enumerate() { let o = q + nn * k; *x = (w3[0][o].powi(2) + w3[1][o].powi(2) + w3[2][o].powi(2)).sqrt(); }
        });
        let mag = &wm[0];
        for c in 0..3 {
            let (a, b) = ((c + 1) % 3, (c + 2) % 3);
            let (heat, dens) = (&self.heat, &self.dens);
            slabs(&mut self.v[c], nn, |k, s| {
                if k < 2 || k > n - 3 { return; }
                for j in 2..n - 2 { for i in 2..n - 2 {
                    let o = i + n * (j + n * k);
                    let g: [f32; 3] = std::array::from_fn(|d| mag[o + steps[d]] - mag[o - steps[d]]);
                    let l = (g[0] * g[0] + g[1] * g[1] + g[2] * g[2]).sqrt() + 1e-4;
                    let mut f = curl * h * (g[a] / l * w3[b][o] - g[b] / l * w3[a][o]) * (dens[o] * 4.0).min(1.0);
                    if c == 1 { f += lift * 0.5 * (heat[o] + heat[o - n]); }
                    s[i + n * j] = (s[i + n * j] + f * dt) * (1.0 - drag * dt);
                } }
            });
        }
        // l'air ne se comprime pas (sauf là où l'explosion souffle)
        let mut div = vec![0.0; nn * n];
        slabs(&mut div, nn, |k, s| {
            for j in 0..n { for i in 0..n {
                let o = i + n * (j + n * k);
                let d = |c: usize, a: usize, st: usize| (if a + 1 < n { self.v[c][o + st] } else { self.v[c][o] }) - self.v[c][o];
                let q = [(i as f32 + 0.5) * h, (j as f32 + 0.5) * h, (k as f32 + 0.5) * h];
                s[i + n * j] = (d(0, i, 1) + d(1, j, n) + d(2, k, nn)) * h - source(q) * h * h;
            } }
        });
        let ptr = P(self.p.as_mut_ptr());
        let floor = self.floor;
        let per = n.div_ceil(threads());
        for it in 0..140 {
            std::thread::scope(|s| {
                for c in 0..n.div_ceil(per) {
                    let div = &div;
                    s.spawn(move || {
                        let ptr = ptr;
                        let get = |o: usize| unsafe { *ptr.0.add(o) };
                        for k in (c * per).max(1)..((c + 1) * per).min(n - 1) { for j in 0..n - 1 {
                            if j == 0 && !floor { continue; }
                            let mut i = 1 + (1 + j + k + it) % 2;
                            while i < n - 1 {
                                let o = i + n * (j + n * k);
                                let (below, m) = if j == 0 { (0.0, 5.0) } else { (get(o - n), 6.0) };
                                let r = (get(o - 1) + get(o + 1) + below + get(o + n) + get(o - nn) + get(o + nn) - div[o]) / m;
                                unsafe { *ptr.0.add(o) += 1.85 * (r - get(o)); }
                                i += 2;
                            }
                        } }
                    });
                }
            });
        }
        for c in 0..3 {
            let p = &self.p;
            slabs(&mut self.v[c], nn, |k, s| {
                for j in 0..n { for i in 0..n {
                    if [i, j, k][c] == 0 { if c == 1 && floor { s[i + n * j] = 0.0; } continue; }
                    let o = i + n * (j + n * k);
                    s[i + n * j] -= (p[o] - p[o - steps[c]]) / h;
                } }
            });
        }
        let v: [Vec<f32>; 3] = std::array::from_fn(|c| { let mut off = [0.0; 3]; off[c] = 0.5; self.carry(&self.v[c], off, dt, false) });
        let (d, t) = (self.carry(&self.dens, [0.0; 3], dt, true), self.carry(&self.heat, [0.0; 3], dt, true));
        (self.v, self.dens, self.heat) = (v, d, t);
    }
    fn each(&mut self, f: impl Fn([f32; 3], &mut f32, &mut f32) + Sync) {
        let n = self.n;
        let heat = P(self.heat.as_mut_ptr());
        slabs(&mut self.dens, n * n, |k, s| {
            let heat = heat;
            for j in 0..n { for i in 0..n {
                let q = [(i as f32 + 0.5) / n as f32, (j as f32 + 0.5) / n as f32, (k as f32 + 0.5) / n as f32];
                f(q, &mut s[i + n * j], unsafe { &mut *heat.0.add(i + n * (j + n * k)) });
            } }
        });
    }
    fn push(&mut self, f: impl Fn([f32; 3]) -> [f32; 3] + Sync) {
        let n = self.n;
        for c in 0..3 {
            slabs(&mut self.v[c], n * n, |k, s| {
                for j in 0..n { for i in 0..n {
                    s[i + n * j] += f([(i as f32 + 0.5) / n as f32, (j as f32 + 0.5) / n as f32, (k as f32 + 0.5) / n as f32])[c];
                } }
            });
        }
    }
    /// La boîte couchée : ce qui était vu d'en haut est vu de face
    fn from_above(&self) -> Sim {
        let n = self.n;
        let lay = |a: &Vec<f32>| {
            let mut out = vec![0.0; n * n * n];
            slabs(&mut out, n * n, |k, s| {
                for j in 0..n { for i in 0..n { s[i + n * j] = a[i + n * (k + n * (n - 1 - j))]; } }
            });
            out
        };
        Sim { n, v: [Vec::new(), Vec::new(), Vec::new()], dens: lay(&self.dens), heat: lay(&self.heat), p: Vec::new(), floor: false }
    }
    /// L'image vue de face, `t` pixels de côté (`thick` : opacité de la fumée,
    /// `shade` : force des ombres dans la fumée, `wide` : part de la largeur montrée)
    fn image(&self, t: usize, thick: f32, shade: f32, wide: f32) -> Vec<[f32; 4]> {
        let n = self.n;
        let nn = n * n;
        let h = 1.0 / n as f32;
        // fumée traversée par la lumière avant d'arriver là : droite, gauche, haut
        let mut depth: [Vec<f32>; 3] = std::array::from_fn(|_| vec![0.0; nn * n]);
        for (c, d) in depth.iter_mut().enumerate() {
            slabs(d, nn, |k, s| {
                for a in 0..n {
                    let mut sum = 0.0;
                    for b in 0..n {
                        let (i, j) = match c { 0 => (n - 1 - b, a), 1 => (b, a), _ => (a, n - 1 - b) };
                        let v = self.dens[i + n * (j + n * k)];
                        s[i + n * j] = sum + v * 0.5;
                        sum += v;
                    }
                }
            });
        }
        let mut flat = vec![0.0; t * t * 4];
        slabs(&mut flat, t * 4, |y, row| {
            for x in 0..t {
                let (px, py) = ((0.5 + ((x as f32 + 0.5) / t as f32 - 0.5) * wide) * n as f32 - 0.5, (1.0 - (y as f32 + 0.5) / t as f32) * n as f32 - 0.5);
                let (mut trans, mut acc) = (1.0f32, [0.0f32; 5]);
                for s in 0..n {
                    let z = (n - 1 - s) as f32;
                    let d = sample(&self.dens, n, px, py, z).0;
                    if d < 1e-3 { continue; }
                    let a = 1.0 - (-d * thick * h).exp();
                    let w = trans * a;
                    let light = |c: usize| (-sample(&depth[c], n, px, py, z).0 * shade * h).exp();
                    let hot = sample(&self.heat, n, px, py, z).0;
                    for (q, v) in [light(0), light(1), light(2), hot].into_iter().enumerate() { acc[q] += w * v; }
                    acc[4] += w;
                    trans *= 1.0 - a;
                    if trans < 0.004 { break; }
                }
                let k = 1.0 / acc[4].max(1e-4);
                let o = if acc[4] < 1e-3 { [0.5, 0.7, 0.0, 0.0] } else { [0.5 + 0.5 * (acc[0] - acc[1]) * k, acc[2] * k, acc[3] * k, 1.0 - trans] };
                row[x * 4..x * 4 + 4].copy_from_slice(&o);
            }
        });
        flat.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect()
    }
}

fn png(path: &str, w: usize, h: usize, px: &[u8]) {
    let mut table = [0u32; 256];
    for (i, t) in table.iter_mut().enumerate() { let mut c = i as u32; for _ in 0..8 { c = if c & 1 == 1 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }; } *t = c; }
    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    for r in px.chunks_exact(w * 4) { raw.push(0); raw.extend_from_slice(r); }
    let mut z = vec![0x78, 1];
    let blocks = raw.chunks(65535).count();
    for (i, b) in raw.chunks(65535).enumerate() {
        z.push((i + 1 == blocks) as u8);
        z.extend((b.len() as u16).to_le_bytes()); z.extend((!(b.len() as u16)).to_le_bytes()); z.extend_from_slice(b);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for x in &raw { a = (a + *x as u32) % 65521; b = (b + a) % 65521; }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut f = std::fs::File::create(path).unwrap();
    f.write_all(b"\x89PNG\r\n\x1a\n").unwrap();
    let mut chunk = |name: &[u8], d: &[u8]| {
        let mut c = name.to_vec(); c.extend_from_slice(d);
        let crc = !c.iter().fold(!0u32, |s, x| table[((s ^ *x as u32) & 255) as usize] ^ (s >> 8));
        f.write_all(&(d.len() as u32).to_be_bytes()).unwrap(); f.write_all(&c).unwrap(); f.write_all(&crc.to_be_bytes()).unwrap();
    };
    let mut head = (w as u32).to_be_bytes().to_vec(); head.extend((h as u32).to_be_bytes()); head.extend([8, 6, 0, 0, 0]);
    chunk(b"IHDR", &head); chunk(b"IDAT", &z); chunk(b"IEND", &[]);
}

/// Une source de feu : gonfle (`blow`) et part avec la vitesse `kick` de
/// `from` à `to` (s) ; son centre suit `path`
struct Source {
    c: [f32; 3],
    path: [f32; 3],
    r: f32,
    from: f32,
    to: f32,
    blow: f32,
    kick: f32,
}
impl Source {
    fn at(&self, t: f32) -> Option<[f32; 3]> {
        let s = t - self.from;
        // (lancée fort, freinée, et qui retombe un peu)
        let k = (1.0 - (-s * 4.0).exp()) / 4.0;
        (s >= 0.0 && t < self.to).then(|| [self.c[0] + self.path[0] * k, self.c[1] + self.path[1] * k - 0.35 * s * s, self.c[2] + self.path[2] * k])
    }
}

/// Sources de chaque explosion
fn sources(kind: &str) -> Vec<Source> {
    let s = |c: [f32; 3], r: f32, from: f32, long: f32, blow: f32| Source { c, path: [0.0; 3], r, from, to: from + long, blow, kick: 0.0 };
    match kind {
        // des éclats enflammés partent en traînées tout autour
        "gerbe" => {
            let mut v = vec![s([0.5, 0.07, 0.5], 0.085, 0.0, 0.13, 32.0)];
            for k in 0..9 {
                let a = k as f32 * 2.399 + 0.4;
                let up = 0.75 + 0.55 * hash(k, 3, 1, 9);
                let out = 0.95 + 0.5 * hash(k, 7, 2, 9);
                v.push(Source {
                    c: [0.5, 0.09, 0.5],
                    path: [a.cos() * out, up * 1.35, a.sin() * out],
                    r: 0.021 + 0.013 * hash(k, 1, 4, 9),
                    from: 0.03,
                    to: 0.42 + 0.22 * hash(k, 5, 5, 9),
                    blow: 1.5,
                    kick: 0.55,
                });
            }
            v
        }
        // quatre détonations qui se suivent
        "chapelet" => vec![
            s([0.47, 0.06, 0.50], 0.080, 0.0, 0.11, 32.0),
            s([0.33, 0.11, 0.56], 0.058, 0.10, 0.10, 34.0),
            s([0.65, 0.14, 0.45], 0.066, 0.19, 0.10, 34.0),
            s([0.49, 0.30, 0.52], 0.070, 0.31, 0.10, 32.0),
        ],
        // une colonne qui file vers le haut, un anneau de feu qui court au sol
        "couronne" => {
            let mut v = vec![s([0.5, 0.06, 0.5], 0.075, 0.0, 0.09, 26.0)];
            v.push(Source { c: [0.5, 0.08, 0.5], path: [0.0, 1.1, 0.0], r: 0.058, from: 0.03, to: 0.30, blow: 7.0, kick: 0.7 });
            for k in 0..14 {
                let a = k as f32 / 14.0 * 6.2832 + 0.2 * hash(k, 2, 2, 2);
                v.push(Source { c: [0.5 + 0.06 * a.cos(), 0.055, 0.5 + 0.06 * a.sin()], path: [a.cos() * 1.2, 0.32, a.sin() * 1.2], r: 0.027, from: 0.02, to: 0.36, blow: 2.0, kick: 0.8 });
            }
            v
        }
        _ => vec![s([0.5, 0.07, 0.5], 0.105, 0.0, 0.14, 34.0)],
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (kind, n, t) = (a[1].as_str(), a[2].parse::<usize>().unwrap(), a[3].parse::<usize>().unwrap());
    let jet = kind.starts_with("jet");
    let puff = kind == "bouffee";
    let boom = !jet && !puff;
    let first = kind == "explosion";
    let above = a.get(6).is_some_and(|s| s == "dessus");
    let mut sim = Sim::new(n, boom);
    let life = if boom { 1.9f32 } else { 1.8 };
    let dt = if jet { 1.0 / 120.0 } else { 0.0125f32 };
    let ball = |q: [f32; 3], c: [f32; 3], r: f32, rough: f32, w: i32| {
        let d = ((q[0] - c[0]).powi(2) + (q[1] - c[1]).powi(2) + (q[2] - c[2]).powi(2)).sqrt();
        if d > r * 2.0 { return 0.0; }
        let e = r * (1.0 + rough * (fbm(q, 9.0, 4, w) - 0.5) * 2.0);
        ((e - d) / (r * 0.18) + 0.5).clamp(0.0, 1.0)
    };
    if boom {
        sim.push(|q| { let s = swirl(q, 7.0, 5); let m = 1.3 * ball(q, [0.5, 0.08, 0.5], 0.26, 0.3, 3); [s[0] * m, s[1] * m, s[2] * m] });
    } else if puff {
        sim.each(|q, d, h| { let m = ball(q, [0.5, 0.42, 0.5], 0.16, 0.5, 11); *d = m; *h = m; });
        sim.push(|q| { let (a, b) = (swirl(q, 6.0, 23), swirl(q, 13.0, 61)); let s = [a[0] + 0.7 * b[0], a[1] + 0.7 * b[1], a[2] + 0.7 * b[2]]; let m = 0.36 * ball(q, [0.5, 0.42, 0.5], 0.3, 0.2, 3); [s[0] * m, s[1] * m + 0.1 * m, s[2] * m] });
    }
    let list = sources(kind);
    let mut images: Vec<Vec<[f32; 4]>> = Vec::new();
    let mut time = 0.0f32;
    // flammes : 12 images de plus, pour raccorder la fin au début
    const JOIN: usize = 12;
    let count = if jet { 64 + JOIN } else { 64 };
    for f in 0..count {
        // plus d'images au début, où tout va vite (le jeu fait l'inverse)
        let until = if jet { 0.6 + f as f32 / 60.0 } else { life * (f as f32 / 63.0).powf(1.4) };
        while time < until - 1e-4 {
            if first {
                let blow = if time < 0.14 { 34.0 } else { 0.0 };
                let on = time < 0.09;
                sim.each(|q, d, h| {
                    if on { let m = ball(q, [0.5, 0.07, 0.5], 0.105, 0.7, 40); *d = d.max(m); *h = h.max(m); }
                    // l'air chaud refroidit (vite quand il est très chaud), la suie se disperse
                    *h *= 1.0 - dt * (0.7 + 0.9 * *h);
                    *d *= 1.0 - dt * 0.30;
                });
                sim.step(dt, 3.1, 0.9, 0.35, |q| blow * ball(q, [0.5, 0.07, 0.5], 0.12, 0.6, 40));
            } else if boom {
                let on: Vec<(&Source, [f32; 3], i32)> = list.iter().enumerate().filter_map(|(k, s)| s.at(time).filter(|c| c[1] > 0.01).map(|c| (s, c, 40 + k as i32 * 13))).collect();
                sim.each(|q, d, h| {
                    for (s, c, w) in &on { let m = ball(q, *c, s.r, 0.7, *w); *d = d.max(m); *h = h.max(m); }
                    *h *= 1.0 - dt * (0.75 + 0.9 * *h);
                    *d *= 1.0 - dt * 0.34;
                });
                sim.push(|q| {
                    let mut v = [0.0; 3];
                    for (s, c, w) in &on {
                        if s.kick == 0.0 { continue; }
                        let m = ball(q, *c, s.r, 0.4, *w) * s.kick * dt * 12.0;
                        for a in 0..3 { v[a] += s.path[a] * m; }
                    }
                    v
                });
                sim.step(dt, 3.0, 1.1, 0.4, |q| on.iter().map(|(s, c, w)| s.blow * ball(q, *c, s.r * 1.12, 0.6, *w)).sum());
            } else if puff {
                sim.each(|_, d, h| { *h *= 1.0 - dt * 1.6; *d *= 1.0 - dt * 0.55; });
                sim.step(dt, 0.55, 2.2, 0.15, |q| if time < 0.7 { 1.3 * ball(q, [0.5, 0.45, 0.5], 0.24, 0.2, 1) } else { 0.0 });
            } else {
                // (rayon, vitesse, remous, refroidissement, battement)
                let (r, v, wild, cool, beat) = match kind {
                    "jet_fou" => (0.044, 7.2, 8.0, 2.8, 0.25),
                    "jet_pulse" => (0.048, 8.2, 4.0, 2.8, 0.92),
                    _ => (0.036, 7.5, 2.5, 2.6, 0.12),
                };
                // (7,5 battements par seconde : 8 pendant la boucle)
                let wave = 1.0 - beat * (0.5 + 0.5 * (time * 7.5 * 6.2832).sin());
                let (c, tt) = ([0.5, 0.07, 0.5], time);
                sim.each(|q, d, h| {
                    let m = ball(q, c, r, 0.25, 40) * (0.35 + 0.65 * wave);
                    *d = d.max(m);
                    *h = h.max(m);
                    *h *= 1.0 - dt * (cool * 0.5 + cool * *h);
                    // (refroidie, elle disparaît : une flamme, presque pas de fumée)
                    *d *= 1.0 - dt * (1.5 + 16.0 * (1.0 - *h * 2.2).max(0.0));
                });
                sim.push(|q| {
                    let m = ball(q, c, r, 0.0, 40);
                    let up = v * wave * m * dt * 16.0;
                    // tourbillons qui montent avec la flamme
                    let near = ((q[0] - 0.5).powi(2) + (q[2] - 0.5).powi(2)).sqrt() < 0.2 && q[1] > 0.08 && q[1] < 0.75;
                    let s = if near { swirl([q[0], q[1] - tt * v * 0.45, q[2]], 9.0, 5) } else { [0.0; 3] };
                    let k = wild * dt * 1.4;
                    [s[0] * k, up + s[1] * k * 0.4, s[2] * k]
                });
                sim.step(dt, 1.0, 1.6, 0.25, |q| 3.0 * wave * ball(q, c, r * 1.1, 0.0, 40));
            }
            time += dt;
        }
        let laid = above.then(|| sim.from_above());
        images.push(laid.as_ref().unwrap_or(&sim).image(t, if boom { 55.0 } else if jet { 90.0 } else { 26.0 }, if boom { 14.0 } else { 9.0 }, if jet { 0.5 } else { 1.0 }));
        eprintln!("image {f} t {time:.2} fumée {:.0} chaleur max {:.2}", sim.dens.iter().sum::<f32>(), sim.heat.iter().copied().fold(0.0, f32::max));
    }
    if jet {
        // la fin rejoint en fondu les images d'avant la première
        let head: Vec<_> = images.drain(..JOIN).collect();
        for (k, h) in head.iter().enumerate() {
            let w = (k as f32 + 1.0) / (JOIN as f32 + 1.0);
            for (p, q) in images[64 - JOIN + k].iter_mut().zip(h) {
                let (x, y) = (p[3] * (1.0 - w), q[3] * w);
                let s = (x + y).max(1e-4);
                for c in 0..3 { p[c] = (p[c] * x + q[c] * y) / s; }
                p[3] = x + y;
            }
        }
    }
    let mut sheet = vec![0u8; t * t * 64 * 4];
    let mut shown = vec![0u8; t * t * 8 * 4];
    let mut top = 0.0f32;
    for (f, img) in images.iter().enumerate() {
        let edge = (0..t).map(|i| img[i][3].max(img[i * t][3]).max(img[i * t + t - 1][3])).fold(0.0, f32::max);
        if edge > top { top = edge; eprintln!("image {f} : opacité au bord {edge:.2}"); }
        for y in 0..t { for x in 0..t {
            let p = img[y * t + x];
            // rien ne doit toucher le bord d'une image (sauf le sol)
            let m = [x, t - 1 - x, y].into_iter().min().unwrap() as f32 / (t as f32 * 0.06);
            let m = if boom && !above { m } else { m.min((t - 1 - y) as f32 / (t as f32 * if jet { 0.02 } else { 0.06 })) }.min(1.0);
            let al = p[3] * m * m * (3.0 - 2.0 * m);
            let o = ((f / 8 * t + y) * t * 8 + f % 8 * t + x) * 4;
            for (c, v) in [p[0], p[1], p[2], al].into_iter().enumerate() { sheet[o + c] = (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8; }
            if f % 8 == 4 {
                // aperçu : lumière en haut à droite, sur fond gris
                let l = 0.35 + 0.5 * p[1] + 0.9 * (p[0] - 0.5);
                let base = if puff { 0.62 } else { 0.30 };
                let h = p[2];
                let g = if puff { 0.0 } else { ((h - 0.12) * 2.2).clamp(0.0, 1.0) };
                let fire = [(g * 2.4).min(1.0), (g * 1.5 - 0.12).clamp(0.0, 1.0), (g * 1.8 - 0.75).clamp(0.0, 1.0)];
                let q = f / 8;
                let o = ((q / 4 * t + y) * t * 4 + q % 4 * t + x) * 4;
                for c in 0..3 { shown[o + c] = (((base * l).max(fire[c]) * al + 0.42 * (1.0 - al)).clamp(0.0, 1.0) * 255.0) as u8; }
                shown[o + 3] = 255;
            }
        } }
    }
    eprintln!("opacité maximale au bord : {top:.2}");
    png(&a[4], t * 8, t * 8, &sheet);
    if let Some(p) = a.get(5) { png(p, t * 4, t * 2, &shown); }
}

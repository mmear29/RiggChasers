//! Les jantes : une par véhicule, dessinées par le code à la taille de
//! n'importe quelle roue, donc interchangeables (Garage, bouton « Jantes »).
//!
//! Seulement pour l'œil : la jante tient dans la largeur de la roue d'origine
//! (12 mm de plus au plus), la conduite et les collisions n'en savent rien.
//! Nouvelle jante : une ligne à la FIN de `RIMS` (les voitures enregistrées
//! gardent son numéro) et sa fonction de dessin. Celles qui ne sont d'aucune
//! voiture se gagnent (`GIFTS`, content/levels.rs).

use crate::*;

pub(crate) struct Rim {
    /// Nom dans les fichiers (voitures, jantes gagnées)
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    /// Part du rayon de la roue qu'elle occupe : le reste est du pneu
    pub(crate) size: f32,
    draw: fn(&mut Sketch),
}

const fn rim(id: &'static str, name: &'static str, size: f32, draw: fn(&mut Sketch)) -> Rim {
    Rim { id, name, size, draw }
}

pub(crate) const RIMS: [Rim; 14] = [
    rim("cinq_branches", "Cinq branches", 0.70, five_spokes),
    rim("turbine", "Turbine", 0.78, turbine),
    rim("tout_terrain", "Tout-terrain", 0.62, off_road),
    rim("enjoliveur", "Enjoliveur", 0.70, hubcap),
    rim("doubles_branches", "Bâtons doubles", 0.80, twin_spokes),
    rim("tole", "Tôle d'antan", 0.60, old_steel),
    rim("nid_abeille", "Nid d'abeille", 0.76, mesh_rim),
    rim("fourches", "Fourches", 0.84, forks),
    rim("tole_noire", "Tôle noire", 0.68, black_steel),
    rim("poids_lourd", "Poids lourd", 0.72, lorry),
    rim("marguerite", "Marguerite", 0.76, daisy),
    rim("scie", "Scie", 0.80, saw),
    rim("flocon", "Flocon", 0.80, snowflake),
    rim("beignet", "Beignet", 0.78, doughnut),
];

/// Place dans `RIMS` d'un nom de fichier
pub(crate) fn rim_index(id: &str) -> Option<u8> {
    RIMS.iter().position(|r| r.id == id).map(|n| n as u8)
}

/// Jante d'une voiture : celle choisie au Garage, sinon la sienne
pub(crate) fn rim_of(model: u8, look: Option<&CarLook>) -> u8 {
    look.and_then(|l| l.rim.checked_sub(1)).filter(|n| (*n as usize) < RIMS.len()).or_else(|| rim_index(&car_def(model).rim)).unwrap_or(0)
}

// ───────────────────────── Le crayon ─────────────────────────

type Rgb = [f32; 3];
const CHROME: Rgb = [0.86, 0.87, 0.90];
const SILVER: Rgb = [0.72, 0.74, 0.77];
const STEEL: Rgb = [0.50, 0.52, 0.55];
const DARK: Rgb = [0.10, 0.105, 0.115];
const BLACK: Rgb = [0.045, 0.048, 0.055];
const DISC: Rgb = [0.30, 0.31, 0.33];

/// Une face de jante, vue de dehors. Distances au centre en parts du rayon de
/// la jante, angles en tours, hauteurs en mètres : 0 au ras du pneu, négatif
/// vers le fond, jamais plus de 0,012.
struct Sketch {
    r: f32,
    /// Le bord mord un peu sur le pneu : jusque-là
    cover: f32,
    quads: Vec<([Vec3; 4], Rgb)>,
}

fn dim(c: Rgb, k: f32) -> Rgb {
    c.map(|v| v * k)
}

impl Sketch {
    /// Le point à cet angle et cette distance ; x : hauteur
    fn at(&self, a: f32, d: f32, x: f32) -> Vec3 {
        let (s, c) = (a * TAU).sin_cos();
        Vec3::new(x, s * d * self.r, c * d * self.r)
    }

    /// Une face tournée du côté de `out`
    fn quad(&mut self, mut q: [Vec3; 4], out: Vec3, c: Rgb) {
        if (q[2] - q[0]).cross(q[3] - q[1]).dot(out) < 0.0 {
            q.reverse();
        }
        self.quads.push((q, c));
    }

    /// Couronne de `d0` (hauteur x0) à `d1` (x1) ; plate ou en cône
    fn ring(&mut self, (d0, x0): (f32, f32), (d1, x1): (f32, f32), c: Rgb) {
        const N: usize = 32;
        for k in 0..N {
            let (a, b) = (k as f32 / N as f32, (k + 1) as f32 / N as f32);
            self.quad([self.at(a, d0, x0), self.at(a, d1, x1), self.at(b, d1, x1), self.at(b, d0, x0)], Vec3::X, c);
        }
    }

    /// Paroi du puits : tournée vers le centre
    fn well(&mut self, d: f32, x0: f32, x1: f32, c: Rgb) {
        const N: usize = 32;
        for k in 0..N {
            let (a, b) = (k as f32 / N as f32, (k + 1) as f32 / N as f32);
            let inward = -self.at((a + b) * 0.5, 1.0, 0.0);
            self.quad([self.at(a, d, x0), self.at(a, d, x1), self.at(b, d, x1), self.at(b, d, x0)], inward, c);
        }
    }

    /// Bouchon à pans (moyeu, écrou, boulon) : dessus à `x`, flancs jusqu'à `back`
    fn plug(&mut self, (a, d): (f32, f32), r: f32, (x, back): (f32, f32), sides: usize, c: Rgb) {
        let m = self.at(a, d, 0.0);
        let p = |k: usize, r: f32, x: f32| {
            let (s, c) = ((k as f32 / sides as f32 + a) * TAU).sin_cos();
            m + Vec3::new(x, s * r * self.r, c * r * self.r)
        };
        let mut faces = Vec::new();
        for k in 0..sides {
            let (u, v) = (p(k, r, x), p(k + 1, r, x));
            // (dessus : des triangles qui se rejoignent au milieu)
            faces.push(([m + Vec3::X * x, u, u.lerp(v, 0.5), v], Vec3::X, c));
            faces.push(([u, v, p(k + 1, r, back), p(k, r, back)], (u + v) * 0.5 - m - Vec3::X * x, dim(c, 0.6)));
        }
        for (q, out, c) in faces {
            self.quad(q, out, c);
        }
    }

    /// Branche droite d'un point (angle, distance) à un autre, plus ou moins
    /// large (`w`) et haute (`x`) aux deux bouts ; `slip` la décale de côté
    fn bar(&mut self, from: (f32, f32), to: (f32, f32), w: (f32, f32), x: (f32, f32), back: f32, slip: f32, c: Rgb) {
        let (p, q) = (self.at(from.0, from.1, 0.0), self.at(to.0, to.1, 0.0));
        let side = Vec3::X.cross(q - p).normalize_or_zero() * self.r;
        let end = |m: Vec3, w: f32, x: f32| [-1.0, 1.0].map(|s| m + side * (slip + s * w * 0.5) + Vec3::X * x);
        let ([a, b], [d, e]) = (end(p, w.0, x.0), end(q, w.1, x.1));
        self.quad([a, b, e, d], Vec3::X, c);
        for (u, v, out) in [(a, d, -side), (b, e, side)] {
            let low = |p: Vec3| Vec3::new(back, p.y, p.z);
            self.quad([u, v, low(v), low(u)], out, dim(c, 0.55));
        }
    }

    /// Morceau de couronne plate d'un angle à l'autre, avec ses quatre parois
    fn sector(&mut self, (a0, a1): (f32, f32), (d0, d1): (f32, f32), (x, back): (f32, f32), c: Rgb) {
        let n = ((a1 - a0) * 32.0).ceil().max(1.0) as usize;
        for k in 0..n {
            let t = |k: usize| a0 + (a1 - a0) * k as f32 / n as f32;
            let (a, b) = (t(k), t(k + 1));
            self.quad([self.at(a, d0, x), self.at(a, d1, x), self.at(b, d1, x), self.at(b, d0, x)], Vec3::X, c);
            for (d, s) in [(d0, -1.0), (d1, 1.0)] {
                let out = self.at((a + b) * 0.5, s, 0.0);
                self.quad([self.at(a, d, x), self.at(b, d, x), self.at(b, d, back), self.at(a, d, back)], out, dim(c, 0.55));
            }
        }
        for (a, s) in [(a0, -0.25), (a1, 0.25)] {
            let out = self.at(a + s, 1.0, 0.0);
            self.quad([self.at(a, d0, x), self.at(a, d1, x), self.at(a, d1, back), self.at(a, d0, back)], out, dim(c, 0.55));
        }
    }

    /// Couronne pleine percée de `n` ouvertures, qui tiennent chacune cette
    /// part de l'espace, entre deux distances
    fn pierced(&mut self, n: usize, share: f32, (d0, o0, o1, d1): (f32, f32, f32, f32), h: (f32, f32), c: Rgb) {
        self.ring((d0, h.0), (o0, h.0), c);
        self.ring((o1, h.0), (d1, h.0), c);
        for k in 0..n {
            let a = |t: f32| (k as f32 + t) / n as f32;
            self.sector((a(share * 0.5), a(1.0 - share * 0.5)), (o0, o1), h, c);
        }
    }

    /// Le bord, sa pente, la paroi du puits et le fond : la base de toute
    /// jante. `lip` : largeur du bord
    fn base(&mut self, lip: f32, depth: f32, edge: Rgb, inside: Rgb) {
        let low = 1.0 - lip;
        self.ring((self.cover, 0.004), (1.0, 0.008), edge);
        self.ring((1.0, 0.008), (low, -0.006), edge);
        self.well(low, -0.006, -depth, dim(inside, 1.6));
        self.ring((low, -depth), (0.0, -depth), inside);
    }

    /// Disque de frein, au fond des jantes ajourées
    fn brake(&mut self, depth: f32) {
        self.ring((0.74, -depth + 0.008), (0.30, -depth + 0.008), DISC);
        self.ring((0.30, -depth + 0.012), (0.0, -depth + 0.012), DARK);
    }

    /// Écrous en rond autour du moyeu
    fn nuts(&mut self, n: usize, d: f32, r: f32, h: (f32, f32), c: Rgb) {
        for k in 0..n {
            self.plug((k as f32 / n as f32 + 0.04, d), r, h, 6, c);
        }
    }
}

// ───────────────────────── Les jantes ─────────────────────────

/// Origine : l'alliage le plus classique, cinq grosses branches en étoile
fn five_spokes(s: &mut Sketch) {
    s.base(0.09, 0.075, SILVER, BLACK);
    s.brake(0.075);
    for k in 0..5 {
        let a = k as f32 / 5.0;
        s.bar((a, 0.10), (a, 0.94), (0.36, 0.30), (-0.004, -0.010), -0.06, 0.0, SILVER);
        // (une gorge au milieu de chaque branche)
        s.bar((a, 0.34), (a, 0.86), (0.07, 0.12), (-0.001, -0.006), -0.02, 0.0, STEEL);
    }
    s.plug((0.0, 0.0), 0.30, (0.002, -0.06), 20, SILVER);
    s.nuts(5, 0.21, 0.045, (0.007, 0.0), DARK);
    s.plug((0.0, 0.0), 0.12, (0.010, 0.0), 16, DARK);
}

/// Bolide : ailettes couchées de voiture d'endurance, qui aspirent l'air
fn turbine(s: &mut Sketch) {
    let blade = [0.40, 0.42, 0.46];
    s.base(0.07, 0.05, CHROME, BLACK);
    for k in 0..16 {
        let (from, turn, wide) = (k as f32 / 16.0, 0.10, 0.052);
        let steps = 4;
        for n in 0..steps {
            let (t, u) = (n as f32 / steps as f32, (n + 1) as f32 / steps as f32);
            let d = |t: f32| 0.30 + 0.62 * t;
            let a = |t: f32| from + turn * t * t;
            // (bord d'attaque haut, bord de fuite au fond)
            let (hi, lo) = (-0.003, -0.034);
            let q = [s.at(a(t), d(t), hi), s.at(a(u), d(u), hi), s.at(a(u) + wide, d(u), lo), s.at(a(t) + wide, d(t), lo)];
            s.quad(q, Vec3::X, blade);
            let out = s.at(a(t) - 0.25, 1.0, 0.0);
            s.quad([q[0], q[1], Vec3::new(-0.05, q[1].y, q[1].z), Vec3::new(-0.05, q[0].y, q[0].z)], out, dim(blade, 0.4));
            // un filet poli sur le bord d'attaque
            s.quad([s.at(a(t), d(t), hi + 0.003), s.at(a(u), d(u), hi + 0.003), s.at(a(u) + 0.007, d(u), hi + 0.001), s.at(a(t) + 0.007, d(t), hi + 0.001)], Vec3::X, CHROME);
        }
    }
    s.ring((0.34, -0.006), (0.18, 0.004), blade);
    s.plug((0.0, 0.0), 0.18, (0.006, -0.03), 6, [0.80, 0.07, 0.06]);
    s.plug((0.0, 0.0), 0.08, (0.011, 0.0), 12, CHROME);
}

/// 4x4 : cercle boulonné qui serre le pneu, voile épais à huit ouvertures
fn off_road(s: &mut Sketch) {
    let plate = [0.13, 0.135, 0.15];
    s.base(0.17, 0.06, STEEL, BLACK);
    s.nuts(16, 0.95, 0.036, (0.012, -0.004), CHROME);
    s.pierced(8, 0.46, (0.0, 0.48, 0.74, 0.84), (-0.022, -0.06), plate);
    s.ring((0.46, -0.018), (0.36, -0.006), plate);
    s.ring((0.36, -0.006), (0.0, -0.006), plate);
    s.nuts(6, 0.27, 0.052, (0.006, -0.006), CHROME);
    s.plug((0.0, 0.0), 0.16, (0.012, -0.006), 12, STEEL);
    s.plug((0.0, 0.0), 0.07, (0.0125 - 0.0005, 0.0), 6, DARK);
}

/// Taxi : grand enjoliveur chromé de berline, fentes fines tout autour
fn hubcap(s: &mut Sketch) {
    s.base(0.08, 0.024, CHROME, BLACK);
    s.pierced(24, 0.42, (0.52, 0.66, 0.86, 0.93), (-0.007, -0.024), CHROME);
    s.ring((0.66, -0.004), (0.54, 0.004), SILVER);
    s.ring((0.54, 0.004), (0.30, -0.006), CHROME);
    s.ring((0.30, -0.006), (0.0, -0.006), CHROME);
    s.plug((0.0, 0.0), 0.25, (0.004, -0.006), 20, [0.96, 0.68, 0.05]);
    s.plug((0.0, 0.0), 0.15, (0.010, 0.0), 20, CHROME);
}

/// Berline : cinq paires de branches fines, fond noir
fn twin_spokes(s: &mut Sketch) {
    s.base(0.08, 0.07, SILVER, BLACK);
    s.brake(0.07);
    for k in 0..5 {
        let a = k as f32 / 5.0;
        for side in [-1.0, 1.0] {
            s.bar((a + side * 0.030, 0.16), (a + side * 0.026, 0.95), (0.10, 0.085), (0.0, -0.006), -0.05, side * 0.035, SILVER);
        }
    }
    s.plug((0.0, 0.0), 0.27, (0.004, -0.05), 20, SILVER);
    s.nuts(5, 0.19, 0.04, (0.007, 0.0), DARK);
    s.plug((0.0, 0.0), 0.11, (0.010, 0.0), 16, DARK);
}

/// Deuche : petite tôle crème toute simple, chapeau chromé, trois écrous
fn old_steel(s: &mut Sketch) {
    let cream = [0.80, 0.77, 0.68];
    s.base(0.10, 0.030, cream, dim(cream, 0.8));
    s.ring((0.90, -0.029), (0.70, -0.012), cream);
    s.ring((0.70, -0.012), (0.0, -0.012), cream);
    for k in 0..3 {
        // (trois bossages qui raidissent la tôle)
        let a = k as f32 / 3.0 + 1.0 / 6.0;
        s.sector((a - 0.055, a + 0.055), (0.54, 0.72), (-0.006, -0.02), dim(cream, 1.08));
    }
    s.nuts(3, 0.58, 0.06, (0.0, -0.012), CHROME);
    s.ring((0.42, -0.010), (0.30, 0.004), CHROME);
    s.ring((0.30, 0.004), (0.0, 0.011), CHROME);
}

/// Formule : croisillons dorés, large bord poli, écrou central
fn mesh_rim(s: &mut Sketch) {
    let gold = [0.86, 0.62, 0.20];
    s.base(0.15, 0.10, CHROME, BLACK);
    s.brake(0.10);
    const N: usize = 14;
    for k in 0..N {
        let a = k as f32 / N as f32;
        // (les deux nappes ne sont pas à la même hauteur : rien ne scintille)
        for (way, x) in [(1.0, -0.010), (-1.0, -0.013)] {
            s.bar((a, 0.24), (a + way * 1.5 / N as f32, 0.88), (0.045, 0.055), (x + 0.006, x), -0.045, 0.0, gold);
        }
        s.plug((a + 0.5 / N as f32, 0.81), 0.028, (-0.004, -0.02), 6, CHROME);
    }
    s.plug((0.0, 0.0), 0.30, (-0.002, -0.06), 20, gold);
    s.plug((0.0, 0.0), 0.19, (0.006, -0.01), 6, [0.78, 0.06, 0.06]);
    s.plug((0.0, 0.0), 0.09, (0.012, 0.0), 12, CHROME);
}

/// Hypercar : cinq grandes fourches sombres aux arêtes polies
fn forks(s: &mut Sketch) {
    let dark = [0.34, 0.35, 0.38];
    s.base(0.05, 0.085, dark, BLACK);
    for k in 0..5 {
        let a = k as f32 / 5.0;
        s.bar((a, 0.10), (a, 0.50), (0.26, 0.17), (0.002, -0.008), -0.06, 0.0, dark);
        for side in [-1.0, 1.0] {
            let (from, to) = ((a + side * 0.010, 0.46), (a + side * 0.068, 0.97));
            s.bar(from, to, (0.11, 0.075), (-0.0075, -0.004), -0.06, 0.0, dark);
            // (l'arête du dehors)
            s.bar((a + side * 0.020, 0.42), (a + side * 0.074, 0.97), (0.022, 0.026), (-0.004, 0.0), -0.01, 0.0, CHROME);
            s.bar((a, 0.16), (a, 0.44), (0.022, 0.022), (0.004, -0.004), -0.01, side * 0.085, CHROME);
        }
    }
    s.plug((0.0, 0.0), 0.20, (0.006, -0.05), 20, dark);
    s.plug((0.0, 0.0), 0.13, (0.010, 0.0), 6, [0.93, 0.42, 0.04]);
    s.plug((0.0, 0.0), 0.06, (0.012, 0.0), 12, DARK);
}

/// Police : tôle noire de service, cercle et petit chapeau chromés
fn black_steel(s: &mut Sketch) {
    let black = [0.085, 0.088, 0.10];
    s.base(0.07, 0.055, CHROME, [0.02, 0.02, 0.024]);
    s.ring((0.93, -0.012), (0.84, -0.018), black);
    s.pierced(10, 0.50, (0.0, 0.62, 0.78, 0.86), (-0.018, -0.055), black);
    s.ring((0.60, -0.016), (0.52, -0.006), black);
    s.ring((0.52, -0.006), (0.0, -0.006), black);
    s.nuts(5, 0.45, 0.045, (0.004, -0.006), CHROME);
    s.ring((0.36, -0.005), (0.27, 0.006), CHROME);
    s.ring((0.27, 0.006), (0.0, 0.011), CHROME);
}

/// Pompiers : roue de camion en acier poli, dix trous ronds, dix gros écrous
/// et moyeu qui ressort
fn lorry(s: &mut Sketch) {
    s.base(0.10, 0.045, CHROME, dim(STEEL, 0.6));
    s.ring((0.90, -0.030), (0.84, -0.010), SILVER);
    s.ring((0.84, -0.010), (0.50, -0.010), SILVER);
    for k in 0..10 {
        let a = k as f32 / 10.0;
        // (chaque trou : un bourrelet poli autour du noir)
        s.plug((a, 0.68), 0.112, (-0.007, -0.010), 14, CHROME);
        s.plug((a, 0.68), 0.088, (-0.0045, -0.007), 14, BLACK);
    }
    s.ring((0.52, -0.010), (0.46, -0.001), CHROME);
    s.ring((0.46, -0.001), (0.0, -0.001), SILVER);
    s.nuts(10, 0.375, 0.052, (0.008, -0.001), CHROME);
    s.plug((0.0, 0.0), 0.25, (0.006, -0.001), 20, CHROME);
    s.plug((0.0, 0.0), 0.17, (0.012, 0.0), 8, [0.72, 0.06, 0.05]);
}

/// À gagner : dix pétales blancs et un cœur jaune, sur fond d'herbe
fn daisy(s: &mut Sketch) {
    let (white, green, yellow) = ([0.93, 0.93, 0.90], [0.10, 0.38, 0.13], [0.98, 0.76, 0.08]);
    s.base(0.07, 0.030, green, dim(green, 0.55));
    for k in 0..10 {
        let a = k as f32 / 10.0;
        // (un pétale : deux morceaux, et son bout rond)
        s.bar((a, 0.20), (a, 0.70), (0.09, 0.27), (-0.002, -0.004), -0.026, 0.0, white);
        s.plug((a, 0.74), 0.135, (-0.004, -0.026), 14, white);
        s.bar((a, 0.32), (a, 0.70), (0.012, 0.03), (0.0, -0.002), -0.004, 0.0, dim(white, 0.72));
    }
    s.ring((0.31, -0.003), (0.22, 0.007), yellow);
    s.ring((0.22, 0.007), (0.0, 0.010), yellow);
    s.nuts(8, 0.20, 0.022, (0.011, 0.004), [0.80, 0.46, 0.04]);
}

/// À gagner : lame de scie circulaire, dents tout autour
fn saw(s: &mut Sketch) {
    const TEETH: usize = 20;
    s.base(0.05, 0.045, DARK, BLACK);
    s.ring((0.76, -0.010), (0.40, -0.010), SILVER);
    for k in 0..TEETH {
        let a = |t: f32| (k as f32 + t) / TEETH as f32;
        // (dos en pente, puis à pic)
        let q = [s.at(a(0.0), 0.75, -0.010), s.at(a(0.62), 0.92, -0.010), s.at(a(0.86), 0.93, -0.010), s.at(a(1.0), 0.75, -0.010)];
        s.quad(q, Vec3::X, SILVER);
        let tip = [s.at(a(0.56), 0.90, -0.006), s.at(a(0.62), 0.93, -0.006), s.at(a(0.86), 0.94, -0.006), s.at(a(0.90), 0.88, -0.006)];
        s.quad(tip, Vec3::X, [0.95, 0.62, 0.14]);
        let deep = |p: Vec3| Vec3::new(-0.03, p.y, p.z);
        for (u, v, turn) in [(q[0], q[1], -0.2), (q[2], q[3], 0.25)] {
            let out = s.at(a(0.5) + turn, 1.0, 0.0);
            s.quad([u, v, deep(v), deep(u)], out, dim(SILVER, 0.45));
        }
    }
    // (traces de meulage, et quatre fentes)
    s.ring((0.70, -0.009), (0.66, -0.009), STEEL);
    s.ring((0.58, -0.009), (0.55, -0.009), STEEL);
    for k in 0..4 {
        let a = k as f32 / 4.0 + 0.06;
        s.bar((a, 0.48), (a + 0.05, 0.70), (0.028, 0.028), (-0.008, -0.008), -0.012, 0.0, BLACK);
    }
    s.plug((0.0, 0.0), 0.42, (-0.002, -0.012), 24, [0.74, 0.08, 0.06]);
    s.nuts(3, 0.29, 0.045, (0.004, -0.002), CHROME);
    s.plug((0.0, 0.0), 0.15, (0.010, -0.002), 6, CHROME);
}

/// À gagner : cristal de neige à six bras, bleu glacé
fn snowflake(s: &mut Sketch) {
    let (ice, deep) = ([0.72, 0.90, 1.0], [0.05, 0.16, 0.36]);
    s.base(0.07, 0.05, ice, deep);
    for k in 0..6 {
        let a = k as f32 / 6.0;
        s.bar((a, 0.10), (a, 0.94), (0.10, 0.075), (0.002, -0.006), -0.044, 0.0, ice);
        for (d, reach) in [(0.38, 0.20), (0.62, 0.24)] {
            for side in [-1.0, 1.0] {
                // (un piquant, à 60 degrés du bras)
                let tip = Vec2::from_angle(side * PI / 3.0) * reach + Vec2::new(d, 0.0);
                s.bar((a, d), (a + tip.to_angle() / TAU, tip.length()), (0.07, 0.045), (-0.001, -0.005), -0.044, 0.0, ice);
            }
        }
        s.plug((a, 0.90), 0.055, (-0.002, -0.044), 6, [0.93, 0.98, 1.0]);
    }
    s.plug((0.0, 0.0), 0.22, (0.005, -0.044), 6, ice);
    s.plug((0.0, 0.0), 0.12, (0.011, 0.0), 6, [0.24, 0.55, 0.92]);
}

/// À gagner : beignet au glaçage rose, avec ses vermicelles
fn doughnut(s: &mut Sketch) {
    let (dough, icing) = ([0.84, 0.54, 0.25], [0.98, 0.38, 0.62]);
    s.base(0.03, 0.040, dim(dough, 0.8), BLACK);
    // la pâte, bombée
    let bulge = [(0.95, -0.030), (0.92, -0.014), (0.84, -0.002), (0.60, 0.004), (0.40, -0.002), (0.32, -0.014), (0.29, -0.034)];
    for w in bulge.windows(2) {
        s.ring(w[0], w[1], dough);
    }
    // le glaçage, au bord qui coule
    const N: usize = 72;
    let drip = |a: f32| 0.045 * (a * TAU * 5.0).sin() + 0.028 * (a * TAU * 11.0 + 1.0).sin();
    for k in 0..N {
        let (a, b) = (k as f32 / N as f32, (k + 1) as f32 / N as f32);
        let edge = |a: f32| [(0.41 - drip(a) * 0.5, 0.001), (0.46, 0.0055), (0.74, 0.0055), (0.83 + drip(a), 0.001)];
        let (p, q) = (edge(a), edge(b));
        for n in 0..3 {
            let f = [s.at(a, p[n].0, p[n].1), s.at(a, p[n + 1].0, p[n + 1].1), s.at(b, q[n + 1].0, q[n + 1].1), s.at(b, q[n].0, q[n].1)];
            s.quad(f, Vec3::X, icing);
        }
    }
    let colors = [[1.0, 0.95, 0.85], [0.98, 0.80, 0.10], [0.20, 0.62, 0.95], [0.30, 0.78, 0.32], [0.62, 0.28, 0.86]];
    for k in 0..30 {
        // (semés en tournesol : jamais deux au même endroit)
        let (a, d) = ((k as f32 * 0.381_966).fract(), 0.48 + 0.26 * ((k as f32 * 0.618).fract()));
        let tilt = (k as f32 * 2.4).sin();
        s.bar((a - 0.012 * tilt, d - 0.030 * (1.0 - tilt.abs())), (a + 0.012 * tilt, d + 0.032 * (1.0 - tilt.abs()) + 0.004), (0.026, 0.026), (0.010, 0.010), 0.004, 0.0, colors[k % 5]);
    }
    s.plug((0.0, 0.0), 0.15, (-0.012, -0.04), 6, STEEL);
}

// ───────────────────────── Maillages et images ─────────────────────────

fn sketch(n: u8, r: f32) -> Sketch {
    let kind = &RIMS[n as usize % RIMS.len()];
    let hole = r * kind.size;
    let mut s = Sketch { r: hole, cover: 1.0 + 0.012 / hole, quads: Vec::new() };
    (kind.draw)(&mut s);
    s
}

/// La jante d'une roue couchée sur l'axe x (rayon `r`, demi-largeur `half`).
/// `left` : roue de gauche, dont le dehors regarde vers -x. Le dedans, caché
/// par la voiture, n'est qu'un disque sombre.
pub(crate) fn rim_mesh(n: u8, r: f32, half: f32, left: bool) -> Mesh {
    let s = sketch(n, r);
    let inside = {
        let mut b = Sketch { r: s.r, cover: s.cover, quads: Vec::new() };
        b.base(0.08, 0.05, STEEL, BLACK);
        b.plug((0.0, 0.0), 0.3, (0.0, -0.05), 12, DARK);
        b.quads
    };
    let (mut pos, mut nrm, mut col, mut idx) = (Vec::new(), Vec::new(), Vec::<[f32; 4]>::new(), Vec::<u32>::new());
    for (quads, mirror) in [(s.quads, left), (inside, !left)] {
        for (mut q, c) in quads {
            for p in &mut q {
                p.x = if mirror { -half - p.x } else { half + p.x };
            }
            if mirror {
                q.reverse();
            }
            let n = (q[2] - q[0]).cross(q[3] - q[1]).normalize_or_zero();
            let c = Color::srgb(c[0].min(1.0), c[1].min(1.0), c[2].min(1.0)).to_linear();
            let base = pos.len() as u32;
            for p in q {
                pos.push(p.to_array());
                nrm.push(n.to_array());
                col.push([c.red, c.green, c.blue, 1.0]);
            }
            idx.extend([0, 1, 2, 0, 2, 3].map(|k| base + k));
        }
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nrm)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, col)
        .with_inserted_indices(Indices::U32(idx))
}

/// Métal de toutes les jantes
pub(crate) fn rim_metal() -> StandardMaterial {
    StandardMaterial { base_color: Color::WHITE, metallic: 0.85, perceptual_roughness: 0.24, ..default() }
}

/// L'image d'une jante dans son pneu, vue de face, d'après les mêmes maillages
/// qu'en jeu
pub(crate) fn rim_photo(n: u8) -> Vec<u8> {
    let (r, half) = (0.45, 0.15);
    let light = Vec3::new(0.62, 0.62, -0.48).normalize();
    let tyre = super::tyres::tyre_around(super::tyres::TyreStyle::Route, r, half, r * RIMS[n as usize].size);
    let rubber = |c: [f32; 4], _: Vec3| [0.028, 0.029, 0.033].map(|v| v * c[0] * 0.9);
    // reflet : la pente d'une face change beaucoup sa clarté, comme sur du métal poli
    let metal = |c: [f32; 4], n: Vec3| [c[0], c[1], c[2]].map(|v| v * (0.62 + 0.62 * n.dot(light).max(0.0)));
    photo(&[(tyre, &rubber), (rim_mesh(n, r, half, false), &metal)], Quat::IDENTITY)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Une jante va sur toute roue sans en dépasser, et ne laisse aucun jour
    /// entre elle et le pneu
    #[test]
    fn every_rim_fits_every_wheel() {
        for n in 0..RIMS.len() as u8 {
            for (r, half) in [(0.375, 0.15), (0.45, 0.225), (0.45, 0.15), (0.55, 0.16), (0.6, 0.15)] {
                let name = RIMS[n as usize].name;
                let s = sketch(n, r);
                let far = s.quads.iter().flat_map(|q| q.0).map(|p| p.y.hypot(p.z)).fold(0.0, f32::max);
                let high = s.quads.iter().flat_map(|q| q.0).map(|p| p.x).fold(f32::MIN, f32::max);
                let deep = s.quads.iter().flat_map(|q| q.0).map(|p| p.x).fold(f32::MAX, f32::min);
                assert!(high <= 0.0121, "{name} : dépasse du pneu de {high}");
                assert!(deep > -half, "{name} : trop profonde");
                assert!(far < r - 0.04, "{name} : {far} pour une roue de {r}");
                assert!(s.quads.len() < 1400, "{name} : {} faces", s.quads.len());
            }
        }
    }

    /// Chaque voiture du jeu a sa jante à elle
    #[test]
    fn every_car_has_its_own_rim() {
        let (cars, _) = load_cars();
        let mut seen = Vec::new();
        for c in &cars {
            let n = rim_index(&c.rim);
            assert!(n.is_some(), "{} : jante « {} » inconnue", c.id, c.rim);
            assert!(!seen.contains(&n), "{} : jante déjà prise", c.id);
            seen.push(n);
        }
    }
}

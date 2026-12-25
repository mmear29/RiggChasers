//! La ville, la nuit : immeubles, boulevard tout autour du circuit, voie
//! rapide, grande roue, enseignes. Les voitures roulent, la roue tourne, et
//! les lampadaires au bord de la piste l'éclairent vraiment.

use super::*;

/// Côté d'un pâté de maisons (m), et largeur des rues
const BLOCK: f32 = 34.0;
const STREET: f32 = 14.0;
/// De la piste au boulevard, et largeur du boulevard qui fait le tour
const PARK: f32 = 24.0;
const AVENUE: f32 = 16.0;
/// Où s'arrête la ville (m au-delà du boulevard)
const REACH: f32 = 400.0;
const SECTORS: usize = 12;
/// Au-dessus de cette hauteur (m), un immeuble est un gratte-ciel
const TALL: f32 = 70.0;
/// Hauteur de la voie rapide
const HIGHWAY: f32 = 13.0;

const WARM: Vec3 = Vec3::new(1.0, 0.50, 0.12);
const CREAM: Vec3 = Vec3::new(1.0, 0.74, 0.36);
const COOL: Vec3 = Vec3::new(0.30, 0.62, 1.0);
const PINK: Vec3 = Vec3::new(1.0, 0.015, 0.36);
const CYAN: Vec3 = Vec3::new(0.0, 0.72, 0.95);
const GOLD: Vec3 = Vec3::new(1.0, 0.44, 0.0);
const GREEN: Vec3 = Vec3::new(0.02, 0.85, 0.25);
const VIOLET: Vec3 = Vec3::new(0.38, 0.06, 1.0);
const RED: Vec3 = Vec3::new(0.95, 0.01, 0.01);
const NEONS: [Vec3; 6] = [PINK, CYAN, GOLD, GREEN, VIOLET, RED];
const HAZE: Vec3 = Vec3::new(0.050, 0.035, 0.150);

struct City {
    center: Vec2,
    /// Bord extérieur du boulevard
    lo: Vec2,
    hi: Vec2,
    solid: Vec<Shape>,
    glow: Shape,
    lamps: Vec<Lamp>,
}

impl City {
    fn sector(&mut self, p: Vec3) -> &mut Shape {
        let a = (p.x - self.center.x).atan2(p.z - self.center.y) / TAU + 0.5;
        &mut self.solid[((a * SECTORS as f32) as usize).min(SECTORS - 1)]
    }
    /// Mètres au-delà du boulevard (0 dedans)
    fn away(&self, p: Vec2) -> f32 {
        (self.lo - p).max(p - self.hi).max(Vec2::ZERO).length()
    }
    /// La nuit bleuit et éclaircit ce qui est loin
    fn haze(&self, c: Vec3, p: Vec3, most: f32) -> Vec4 {
        let k = (self.away(p.xz()) / 420.0).clamp(0.0, 1.0).powf(0.8) * most;
        c.lerp(HAZE, k).extend(1.0)
    }
    /// Boîte orientée (demi-axes u, v, w), éclairée par la lune ou lumineuse
    fn beam(&mut self, c: Vec3, u: Vec3, v: Vec3, w: Vec3, color: Vec3, lit: bool) {
        let moon = Vec3::new(0.35, 0.8, 0.45).normalize();
        for (n, a, b) in [(u, v, w), (-u, w, v), (v, w, u), (-v, u, w), (w, u, v), (-w, v, u)] {
            let dir = n.normalize_or_zero();
            if dir.y < -0.9 && c.y < 4.0 {
                continue;
            }
            let k = if lit { 0.86 + 0.14 * dir.dot(moon) } else { 0.62 + 0.38 * dir.dot(moon) };
            let tint = self.haze(color * k, c, if lit { 0.25 } else { 0.85 });
            self.sector(c).quad([c + n - a - b, c + n + a - b, c + n + a + b, c + n - a + b], [tint; 4]);
        }
    }
    fn cube(&mut self, lo: Vec3, hi: Vec3, color: Vec3, lit: bool) {
        let h = (hi - lo) * 0.5;
        self.beam((lo + hi) * 0.5, Vec3::X * h.x, Vec3::Y * h.y, Vec3::Z * h.z, color, lit);
    }
    fn halo(&mut self, c: Vec3, u: Vec3, v: Vec3, color: Vec3, power: f32) {
        self.glow.halo(c, u, v, color, power);
    }
    /// Halo tourné vers le circuit
    fn aura(&mut self, c: Vec3, w: f32, h: f32, color: Vec3, power: f32) {
        let to = (self.center - c.xz()).normalize_or_zero();
        let side = Vec3::new(-to.y, 0.0, to.x);
        self.halo(c + Vec3::new(to.x, 0.0, to.y) * 0.6, side * w, Vec3::Y * h, color, power);
    }
    fn lamp(&mut self, p: Vec2, toward: Vec2, color: Vec3) {
        let base = Vec3::new(p.x, 0.0, p.y);
        let arm = Vec3::new(toward.x, 0.0, toward.y);
        let pole = Vec3::new(0.05, 0.055, 0.09);
        self.cube(base + Vec3::new(-0.15, 0.0, -0.15), base + Vec3::new(0.15, 7.5, 0.15), pole, false);
        self.beam(base + arm * 1.0 + Vec3::Y * 7.5, arm * 1.1, Vec3::Y * 0.12, Vec3::new(-arm.z, 0.0, arm.x) * 0.12, pole, false);
        let head = base + arm * 1.9 + Vec3::Y * 7.3;
        self.cube(head - Vec3::new(0.45, 0.15, 0.45), head + Vec3::new(0.45, 0.15, 0.45), color.lerp(Vec3::ONE, 0.4), true);
        self.halo(Vec3::new(head.x, 0.27, head.z), Vec3::X * 7.5, Vec3::Z * 7.5, color, 0.34);
        self.aura(head, 2.6, 2.6, color, 0.38);
    }
    fn tree(&mut self, p: Vec2, s: f32) {
        let b = Vec3::new(p.x, 0.2, p.y);
        self.cube(b + Vec3::new(-0.2, 0.0, -0.2) * s, b + Vec3::new(0.2, 2.0, 0.2) * s, Vec3::new(0.07, 0.035, 0.03), false);
        for (r, y0, y1) in [(1.3, 1.6, 3.0), (0.9, 3.0, 3.9)] {
            self.cube(b + Vec3::new(-r, y0, -r) * s, b + Vec3::new(r, y1, r) * s, Vec3::new(0.02, 0.10, 0.075), false);
        }
    }
    /// Mot en voxels lumineux sur un panneau : `right` le long du texte,
    /// `out` vers le lecteur ; `tall` : lettres les unes sous les autres
    fn sign(&mut self, at: Vec3, right: Vec3, out: Vec3, word: &str, px: f32, color: Vec3, tall: bool) {
        let n = word.chars().count() as f32;
        let (w, h) = if tall { (7.0, n * 6.0 + 1.0) } else { (n * 6.0 + 1.0, 7.0) };
        self.beam(at, right * (w * px * 0.5), Vec3::Y * (h * px * 0.5), out * 0.2, Vec3::new(0.018, 0.015, 0.04), false);
        // cadre
        for (dx, dy, a, b) in [(0.0, h * 0.5, w * 0.5, 0.12), (0.0, -h * 0.5, w * 0.5, 0.12), (w * 0.5, 0.0, 0.12, h * 0.5), (-w * 0.5, 0.0, 0.12, h * 0.5)] {
            self.beam(at + right * (dx * px) + Vec3::Y * (dy * px), right * (a * px), Vec3::Y * (b * px), out * 0.3, color * 0.75, true);
        }
        for (k, ch) in word.chars().enumerate() {
            let rows = letter(ch);
            let origin = if tall { Vec2::new(-2.0, h * 0.5 - 1.5 - k as f32 * 6.0) } else { Vec2::new(-w * 0.5 + 1.5 + k as f32 * 6.0, 2.0) };
            for (j, row) in rows.iter().enumerate() {
                for i in 0..5 {
                    if row >> (4 - i) & 1 == 1 {
                        let c = at + right * ((origin.x + i as f32) * px) + Vec3::Y * ((origin.y - j as f32) * px) + out * 0.3;
                        self.beam(c, right * (px * 0.47), Vec3::Y * (px * 0.47), out * 0.2, color.lerp(Vec3::ONE, 0.06), true);
                    }
                }
            }
        }
        let (gw, gh) = (w * px * 0.5 + 5.0, h * px * 0.5 + 5.0);
        self.halo(at + out * 1.2, right * gw, Vec3::Y * gh, color, 0.26);
    }

    /// Un immeuble : étages éclairés, corniches, toit garni
    fn tower(&mut self, lo: Vec2, hi: Vec2, y0: f32, h: f32, seed: i32, crown: bool) {
        let mid = (lo + hi) * 0.5;
        let d = self.away(mid);
        let near = d < 90.0;
        const WALLS: [Vec3; 7] = [
            Vec3::new(0.030, 0.032, 0.085),
            Vec3::new(0.060, 0.030, 0.090),
            Vec3::new(0.095, 0.040, 0.045),
            Vec3::new(0.025, 0.055, 0.085),
            Vec3::new(0.055, 0.055, 0.085),
            Vec3::new(0.085, 0.055, 0.050),
            Vec3::new(0.022, 0.022, 0.055),
        ];
        let wall = WALLS[(dice(seed, 1, 0) * 6.99) as usize] * 0.5;
        let (a, b) = (Vec3::new(lo.x, y0, lo.y), Vec3::new(hi.x, y0 + h, hi.y));
        self.cube(a, b, wall, false);
        // fenêtres : plus grosses au loin (sinon elles scintillent)
        let (pitch, floor) = if near { (2.5, 3.0) } else if d < 220.0 { (3.2, 3.6) } else { (5.0, 5.0) };
        let style = (dice(seed, 2, 0) * 4.0) as usize;
        let share = 0.22 + 0.38 * dice(seed, 3, 0);
        let main = [WARM, CREAM, COOL, CREAM, WARM][(dice(seed, 4, 0) * 4.99) as usize];
        let floors = ((h - 1.0) / floor) as i32;
        for (n, u, half, len) in [
            (Vec3::X, Vec3::NEG_Z, (hi.x - lo.x) * 0.5, hi.y - lo.y),
            (Vec3::NEG_X, Vec3::Z, (hi.x - lo.x) * 0.5, hi.y - lo.y),
            (Vec3::Z, Vec3::X, (hi.y - lo.y) * 0.5, hi.x - lo.x),
            (Vec3::NEG_Z, Vec3::NEG_X, (hi.y - lo.y) * 0.5, hi.x - lo.x),
        ] {
            // (façades qui tournent le dos au circuit : personne ne les voit)
            if n.xz().dot(self.center - mid) < -20.0 {
                continue;
            }
            let face = Vec3::new(mid.x, y0, mid.y) + n * (half + 0.05);
            let count = ((len - 1.0) / pitch) as i32;
            let side = (n.x * 2.0 + n.z * 3.0) as i32;
            for f in 0..floors {
                let whole = dice(seed, f, 77) < 0.07; // étage de bureaux allumé en entier
                for k in 0..count {
                    let x = (k as f32 + 0.5 - count as f32 * 0.5) * pitch;
                    let y = 1.0 + (f as f32 + 0.5) * floor;
                    let r = dice(seed.wrapping_mul(31) + side, f, k);
                    let on = whole || r < share && !(style == 3 && k % 3 == 2);
                    if !on && !near {
                        continue;
                    }
                    let t = dice(seed + side, k, f + 500);
                    let color = if !on {
                        wall * 1.4 + Vec3::new(0.003, 0.005, 0.016)
                    } else {
                        let c = if t > 0.975 { NEONS[(t * 4000.0) as usize % 6] } else if t > 0.86 { COOL } else { main };
                        c * (0.45 + 0.55 * dice(k, seed, f))
                    };
                    let (w, v) = match style {
                        0 => (pitch * 0.30, floor * 0.30),
                        1 => (pitch * 0.40, floor * 0.22), // bandeaux
                        2 => (pitch * 0.22, floor * 0.38), // hautes et étroites
                        _ => (pitch * 0.33, floor * 0.33),
                    };
                    let c = face + u * x + Vec3::Y * y;
                    let tint = self.haze(color, c, 0.3);
                    self.sector(c).quad([c - u * w - Vec3::Y * v, c + u * w - Vec3::Y * v, c + u * w + Vec3::Y * v, c - u * w + Vec3::Y * v], [tint; 4]);
                }
            }
        }
        // corniches et angles, là où on les voit
        if near {
            let step = 3 + (dice(seed, 5, 0) * 4.0) as i32;
            for f in (step..floors).step_by(step as usize) {
                let y = y0 + 1.0 + f as f32 * floor;
                self.cube(Vec3::new(lo.x - 0.35, y - 0.2, lo.y - 0.35), Vec3::new(hi.x + 0.35, y + 0.2, hi.y + 0.35), wall * 1.5, false);
            }
        }
        // acrotère, et liseré de néon de quelques-uns
        let e = 0.5;
        let neon = crown && dice(seed, 6, 0) < if h > 60.0 { 0.45 } else { 0.16 };
        let rim = if neon { NEONS[(dice(seed, 7, 0) * 5.99) as usize] } else { wall * 1.7 };
        let top = y0 + h;
        for (x0, z0, x1, z1) in [(lo.x - e, lo.y - e, hi.x + e, lo.y + e), (lo.x - e, hi.y - e, hi.x + e, hi.y + e), (lo.x - e, lo.y, lo.x + e, hi.y), (hi.x - e, lo.y, hi.x + e, hi.y)] {
            self.cube(Vec3::new(x0, top - 0.1, z0), Vec3::new(x1, top + 1.0, z1), rim, neon);
        }
        if !crown {
            return;
        }
        // sur le toit
        let r = dice(seed, 8, 0);
        let c = Vec3::new(mid.x, top, mid.y);
        if h > 85.0 {
            let up = 12.0 + 22.0 * r;
            self.cube(c + Vec3::new(-2.5, 0.0, -2.5), c + Vec3::new(2.5, 4.0, 2.5), wall * 1.3, false);
            self.cube(c + Vec3::new(-0.45, 4.0, -0.45), c + Vec3::new(0.45, up, 0.45), wall * 2.2, false);
            self.cube(c + Vec3::new(-0.9, up, -0.9), c + Vec3::new(0.9, up + 1.8, 0.9), RED, true);
            self.aura(c + Vec3::Y * (up + 0.9), 7.0, 7.0, RED, 0.45);
        } else if near && r < 0.35 {
            // château d'eau
            let (w, dark) = (Vec3::new(0.11, 0.055, 0.04), Vec3::new(0.04, 0.03, 0.05));
            for (x, z) in [(-1.3, -1.3), (1.3, -1.3), (-1.3, 1.3), (1.3, 1.3)] {
                self.cube(c + Vec3::new(x - 0.15, 0.0, z - 0.15), c + Vec3::new(x + 0.15, 2.6, z + 0.15), dark, false);
            }
            self.cube(c + Vec3::new(-2.0, 2.5, -1.4), c + Vec3::new(2.0, 5.6, 1.4), w, false);
            self.cube(c + Vec3::new(-1.4, 2.5, -2.0), c + Vec3::new(1.4, 5.6, 2.0), w, false);
            self.cube(c + Vec3::new(-1.0, 5.6, -1.0), c + Vec3::new(1.0, 6.4, 1.0), dark, false);
        } else if near {
            for k in 0..3 {
                let o = Vec3::new((dice(seed, k, 21) - 0.5) * 7.0, 0.0, (dice(seed, k, 22) - 0.5) * 7.0);
                self.cube(c + o - Vec3::new(1.0, 0.0, 0.8), c + o + Vec3::new(1.0, 1.3, 0.8), Vec3::new(0.09, 0.09, 0.13), false);
            }
        }
    }

    /// Immeuble simple, ou tour à étages en retrait
    fn building(&mut self, lo: Vec2, hi: Vec2, h: f32, seed: i32) {
        // rez-de-chaussée : vitrines éclairées
        let d = self.away((lo + hi) * 0.5);
        if d < 60.0 {
            let c = [CREAM, WARM, CYAN, PINK, CREAM, GOLD][(dice(seed, 30, 0) * 5.99) as usize];
            let (a, b) = (lo - Vec2::splat(0.25), hi + Vec2::splat(0.25));
            self.cube(Vec3::new(a.x, 0.9, a.y), Vec3::new(b.x, 3.0, b.y), c * 0.75, true);
            let n = ((b - a).max_element() / 3.0).round().clamp(3.0, 12.0) as i32;
            let dark = Vec3::new(0.02, 0.02, 0.05);
            for k in 1..n {
                let t = k as f32 / n as f32;
                let (x, z) = (a.x.lerp(b.x, t), a.y.lerp(b.y, t));
                self.cube(Vec3::new(x - 0.3, 0.2, a.y - 0.1), Vec3::new(x + 0.3, 3.4, b.y + 0.1), dark, false);
                self.cube(Vec3::new(a.x - 0.1, 0.2, z - 0.3), Vec3::new(b.x + 0.1, 3.4, z + 0.3), dark, false);
            }
            // auvent
            self.cube(Vec3::new(a.x - 1.0, 3.2, a.y - 1.0), Vec3::new(b.x + 1.0, 3.7, b.y + 1.0), c * 0.35, false);
        }
        if h > TALL {
            let s = hi - lo;
            let k1 = 0.45 + 0.2 * dice(seed, 31, 0);
            self.tower(lo, hi, 0.0, h * k1, seed, false);
            self.tower(lo + s * 0.12, hi - s * 0.12, h * k1, h * 0.3, seed, false);
            self.tower(lo + s * 0.25, hi - s * 0.25, h * (k1 + 0.3), h * (0.7 - k1), seed, true);
        } else {
            self.tower(lo, hi, 0.0, h, seed, true);
        }
    }

    /// Les pieds de la grande roue ; renvoie son moyeu et ses axes (vers le
    /// circuit, et de côté)
    fn wheel(&mut self, at: Vec2, r: f32) -> (Vec3, Vec3, Vec3) {
        let to = (self.center - at).normalize_or_zero();
        let (out, side) = (Vec3::new(to.x, 0.0, to.y), Vec3::new(-to.y, 0.0, to.x));
        let hub = Vec3::new(at.x, r + 7.0, at.y);
        for s in [-1.0, 1.0] {
            for k in [-1.0, 1.0] {
                let foot = Vec3::new(at.x, 0.0, at.y) + side * (k * r * 0.55) + out * (s * 4.0);
                let top = hub + out * (s * 2.2);
                let d = (top - foot) * 0.5;
                self.beam((foot + top) * 0.5, d, side * 0.6, out * 0.6, STEEL, false);
            }
        }
        self.aura(hub + out * 3.0, r * 1.45, r * 1.45, VIOLET, 0.34);
        (hub, out, side)
    }

    /// Voie rapide sur piliers, le long de x ; `streets` : rues qui passent
    /// dessous (pas de pilier au milieu)
    fn viaduct(&mut self, z: f32, x0: f32, x1: f32, streets: &[f32]) {
        const Y: f32 = HIGHWAY;
        let concrete = Vec3::new(0.085, 0.085, 0.14);
        let n = ((x1 - x0) / 24.0) as i32;
        for k in 0..n {
            let x = x0 + (k as f32 + 0.5) * 24.0;
            self.cube(Vec3::new(x - 12.0, Y - 1.6, z - 7.5), Vec3::new(x + 12.0, Y, z + 7.5), concrete, false);
            if streets.iter().all(|s| (s - x).abs() > STREET * 0.5 + 1.0) {
                self.cube(Vec3::new(x - 1.4, 0.0, z - 2.5), Vec3::new(x + 1.4, Y - 1.6, z + 2.5), concrete * 0.8, false);
            }
            for s in [-1.0, 1.0] {
                self.cube(Vec3::new(x - 12.0, Y, z + s * 7.5 - 0.25), Vec3::new(x + 12.0, Y + 1.0, z + s * 7.5 + 0.25), concrete * 1.2, false);
                self.cube(Vec3::new(x - 12.0, Y - 0.6, z + s * 7.65 - 0.2), Vec3::new(x + 12.0, Y - 0.25, z + s * 7.65 + 0.2), if s > 0.0 { CYAN } else { PINK }, true);
            }
            self.lamp_at(Vec3::new(x, Y, z), WARM);
        }
    }
    fn lamp_at(&mut self, p: Vec3, color: Vec3) {
        self.cube(p - Vec3::new(0.15, 0.0, 0.15), p + Vec3::new(0.15, 7.0, 0.15), Vec3::new(0.05, 0.055, 0.09), false);
        for s in [-1.0, 1.0] {
            let h = p + Vec3::new(0.0, 7.0, 1.6 * s);
            self.cube(h - Vec3::new(0.3, 0.12, 0.9), h + Vec3::new(0.3, 0.12, 0.9), color.lerp(Vec3::ONE, 0.4), true);
        }
        self.aura(p + Vec3::Y * 7.0, 3.6, 3.0, color, 0.4);
    }
}

/// Lettres de 5 cases sur 5
pub(crate) fn letter(c: char) -> [u8; 5] {
    match c {
        'A' => [0b01110, 0b10001, 0b11111, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b11110, 0b10001, 0b11110],
        'C' => [0b01111, 0b10000, 0b10000, 0b10000, 0b01111],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b11110, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b11110, 0b10000, 0b10000],
        'G' => [0b01111, 0b10000, 0b10011, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b11111, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b01110],
        'K' => [0b10001, 0b10010, 0b11100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b11110, 0b10000, 0b10000],
        'R' => [0b11110, 0b10001, 0b11110, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b01110, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'Z' => [0b11111, 0b00010, 0b00100, 0b01000, 0b11111],
        _ => [0; 5],
    }
}

const STEEL: Vec3 = Vec3::new(0.16, 0.16, 0.26);

/// La partie qui tourne de la roue, autour de l'origine
fn wheel_mesh(r: f32, out: Vec3, side: Vec3) -> Mesh {
    const N: usize = 24;
    let mut m = Shape::default();
    let dir = |k: usize, half: f32| {
        let a = (k as f32 + half) / N as f32 * TAU;
        (side * a.sin() + Vec3::Y * a.cos(), side * a.cos() - Vec3::Y * a.sin())
    };
    for k in 0..N {
        let color = NEONS[[0, 4, 1, 3, 2, 5][k / 4 % 6]];
        let (d, t) = dir(k, 0.0);
        for s in [-1.6, 1.6] {
            m.beam(d * (r * 0.5) + out * s, d * (r * 0.5), t * 0.14, out * 0.14, if k % 2 == 0 { color * 0.7 } else { STEEL });
            let (e, et) = dir(k, 0.5);
            m.beam(e * (r * 0.99) + out * s, et * (r * PI / N as f32 * 1.02), e * 0.38, out * 0.3, color);
            m.beam(e * (r * 0.62) + out * s, et * (r * 0.62 * PI / N as f32 * 1.02), e * 0.22, out * 0.2, CREAM * 0.8);
        }
    }
    m.beam(Vec3::ZERO, side * 2.0, Vec3::Y * 2.0, out * 2.6, GOLD);
    m.mesh()
}

/// Une voiture de la ville (avant : -Z) : la carrosserie, et ses lumières
fn car_meshes(paint: Vec3) -> (Mesh, Mesh) {
    let (mut m, mut glow) = (Shape::default(), Shape::default());
    let (f, s) = (Vec3::NEG_Z, Vec3::X);
    m.beam(Vec3::Y * 0.75, f * 2.1, Vec3::Y * 0.4, s * 0.95, paint);
    m.beam(Vec3::Y * 1.4 - f * 0.2, f * 1.1, Vec3::Y * 0.3, s * 0.8, Vec3::new(0.03, 0.04, 0.08));
    for k in [-0.65, 0.65] {
        m.beam(Vec3::Y * 0.8 + f * 2.12 + s * k, f * 0.05, Vec3::Y * 0.15, s * 0.22, Vec3::new(1.0, 0.95, 0.75));
        m.beam(Vec3::Y * 0.8 - f * 2.12 + s * k, f * 0.05, Vec3::Y * 0.13, s * 0.22, RED);
        glow.halo(Vec3::Y * 0.8 + f * 2.3 + s * k, s * 0.8, Vec3::Y * 0.8, CREAM, 0.5);
        glow.halo(Vec3::Y * 0.8 - f * 2.3 + s * k, s * 0.6, Vec3::Y * 0.6, RED, 0.4);
    }
    glow.halo(f * 6.5 + Vec3::Y * 0.12, f * 4.8, s * 2.2, CREAM, 0.30);
    glow.halo(-f * 3.2 + Vec3::Y * 0.12, f * 1.8, s * 1.6, RED, 0.16);
    (m.mesh(), glow.mesh())
}

/// Les modèles de voitures, partagés par toute la circulation
struct Traffic {
    models: Vec<(Handle<Mesh>, Handle<Mesh>)>,
    share: f32,
    speed: f32,
    seed: i32,
}

impl Traffic {
    /// Une voiture de plus (ou pas, selon le réglage)
    fn car(&mut self, w: &mut Maker, y: f32, yaw: f32, mover: impl Fn(f32) -> Mover) {
        self.seed += 1;
        if dice(self.seed, 7, 41) >= self.share {
            return;
        }
        let (body, glow) = self.models[(dice(self.seed, 3, 9) * 4.99) as usize].clone();
        let tf = Transform::from_xyz(0.0, y, 0.0).with_rotation(Quat::from_rotation_y(yaw));
        let mats = w.mats.clone();
        let car = w.part(&body, &mats.bright, tf, Some(mover(self.speed)));
        w.commands.entity(car).with_children(|p| {
            p.spawn((Mesh3d(glow), MeshMaterial3d(mats.glow.clone()), Transform::default(), bevy::pbr::NotShadowCaster));
        });
    }
    /// Une file de voitures sur une rue droite, de `a` à `b`
    fn lane(&mut self, w: &mut Maker, a: Vec3, b: Vec3, gap: f32, pace: f32) {
        let (length, dir) = (a.distance(b), (b - a).normalize_or(Vec3::X));
        for k in 0..(length / gap) as i32 {
            let start = (k as f32 + 0.6 * dice(k, self.seed, 5)) * gap;
            self.car(w, a.y, (-dir.x).atan2(-dir.z), |v| Mover::Street { from: a, dir, length, start, speed: v * pace });
        }
    }
}

/// Lampadaires au bord de la piste, dehors, d'un côté puis de l'autre : ce
/// sont eux qui l'éclairent
fn track_lamps(city: &mut City, lay: &TrackLayout) {
    let wanted = CITY_LAMPS.get();
    if wanted == 0 {
        return;
    }
    let step = (lay.length / wanted as f32).max(12.0);
    let count = (lay.length / step) as usize;
    for k in 0..count {
        let u = (k as f32 + 0.5) / count as f32 * TAU;
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let edge = lay.mid_r + side * lay.half_w;
        let p = lay.point(u, edge + side * 2.4);
        // (piste repliée, ajoutée ou effacée à cet endroit : pas de lampadaire)
        if (lay.edge_distance(p) - 2.4).abs() > 1.0 {
            continue;
        }
        let toward = (lay.point(u, edge) - p).normalize_or_zero();
        let color = [WARM, PINK, WARM, CYAN, WARM, VIOLET][k % 6];
        let h = outside_height(lay, p);
        let (base, arm) = (Vec3::new(p.x, h - 0.5, p.y), Vec3::new(toward.x, 0.0, toward.y));
        let pole = Vec3::new(0.05, 0.055, 0.09);
        city.cube(base - Vec3::new(0.15, 0.0, 0.15), base + Vec3::new(0.15, 8.0, 0.15), pole, false);
        city.beam(base + arm * 1.5 + Vec3::Y * 8.0, arm * 1.6, Vec3::Y * 0.12, Vec3::new(-arm.z, 0.0, arm.x) * 0.12, pole, false);
        let head = base + arm * 3.0 + Vec3::Y * 7.8;
        city.beam(head, arm * 0.7, Vec3::Y * 0.15, Vec3::new(-arm.z, 0.0, arm.x) * 0.3, color.lerp(Vec3::ONE, 0.4), true);
        city.aura(head, 2.2, 2.2, color, 0.35);
        city.lamps.push(Lamp { at: head - Vec3::Y * 0.4, color: color.lerp(Vec3::ONE, 0.12), power: 4200.0, range: 38.0 });
    }
}

/// Pose la ville autour du circuit
pub(crate) fn spawn(w: &mut Maker) {
    let lay = w.lay.clone();
    let park = (lay.bounds.0 - Vec2::splat(PARK), lay.bounds.1 + Vec2::splat(PARK));
    let (lo, hi) = (park.0 - Vec2::splat(AVENUE), park.1 + Vec2::splat(AVENUE));
    let mut city = City { center: (lo + hi) * 0.5, lo, hi, solid: (0..SECTORS).map(|_| Shape::default()).collect(), glow: Shape::default(), lamps: Vec::new() };
    let center = city.center;

    // le sol : asphalte partout au-delà du parc
    let road = Vec3::new(0.022, 0.023, 0.045);
    let far = Vec2::splat(REACH + 60.0);
    for (a, b) in [
        (lo - far, Vec2::new(hi.x + far.x, park.0.y)),
        (Vec2::new(lo.x - far.x, park.1.y), hi + far),
        (Vec2::new(lo.x - far.x, park.0.y), Vec2::new(park.0.x, park.1.y)),
        (Vec2::new(park.1.x, park.0.y), Vec2::new(hi.x + far.x, park.1.y)),
    ] {
        let c = Vec3::new((a.x + b.x) * 0.5, 0.0, (a.y + b.y) * 0.5);
        let tint = road.extend(1.0);
        city.sector(c).quad([Vec3::new(a.x, 0.02, a.y), Vec3::new(a.x, 0.02, b.y), Vec3::new(b.x, 0.02, b.y), Vec3::new(b.x, 0.02, a.y)], [tint; 4]);
    }
    // le boulevard : trottoir, lignes, lampadaires, voitures
    let kerb = Vec3::new(0.10, 0.10, 0.16);
    let sides = [
        (Vec2::new(park.0.x, park.0.y), Vec2::X, Vec2::NEG_Y, park.1.x - park.0.x),
        (Vec2::new(park.1.x, park.1.y), Vec2::NEG_X, Vec2::Y, park.1.x - park.0.x),
        (Vec2::new(park.1.x, park.0.y), Vec2::Y, Vec2::X, park.1.y - park.0.y),
        (Vec2::new(park.0.x, park.1.y), Vec2::NEG_Y, Vec2::NEG_X, park.1.y - park.0.y),
    ];
    for (from, along, out, len) in sides {
        let v3 = |p: Vec2, y: f32| Vec3::new(p.x, y, p.y);
        city.beam(v3(from + along * len * 0.5 - out * 0.6, 0.1), v3(along, 0.0) * (len * 0.5 + 1.2), Vec3::Y * 0.12, v3(out, 0.0) * 1.0, kerb, false);
        for k in 0..(len / 7.0) as i32 {
            let c = from + along * (k as f32 * 7.0 + 3.5) + out * (AVENUE * 0.5);
            city.beam(v3(c, 0.04), v3(along, 0.0) * 1.6, Vec3::Y * 0.02, v3(out, 0.0) * 0.12, Vec3::new(0.45, 0.38, 0.12), false);
        }
        for k in 0..=(len / 20.0) as i32 {
            city.lamp(from + along * (k as f32 * 20.0) - out * 0.8, out, WARM);
        }
    }

    // repères : grande roue, voie rapide
    let viaduct = lo.y - 2.0 - BLOCK - STREET - BLOCK * 0.5;
    let wheel = Vec2::new(hi.x + 2.0 + BLOCK * 0.5, center.y + 26.0);
    // milieux des rues de part et d'autre du boulevard
    let streets = |lo: f32, hi: f32| {
        let at = |k: i32| 2.0 + BLOCK + STREET * 0.5 + k as f32 * (BLOCK + STREET);
        [lo - at(1), lo - at(0), hi + at(0), hi + at(1)]
    };
    let (across, along) = (streets(lo.x, hi.x), streets(lo.y, hi.y));
    city.viaduct(viaduct, lo.x - 330.0, hi.x + 330.0, &across);
    let (hub, out, side) = city.wheel(wheel, 30.0);
    let mesh = w.meshes.add(wheel_mesh(30.0, out, side));
    let mats = w.mats.clone();
    let turns = CITY_WHEEL.get() / 60.0;
    // (dans le même sens que ses nacelles)
    let spin = Mover::Spin { axis: side.cross(Vec3::Y), base: Quat::IDENTITY, speed: -turns };
    w.part(&mesh, &mats.bright, Transform::from_translation(hub), Some(spin));
    for k in 0..12 {
        let mut cabin = Shape::default();
        let color = NEONS[[0, 4, 1, 3, 2, 5][k / 2]];
        cabin.beam(Vec3::Y * -1.8, side * 1.3, Vec3::Y * 1.1, out * 1.3, color * 0.35);
        cabin.beam(Vec3::Y * -1.6, side * 1.35, Vec3::Y * 0.45, out * 1.35, CREAM);
        let mesh = w.meshes.add(cabin.mesh());
        w.part(&mesh, &mats.bright, Transform::from_translation(hub), Some(Mover::Cabin { hub, side, radius: 30.3, start: k as f32 / 12.0, speed: turns }));
    }

    // la circulation : boulevard (deux files dans chaque sens), rues, voie rapide
    let paints = [Vec3::new(0.25, 0.03, 0.04), Vec3::new(0.05, 0.10, 0.28), Vec3::new(0.30, 0.30, 0.34), Vec3::new(0.32, 0.20, 0.03), Vec3::new(0.03, 0.18, 0.16)];
    let models = paints.map(|p| {
        let (a, b) = car_meshes(p);
        (w.meshes.add(a), w.meshes.add(b))
    });
    let mut traffic = Traffic { models: models.into(), share: CITY_TRAFFIC.get(), speed: CITY_TRAFFIC_SPEED.get(), seed: 0 };
    for (inset, sense) in [(AVENUE * 0.5 - 3.8, 1.0), (AVENUE * 0.5 + 3.8, -1.0)] {
        let (a, b) = (lo + Vec2::splat(inset), hi - Vec2::splat(inset));
        let around = 2.0 * (b.x - a.x + b.y - a.y);
        for k in 0..(around / 17.0) as i32 {
            let start = (k as f32 + 0.5 * dice(k, 1, 50)) * 17.0;
            traffic.car(w, 0.03, 0.0, |v| Mover::Loop { lo: a, hi: b, start, speed: v * sense });
        }
    }
    const FAR: f32 = 150.0;
    for x in across {
        for (dx, a, b) in [(-3.6, lo.y - FAR, hi.y + FAR), (3.6, hi.y + FAR, lo.y - FAR)] {
            traffic.lane(w, Vec3::new(x + dx, 0.03, a), Vec3::new(x + dx, 0.03, b), 34.0, 0.9);
        }
    }
    for z in along {
        for (dz, a, b) in [(3.6, lo.x - FAR, hi.x + FAR), (-3.6, hi.x + FAR, lo.x - FAR)] {
            traffic.lane(w, Vec3::new(a, 0.03, z + dz), Vec3::new(b, 0.03, z + dz), 34.0, 0.9);
        }
    }
    for (dz, a, b) in [(3.6, lo.x - 330.0, hi.x + 330.0), (-3.6, hi.x + 330.0, lo.x - 330.0)] {
        traffic.lane(w, Vec3::new(a, HIGHWAY, viaduct + dz), Vec3::new(b, HIGHWAY, viaduct + dz), 30.0, 1.7);
    }
    track_lamps(&mut city, &lay);

    // les pâtés de maisons
    let words = ["HOTEL", "GARAGE", "ARCADE", "TURBO", "PIZZA", "NITRO", "CAFE", "MOTEL", "BOOST", "PNEUS", "DRIFT", "RADIO"];
    let turn = SUN_AZIMUTH.get().to_radians();
    // milieux des pâtés : les premiers juste au bord du boulevard
    let places = |lo: f32, hi: f32| -> Vec<f32> {
        let pitch = BLOCK + STREET;
        let first = 2.0 + BLOCK * 0.5;
        let inside = ((hi - lo) / pitch).floor().max(1.0);
        let gap = (hi - lo) / inside;
        let outer = (0..=(REACH / pitch) as i32).map(|k| first + k as f32 * pitch);
        let mut all: Vec<f32> = outer.clone().map(|d| lo - d).collect();
        all.extend((0..inside as i32).map(|k| lo + (k as f32 + 0.5) * gap));
        all.extend(outer.map(|d| hi + d));
        all
    };
    let mut signs = 0;
    for (j, z) in places(lo.y, hi.y).into_iter().enumerate() {
        for (i, x) in places(lo.x, hi.x).into_iter().enumerate() {
            let (i, j) = (i as i32, j as i32);
            let c = Vec2::new(x, z);
            let (a, b) = (c - Vec2::splat(BLOCK * 0.5), c + Vec2::splat(BLOCK * 0.5));
            // (sur le boulevard ou le circuit)
            if a.x < hi.x && b.x > lo.x && a.y < hi.y && b.y > lo.y {
                continue;
            }
            let d = city.away(c);
            if d > REACH {
                continue;
            }
            city.cube(Vec3::new(a.x, 0.0, a.y), Vec3::new(b.x, 0.2, b.y), kerb * 0.8, false);
            let plaza = (c - wheel).abs().cmplt(Vec2::new(20.0, 42.0)).all();
            let under = (c.y - viaduct).abs() < 5.0;
            if d < 130.0 {
                for (x, z) in [(a.x, a.y), (b.x, a.y), (b.x, b.y), (a.x, b.y)] {
                    let p = Vec2::new(x, z);
                    city.lamp(p + (c - p).normalize() * 1.5, (p - c).normalize(), if plaza { PINK } else { WARM });
                }
            }
            if plaza || under {
                for k in 0..5 {
                    let p = Vec2::new(a.x.lerp(b.x, 0.1 + 0.8 * dice(i, j, 70 + k)), a.y.lerp(b.y, 0.1 + 0.8 * dice(i, j, 80 + k)));
                    if p.distance(wheel) > 20.0 && (p.y - viaduct).abs() > 11.0 {
                        city.tree(p, 1.2 + dice(i, j, 90 + k));
                    }
                }
                continue;
            }
            // gratte-ciel de deux côtés ; bas du côté de la lune
            let az = (c.x - center.x).atan2(c.y - center.y) - turn;
            let down = (0.5 + 0.5 * (az - 2.5).cos()).powi(3) + 0.8 * (0.5 + 0.5 * (az + 1.35).cos()).powi(8);
            let rise = (d / 120.0).clamp(0.0, 1.0);
            let lots: &[(f32, f32, f32, f32)] = match (dice(i, j, 1) * 4.0) as usize {
                0 => &[(0.0, 0.0, 1.0, 1.0)],
                1 => &[(0.0, 0.0, 0.47, 1.0), (0.53, 0.0, 1.0, 1.0)],
                _ => &[(0.0, 0.0, 0.47, 0.47), (0.53, 0.0, 1.0, 0.47), (0.0, 0.53, 0.47, 1.0), (0.53, 0.53, 1.0, 1.0)],
            };
            let (la, size) = (a + Vec2::splat(2.0), BLOCK - 4.0);
            for (k, l) in lots.iter().enumerate() {
                let seed = i * 911 + j * 353 + k as i32 * 17;
                let r = dice(i, j, 10 + k as i32);
                let wide = if lots.len() == 1 { 0.75 } else { 1.0 };
                let h = (9.0 + 20.0 * r + down * (18.0 + 175.0 * r * r) * rise) * wide;
                // un gratte-ciel sur cinq est remplacé par un immeuble bas :
                // on voit mieux le ciel entre les tours
                let h = if h > TALL && dice(seed, 95, 0) < CITY_FEWER_TOWERS.get() { 12.0 + 12.0 * r } else { h };
                let h = (h / 3.0).round() * 3.0 + 1.0;
                let (p, q) = (la + Vec2::new(l.0, l.1) * size, la + Vec2::new(l.2, l.3) * size);
                city.building(p, q, h, seed);
                // enseignes sur les premières rangées, face au circuit
                if d > 60.0 || dice(seed, 90, 0) > 0.72 {
                    continue;
                }
                let m = (p + q) * 0.5;
                let v = center - m;
                let rel = v / ((hi - lo) * 0.5);
                let out = if rel.x.abs() > rel.y.abs() { Vec3::X * v.x.signum() } else { Vec3::Z * v.y.signum() };
                let right = Vec3::Y.cross(out);
                let half = if out.x != 0.0 { (q.x - p.x) * 0.5 } else { (q.y - p.y) * 0.5 };
                let span = if out.x != 0.0 { q.y - p.y } else { q.x - p.x };
                let word = words[signs % words.len()];
                let color = NEONS[signs % 5];
                signs += 1;
                let face = Vec3::new(m.x, 0.0, m.y) + out * half;
                if h > 20.0 && signs % 2 == 0 {
                    let px = ((h - 8.0) / (word.len() as f32 * 6.0 + 1.0)).min(0.55);
                    city.sign(face + out * 0.7 + right * (span * 0.5 - 2.6) + Vec3::Y * (h * 0.5 + 3.0), right, out, word, px, color, true);
                } else {
                    let px = (span / (word.len() as f32 * 6.0 + 1.0)).min(0.5);
                    // sur le toit, avec ses pieds
                    for s in [-0.35, 0.35] {
                        city.beam(face - out * 1.5 + right * (s * span * 0.8) + Vec3::Y * (h + 1.2), right * 0.15, Vec3::Y * 1.4, out * 0.15, Vec3::new(0.05, 0.05, 0.08), false);
                    }
                    city.sign(face - out * 1.5 + Vec3::Y * (h + 2.2 + 3.5 * px), right, out, word, px, color, false);
                }
            }
        }
    }
    // l'enseigne du circuit, au-dessus du boulevard du fond
    let at = Vec3::new(center.x, 0.0, hi.y + 1.5);
    for s in [-24.0, 24.0] {
        city.cube(at + Vec3::new(s - 0.6, 0.0, -0.6), at + Vec3::new(s + 0.6, 15.0, 0.6), Vec3::new(0.06, 0.06, 0.1), false);
    }
    city.sign(at + Vec3::new(0.0, 15.0, -1.3), Vec3::NEG_X, Vec3::NEG_Z, "RING RACERS", 0.85, PINK, false);

    // brume : des voiles de plus en plus lointains
    for (k, d) in [90.0_f32, 190.0, 300.0].into_iter().enumerate() {
        let top = 45.0 + 35.0 * k as f32;
        let (a, b) = (lo - Vec2::splat(d), hi + Vec2::splat(d));
        let ring = [Vec2::new(a.x, a.y), Vec2::new(b.x, a.y), Vec2::new(b.x, b.y), Vec2::new(a.x, b.y)];
        let (low, none) = (Vec3::new(0.20, 0.10, 0.42).extend(0.13), Vec3::new(0.20, 0.10, 0.42).extend(0.0));
        for s in 0..4 {
            let (p, q) = (ring[s], ring[(s + 1) % 4]);
            city.glow.quad([Vec3::new(p.x, 0.0, p.y), Vec3::new(q.x, 0.0, q.y), Vec3::new(q.x, top, q.y), Vec3::new(p.x, top, p.y)], [low, low, none, none]);
        }
    }

    // tout est déjà peint éclairé : la matière lumineuse suffit
    for (shape, mat) in city.solid.into_iter().map(|s| (s, &mats.bright)).chain([(city.glow, &mats.glow)]) {
        if !shape.index.is_empty() {
            let mesh = w.meshes.add(shape.mesh());
            w.part(&mesh, mat, Transform::default(), None);
        }
    }
    for lamp in &city.lamps {
        w.lamp(lamp);
    }
}

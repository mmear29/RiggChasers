//! Le coucher de soleil : le Far West. Un canyon de roches rouges, un train à
//! vapeur qui sort d'un tunnel, passe sur un grand pont en bois et rentre dans
//! un autre tunnel, une ville de pionniers, une diligence, des cactus, du
//! bétail, des vautours, et des boules d'herbes sèches que le vent pousse.

use super::*;
use super::nature::*;

/// Piste de la diligence (m du cadre)
const TRAIL: f32 = 21.0;
/// Le pont : distance au cadre, moitié de sa longueur, hauteur des rails
const BRIDGE_OUT: f32 = 47.0;
const SPAN: f32 = 44.0;
const DECK: f32 = 11.0;
/// Ce que chaque voiture du train parcourt dans la montagne avant de
/// disparaître (m)
const HIDDEN: f32 = 27.0;
const CAR: f32 = 7.75;

const WOOD: Vec3 = Vec3::new(0.33, 0.175, 0.080);
const OLD: Vec3 = Vec3::new(0.40, 0.29, 0.19);
const BARK: Vec3 = Vec3::new(0.16, 0.085, 0.042);
const ROCK: Vec3 = Vec3::new(0.56, 0.165, 0.070);
const CACTUS: Vec3 = Vec3::new(0.085, 0.235, 0.070);
const STRAW: Vec3 = Vec3::new(0.62, 0.42, 0.17);
const BONE: Vec3 = Vec3::new(0.80, 0.74, 0.62);
const WHITE: Vec3 = Vec3::new(0.84, 0.80, 0.72);
const IRON: Vec3 = Vec3::new(0.060, 0.058, 0.066);
const DARK: Vec3 = Vec3::new(0.030, 0.026, 0.026);
const RED: Vec3 = Vec3::new(0.56, 0.045, 0.025);
const GOLD: Vec3 = Vec3::new(0.80, 0.46, 0.070);
const PINK: Vec3 = Vec3::new(0.85, 0.12, 0.30);
/// Lumière des lampes à pétrole et des feux
const FLAME: Vec3 = Vec3::new(1.7, 0.72, 0.16);
const LAMP: Vec3 = Vec3::new(1.0, 0.52, 0.20);

// ───────────────────────────── Le canyon ─────────────────────────────

/// Le côté du pont : vers le soleil couchant, et si possible un long côté
fn bridge_side(f: (Vec2, Vec2)) -> usize {
    let sun = sun_transform().translation.xz().normalize_or(Vec2::Y);
    let size = (f.1 - f.0).normalize_or(Vec2::ONE);
    let worth = |k: usize| [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X][k].dot(sun) + 0.7 * if k % 2 == 0 { size.x } else { size.y };
    (0..4).max_by(|a, b| worth(*a).total_cmp(&worth(*b))).unwrap_or(0)
}

/// Un repère au bord du circuit, façade (+Z) vers la piste
fn square(f: (Vec2, Vec2), side: usize, along: f32, out: f32) -> Spot {
    let p = site(f, side, along, out);
    let to = [Vec2::NEG_Y, Vec2::NEG_X, Vec2::Y, Vec2::X][side % 4];
    Spot::new(Vec3::new(p.x, -0.1, p.y), to.x.atan2(to.y))
}

struct Canyon {
    frame: (Vec2, Vec2),
    bridge: Spot,
    town: Spot,
}

impl Canyon {
    fn new(lay: &TrackLayout) -> Self {
        let f = frame(lay);
        let side = bridge_side(f);
        Canyon { frame: f, bridge: square(f, side, 0.0, BRIDGE_OUT), town: square(f, side + 2, 0.0, 40.0) }
    }
    /// Place dans le repère d'un des deux (le long, vers la piste)
    fn local(s: &Spot, p: Vec2) -> Vec2 {
        (s.rot.inverse() * (Vec3::new(p.x, s.at.y, p.y) - s.at)).xz()
    }

    /// Hauteur de la roche
    fn height(&self, p: Vec2) -> f32 {
        let d = beyond(self.frame, p);
        if d < 26.0 {
            return 0.0;
        }
        let q = Self::local(&self.bridge, p);
        // les deux montagnes que le train traverse
        let deep = q.x.abs() - SPAN;
        let wide = if q.y > 0.0 { 17.0 } else { 46.0 };
        let mut h = 0.0_f32;
        if deep > 0.0 && q.y < wide {
            let rise = 21.0 + 17.0 * soft_step(deep / 26.0);
            let along = soft_step((78.0 - deep) / 34.0);
            let across = 1.0 - soft_step((q.y.abs() - 8.0) / (wide - 8.0));
            h = rise * along * across + 4.0 * (noise(p, 13.0, 500) - 0.5) * across;
        }
        // la gorge reste ouverte : on voit le soleil sous le pont
        if deep <= 0.0 && q.y > -150.0 {
            return 0.0;
        }
        let t = Self::local(&self.town, p);
        if t.x.abs() < 66.0 && t.y > -30.0 {
            return h;
        }
        // les mesas : une table de roche, un éboulis autour
        const SIZE: f32 = 58.0;
        let cell = (p / SIZE).floor().as_ivec2();
        for j in -1..=1 {
            for i in -1..=1 {
                let c = cell + IVec2::new(i, j);
                if dice(c.x, c.y, 501) > 0.55 {
                    continue;
                }
                let at = (c.as_vec2() + 0.25 + 0.5 * Vec2::new(dice(c.x, c.y, 502), dice(c.x, c.y, 503))) * SIZE;
                let r = 13.0 + 15.0 * dice(c.x, c.y, 504);
                let from = beyond(self.frame, at);
                if from < 44.0 + r {
                    continue;
                }
                let top = (15.0 + 27.0 * dice(c.x, c.y, 505)) * soft_step((from - 30.0) / 60.0).max(0.45);
                let e = (p.distance(at) / r) * (0.84 + 0.36 * noise(p, 8.0, 506));
                h = h.max(if e < 0.60 { top * (1.0 - 0.10 * noise(p, 6.0, 507)) } else if e < 1.0 { top * 0.36 * (1.0 - e) / 0.40 } else { 0.0 });
            }
        }
        // et des dunes basses
        let dune = soft_step((d - 34.0) / 60.0) * 7.0 * noise(p, 36.0, 508).powi(2);
        h = h.max(dune);
        if h > 7.0 { (h / 1.5).round() * 1.5 } else { (h / 0.75).floor() * 0.75 }
    }

    /// Des couches de roche, rouges, orange et crème
    fn color(p: Vec2, h: f32, drop: f32) -> Vec3 {
        let grain = 0.88 + 0.24 * dice(p.x as i32, p.y as i32, 509);
        if h < 7.0 && drop < 2.0 {
            return Vec3::new(0.66, 0.29, 0.105) * grain;
        }
        let band = ((h + 2.0 * noise(p, 40.0, 510)) / 2.2) as i32;
        let c = match band.rem_euclid(7) {
            0 | 3 => ROCK,
            1 => Vec3::new(0.68, 0.27, 0.105),
            2 => Vec3::new(0.46, 0.115, 0.055),
            4 => Vec3::new(0.76, 0.42, 0.20),
            5 => Vec3::new(0.60, 0.20, 0.085),
            _ => Vec3::new(0.38, 0.095, 0.055),
        };
        c * grain
    }
}

/// Un éboulis, ou un rocher en équilibre
fn boulder(kit: &mut Kit, s: Spot, r: f32, seed: i32) {
    for k in 0..4 {
        let o = Vec2::new(dice(seed, k, 511) - 0.5, dice(seed, k, 512) - 0.5) * r * 1.4;
        let (a, h) = (r * (0.35 + 0.35 * dice(seed, k, 513)), r * (0.35 + 0.75 * dice(seed, k, 514)));
        kit.cube(s, [o.x - a, -0.5, o.y - a], [o.x + a, h, o.y + a], ROCK.lerp(Vec3::new(0.70, 0.32, 0.14), dice(seed, k, 515)) * 0.95);
    }
}

/// Une arche naturelle (24 m de large)
fn arch(kit: &mut Kit, s: Spot) {
    kit.voxels(s, 1.1, IVec3::new(-13, -1, -3), IVec3::new(13, 17, 3), |c| {
        let (x, y, z) = (c.x as f32, c.y as f32, c.z as f32);
        let out = (x / 12.5).hypot(y / 16.0) + 0.05 * (dice(c.x, c.y, 516) - 0.5);
        let hole = (x / (7.0 + 0.3 * z.abs())).hypot(y / 11.0);
        let thick = 3.2 - y * 0.07;
        (out <= 1.0 && hole >= 1.0 && z.abs() <= thick).then(|| Canyon::color(Vec2::new(x, z), y * 1.1 + 9.0, 9.0))
    });
}

// ───────────────────────────── Le pont et le train ─────────────────────────────

/// `rocks` : la montagne, sans ombre
fn trestle(kit: &mut Kit, rocks: &mut Kit, s: Spot) {
    // tablier, traverses, rails et garde-corps
    let n = (2.0 * SPAN / 1.1) as i32;
    kit.cube(s, [-SPAN - 6.0, DECK - 0.75, -1.6], [SPAN + 6.0, DECK - 0.35, -1.0], WOOD);
    kit.cube(s, [-SPAN - 6.0, DECK - 0.75, 1.0], [SPAN + 6.0, DECK - 0.35, 1.6], WOOD);
    for k in 0..n {
        let x = -SPAN + k as f32 * 1.1;
        kit.cube(s, [x, DECK - 0.35, -2.4], [x + 0.62, DECK - 0.12, 2.4], OLD * (0.75 + 0.4 * dice(k, 1, 520)));
        if k % 3 == 0 {
            for z in [-2.35, 2.2] {
                kit.cube(s, [x, DECK - 0.2, z], [x + 0.15, DECK + 1.0, z + 0.15], WOOD);
            }
        }
    }
    for z in [-2.35, 2.2] {
        kit.cube(s, [-SPAN, DECK + 0.85, z - 0.02], [SPAN, DECK + 1.02, z + 0.17], WOOD * 1.2);
    }
    for z in [-0.95, 0.83] {
        kit.cube(s, [-SPAN - 8.0, DECK - 0.12, z], [SPAN + 8.0, DECK + 0.04, z + 0.12], IRON * 4.0);
    }
    // les chevalets : quatre jambes qui s'écartent, des étages, des croix
    let bents = 12;
    for k in 0..=bents {
        let x = -SPAN + 2.0 * SPAN * k as f32 / bents as f32;
        for (top, foot) in [(-1.7_f32, -5.4_f32), (-0.7, -2.0), (0.7, 2.0), (1.7, 5.4)] {
            let (a, b) = (s.p(x, DECK - 0.7, top), s.p(x, -0.8, foot));
            let up = (a - b) * 0.5;
            let side = s.rot * Vec3::X;
            kit.at(a).beam((a + b) * 0.5, side * 0.24, up, side.cross(up).normalize() * 0.24, WOOD * (0.85 + 0.3 * dice(k, 2, 520)));
        }
        for (y, half) in [(DECK - 1.0, 2.3_f32), (7.2, 3.1), (3.6, 4.3)] {
            kit.cube(s, [x - 0.3, y - 0.17, -half], [x + 0.3, y + 0.17, half], WOOD * 1.1);
        }
        for (y0, y1, w0, w1) in [(3.6_f32, 7.2_f32, 4.1_f32, 2.9_f32), (0.0, 3.6, 5.2, 4.1), (7.2, DECK - 1.0, 2.9, 1.9)] {
            for a in [-1.0_f32, 1.0] {
                let (p, q) = (s.p(x + 0.28 * a, y0, -w0 * a), s.p(x + 0.28 * a, y1, w1 * a));
                let up = (q - p) * 0.5;
                let side = s.rot * Vec3::X;
                kit.at(p).beam((p + q) * 0.5, side * 0.06, up, side.cross(up).normalize() * 0.14, OLD * 0.8);
            }
        }
        // d'un chevalet à l'autre
        if k < bents {
            let step = 2.0 * SPAN / bents as f32;
            for z in [-3.05_f32, 3.05] {
                kit.cube(s, [x, 7.05, z - 0.13], [x + step, 7.33, z + 0.13], WOOD);
                let (from, to) = if k % 2 == 0 { (3.6, 7.1) } else { (7.1, 3.6) };
                let (p, q) = (s.p(x, from, z * 1.14), s.p(x + step, to, z * 1.14));
                let up = (q - p) * 0.5;
                let side = s.rot * Vec3::Z;
                kit.at(p).beam((p + q) * 0.5, side * 0.07, up, side.cross(up).normalize() * 0.15, OLD * 0.85);
            }
        }
    }
    // les entrées des tunnels, taillées dans la roche
    for a in [-1.0_f32, 1.0] {
        let t = Spot { rot: s.rot * Quat::from_rotation_y(-a * FRAC_PI_2), at: s.p(a * SPAN, 0.0, 0.0) };
        // (dans ce repère, +Z sort du tunnel)
        for k in 0..20 {
            for j in 0..3 {
                let (x, y) = (-7.5 + 5.0 * j as f32, k as f32 * 1.05);
                if j == 1 && (DECK - 1.0..DECK + 4.6).contains(&y) {
                    continue;
                }
                let out = 0.9 * dice(k, j + 5 * (a as i32 + 1), 521);
                rocks.cube(t, [x, y - 0.5, -9.0], [x + 5.02, y + 0.6, -0.6 + out], Canyon::color(Vec2::new(x, a), y + 7.0, 9.0));
            }
        }
        kit.light(t, [-2.6, DECK - 0.8, -2.2], [2.6, DECK + 5.0, -2.0], Vec3::new(0.012, 0.007, 0.006));
        for x in [-2.75, 2.15] {
            kit.cube(t, [x, DECK - 0.6, -1.0], [x + 0.6, DECK + 4.6, 0.7], WOOD);
        }
        kit.cube(t, [-3.2, DECK + 4.4, -1.0], [3.2, DECK + 5.1, 0.8], WOOD * 1.15);
        for x in [-1.0_f32, 1.0] {
            kit.cube(t.moved(x * 1.9, DECK + 4.0, 0.2).tilted(Quat::from_rotation_z(x * 0.8)), [-0.18, -0.9, -0.3], [0.18, 0.9, 0.3], WOOD);
        }
        for x in [-3.3, 3.1] {
            kit.light(t, [x, DECK + 3.0, 0.7], [x + 0.25, DECK + 3.4, 0.95], FLAME);
            kit.aura(t.p(x + 0.12, DECK + 3.2, 1.0), 1.9, LAMP, 0.40);
        }
    }
}

/// Locomotive américaine à cheminée en entonnoir, tender et voitures
/// (avant : -Z)
fn train_car(kit: &mut Kit, k: i32) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let wheels: &[(f32, f32)] = if k == 0 { &[(-2.9, 0.34), (-2.1, 0.34), (-0.4, 0.68), (1.2, 0.68)] } else { &[(-2.7, 0.38), (-1.8, 0.38), (1.8, 0.38), (2.7, 0.38)] };
    for (z, r) in wheels {
        for x in [-0.95_f32, 0.75] {
            for q in 0..3 {
                let t = s.moved(x, *r, *z).tilted(Quat::from_rotation_x(q as f32 * PI / 6.0));
                let c = if k == 0 { RED } else { IRON };
                kit.cube(t, [0.0, -r, -r * 0.5], [0.2, *r, r * 0.5], c);
                kit.cube(t, [0.0, -r * 0.5, -r], [0.2, r * 0.5, *r], c);
            }
        }
    }
    kit.cube(s, [-0.80, 0.70, -3.4], [0.80, 1.0, 3.5], IRON);
    kit.cube(s, [-0.12, 0.70, 3.5], [0.12, 0.90, 4.2], IRON);
    match k {
        0 => {
            for (z0, z1, r, c) in [(-3.0, 0.9, 0.78, IRON * 1.6), (-3.15, -2.9, 0.86, IRON), (-2.0, -1.88, 0.83, GOLD), (-0.9, -0.78, 0.83, GOLD), (0.2, 0.32, 0.83, GOLD)] {
                kit.cube(s, [-r, 1.85 - r * 0.6, z0], [r, 1.85 + r * 0.6, z1], c);
                kit.cube(s, [-r * 0.62, 1.85 - r, z0], [r * 0.62, 1.85 + r, z1], c);
            }
            // cheminée en entonnoir, cloche, dôme de sable
            kit.cube(s, [-0.20, 2.5, -2.72], [0.20, 3.3, -2.32], IRON);
            for (y, r) in [(3.2, 0.36), (3.45, 0.50), (3.70, 0.62), (3.95, 0.50)] {
                kit.cube(s, [-r, y, -2.52 - r], [r, y + 0.27, -2.52 + r], if y > 3.6 && y < 3.8 { RED } else { IRON });
            }
            kit.cube(s, [-0.26, 2.6, -1.65], [0.26, 3.0, -1.13], GOLD);
            kit.cube(s, [-0.30, 2.6, -0.35], [0.30, 3.15, 0.15], RED);
            // lanterne et chasse-buffles
            kit.cube(s, [-0.36, 2.55, -3.35], [0.36, 3.15, -2.95], RED);
            kit.light(s, [-0.26, 2.63, -3.43], [0.26, 3.07, -3.33], Vec3::new(2.0, 1.45, 0.70));
            kit.glow.halo(Vec3::new(0.0, 2.85, -3.55), Vec3::X * 1.7, Vec3::Y * 1.7, Vec3::new(1.0, 0.72, 0.36), 0.55);
            for q in 0..5 {
                let r = 1.05 - 0.17 * q as f32;
                kit.cube(s, [-r, 0.18, -3.65 - 0.24 * q as f32], [r, 0.92 - 0.12 * q as f32, -3.40 - 0.24 * q as f32], RED);
            }
            // cabine
            kit.cube(s, [-1.05, 1.0, 1.0], [1.05, 2.1, 3.4], RED);
            kit.cube(s, [-1.07, 1.95, 0.98], [1.07, 2.1, 3.42], GOLD);
            for (x, z) in [(-1.05, 1.0), (0.93, 1.0), (-1.05, 3.28), (0.93, 3.28)] {
                kit.cube(s, [x, 2.1, z], [x + 0.12, 3.3, z + 0.12], WOOD);
            }
            kit.cube(s, [-1.25, 3.25, 0.7], [1.25, 3.45, 3.7], IRON);
            kit.light(s, [-0.35, 1.25, 1.02], [0.35, 1.9, 1.10], Vec3::new(1.8, 0.50, 0.08));
        }
        1 => {
            kit.cube(s, [-1.0, 1.0, -3.3], [1.0, 2.1, 3.3], RED);
            kit.cube(s, [-1.02, 1.85, -3.32], [1.02, 1.98, 3.32], GOLD);
            for n in 0..20 {
                let (x, z) = (-0.9 + 1.2 * dice(n, 1, 522), -3.0 + 5.0 * dice(n, 2, 522));
                kit.cube(s, [x, 2.0, z], [x + 0.6, 2.25 + 0.3 * dice(n, 3, 522), z + 0.22], WOOD * (0.8 + 0.6 * dice(n, 4, 522)));
            }
        }
        2 | 3 => {
            let c = if k == 2 { Vec3::new(0.60, 0.33, 0.07) } else { Vec3::new(0.05, 0.17, 0.13) };
            kit.cube(s, [-1.05, 1.0, -3.0], [1.05, 1.95, 3.0], c);
            for n in 0..7 {
                let z = -3.0 + 0.96 * n as f32;
                kit.cube(s, [-1.05, 1.95, z], [1.05, 2.8, z + 0.24], c);
            }
            // les vitres éclairées
            for z in 0..6 {
                let z = -2.76 + 0.96 * z as f32;
                for x in [-1.0_f32, 0.94] {
                    kit.light(s, [x, 1.95, z], [x + 0.06, 2.8, z + 0.72], Vec3::new(1.15, 0.72, 0.28));
                }
            }
            kit.cube(s, [-1.2, 2.8, -3.6], [1.2, 2.98, 3.6], WHITE);
            kit.cube(s, [-0.8, 2.98, -3.4], [0.8, 3.25, 3.4], WHITE * 0.85);
            for z in [-3.5_f32, 3.35] {
                for x in [-1.05, 0.95] {
                    kit.cube(s, [x, 1.0, z], [x + 0.1, 2.85, z + 0.1], IRON);
                }
                kit.cube(s, [-1.05, 1.75, z], [1.05, 1.85, z + 0.1], IRON);
            }
        }
        _ => {
            // wagon à bestiaux, et le fourgon de queue rouge
            let c = if k == 4 { WOOD * 1.2 } else { RED };
            for y in 0..5 {
                kit.cube(s, [-1.05, 1.0 + 0.40 * y as f32, -3.4], [1.05, 1.32 + 0.40 * y as f32, 3.4], c);
            }
            kit.cube(s, [-0.98, 1.0, -3.3], [0.98, 2.95, 3.3], DARK);
            kit.cube(s, [-1.2, 2.95, -3.6], [1.2, 3.12, 3.6], if k == 4 { OLD } else { IRON });
            if k > 4 {
                kit.cube(s, [-0.7, 3.12, -0.9], [0.7, 3.75, 0.9], RED);
                kit.cube(s, [-0.85, 3.75, -1.1], [0.85, 3.88, 1.1], IRON);
                kit.light(s, [-0.12, 2.3, 3.42], [0.12, 2.6, 3.55], Vec3::new(1.9, 0.10, 0.04));
            }
        }
    }
}

fn railway(w: &mut Maker, kit: &mut Kit, rocks: &mut Kit, s: Spot) {
    trestle(kit, rocks, s);
    let speed = WEST_TRAIN.get().max(1.0);
    let length = 2.0 * (SPAN + HIDDEN);
    let gap = (WEST_TRAIN_GAP.get() * speed).max(0.0) + 6.0 * CAR;
    // (il roule vers +X du repère, l'avant des voitures est -Z)
    let dir = s.rot * Vec3::X;
    let turn = Quat::from_rotation_y((-dir.x).atan2(-dir.z));
    let from = s.p(-SPAN - HIDDEN, DECK, 0.0);
    let puff = Model::new(w, |kit| {
        kit.ball(Spot::new(Vec3::ZERO, 0.0), Vec3::splat(0.75), 0.36, |p| Vec3::new(0.78, 0.66, 0.62) * (0.9 + 0.2 * p.y));
    });
    for k in 0..6 {
        let car = Model::new(w, |kit| train_car(kit, k));
        let mover = Mover::Rail { from, dir, length, gap, start: gap - (k as f32) * CAR - 6.0 * CAR, speed };
        let e = car.put(w, Transform::from_rotation(turn).with_scale(Vec3::ZERO), Some(mover), true);
        if k == 0 {
            let n = if light_scenery() { 9 } else { 18 };
            for i in 0..n {
                let mover = Mover::Puff { from: Vec3::new(0.0, 4.3, -2.5), drift: Vec3::new(0.6, 5.5, (speed * 1.25).min(24.0)), speed: 0.40, seed: i as f32 / n as f32, size: 1.35 };
                puff.hang(w, e, Transform::from_scale(Vec3::ZERO), Some(mover), false);
            }
        }
    }
}

/// La rivière au fond de la gorge
fn river(w: &mut Maker, kit: &mut Kit, s: Spot) {
    const STEP: f32 = 4.0;
    let mid = |v: f32| 5.0 * (v * 0.045).sin() + 2.5 * (v * 0.11 + 1.0).sin();
    let mut m = Shape::default();
    for k in 0..46 {
        let (a, b) = (14.0 - k as f32 * STEP, 14.0 - (k + 1) as f32 * STEP);
        let half = |v: f32| 3.6 + 1.2 * noise(Vec2::new(v, 3.0), 9.0, 523) - 3.6 * soft_step((v - 6.0) / 8.0);
        let c = Vec3::new(0.16, 0.30, 0.36).extend(1.0);
        m.face([s.p(mid(a) - half(a), 0.05, a), s.p(mid(a) + half(a), 0.05, a), s.p(mid(b) + half(b), 0.05, b), s.p(mid(b) - half(b), 0.05, b)], Vec3::Y, [c; 4], [[0.0; 2]; 4]);
        for side in [-1.0_f32, 1.0] {
            let v = (a + b) * 0.5;
            let x = mid(v) + side * (half(v) + 0.5);
            kit.cube(s, [x - 0.9, -0.2, b - 0.2], [x + 0.9, 0.14, a + 0.2], Vec3::new(0.40, 0.17, 0.075));
            if dice(k, side as i32, 524) < 0.7 {
                boulder(kit, s.moved(x + side * 1.2, 0.0, v), 0.5 + 0.8 * dice(k, side as i32, 525), k * 2 + side as i32);
            }
        }
    }
    let mesh = w.meshes.add(m.mesh());
    let mat = w.mats.water.clone();
    w.part(&mesh, &mat, Transform::default(), None);
}

// ───────────────────────────── La ville ─────────────────────────────

/// Un mot peint sur une planche (lettres en relief)
fn board(kit: &mut Kit, s: Spot, word: &str, px: f32, wood: Vec3, ink: Vec3) {
    let n = word.chars().count() as f32;
    let (w, h) = ((n * 6.0 + 1.0) * px * 0.5, 3.6 * px);
    kit.cube(s, [-w, -h, -0.08], [w, h, 0.0], wood);
    for (k, ch) in word.chars().enumerate() {
        for (j, row) in city::letter(ch).iter().enumerate() {
            for i in 0..5 {
                if row >> (4 - i) & 1 == 1 {
                    let (x, y) = (-w + (1.0 + k as f32 * 6.0 + i as f32) * px, (2.5 - j as f32) * px);
                    kit.cube(s, [x, y - px, 0.0], [x + px, y, 0.06], ink);
                }
            }
        }
    }
}

/// Maison de la grand-rue : fausse façade, galerie, vitres éclairées
fn shop(kit: &mut Kit, s: Spot, w: f32, h: f32, word: &str, paint: Vec3, seed: i32) {
    let x = w * 0.5;
    let two = h > 5.4;
    kit.cube(s, [-x + 0.15, -0.3, -8.0], [x - 0.15, h - 0.9, -0.1], paint * 0.7);
    for k in 0..(h / 0.42) as i32 + 1 {
        let y = k as f32 * 0.42;
        kit.cube(s, [-x, y, -0.2], [x, y + 0.40, 0.05], paint * if k % 2 == 0 { 1.0 } else { 0.86 });
    }
    // corniche
    kit.cube(s, [-x - 0.2, h + 0.2, -0.3], [x + 0.2, h + 0.5, 0.35], paint * 1.25);
    kit.cube(s, [-x * 0.5, h + 0.5, -0.2], [x * 0.5, h + 1.0, 0.1], paint * 1.1);
    // trottoir et galerie de bois
    for k in 0..(w / 0.5) as i32 {
        let a = -x + 0.5 * k as f32;
        kit.cube(s, [a, -0.2, 0.0], [a + 0.46, 0.28, 2.4], OLD * (0.8 + 0.35 * dice(k, seed, 530)));
    }
    for k in 0..4 {
        let a = -x + 0.1 + k as f32 * (w - 0.35) / 3.0;
        kit.cube(s, [a, 0.2, 2.1], [a + 0.16, 3.0, 2.26], WOOD);
    }
    kit.cube(s, [-x - 0.1, 2.95, 0.0], [x + 0.1, 3.12, 2.5], WOOD * 1.15);
    if two {
        for k in 0..(w / 0.6) as i32 {
            let a = -x + 0.6 * k as f32;
            kit.cube(s, [a, 3.1, 2.25], [a + 0.09, 3.95, 2.34], WHITE * 0.9);
        }
        kit.cube(s, [-x, 3.9, 2.2], [x, 4.02, 2.4], WOOD);
    }
    // vitres et porte
    let warm = Vec3::new(1.25, 0.70, 0.24) * (0.75 + 0.4 * dice(seed, 1, 531));
    let floors: &[f32] = if two { &[0.95, 4.1] } else { &[0.95] };
    for (n, y) in floors.iter().enumerate() {
        for a in [-0.62_f32, 0.62] {
            let c = a * x;
            kit.light(s, [c - 0.55, *y, 0.05], [c + 0.55, y + 1.25, 0.10], if dice(seed, n as i32 * 3 + a as i32, 532) < 0.85 { warm } else { Vec3::new(0.03, 0.03, 0.05) });
            kit.cube(s, [c - 0.65, y - 0.1, 0.05], [c + 0.65, *y, 0.18], WHITE);
            kit.cube(s, [c - 0.04, *y, 0.09], [c + 0.04, y + 1.25, 0.14], WHITE);
            kit.cube(s, [c - 0.65, y + 1.25, 0.05], [c + 0.65, y + 1.38, 0.18], WHITE);
        }
    }
    kit.cube(s, [-0.65, 0.2, 0.05], [0.65, 2.4, 0.12], DARK);
    for a in [-0.62, 0.04] {
        kit.cube(s, [a, 0.75, 0.15], [a + 0.58, 1.8, 0.24], RED * 0.9);
    }
    let px = ((w - 0.9) / (word.len() as f32 * 6.0 + 1.0)).min(0.17);
    board(kit, s.moved(0.0, h - 0.62, 0.16), word, px, BARK, GOLD * 1.1);
    kit.aura(s.p(0.0, 1.8, 1.4), w * 0.55, LAMP, 0.16);
}

/// Château d'eau sur pilotis
fn water_tower(kit: &mut Kit, s: Spot) {
    for (x, z) in [(-1.7_f32, -1.7_f32), (1.7, -1.7), (-1.7, 1.7), (1.7, 1.7)] {
        kit.cube(s, [x - 0.17, -0.4, z - 0.17], [x + 0.17, 5.6, z + 0.17], WOOD);
    }
    for a in 0..4 {
        let t = Spot { rot: s.rot * Quat::from_rotation_y(a as f32 * FRAC_PI_2), ..s };
        for r in [-0.72, 0.72] {
            kit.cube(t.moved(0.0, 2.8, 1.7).tilted(Quat::from_rotation_z(r)), [-0.08, -2.5, -0.05], [0.08, 2.5, 0.05], OLD);
        }
    }
    kit.cube(s, [-2.6, 5.5, -2.6], [2.6, 5.8, 2.6], WOOD);
    kit.voxels(s.moved(0.0, 5.95, 0.0), 0.4, IVec3::new(-6, 0, -6), IVec3::new(6, 14, 6), |c| {
        let y = c.y as f32;
        let r = if y < 9.0 { 5.6 } else { 6.4 - (y - 9.0) * 1.2 };
        let d = (c.x as f32).hypot(c.z as f32);
        (d <= r && (d > r - 1.6 || y >= 9.0)).then(|| if y >= 9.0 { WOOD * 0.7 } else if c.y == 2 || c.y == 6 { IRON * 2.0 } else { OLD * (0.75 + 0.4 * dice(c.x, c.z, 533)) })
    });
}

/// Éolienne de ranch : le pylône ; la roue tourne à part
fn windpump(kit: &mut Kit, s: Spot) {
    for (x, z) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let (a, b) = (s.p(x * 1.25, -0.4, z * 1.25), s.p(x * 0.22, 9.4, z * 0.22));
        let up = (b - a) * 0.5;
        kit.at(a).beam((a + b) * 0.5, s.rot * Vec3::X * 0.07, up, s.rot * Vec3::Z * 0.07, OLD);
    }
    for k in 0..5 {
        let r = 1.15 - 0.19 * k as f32;
        let y = 1.2 + 1.8 * k as f32;
        for (a, b) in [([-r, y, -r], [r, y + 0.1, -r + 0.1]), ([-r, y, r - 0.1], [r, y + 0.1, r]), ([-r, y, -r], [-r + 0.1, y + 0.1, r]), ([r - 0.1, y, -r], [r, y + 0.1, r])] {
            kit.cube(s, a, b, OLD * 0.8);
        }
    }
    kit.cube(s, [-0.07, 9.3, -2.2], [0.07, 9.5, 0.7], IRON);
    kit.cube(s, [-0.04, 8.9, -3.4], [0.04, 10.2, -2.1], RED);
    kit.cube(s, [1.6, -0.2, -1.2], [3.6, 0.7, 1.2], OLD * 0.8);
    kit.cube(s, [1.75, 0.55, -1.05], [3.45, 0.62, 1.05], Vec3::new(0.12, 0.28, 0.36));
}

fn wheel(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.cube(s, [-0.2, -0.2, -0.1], [0.2, 0.2, 0.15], IRON);
    for k in 0..12 {
        let t = s.tilted(Quat::from_rotation_z(k as f32 / 12.0 * TAU));
        kit.cube(t.moved(0.0, 1.15, 0.0).tilted(Quat::from_rotation_y(0.5)), [-0.20, -0.75, -0.02], [0.20, 0.75, 0.02], if k % 3 == 0 { RED } else { WHITE });
    }
}

fn cowboy(kit: &mut Kit, shirt: Vec3, hat: Vec3, riding: bool) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let skin = Vec3::new(0.62, 0.36, 0.22);
    let jeans = Vec3::new(0.06, 0.11, 0.24);
    for a in [-1.0_f32, 1.0] {
        let leg = if riding { s.moved(0.34 * a, 0.75, -0.05).tilted(Quat::from_rotation_z(0.30 * a)) } else { s.moved(0.13 * a, 0.75, 0.0) };
        kit.cube(leg, [-0.10, -0.75, -0.11], [0.10, 0.05, 0.11], jeans);
        kit.cube(leg, [-0.11, -0.78, -0.22], [0.11, -0.55, 0.12], BARK);
    }
    kit.cube(s, [-0.27, 0.70, -0.15], [0.27, 1.30, 0.15], shirt);
    kit.cube(s, [-0.29, 0.72, -0.17], [-0.12, 1.28, 0.17], BARK * 1.4);
    kit.cube(s, [0.12, 0.72, -0.17], [0.29, 1.28, 0.17], BARK * 1.4);
    kit.cube(s, [-0.18, 1.24, -0.19], [0.18, 1.36, 0.19], RED);
    kit.cube(s, [-0.17, 1.34, -0.17], [0.17, 1.66, 0.17], skin);
    kit.cube(s, [-0.40, 1.62, -0.42], [0.40, 1.70, 0.42], hat);
    kit.cube(s, [-0.20, 1.68, -0.24], [0.20, 1.92, 0.24], hat);
    // un bras tient les rênes, l'autre salue
    kit.cube(s, [-0.40, 0.92, -0.45], [-0.26, 1.24, 0.05], shirt);
    let arm = s.moved(0.30, 1.18, 0.0).tilted(Quat::from_rotation_z(if riding { -1.9 } else { -0.35 }));
    kit.cube(arm, [-0.07, 0.0, -0.07], [0.07, 0.50, 0.07], shirt);
    kit.cube(arm, [-0.06, 0.50, -0.06], [0.06, 0.64, 0.06], skin);
}

/// La diligence (avant : -Z)
fn stagecoach(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    for (z, r) in [(-1.7_f32, 0.62_f32), (1.6, 0.85)] {
        for x in [-1.05_f32, 0.93] {
            for q in 0..4 {
                let t = s.moved(x, r, z).tilted(Quat::from_rotation_x(q as f32 * PI / 4.0));
                kit.cube(t, [0.0, -r, -0.07], [0.12, r, 0.07], GOLD);
                for e in [-1.0_f32, 1.0] {
                    kit.cube(t, [0.0, (r - 0.12) * e - 0.06, -r * 0.42], [0.12, (r - 0.06) * e + 0.06, r * 0.42], GOLD * 0.8);
                }
            }
        }
    }
    kit.cube(s, [-0.75, 0.95, -1.5], [0.75, 1.15, 1.5], WOOD);
    kit.cube(s, [-0.80, 1.15, -1.05], [0.80, 2.45, 1.10], RED);
    kit.cube(s, [-0.83, 1.55, -1.08], [0.83, 1.65, 1.13], GOLD);
    for z in [-0.75_f32, 0.25] {
        kit.cube(s, [-0.82, 1.75, z], [0.82, 2.25, z + 0.55], DARK);
    }
    kit.cube(s, [-0.9, 2.45, -1.2], [0.9, 2.58, 1.25], BARK);
    kit.cube(s, [-0.7, 2.58, -0.4], [0.1, 3.0, 0.5], WOOD * 1.3);
    kit.cube(s, [0.15, 2.58, -0.2], [0.65, 2.85, 0.9], BARK * 1.8);
    kit.cube(s, [-0.7, 1.2, 1.1], [0.7, 2.0, 1.75], BARK * 1.4);
    kit.cube(s, [-0.7, 1.7, -1.8], [0.7, 1.9, -1.0], WOOD);
    kit.cube(s, [-0.06, 0.95, -7.2], [0.06, 1.08, -1.4], WOOD);
}

/// Vache à longues cornes
fn longhorn(w: &mut Maker, coat: Vec3) -> Beast {
    Beast {
        body: Model::new(w, |kit| {
            let s = Spot::new(Vec3::ZERO, 0.0);
            kit.cube(s, [-0.42, 0.85, -1.05], [0.42, 1.62, 1.0], coat);
            kit.cube(s, [-0.36, 1.55, -1.0], [0.36, 1.78, -0.35], coat);
            kit.cube(s, [-0.44, 0.95, 0.15], [0.44, 1.45, 0.70], WHITE);
            kit.cube(s, [-0.05, 0.70, 1.0], [0.05, 1.55, 1.08], coat * 0.7);
        }),
        leg: Model::new(w, |kit| {
            let s = Spot::new(Vec3::ZERO, 0.0);
            kit.cube(s, [-0.11, -0.80, -0.11], [0.11, 0.05, 0.11], coat * 0.85);
            kit.cube(s, [-0.12, -0.90, -0.13], [0.12, -0.78, 0.12], DARK);
        }),
        hips: vec![Vec3::new(-0.28, 0.85, -0.85), Vec3::new(0.28, 0.85, -0.85), Vec3::new(-0.28, 0.85, 0.82), Vec3::new(0.28, 0.85, 0.82)],
        head: Model::new(w, |kit| {
            let s = Spot::new(Vec3::ZERO, 0.0);
            kit.cube(s, [-0.22, -0.32, -0.35], [0.22, 0.20, 0.10], coat);
            kit.cube(s, [-0.21, -0.20, -0.85], [0.21, 0.22, -0.33], coat);
            kit.cube(s, [-0.19, -0.20, -0.97], [0.19, 0.05, -0.83], BARK * 1.5);
            kit.cube(s, [-0.09, 0.0, -0.87], [0.09, 0.24, -0.40], WHITE);
            for a in [-1.0_f32, 1.0] {
                for (x0, x1, y) in [(0.18, 0.75, 0.16), (0.70, 1.15, 0.26), (1.08, 1.30, 0.42)] {
                    let (p, q) = (x0 * a, x1 * a);
                    kit.cube(s, [p.min(q), y, -0.50], [p.max(q), y + 0.12, -0.38], BONE);
                }
            }
        }),
        neck: Vec3::new(0.0, 1.45, -1.0),
        nod: [-0.95, 0.05],
        step: 1.7,
    }
}

// ───────────────────────────── Le désert ─────────────────────────────

/// Cactus : `kind` 0 à 2 candélabres, 3 figuier de Barbarie, 4 cactus boule,
/// 5 agave
fn cactus(kit: &mut Kit, kind: i32) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    // une colonne cannelée
    let column = |kit: &mut Kit, x: f32, y0: f32, y1: f32, r: f32| {
        kit.cube(s, [x - r, y0, -r * 0.6], [x + r, y1, r * 0.6], CACTUS);
        kit.cube(s, [x - r * 0.6, y0, -r], [x + r * 0.6, y1, r], CACTUS * 1.15);
        kit.cube(s, [x - r * 0.65, y1, -r * 0.65], [x + r * 0.65, y1 + r * 0.5, r * 0.65], CACTUS * 1.3);
        for k in 0..((y1 - y0) / 0.4) as i32 {
            let y = y0 + 0.4 * k as f32 + 0.1;
            for z in [-r - 0.05, r] {
                kit.cube(s, [x - 0.03, y, z], [x + 0.03, y + 0.06, z + 0.05], BONE);
            }
        }
    };
    match kind {
        0..=2 => {
            let h = [4.6, 3.6, 5.6][kind as usize];
            column(kit, 0.0, -0.4, h, 0.36);
            let arms: &[(f32, f32, f32)] = [&[(-1.0, 1.6, 3.4), (1.0, 2.2, 3.9)][..], &[(1.0, 1.4, 2.9)][..], &[(-1.0, 2.4, 4.6), (1.0, 1.7, 3.9), (-1.75, 3.2, 4.3)][..]][kind as usize];
            for (x, y0, y1) in arms {
                let r = 0.25;
                kit.cube(s, [x.min(0.0) - r * 0.5, y0 - r, -r], [x.max(0.0) + r * 0.5, y0 + r, r], CACTUS * 0.95);
                column(kit, *x, *y0, *y1, r);
                kit.cube(s, [x - 0.12, y1 + 0.12, -0.12], [x + 0.12, y1 + 0.28, 0.12], PINK);
            }
            kit.cube(s, [-0.16, h + 0.17, -0.16], [0.16, h + 0.38, 0.16], WHITE);
        }
        3 => {
            // raquettes l'une sur l'autre, fruits rouges
            for (x, y, r, tilt) in [(0.0_f32, 0.45_f32, 0.55_f32, 0.0_f32), (-0.50, 1.15, 0.45, 0.5), (0.52, 1.20, 0.46, -0.45), (-0.95, 1.75, 0.34, 0.8), (0.15, 1.85, 0.36, 0.1), (1.0, 1.80, 0.32, -0.7)] {
                let t = s.moved(x, y, 0.1 * x).tilted(Quat::from_rotation_z(tilt) * Quat::from_rotation_y(tilt));
                kit.cube(t, [-r * 0.7, -r, -0.10], [r * 0.7, r, 0.10], CACTUS * 1.2);
                kit.cube(t, [-r, -r * 0.6, -0.09], [r, r * 0.6, 0.09], CACTUS * 1.1);
                for q in [-0.45, 0.0, 0.45] {
                    kit.cube(t, [q * r - 0.07, r, -0.07], [q * r + 0.07, r + 0.17, 0.07], if q == 0.0 { GOLD } else { PINK });
                }
            }
        }
        4 => {
            for (x, z, r) in [(0.0, 0.0, 0.50), (0.75, 0.3, 0.34), (-0.4, 0.7, 0.28)] {
                kit.ball(s.moved(x, r * 0.7, z), Vec3::new(r, r * 0.95, r), 0.14, |p| if (p.x.atan2(p.z) * 5.0).sin() > 0.3 { CACTUS * 1.3 } else { CACTUS * 0.8 });
                kit.cube(s, [x - 0.12, r * 1.6, z - 0.12], [x + 0.12, r * 1.6 + 0.16, z + 0.12], PINK);
            }
        }
        _ => {
            for k in 0..14 {
                let t = s.tilted(Quat::from_rotation_y(k as f32 * 2.4) * Quat::from_rotation_x(0.35 + 0.055 * k as f32));
                kit.cube(t, [-0.12, 0.0, -0.04], [0.12, 0.65, 0.04], Vec3::new(0.16, 0.30, 0.20));
                kit.cube(t, [-0.06, 0.65, -0.03], [0.06, 1.15, 0.03], Vec3::new(0.20, 0.34, 0.22));
            }
            kit.cube(s, [-0.05, 0.0, -0.05], [0.05, 3.2, 0.05], STRAW);
            for k in 0..5 {
                let y = 2.0 + 0.27 * k as f32;
                kit.cube(s, [-0.5 + 0.08 * k as f32, y, -0.08], [0.5 - 0.08 * k as f32, y + 0.12, 0.08], GOLD);
            }
        }
    }
}

fn dead_tree(kit: &mut Kit, s: Spot, seed: i32) {
    kit.cube(s, [-0.26, -0.4, -0.26], [0.26, 2.4, 0.26], BONE * 0.55);
    for k in 0..6 {
        let t = s.moved(0.0, 1.3 + 0.28 * k as f32, 0.0).tilted(Quat::from_rotation_y(dice(seed, k, 540) * TAU) * Quat::from_rotation_z(0.8 + 0.3 * dice(seed, k, 541)));
        let long = 1.6 - 0.12 * k as f32;
        kit.cube(t, [-0.10, 0.0, -0.10], [0.10, long, 0.10], BONE * 0.5);
        kit.cube(t.moved(0.0, long * 0.7, 0.0).tilted(Quat::from_rotation_z(-0.9)), [-0.06, 0.0, -0.06], [0.06, 0.9, 0.06], BONE * 0.5);
    }
}

fn skull(kit: &mut Kit, s: Spot) {
    kit.cube(s, [-0.28, 0.0, -0.25], [0.28, 0.42, 0.25], BONE);
    kit.cube(s, [-0.18, 0.0, 0.25], [0.18, 0.26, 0.75], BONE);
    for a in [-1.0_f32, 1.0] {
        kit.cube(s, [0.16 * a - 0.08, 0.18, 0.18], [0.16 * a + 0.08, 0.34, 0.28], DARK);
        let (p, q) = (0.28 * a, 0.95 * a);
        kit.cube(s, [p.min(q), 0.30, -0.10], [p.max(q), 0.42, 0.04], BONE * 0.9);
        let (p, q) = (0.85 * a, 1.05 * a);
        kit.cube(s, [p.min(q), 0.36, -0.10], [p.max(q), 0.68, 0.04], BONE * 0.8);
    }
}

/// Chariot bâché de pionnier
fn wagon(kit: &mut Kit, s: Spot) {
    for (z, r) in [(-1.4_f32, 0.55_f32), (1.4, 0.7)] {
        for x in [-1.05_f32, 0.93] {
            for q in 0..4 {
                let t = s.moved(x, r, z).tilted(Quat::from_rotation_x(q as f32 * PI / 4.0));
                kit.cube(t, [0.0, -r, -0.09], [0.12, r, 0.09], WOOD);
                kit.cube(t, [0.0, r - 0.12, -r * 0.42], [0.12, r, r * 0.42], WOOD * 0.8);
                kit.cube(t, [0.0, -r, -r * 0.42], [0.12, 0.12 - r, r * 0.42], WOOD * 0.8);
            }
        }
    }
    kit.cube(s, [-0.95, 0.85, -2.1], [0.95, 1.65, 2.1], WOOD * 1.3);
    for k in 0..7 {
        let z = -2.2 + 0.63 * k as f32;
        let c = WHITE * if k % 2 == 0 { 1.0 } else { 0.86 };
        for (x, y0, y1) in [(1.05_f32, 1.6_f32, 2.5_f32), (0.85, 2.5, 2.85), (0.5, 2.85, 3.1)] {
            kit.cube(s, [-x, y0, z], [x, y1, z + 0.63], c);
        }
    }
    kit.cube(s, [-0.06, 0.7, -4.2], [0.06, 0.85, -2.0], WOOD);
}

/// Feu de camp : pierres et bûches ; la flamme tourne à part
fn campfire(kit: &mut Kit, s: Spot, fires: &mut Vec<(Vec3, f32)>) {
    for k in 0..9 {
        let a = k as f32 / 9.0 * TAU;
        kit.cube(s.moved(a.cos() * 0.75, 0.0, a.sin() * 0.75), [-0.17, -0.1, -0.17], [0.17, 0.26, 0.17], Vec3::new(0.25, 0.22, 0.21));
    }
    for k in 0..3 {
        kit.cube(s.moved(0.0, 0.16, 0.0).tilted(Quat::from_rotation_y(k as f32 * 1.05)), [-0.6, -0.1, -0.09], [0.6, 0.09, 0.09], BARK);
    }
    for a in [0.4_f32, 2.3, 4.4] {
        kit.cube(s.moved(a.cos() * 2.0, 0.0, a.sin() * 2.0).tilted(Quat::from_rotation_y(-a + FRAC_PI_2)), [-0.75, -0.1, -0.2], [0.75, 0.38, 0.2], WOOD);
    }
    kit.aura(s.p(0.0, 0.7, 0.0), 3.2, LAMP, 0.35);
    fires.push((s.p(0.0, 0.2, 0.0), 2.0));
}

/// L'entrée d'une mine d'or, son wagonnet et son enseigne
fn mine(kit: &mut Kit, s: Spot) {
    kit.voxels(s.moved(0.0, 0.0, -5.0), 1.2, IVec3::new(-7, -1, -5), IVec3::new(7, 8, 4), |c| {
        let (x, y, z) = (c.x as f32, c.y as f32, c.z as f32);
        let r = (x / 7.2).hypot(z / 5.4);
        let hole = c.x.abs() <= 1 && c.y <= 2 && c.z > 0;
        (y < 8.5 * (1.0 - r * r) + 0.8 * dice(c.x, c.z, 542) && !hole).then(|| Canyon::color(Vec2::new(x, z), y * 1.2 + 8.0, 9.0) * 0.95)
    });
    kit.cube(s, [-1.9, 0.0, -4.6], [1.9, 3.4, -4.4], DARK * 0.4);
    for x in [-1.7, 1.3] {
        kit.cube(s, [x, -0.2, -0.4], [x + 0.4, 3.2, 0.3], WOOD);
    }
    kit.cube(s, [-2.2, 3.1, -0.5], [2.2, 3.6, 0.4], WOOD * 1.1);
    board(kit, s.moved(0.0, 4.2, 0.35), "GOLD", 0.14, OLD * 0.6, GOLD * 1.3);
    for k in 0..9 {
        kit.cube(s, [-1.0, -0.05, -3.0 + 1.0 * k as f32], [1.0, 0.08, -2.7 + 1.0 * k as f32], BARK);
    }
    for x in [-0.65, 0.55] {
        kit.cube(s, [x, 0.08, -4.0], [x + 0.1, 0.18, 6.2], IRON * 3.0);
    }
    let c = s.moved(0.0, 0.2, 3.6);
    kit.cube(c, [-0.75, 0.35, -1.0], [0.75, 1.2, 1.0], IRON * 2.2);
    for n in 0..14 {
        let (x, z) = (-0.6 + 0.95 * dice(n, 1, 543), -0.85 + 1.4 * dice(n, 2, 543));
        kit.cube(c, [x, 1.1, z], [x + 0.28, 1.32 + 0.2 * dice(n, 3, 543), z + 0.3], if n % 3 == 0 { GOLD * 1.6 } else { ROCK * 0.8 });
    }
    for z in [-0.6, 0.6] {
        for x in [-0.72, 0.58] {
            kit.cube(c, [x, -0.05, z - 0.2], [x + 0.14, 0.38, z + 0.2], IRON);
        }
    }
}

/// Barrière à chevaux et abreuvoir
fn hitch(kit: &mut Kit, s: Spot) {
    for x in [-1.8, 1.7] {
        kit.cube(s, [x, -0.3, -0.07], [x + 0.14, 1.15, 0.07], WOOD);
    }
    kit.cube(s, [-2.0, 1.0, -0.06], [2.0, 1.14, 0.06], WOOD * 1.2);
}

fn coyote(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let c = Vec3::new(0.30, 0.17, 0.09);
    kit.cube(s, [-0.18, 0.45, -0.45], [0.18, 0.85, 0.45], c);
    for (x, z) in [(-0.16, -0.40), (0.06, -0.40), (-0.16, 0.30), (0.06, 0.30)] {
        kit.cube(s, [x, 0.0, z], [x + 0.10, 0.5, z + 0.12], c * 0.8);
    }
    let n = s.moved(0.0, 0.75, -0.38).tilted(Quat::from_rotation_x(0.75));
    kit.cube(n, [-0.13, -0.10, -0.35], [0.13, 0.16, 0.08], c);
    kit.cube(n, [-0.14, -0.10, -0.58], [0.14, 0.20, -0.30], c * 1.1);
    kit.cube(n, [-0.07, -0.08, -0.85], [0.07, 0.07, -0.56], c * 1.2);
    kit.cube(s.moved(0.0, 0.7, 0.42).tilted(Quat::from_rotation_x(-0.7)), [-0.07, -0.07, 0.0], [0.07, 0.07, 0.60], c);
}

/// Chien de prairie, debout devant son terrier
fn prairie_dog(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let c = Vec3::new(0.46, 0.27, 0.12);
    kit.cube(s, [-0.16, -0.2, -0.14], [0.16, 0.42, 0.14], c);
    kit.cube(s, [-0.10, 0.02, 0.12], [0.10, 0.38, 0.17], BONE);
    kit.cube(s, [-0.14, 0.40, -0.13], [0.14, 0.66, 0.17], c * 1.1);
    kit.cube(s, [-0.07, 0.43, 0.16], [0.07, 0.54, 0.26], BONE);
    for x in [-0.12_f32, 0.07] {
        kit.cube(s, [x, 0.55, 0.16], [x + 0.05, 0.61, 0.19], DARK);
        kit.cube(s, [x, 0.64, -0.06], [x + 0.06, 0.72, 0.02], c);
        kit.cube(s, [x, 0.22, 0.13], [x + 0.06, 0.30, 0.26], c * 0.8);
    }
}

// ───────────────────────────── Les boules d'herbes ─────────────────────────────

/// Boule d'herbes sèches : le vent la pousse, elle rebondit, saute les murets
/// et s'envole si une voiture la touche. Chacun a les siennes : rien en
/// réseau, et elles ne freinent personne
#[derive(Component)]
pub(crate) struct Weed {
    vel: Vec3,
    size: f32,
    seed: f32,
}

const WEED: f32 = 0.55;
/// Jusqu'où elles roulent autour du circuit (m)
const WEED_REACH: f32 = 22.0;

fn weed(kit: &mut Kit) {
    let m = kit.at(Vec3::ZERO);
    for k in 0..64 {
        // des brins courbés, tout autour d'une boule presque vide
        let axis = Vec3::new(dice(k, 1, 544) - 0.5, dice(k, 2, 544) - 0.5, dice(k, 3, 544) - 0.5).normalize_or(Vec3::Y);
        let side = axis.any_orthonormal_vector();
        let turn = Quat::from_axis_angle(axis, dice(k, 4, 544) * TAU);
        let r = WEED * (0.72 + 0.28 * dice(k, 5, 544));
        let at = |a: f32| turn * (side * a.cos() + axis.cross(side) * a.sin()) * r;
        for j in 0..3 {
            let (p, q) = (at(0.5 * j as f32), at(0.5 * (j + 1) as f32));
            let half = (q - p) * 0.5;
            let u = half.any_orthonormal_vector() * 0.020;
            m.beam((p + q) * 0.5, u, half, half.cross(u).normalize_or_zero() * 0.020, STRAW * (0.60 + 0.7 * dice(k, 6, 544)));
        }
    }
}

/// Sens du vent
fn wind() -> Vec2 {
    Vec2::new(0.90, -0.436)
}

pub(crate) fn tumble(
    time: Res<Time>,
    ground: Res<Ground>,
    cars: Query<(Entity, &Transform), (Or<(With<DrivenCar>, With<RemoteCar>)>, Without<Weed>)>,
    mut weeds: Query<(&mut Weed, &mut Transform)>,
    mut before: Local<HashMap<Entity, Vec3>>,
) {
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 || weeds.is_empty() {
        return;
    }
    let lay = &ground.terrain.layout;
    let (lo, hi) = (lay.bounds.0 - WEED_REACH, lay.bounds.1 + WEED_REACH);
    let now: Vec<(Vec3, Vec3)> = cars
        .iter()
        .map(|(e, t)| {
            let was = before.insert(e, t.translation).unwrap_or(t.translation);
            let v = (t.translation - was) / dt;
            // (une voiture qui réapparaît ailleurs ne souffle rien)
            (t.translation, if v.length() < 90.0 { v } else { Vec3::ZERO })
        })
        .collect();
    let t = time.elapsed_secs_wrapped();
    for (mut weed, mut tf) in &mut weeds {
        let r = WEED * weed.size;
        let mut p = tf.translation;
        // des rafales, un peu différentes pour chacune
        let gust = (0.55 + 0.75 * (0.5 + 0.5 * (t * 0.45 + weed.seed * 9.0 + p.x * 0.02).sin())) * WEST_WEED_WIND.get();
        let push = Quat::from_rotation_y(0.35 * (t * 0.3 + weed.seed * 40.0).sin()) * Vec3::new(wind().x, 0.0, wind().y) * gust;
        let grip = 1.0 - (-0.9 * dt).exp();
        let slow = (push - weed.vel) * Vec3::new(grip, 0.0, grip);
        weed.vel += slow - Vec3::Y * (9.0 * dt);
        for (c, v) in &now {
            let off = p - *c;
            let near = r + 1.35;
            if off.xz().length() < near && off.y.abs() < 1.8 {
                let away = Vec3::new(off.x, 0.0, off.z).normalize_or(Vec3::X);
                let hit = v.xz().length();
                weed.vel = *v * 0.75 + away * (2.0 + 0.35 * hit) + Vec3::Y * (1.5 + 0.28 * hit).min(9.0);
                p += away * (near - off.xz().length());
            }
        }
        p += weed.vel * dt;
        let q = p.xz();
        if q.cmplt(lo).any() || q.cmpgt(hi).any() {
            // elle repart du bord d'où vient le vent
            let n = (t * 60.0) as i32 + (weed.seed * 1000.0) as i32;
            let across = dice(n, 1, 545);
            let q = if dice(n, 2, 545) * (hi.x - lo.x + hi.y - lo.y) < hi.y - lo.y { Vec2::new(lo.x + 0.5, lo.y.lerp(hi.y, across)) } else { Vec2::new(lo.x.lerp(hi.x, across), hi.y - 0.5) };
            p = Vec3::new(q.x, ground_height(Theme::West, lay, q) + r, q.y);
            weed.vel = Vec3::new(wind().x, 0.0, wind().y) * gust;
        }
        let q = p.xz();
        let e = lay.edge_distance(q);
        let floor = if e < 0.0 { ground.fixed_height(q.x, q.y) } else { ground_height(Theme::West, lay, q) };
        // (elle saute par-dessus le muret)
        let floor = floor + 1.0 * (1.0 - (e / 1.3).abs()).max(0.0);
        if p.y < floor + r {
            // (rebonds irréguliers : ce n'est pas une boule bien ronde)
            let bounce = weed.vel.y.abs() * 0.45 + 1.4 * dice((t * 7.0) as i32, (weed.seed * 1000.0) as i32, 546) * (gust / 6.0).min(1.5);
            p.y = floor + r;
            weed.vel.y = bounce;
        }
        let flat = Vec3::new(weed.vel.x, 0.0, weed.vel.z);
        let axis = Vec3::Y.cross(flat).normalize_or(Vec3::X);
        tf.rotation = (Quat::from_axis_angle(axis, flat.length() * dt / r) * tf.rotation).normalize();
        tf.translation = p;
    }
}

// ───────────────────────────── Tout poser ─────────────────────────────

pub(crate) fn spawn(w: &mut Maker) {
    let lay = w.lay.clone();
    let (lo, hi) = lay.bounds;
    let center = (lo + hi) * 0.5;
    let land = Canyon::new(&lay);
    let f = land.frame;
    let light = light_scenery();
    let many = |n: usize| crowd(&lay, n);
    let mut kit = Kit::new(center);
    let at = |p: Vec2| Vec3::new(p.x, ground_height(Theme::West, &lay, p), p.y);
    let facing = |p: Vec2| (center - p).x.atan2((center - p).y);
    let mut taken = colosseum::own_objects(&lay);
    let mut fires: Vec<(Vec3, f32)> = Vec::new();

    let (cell, far) = if light { (8.0, 140.0) } else { (4.4, 190.0) };
    // (sans ombre : sous un soleil si bas, elles couvriraient toute la piste)
    let mut rocks = Kit::new(center);
    rocks.shadeless = true;
    hills(&mut rocks, f, far, cell, &|p| land.height(p), &Canyon::color);
    railway(w, &mut kit, &mut rocks, land.bridge);
    rocks.spawn(w);
    river(w, &mut kit, land.bridge);

    // la grand-rue
    let town = land.town;
    let shops = [("HOTEL", 8.6, 7.4, Vec3::new(0.52, 0.40, 0.24)), ("BANK", 6.6, 6.0, Vec3::new(0.40, 0.33, 0.28)), ("SHERIFF", 7.0, 4.9, Vec3::new(0.34, 0.20, 0.11)), ("SALOON", 10.4, 7.6, Vec3::new(0.50, 0.16, 0.075)), ("STORE", 7.4, 5.0, Vec3::new(0.20, 0.30, 0.24)), ("BARBER", 6.2, 5.8, Vec3::new(0.44, 0.40, 0.36)), ("STABLE", 8.8, 5.2, Vec3::new(0.36, 0.17, 0.085))];
    let wide: f32 = shops.iter().map(|s| s.1 + 0.9).sum();
    let mut x = -wide * 0.5;
    for (k, (word, width, high, paint)) in shops.into_iter().enumerate() {
        shop(&mut kit, town.moved(x + width * 0.5, 0.0, 0.0), width, high, word, paint, k as i32);
        if k % 2 == 1 {
            hitch(&mut kit, town.moved(x + width * 0.5, 0.0, 4.2));
        }
        x += width + 0.9;
    }
    water_tower(&mut kit, town.moved(wide * 0.5 + 6.0, 0.0, -2.0));
    // des chevaux attachés, des habitants sur le trottoir
    let coats = [(Vec3::new(0.30, 0.13, 0.050), DARK), (Vec3::new(0.62, 0.46, 0.28), WHITE), (DARK * 2.4, DARK), (WHITE, STRAW)];
    let horses: Vec<Beast> = coats.into_iter().map(|(a, b)| meadow::horse(w, a, b)).collect();
    for k in 0..6 {
        let s = town.moved(-19.0 + 7.4 * k as f32, 0.0, 5.9);
        horses[k % 4].put(w, Transform::from_translation(s.at).with_rotation(s.rot), None, 0.0, 0.17 * k as f32);
    }
    let men: Vec<Model> = [(RED, BARK), (Vec3::new(0.08, 0.20, 0.42), DARK), (WHITE, OLD * 0.7), (GOLD * 0.8, BARK * 1.5)].into_iter().map(|(a, b)| Model::new(w, |kit| cowboy(kit, a, b, false))).collect();
    for k in 0..7 {
        let i = k as i32;
        let s = town.moved(-24.0 + 7.6 * k as f32 + 2.0 * dice(i, 1, 550), 0.3, 1.2);
        men[k % 4].put(w, Transform::from_translation(s.at).with_rotation(s.rot * Quat::from_rotation_y(PI)), None, false);
    }

    // éoliennes, mine d'or, arche et camp de pionniers, sur les autres côtés
    let side = bridge_side(f);
    let blades = Model::new(w, wheel);
    for (n, along, out) in [(side + 1, 0.55, 30.0), (side + 3, -0.6, 32.0), (side + 2, 0.98, 33.0)] {
        let s = square(f, n, along, out);
        windpump(&mut kit, s);
        blades.put(w, Transform::from_translation(s.p(0.0, 9.4, 0.8)).with_rotation(s.rot), Some(Mover::Spin { axis: s.rot * Vec3::Z, base: s.rot, speed: 0.35 }), false);
    }
    mine(&mut kit, square(f, side + 1, -0.25, 34.0));
    arch(&mut kit, square(f, side + 3, 0.25, 36.0));
    let camp = square(f, side, if f.1.x - f.0.x > 150.0 { 0.72 } else { 0.95 }, 26.0);
    campfire(&mut kit, camp, &mut fires);
    for (x, z, turn) in [(-5.5_f32, -2.5_f32, 0.5_f32), (0.5, -5.5, 1.5), (6.0, -2.0, 2.6)] {
        wagon(&mut kit, camp.moved(x, 0.0, z).tilted(Quat::from_rotation_y(turn)));
    }
    for (k, (x, z)) in [(-1.6_f32, 1.4_f32), (1.7, 1.2), (0.2, -2.3)].into_iter().enumerate() {
        let s = camp.moved(x, 0.0, z);
        let to = camp.at - s.at;
        men[k].put(w, Transform::from_translation(s.at).with_rotation(Quat::from_rotation_y((-to.x).atan2(-to.z))), None, false);
    }

    // au bord de la piste
    let reach = 14.0;
    let shapes: Vec<Model> = (0..6).map(|k| Model::new(w, |kit| cactus(kit, k))).collect();
    for (k, p) in w.free_spots(many(WEST_CACTI.get()), 1.6, reach, 551, &mut taken).into_iter().enumerate() {
        let i = k as i32;
        let kind = [0, 3, 1, 4, 2, 5, 0, 4][k % 8];
        let tf = Transform::from_translation(at(p)).with_rotation(Quat::from_rotation_y(facing(p) + 1.2 * (dice(i, 1, 552) - 0.5))).with_scale(Vec3::splat(0.85 + 0.45 * dice(i, 2, 552)));
        shapes[kind].put(w, tf, None, true);
    }
    for (k, p) in w.free_spots(many(30), 2.6, reach, 553, &mut taken).into_iter().enumerate() {
        let i = k as i32;
        let s = Spot::new(at(p), facing(p));
        match k % 10 {
            0 | 4 | 7 => boulder(&mut kit, s, 1.0 + 1.3 * dice(i, 1, 554), i),
            1 | 6 => dead_tree(&mut kit, s, i),
            2 => skull(&mut kit, s),
            3 => wagon(&mut kit, s.tilted(Quat::from_rotation_y(1.2))),
            5 => {
                // tonneaux, caisse et pancarte
                for (x, z) in [(-0.8, 0.0), (0.2, -0.5)] {
                    kit.cube(s, [x - 0.36, -0.1, z - 0.25], [x + 0.36, 1.05, z + 0.25], WOOD);
                    kit.cube(s, [x - 0.25, -0.1, z - 0.36], [x + 0.25, 1.05, z + 0.36], WOOD * 1.15);
                    kit.cube(s, [x - 0.38, 0.25, z - 0.27], [x + 0.38, 0.35, z + 0.27], IRON);
                    kit.cube(s, [x - 0.38, 0.70, z - 0.27], [x + 0.38, 0.80, z + 0.27], IRON);
                }
                kit.cube(s, [1.3, -0.3, 0.0], [1.45, 2.2, 0.15], OLD);
                board(&mut kit, s.moved(1.4, 1.85, 0.25), ["WEST", "GOLD", "TEXAS"][k / 10 % 3], 0.065, OLD, DARK);
            }
            8 => campfire(&mut kit, s, &mut fires),
            _ => {
                for n in 0..3 {
                    let x = (n as f32 - 1.0) * 2.0;
                    kit.cube(s, [x - 0.08, -0.3, -0.08], [x + 0.08, 1.2, 0.08], OLD);
                }
                kit.cube(s, [-2.1, 0.85, -0.05], [2.1, 1.0, 0.05], OLD * 1.1);
                kit.cube(s.moved(-1.0, 0.45, 0.0).tilted(Quat::from_rotation_z(-0.16)), [-1.1, -0.07, -0.05], [1.1, 0.07, 0.05], OLD);
            }
        }
    }
    let tufts = [Model::new(w, |kit| clump(kit, 0.75, 0.85, 26, 555, &[STRAW, STRAW * 1.3, STRAW * 0.8], None)), Model::new(w, |kit| clump(kit, 0.95, 0.70, 30, 556, &[Vec3::new(0.24, 0.23, 0.10), STRAW * 0.8, Vec3::new(0.17, 0.20, 0.10)], None)), Model::new(w, |kit| clump(kit, 0.5, 1.1, 14, 557, &[STRAW * 1.1], Some(GOLD)))];
    for (k, p) in w.free_spots(many(WEST_BRUSH.get()), 0.9, reach, 558, &mut taken).into_iter().enumerate() {
        let i = k as i32;
        let base = Quat::from_rotation_y(dice(i, 1, 559) * TAU);
        let tf = Transform::from_translation(at(p)).with_rotation(base).with_scale(Vec3::splat(0.8 + 0.6 * dice(i, 2, 559)));
        tufts[k % 3].put(w, tf, Some(Mover::Sway { base, seed: dice(i, 3, 559) }), false);
    }
    let dog = Model::new(w, prairie_dog);
    for (k, p) in w.free_spots(many(14), 0.9, 7.0, 570, &mut taken).into_iter().enumerate() {
        let i = k as i32;
        let s = Spot::new(at(p), 0.0);
        for q in 0..7 {
            let a = q as f32 * 0.9;
            kit.cube(s.moved(a.cos() * 0.42, 0.0, a.sin() * 0.42), [-0.22, -0.1, -0.22], [0.22, 0.10 + 0.08 * dice(i, q, 571), 0.22], Vec3::new(0.52, 0.22, 0.09));
        }
        dog.put(w, Transform::from_scale(Vec3::splat(1.3)), Some(Mover::Peek { from: at(p) - Vec3::Y * 0.95, height: 1.05, every: 7.0 + 5.0 * dice(i, 1, 572), seed: dice(i, 2, 572) }), false);
    }
    let herd = [longhorn(w, Vec3::new(0.40, 0.16, 0.060)), longhorn(w, Vec3::new(0.16, 0.085, 0.050)), longhorn(w, Vec3::new(0.60, 0.44, 0.28))];
    for (k, p) in w.free_spots(many(WEST_CATTLE.get()), 1.7, reach, 560, &mut taken).into_iter().enumerate() {
        let i = k as i32;
        let tf = Transform::from_translation(at(p)).with_rotation(Quat::from_rotation_y(dice(i, 1, 561) * TAU)).with_scale(Vec3::splat(1.1 + 0.15 * dice(i, 2, 561)));
        herd[k % 3].put(w, tf, None, 0.0, dice(i, 3, 561));
    }
    for (k, p) in w.free_spots(many(16), 0.8, 5.0, 562, &mut taken).into_iter().enumerate() {
        let i = k as i32;
        let hop = Mover::Hop { from: at(p), height: 0.32, every: 0.6 + 0.35 * dice(i, 1, 563), seed: dice(i, 2, 563) };
        men[k % 4].put(w, Transform::from_translation(at(p)).with_rotation(Quat::from_rotation_y(facing(p) + PI)).with_scale(Vec3::splat(1.1)), Some(hop), true);
    }

    // la diligence et ses cavaliers, dans un nuage de poussière
    let speed = 8.5;
    let dust = Model::new(w, |kit| kit.ball(Spot::new(Vec3::ZERO, 0.0), Vec3::splat(0.55), 0.28, |_| Vec3::new(0.66, 0.38, 0.20)));
    let lane = |off: f32| (f.0 - TRAIL - off, f.1 + TRAIL + off);
    let trail = |w: &mut Maker, e: Entity, n: i32, seed: f32| {
        for i in 0..if light { n / 2 } else { n } {
            let side = if i % 2 == 0 { 0.5 } else { -0.5 };
            let mover = Mover::Puff { from: Vec3::new(side, 0.25, 1.5), drift: Vec3::new(side * 3.0, 1.3, 7.0), speed: 0.8, seed: seed + i as f32 / n as f32, size: 0.9 };
            dust.hang(w, e, Transform::from_scale(Vec3::ZERO), Some(mover), false);
        }
    };
    for (k, (off, back)) in [(-0.62, 0.0), (0.62, 0.0), (-0.62, 3.2), (0.62, 3.2)].into_iter().enumerate() {
        let (a, b) = lane(off);
        horses[k % 3].put(w, Transform::from_xyz(0.0, -0.1, 0.0), Some(Mover::Loop { lo: a, hi: b, start: -back, speed }), speed, 0.21 * k as f32);
    }
    let (a, b) = lane(0.0);
    let coach = Model::new(w, stagecoach).put(w, Transform::from_xyz(0.0, -0.1, 0.0), Some(Mover::Loop { lo: a, hi: b, start: -8.2, speed }), true);
    let driver = Model::new(w, |kit| cowboy(kit, WHITE, BARK, false));
    driver.hang(w, coach, Transform::from_xyz(0.0, 1.35, -1.35), None, false);
    trail(w, coach, 10, 0.0);
    let riders: Vec<Model> = [(RED, BARK), (Vec3::new(0.08, 0.20, 0.42), DARK), (GOLD * 0.8, WHITE)].into_iter().map(|(a, b)| Model::new(w, |kit| cowboy(kit, a, b, true))).collect();
    for k in 0..WEST_RIDERS.get() as usize {
        let i = k as i32;
        let (a, b) = lane(if k % 2 == 0 { -1.3 } else { 1.4 });
        let e = horses[(k + 1) % 4].put(w, Transform::from_xyz(0.0, -0.1, 0.0).with_scale(Vec3::splat(1.05)), Some(Mover::Loop { lo: a, hi: b, start: -18.0 - 4.4 * k as f32 - 1.5 * dice(i, 1, 564), speed }), speed, 0.31 * k as f32);
        riders[k % 3].hang(w, e, Transform::from_xyz(0.0, 1.05, 0.05), None, false);
        trail(w, e, 4, 0.13 * k as f32);
    }

    // vautours, coyote qui hurle, boules d'herbes
    let vulture = Model::new(w, |kit| bird(kit, DARK * 1.4, DARK, RED));
    // (pas dans le bac à sable, vu du ciel : ils cacheraient la voiture)
    for k in 0..if lay.data.sandbox { 0 } else { WEST_BIRDS.get() as i32 } {
        let flock = k / 4;
        let c = lo + (hi - lo) * Vec2::new(dice(flock, 1, 565), dice(flock, 2, 565));
        let mover = Mover::Glide { center: c, radius: 13.0 + 6.0 * dice(k, 3, 565), y: 21.0 + 3.0 * (k % 4) as f32, start: dice(k, 4, 565), speed: 5.0 + dice(k, 5, 565), flap: 0.25 };
        let e = vulture.put(w, Transform::from_scale(Vec3::splat(2.1)), Some(mover), false);
        w.commands.entity(e).insert(OverTrack);
    }
    let dog = Model::new(w, coyote);
    for a in [-1.0_f32, 1.0] {
        // (au bord des montagnes du pont)
        let p = land.bridge.p(a * (SPAN + 5.0), 0.0, 3.0);
        let y = land.height(p.xz()).max(20.4);
        dog.put(w, Transform::from_xyz(p.x, y - 0.1, p.z).with_rotation(land.bridge.rot * Quat::from_rotation_y(PI - a * 0.6)).with_scale(Vec3::splat(1.8)), None, false);
    }
    let ball = Model::new(w, weed);
    for k in 0..WEST_WEEDS.get() as i32 {
        let p = lo - WEED_REACH + (hi - lo + 2.0 * WEED_REACH) * Vec2::new(dice(k, 1, 566), dice(k, 2, 566));
        let size = 0.75 + 0.75 * dice(k, 3, 566);
        let tf = Transform::from_translation(at(p) + Vec3::Y * 1.5).with_scale(Vec3::splat(size));
        let e = ball.put(w, tf, None, true);
        w.commands.entity(e).insert(Weed { vel: Vec3::ZERO, size, seed: dice(k, 4, 566) });
    }

    // les lanternes, et les flammes
    track_lamps(&mut kit, &lay, WEST_LAMPS.get() as usize, 2600.0, 32.0, |kit, s, _| {
        kit.cube(s, [-0.14, 0.0, -0.14], [0.14, 4.6, 0.14], WOOD);
        kit.cube(s, [-0.09, 4.2, -0.09], [0.09, 4.38, 1.35], WOOD);
        kit.cube(s.moved(0.0, 3.7, 0.0).tilted(Quat::from_rotation_x(0.75)), [-0.07, 0.0, -0.07], [0.07, 0.9, 0.07], WOOD);
        kit.cube(s, [-0.02, 3.95, 1.18], [0.02, 4.2, 1.22], IRON);
        kit.cube(s, [-0.22, 3.88, 0.98], [0.22, 3.98, 1.42], IRON);
        kit.light(s, [-0.16, 3.45, 1.04], [0.16, 3.88, 1.36], FLAME);
        kit.cube(s, [-0.20, 3.36, 1.0], [0.20, 3.45, 1.40], IRON);
        let c = s.p(0.0, 3.66, 1.2);
        kit.aura(c, 1.9, LAMP, 0.42);
        (c - Vec3::Y * 0.5, LAMP)
    });
    let flame = Model::new(w, |kit| {
        for (k, (r, h, c)) in [(0.24_f32, 0.50_f32, Vec3::new(1.5, 0.20, 0.01)), (0.17, 0.80, Vec3::new(1.8, 0.62, 0.03)), (0.09, 1.05, Vec3::new(2.0, 1.3, 0.2))].into_iter().enumerate() {
            let q = Quat::from_rotation_y(k as f32 * 0.6);
            kit.bright.beam(Vec3::Y * h * 0.5, q * Vec3::X * r, Vec3::Y * h * 0.5, q * Vec3::Z * r, c);
        }
    });
    let ember = Model::new(w, |kit| kit.bright.cube(Vec3::splat(-0.5), Vec3::splat(0.5), Vec3::new(1.9, 0.62, 0.06)));
    for (k, (p, size)) in fires.into_iter().enumerate() {
        let i = k as i32;
        flame.put(w, Transform::from_translation(p).with_scale(Vec3::splat(size * 0.75)), Some(Mover::Spin { axis: Vec3::Y, base: Quat::IDENTITY, speed: 1.3 + dice(i, 1, 567) }), false);
        for e in 0..6 {
            let mover = Mover::Mote { from: p + Vec3::Y * 0.5, rise: 4.5, sway: 0.5, speed: 0.35, seed: dice(i, e, 568), size: 0.07 };
            ember.put(w, Transform::from_scale(Vec3::ZERO), Some(mover), false);
        }
        kit.lamps.push(Lamp { at: p + Vec3::Y * 1.4, color: LAMP, power: 900.0, range: 20.0 });
    }
    kit.spawn(w);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La roche et le pont restent loin des murets, et le train disparaît
    /// toujours au cœur de la montagne
    #[test]
    fn le_canyon_laisse_la_piste_libre() {
        for (id, _) in list_circuits() {
            let Ok(data) = load_circuit(&id) else { continue };
            if data.planet {
                continue;
            }
            let lay = TrackLayout::build(&data);
            let land = Canyon::new(&lay);
            for k in 0..3000 {
                let p = lay.bounds.0 - 60.0 + (lay.bounds.1 - lay.bounds.0 + 120.0) * Vec2::new(dice(k, 1, 1), dice(k, 2, 1));
                if land.height(p) > 0.0 {
                    assert!(lay.edge_distance(p) > 15.0, "{id} : roche à {} m du muret", lay.edge_distance(p));
                }
            }
            for a in [-1.0_f32, 1.0] {
                for deep in [9.0_f32, 15.0, HIDDEN - CAR * 0.5, HIDDEN, HIDDEN + CAR * 0.5] {
                    for z in [-1.5, 0.0, 1.5] {
                        let h = land.height(land.bridge.p(a * (SPAN + deep), 0.0, z).xz());
                        assert!(h > DECK + 4.6, "{id} : le train se voit, {h} m de roche à {deep} m de l'entrée");
                    }
                }
                let p = land.bridge.p(a * SPAN * 0.5, 0.0, 0.0).xz();
                assert!(land.height(p) == 0.0, "{id} : roche sous le pont");
            }
        }
    }
}

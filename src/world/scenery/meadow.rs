//! Le grand jour : une vallée en fête. Des collines cultivées, un village et
//! son clocher, une ferme, des moulins, un manège, un train à vapeur qui fait
//! le tour du circuit, des montgolfières, des bêtes au pré et des papillons.

use super::*;
use super::nature::*;

/// Voie ferrée et début des collines (m du cadre)
const RAILS: f32 = 17.0;
const HILLS: f32 = 30.0;
/// Au-delà, les arbres de l'auteur du circuit seraient sur les rails
pub(crate) const TREES_REACH: f32 = RAILS - 4.0;

const GREEN: Vec3 = Vec3::new(0.085, 0.30, 0.050);
const FRESH: Vec3 = Vec3::new(0.17, 0.42, 0.060);
const BARK: Vec3 = Vec3::new(0.17, 0.095, 0.050);
const WOOD: Vec3 = Vec3::new(0.34, 0.19, 0.090);
const CREAM: Vec3 = Vec3::new(0.82, 0.74, 0.58);
const WHITE: Vec3 = Vec3::new(0.86, 0.86, 0.84);
const STONE: Vec3 = Vec3::new(0.40, 0.38, 0.35);
const TILE: Vec3 = Vec3::new(0.56, 0.145, 0.060);
const SLATE: Vec3 = Vec3::new(0.085, 0.12, 0.19);
const RED: Vec3 = Vec3::new(0.66, 0.045, 0.030);
const GOLD: Vec3 = Vec3::new(0.82, 0.52, 0.090);
const YELLOW: Vec3 = Vec3::new(0.95, 0.66, 0.030);
const BLUE: Vec3 = Vec3::new(0.035, 0.18, 0.55);
const LILAC: Vec3 = Vec3::new(0.34, 0.16, 0.62);
const PINK: Vec3 = Vec3::new(0.90, 0.34, 0.46);
const DARK: Vec3 = Vec3::new(0.030, 0.030, 0.036);
const GLASS: Vec3 = Vec3::new(0.10, 0.24, 0.36);
const HAPPY: [Vec3; 5] = [RED, YELLOW, BLUE, PINK, Vec3::new(0.05, 0.42, 0.36)];

// ───────────────────────────── Le village ─────────────────────────────

/// Maison à colombages, façade vers +Z ; `w`, `d`, `h` : façade, profondeur,
/// hauteur des murs. Renvoie le haut de sa cheminée
fn house(kit: &mut Kit, s: Spot, w: f32, d: f32, h: f32, seed: i32) -> Vec3 {
    let wall = [CREAM, WHITE, Vec3::new(0.80, 0.56, 0.32), Vec3::new(0.62, 0.68, 0.60)][seed as usize % 4];
    let roof = if seed % 3 == 0 { SLATE } else { TILE } * (0.85 + 0.3 * dice(seed, 1, 400));
    let shutter = HAPPY[seed as usize % 5] * 0.8;
    let (x, z) = (w * 0.5, d * 0.5);
    kit.cube(s, [-x - 0.08, -0.4, -z - 0.08], [x + 0.08, 0.55, z + 0.08], STONE);
    kit.cube(s, [-x, 0.5, -z], [x, h, z], wall);
    // poutres : angles, étage, et croisillons
    for a in [-x, x] {
        for b in [-z, z] {
            kit.cube(s, [a - 0.12, 0.5, b - 0.12], [a + 0.12, h, b + 0.12], BARK);
        }
    }
    for b in [-z, z] {
        kit.cube(s, [-x, h * 0.52, b - 0.1], [x, h * 0.52 + 0.22, b + 0.1], BARK);
        kit.cube(s, [-x, h - 0.2, b - 0.1], [x, h, b + 0.1], BARK);
        for a in [-1.0_f32, 1.0] {
            let t = s.moved(a * (x - 0.75), h * 0.76, b).tilted(Quat::from_rotation_z(a * 0.62));
            kit.cube(t, [-0.09, -h * 0.25, -0.08], [0.09, h * 0.25, 0.08], BARK);
        }
    }
    // porte, fenêtres, volets et jardinières
    kit.cube(s, [-0.55, 0.0, z], [0.55, 2.1, z + 0.08], BARK * 1.4);
    kit.cube(s, [0.28, 1.0, z + 0.06], [0.38, 1.12, z + 0.14], GOLD);
    let columns = ((w / 2.2) as i32).max(2);
    for floor in 0..2 {
        for k in 0..columns {
            let a = -x + (k as f32 + 0.5) * w / columns as f32;
            if floor == 0 && a.abs() < 1.1 {
                continue;
            }
            let y = if floor == 0 { 0.95 } else { h * 0.52 + 0.55 };
            for (b, out) in [(z, 1.0_f32), (-z, -1.0)] {
                let (b0, b1) = if out > 0.0 { (b, b + 0.06) } else { (b - 0.06, b) };
                kit.cube(s, [a - 0.36, y, b0], [a + 0.36, y + 0.95, b1], GLASS);
                for e in [-0.56, 0.36] {
                    kit.cube(s, [a + e, y - 0.05, b0], [a + e + 0.20, y + 1.0, b1 + 0.03 * out], shutter);
                }
                if out > 0.0 {
                    kit.cube(s, [a - 0.45, y - 0.24, b], [a + 0.45, y - 0.02, b + 0.28], WOOD);
                    for q in 0..5 {
                        let f = a - 0.40 + 0.17 * q as f32;
                        kit.cube(s, [f, y - 0.02, b + 0.06], [f + 0.13, y + 0.15, b + 0.22], [PINK, RED, YELLOW][(q as usize + k as usize) % 3]);
                    }
                }
            }
        }
    }
    // toit à deux pans, en marches (le pignon garde la couleur du mur)
    let steps = (z / 0.42) as i32;
    for k in 0..=steps {
        let f = z + 0.35 - k as f32 * 0.42;
        let y = h + k as f32 * 0.40;
        if f <= 0.2 {
            kit.cube(s, [-x - 0.35, y - 0.05, -0.3], [x + 0.35, y + 0.14, 0.3], roof * 0.7);
            break;
        }
        kit.cube(s, [-x, y, -f + 0.3], [x, y + 0.40, f - 0.3], wall);
        for (a, b) in [(-f, -f + 0.52), (f - 0.52, f)] {
            kit.cube(s, [-x - 0.35, y - 0.06, a], [x + 0.35, y + 0.42, b], roof * (0.92 + 0.12 * (k % 2) as f32));
        }
    }
    let top = h + steps as f32 * 0.40 + 0.7;
    kit.cube(s, [x * 0.45, h, -0.35 - z * 0.3], [x * 0.45 + 0.7, top, 0.30 - z * 0.3], STONE * 0.9);
    s.p(x * 0.45 + 0.35, top, -z * 0.3)
}

/// L'église : nef, clocher carré, flèche d'ardoise et horloge
fn church(kit: &mut Kit, s: Spot) {
    house(kit, s.moved(0.0, 0.0, -5.0), 6.4, 13.0, 5.6, 9);
    let wall = WHITE * 0.96;
    kit.cube(s, [-2.3, -0.4, 0.8], [2.3, 13.0, 5.4], wall);
    for a in [-2.3, 2.3] {
        for b in [0.8, 5.4] {
            kit.cube(s, [a - 0.22, -0.4, b - 0.22], [a + 0.22, 13.2, b + 0.22], STONE);
        }
    }
    kit.cube(s, [-2.6, 12.9, 0.5], [2.6, 13.4, 5.7], STONE);
    // l'horloge sur les quatre faces, et les abat-sons
    for q in 0..4 {
        let t = Spot { rot: s.rot * Quat::from_rotation_y(q as f32 * FRAC_PI_2), at: s.p(0.0, 0.0, 3.1) };
        kit.cube(t, [-0.95, 8.2, 2.28], [0.95, 10.1, 2.42], CREAM);
        kit.cube(t, [-1.1, 8.05, 2.26], [1.1, 10.25, 2.38], GOLD);
        kit.cube(t, [-0.07, 9.1, 2.40], [0.07, 9.85, 2.48], DARK);
        kit.cube(t, [-0.07, 9.05, 2.40], [0.55, 9.19, 2.48], DARK);
        for a in [-1.2, 0.4] {
            kit.cube(t, [a, 10.9, 2.28], [a + 0.8, 12.6, 2.36], DARK);
        }
    }
    for k in 0..15 {
        let r = 2.55 * (1.0 - k as f32 / 15.0) + 0.10;
        let y = 13.4 + 0.55 * k as f32;
        kit.cube(s, [-r, y, 3.1 - r], [r, y + 0.56, 3.1 + r], SLATE * (0.9 + 0.25 * (k % 2) as f32));
    }
    kit.cube(s, [-0.06, 21.4, 3.04], [0.06, 23.4, 3.16], DARK);
    kit.cube(s, [-0.45, 22.6, 3.04], [0.35, 23.2, 3.16], GOLD);
    kit.cube(s, [-0.8, -0.2, 5.4], [0.8, 2.6, 5.5], BARK);
}

/// Moulin à vent : la tour ; les ailes tournent à part
fn mill(kit: &mut Kit, s: Spot) {
    kit.voxels(s, 0.6, IVec3::new(-7, -1, -7), IVec3::new(7, 18, 7), |c| {
        let y = c.y as f32;
        let r = 6.4 - y * 0.16;
        let d = (c.x as f32).hypot(c.z as f32);
        if d > r || (d < r - 1.6 && c.y < 17) {
            return None;
        }
        Some(if c.y < 2 { STONE } else if (6..=7).contains(&c.y) && d > r - 0.8 { RED * 0.9 } else if c.z > 3 && c.x.abs() <= 1 && c.y < 5 { BARK } else if c.z.abs() <= 1 && (9..=11).contains(&c.y) { GLASS } else { WHITE * 0.95 })
    });
    // balcon et calotte
    kit.cube(s, [-4.4, 3.9, -4.4], [4.4, 4.1, 4.4], WOOD);
    for k in 0..6 {
        let r = 2.9 - 0.42 * k as f32;
        kit.cube(s, [-r, 11.2 + 0.5 * k as f32, -r - 0.3], [r, 11.75 + 0.5 * k as f32, r + 0.3], if k % 2 == 0 { TILE } else { TILE * 0.85 });
    }
    kit.cube(s, [-0.25, 11.9, 1.6], [0.25, 12.4, 4.4], BARK);
}

fn sails(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.cube(s, [-0.45, -0.45, -0.25], [0.45, 0.45, 0.3], BARK);
    for q in 0..4 {
        let t = s.tilted(Quat::from_rotation_z(q as f32 * FRAC_PI_2));
        kit.cube(t, [-0.12, 0.0, -0.08], [0.12, 8.2, 0.08], BARK);
        for k in 0..7 {
            let y = 1.7 + 0.92 * k as f32;
            kit.cube(t, [0.12, y, -0.05], [1.65, y + 0.10, 0.05], WOOD);
            kit.cube(t, [0.16, y + 0.12, -0.03], [1.55, y + 0.86, 0.02], if q % 2 == 0 { WHITE } else { CREAM * 1.05 });
        }
        kit.cube(t, [1.58, 1.7, -0.06], [1.70, 8.2, 0.06], WOOD);
    }
}

/// Le manège : tout ce qui tourne (le socle est posé à part)
fn carousel(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.cube(s, [-0.5, 0.3, -0.5], [0.5, 5.2, 0.5], GOLD);
    for q in 0..16 {
        let t = Spot { rot: Quat::from_rotation_y(q as f32 / 16.0 * TAU), ..s };
        let c = if q % 2 == 0 { RED } else { WHITE };
        for k in 0..5 {
            let (a, b) = (5.0 - 1.0 * k as f32, 4.0 - 1.0 * k as f32);
            let half = a * 0.205;
            kit.cube(t, [-half, 4.1 + 0.42 * k as f32, b], [half, 4.54 + 0.42 * k as f32, a], c);
        }
        kit.cube(t, [-0.98, 3.55, 4.9], [0.98, 4.12, 5.05], if q % 2 == 0 { YELLOW } else { BLUE });
        kit.light(t, [-0.12, 3.4, 5.02], [0.12, 3.62, 5.14], Vec3::new(1.4, 1.0, 0.45));
        if q % 2 == 0 {
            // un cheval de bois sur sa barre
            let up = if q % 4 == 0 { 0.35 } else { 0.0 };
            let h = t.moved(0.0, 0.35 + up, 3.7);
            let coat = HAPPY[q as usize / 2 % 5];
            kit.cube(t, [-0.05, 0.3, 3.65], [0.05, 4.1, 3.75], GOLD);
            kit.cube(h, [-0.75, 0.55, -0.22], [0.55, 1.1, 0.22], WHITE);
            kit.cube(h, [0.40, 0.95, -0.16], [0.75, 1.75, 0.16], WHITE);
            kit.cube(h, [0.60, 1.45, -0.15], [1.15, 1.75, 0.15], WHITE);
            kit.cube(h, [0.22, 1.05, -0.08], [0.45, 1.85, 0.08], coat);
            kit.cube(h, [-0.35, 1.05, -0.26], [0.15, 1.25, 0.26], coat);
            for (a, b) in [(-0.7, -0.2), (-0.7, 0.06), (0.35, -0.2), (0.35, 0.06)] {
                kit.cube(h, [a, 0.0, b], [a + 0.16, 0.6, b + 0.14], WHITE);
            }
        }
    }
}

/// Chapiteau rayé (rayon 5 m)
fn tent(kit: &mut Kit, s: Spot, color: Vec3) {
    for q in 0..12 {
        let t = Spot { rot: s.rot * Quat::from_rotation_y(q as f32 / 12.0 * TAU), ..s };
        let c = if q % 2 == 0 { color } else { WHITE };
        if q != 0 {
            kit.cube(t, [-1.25, -0.2, 4.4], [1.25, 2.9, 4.6], c);
        }
        for k in 0..6 {
            let a = 5.1 - 0.85 * k as f32;
            kit.cube(t, [-a * 0.275, 2.9 + 0.62 * k as f32, a - 0.9], [a * 0.275, 3.55 + 0.62 * k as f32, a], c);
        }
    }
    kit.cube(s, [-0.07, 6.4, -0.07], [0.07, 8.6, 0.07], BARK);
    kit.cube(s, [0.0, 7.7, -0.03], [1.3, 8.5, 0.03], YELLOW);
}

/// Étal de marché
fn stall(kit: &mut Kit, s: Spot, color: Vec3, seed: i32) {
    for (x, z) in [(-1.4, -0.7), (1.3, -0.7), (-1.4, 0.8), (1.3, 0.8)] {
        kit.cube(s, [x, -0.3, z], [x + 0.1, 2.3, z + 0.1], WOOD);
    }
    kit.cube(s, [-1.4, 0.0, -0.1], [1.4, 0.95, 0.85], WOOD * 1.2);
    for k in 0..7 {
        let x = -1.6 + 0.46 * k as f32;
        kit.cube(s, [x, 2.25, -0.95], [x + 0.46, 2.4, 1.25], if k % 2 == 0 { color } else { WHITE });
        kit.cube(s, [x, 2.02, 1.18], [x + 0.46, 2.4, 1.27], if k % 2 == 0 { color } else { WHITE });
        let fruit = [RED, YELLOW, FRESH, GOLD][(seed + k) as usize % 4];
        for z in [0.05, 0.32, 0.58] {
            kit.cube(s, [x * 0.82, 0.95, z], [x * 0.82 + 0.26, 1.15, z + 0.22], fruit * (0.85 + 0.3 * dice(k, seed, 401)));
        }
    }
}

/// Guirlande de fanions entre deux mâts
fn bunting(kit: &mut Kit, a: Vec3, b: Vec3) {
    let along = b - a;
    let n = (along.length() / 0.8) as i32;
    let dir = along.normalize_or(Vec3::X);
    let turn = Quat::from_rotation_y((-dir.z).atan2(dir.x));
    for k in 0..n {
        let f = (k as f32 + 0.5) / n as f32;
        let p = a + along * f - Vec3::Y * (4.0 * f * (1.0 - f) * along.length() * 0.09);
        let s = Spot { at: p, rot: turn };
        let c = HAPPY[k as usize % 5];
        kit.cube(s, [-0.42, 0.0, -0.02], [0.42, 0.04, 0.02], WHITE);
        kit.cube(s, [-0.22, -0.22, -0.02], [0.22, 0.0, 0.02], c);
        kit.cube(s, [-0.11, -0.42, -0.02], [0.11, -0.22, 0.02], c);
    }
}

fn village(w: &mut Maker, kit: &mut Kit, s: Spot, smokes: &mut Vec<Vec3>) {
    church(kit, s.moved(0.0, 0.0, -16.0));
    let row = [(-31.0, -14.0, 0.35), (-22.0, -20.0, 0.12), (-12.5, -17.0, 0.1), (12.5, -17.5, -0.1), (21.5, -20.0, -0.14), (31.0, -14.5, -0.36), (-37.0, -3.0, 0.75), (-26.0, -2.0, 0.42), (26.5, -2.5, -0.42), (37.5, -4.0, -0.8), (-16.0, -31.0, 0.0), (16.0, -31.0, 0.0)];
    for (k, (x, z, turn)) in row.into_iter().enumerate() {
        let k = k as i32;
        let t = s.moved(x, 0.0, z).tilted(Quat::from_rotation_y(turn));
        let top = house(kit, t, 5.6 + 2.2 * dice(k, 1, 402), 5.4 + 1.2 * dice(k, 2, 402), 4.3 + 1.3 * dice(k, 3, 402), k + 1);
        if k % 3 != 1 {
            smokes.push(top);
        }
    }
    // la place : pavés, fontaine, étals et fanions
    for i in -9..=9 {
        for j in -3..=4 {
            let c = STONE * (0.95 + 0.35 * dice(i, j, 403));
            kit.cube(s, [i as f32 * 1.6 - 0.77, -0.1, j as f32 * 1.6 - 0.77], [i as f32 * 1.6 + 0.77, 0.06, j as f32 * 1.6 + 0.77], c);
        }
    }
    let f = s.moved(0.0, 0.0, 1.0);
    for q in 0..8 {
        let t = Spot { rot: f.rot * Quat::from_rotation_y(q as f32 / 8.0 * TAU), ..f };
        kit.cube(t, [-1.0, 0.0, 2.1], [1.0, 0.8, 2.5], STONE * 1.3);
        kit.cube(t, [-0.9, 0.0, 0.0], [0.9, 0.55, 2.15], Vec3::new(0.16, 0.42, 0.58));
    }
    kit.cube(f, [-0.35, 0.0, -0.35], [0.35, 2.2, 0.35], STONE * 1.3);
    kit.cube(f, [-0.8, 2.1, -0.8], [0.8, 2.4, 0.8], STONE * 1.4);
    let drop = Model::new(w, |kit| kit.cube(Spot::new(Vec3::ZERO, 0.0), [-0.5; 3], [0.5; 3], Vec3::new(0.70, 0.88, 0.96)));
    for k in 0..26 {
        let a = Vec2::from_angle(dice(k, 1, 404) * TAU) * (0.9 + 0.5 * dice(k, 2, 404));
        let mover = Mover::Drop { from: f.p(0.0, 2.4, 0.0), vel: Vec3::new(a.x, 3.6 + 1.2 * dice(k, 3, 404), a.y), every: 1.5, seed: dice(k, 4, 404), size: 0.15 };
        drop.put(w, Transform::from_scale(Vec3::ZERO), Some(mover), false);
    }
    for (k, x) in [-11.5_f32, -7.5, 7.5, 11.5].into_iter().enumerate() {
        stall(kit, s.moved(x, 0.0, 4.4), HAPPY[k], k as i32 * 3);
    }
    let poles = [-15.0_f32, -5.0, 5.0, 15.0];
    for x in poles {
        kit.cube(s, [x - 0.08, -0.3, 6.9], [x + 0.08, 5.0, 7.06], WHITE);
    }
    for p in poles.windows(2) {
        bunting(kit, s.p(p[0], 4.9, 7.0), s.p(p[1], 4.9, 7.0));
    }
}

// ───────────────────────────── La ferme ─────────────────────────────

fn barn(kit: &mut Kit, s: Spot) {
    let paint = RED * 0.92;
    kit.cube(s, [-5.0, -0.4, -8.0], [5.0, 0.4, 8.0], STONE);
    for k in 0..20 {
        let x = -5.0 + 0.5 * k as f32;
        kit.cube(s, [x, 0.3, -7.9], [x + 0.5, 4.8, 7.9], paint * if k % 2 == 0 { 1.0 } else { 0.86 });
    }
    // toit brisé
    for (k, r) in [5.4_f32, 5.0, 4.6, 4.1, 3.2, 2.2, 1.1].into_iter().enumerate() {
        let y = 4.7 + 0.62 * k as f32;
        kit.cube(s, [-r + 0.4, y, -7.9], [r - 0.4, y + 0.64, 7.9], paint);
        for a in [-1.0_f32, 1.0] {
            let (p, q) = (a * r, a * (r - 0.95));
            kit.cube(s, [p.min(q), y - 0.05, -8.4], [p.max(q), y + 0.70, 8.4], SLATE * 1.4);
        }
    }
    // grande porte à croisillons blancs, lucarne
    kit.cube(s, [-2.0, 0.0, 7.9], [2.0, 3.7, 8.05], paint * 0.75);
    for (a, b, c, d) in [(-2.15, 0.0, -1.9, 3.8), (1.9, 0.0, 2.15, 3.8), (-2.15, 3.6, 2.15, 3.85), (-0.1, 0.0, 0.1, 3.7)] {
        kit.cube(s, [a, b, 7.95], [c, d, 8.15], WHITE);
    }
    for x in [-1.0_f32, 1.0] {
        for r in [-0.50_f32, 0.50] {
            let t = s.moved(x, 1.85, 8.08).tilted(Quat::from_rotation_z(r));
            kit.cube(t, [-0.09, -2.0, -0.05], [0.09, 2.0, 0.05], WHITE);
        }
    }
    kit.cube(s, [-0.8, 5.5, 7.9], [0.8, 7.0, 8.1], WHITE);
    kit.cube(s, [-0.6, 5.7, 8.05], [0.6, 6.8, 8.15], DARK);
    // le silo
    let silo = s.moved(8.4, 0.0, -3.0);
    kit.voxels(silo, 0.6, IVec3::new(-4, -1, -4), IVec3::new(4, 21, 4), |c| {
        let y = c.y as f32;
        let r = if y < 17.0 { 4.0 } else { (16.0 - (y - 17.0).powi(2)).max(0.0).sqrt() };
        let d = (c.x as f32).hypot(c.z as f32);
        (d <= r + 0.2 && (d > r - 1.5 || y >= 17.0)).then(|| if y >= 17.0 { Vec3::new(0.55, 0.60, 0.66) } else if c.y % 5 == 0 { WHITE * 0.7 } else { WHITE * 0.95 })
    });
}

/// Tracteur vert (avant : -Z)
fn tractor(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let green = Vec3::new(0.035, 0.27, 0.060);
    kit.cube(s, [-0.45, 0.75, -2.0], [0.45, 1.55, 0.2], green);
    kit.cube(s, [-0.47, 1.0, -2.05], [0.47, 1.15, 0.1], YELLOW);
    kit.cube(s, [-0.75, 0.75, 0.2], [0.75, 1.3, 1.5], green);
    for (x, z) in [(-0.75, 0.25), (0.65, 0.25), (-0.75, 1.4), (0.65, 1.4)] {
        kit.cube(s, [x, 1.3, z], [x + 0.1, 2.6, z + 0.1], DARK);
    }
    kit.cube(s, [-0.9, 2.55, 0.1], [0.9, 2.7, 1.65], green);
    kit.cube(s, [-0.2, 1.3, 0.8], [0.2, 2.1, 1.1], BLUE);
    kit.cube(s, [-0.16, 2.1, 0.8], [0.16, 2.42, 1.1], Vec3::new(0.72, 0.45, 0.30));
    kit.cube(s, [0.25, 1.5, -1.3], [0.37, 2.5, -1.18], DARK);
    for x in [-1.15_f32, 0.75] {
        for k in 0..4 {
            let t = s.moved(x, 0.8, 1.0).tilted(Quat::from_rotation_x(k as f32 * PI / 8.0));
            kit.cube(t, [0.0, -0.75, -0.32], [0.4, 0.75, 0.32], DARK);
            kit.cube(t, [0.0, -0.32, -0.75], [0.4, 0.32, 0.75], DARK);
        }
        kit.cube(s, [x - 0.03, 0.5, 0.7], [x + 0.43, 1.1, 1.3], YELLOW);
    }
    for x in [-0.8_f32, 0.52] {
        kit.cube(s, [x, 0.05, -1.95], [x + 0.28, 0.85, -1.15], DARK);
        kit.cube(s, [x - 0.02, 0.28, -1.75], [x + 0.30, 0.62, -1.35], YELLOW);
    }
    // la charrue
    kit.cube(s, [-1.6, 0.5, 2.3], [1.6, 0.65, 2.5], RED);
    kit.cube(s, [-0.08, 0.5, 1.5], [0.08, 0.65, 2.4], DARK);
    for k in 0..6 {
        kit.cube(s, [-1.5 + 0.55 * k as f32, 0.0, 2.3], [-1.38 + 0.55 * k as f32, 0.55, 2.6], STONE);
    }
}

/// Botte de paille ronde
fn bale(kit: &mut Kit, s: Spot) {
    kit.voxels(s.moved(0.0, 0.72, 0.0), 0.24, IVec3::new(-3, -3, -3), IVec3::new(3, 3, 3), |c| {
        let r = (c.y * c.y + c.z * c.z) as f32;
        (r <= 11.0).then(|| if c.x.abs() == 3 && (r as i32) % 5 < 2 { GOLD * 0.62 } else { GOLD * (0.75 + 0.25 * dice(c.x, c.y * 7 + c.z, 405)) })
    });
}

/// Barrière de bois, `n` travées le long de X
fn fence(kit: &mut Kit, s: Spot, n: i32) {
    for k in 0..=n {
        let x = (k as f32 - n as f32 * 0.5) * 2.0;
        kit.cube(s, [x - 0.09, -0.4, -0.09], [x + 0.09, 1.25, 0.09], WOOD);
        if k < n {
            for y in [0.45, 0.92] {
                kit.cube(s, [x, y, -0.05], [x + 2.0, y + 0.15, 0.05], WOOD * 1.25);
            }
        }
    }
}

fn scarecrow(kit: &mut Kit, s: Spot) {
    kit.cube(s, [-0.07, -0.3, -0.07], [0.07, 2.2, 0.07], WOOD);
    kit.cube(s, [-1.1, 1.45, -0.06], [1.1, 1.6, 0.06], WOOD);
    kit.cube(s, [-0.38, 0.75, -0.2], [0.38, 1.72, 0.2], BLUE * 0.8);
    kit.cube(s, [-0.95, 1.36, -0.15], [0.95, 1.7, 0.15], RED * 0.8);
    kit.cube(s, [-0.24, 1.75, -0.22], [0.24, 2.25, 0.22], GOLD);
    kit.cube(s, [-0.45, 2.2, -0.45], [0.45, 2.3, 0.45], BARK * 1.5);
    kit.cube(s, [-0.25, 2.3, -0.25], [0.25, 2.65, 0.25], BARK * 1.5);
    for x in [-1.25, 0.95] {
        kit.cube(s, [x, 1.38, -0.12], [x + 0.3, 1.66, 0.12], GOLD);
    }
}

/// Ruches de couleur sur leur banc
fn hives(kit: &mut Kit, s: Spot) {
    for (k, x) in [-1.2_f32, 0.0, 1.2].into_iter().enumerate() {
        kit.cube(s, [x - 0.4, -0.2, -0.35], [x + 0.4, 0.3, 0.35], WOOD);
        kit.cube(s, [x - 0.36, 0.3, -0.32], [x + 0.36, 1.15, 0.32], [YELLOW, WHITE, BLUE * 1.6][k]);
        kit.cube(s, [x - 0.44, 1.15, -0.4], [x + 0.44, 1.27, 0.4], STONE);
        kit.cube(s, [x - 0.18, 0.4, 0.32], [x + 0.18, 0.48, 0.42], DARK);
    }
}

/// Pique-nique : nappe à carreaux, panier, ballon
fn picnic(kit: &mut Kit, s: Spot) {
    for i in -3..3 {
        for j in -3..3 {
            let (x, z) = (i as f32 * 0.4, j as f32 * 0.4);
            kit.cube(s, [x, 0.0, z], [x + 0.4, 0.05, z + 0.4], if (i + j) % 2 == 0 { RED } else { WHITE });
        }
    }
    kit.cube(s, [-0.4, 0.05, -0.3], [0.3, 0.45, 0.15], WOOD * 1.4);
    kit.cube(s, [-0.06, 0.4, -0.12], [0.06, 0.75, -0.04], WOOD);
    kit.cube(s, [0.6, 0.05, 0.4], [0.75, 0.42, 0.55], Vec3::new(0.05, 0.25, 0.08));
    kit.cube(s, [-0.8, 0.05, 0.4], [-0.5, 0.2, 0.7], GOLD);
    kit.ball(s.moved(2.0, 0.35, 0.3), Vec3::splat(0.36), 0.09, |p| if p.x * p.z > 0.0 { YELLOW } else { WHITE });
}

// ───────────────────────────── Arbres et fleurs ─────────────────────────────

/// Arbre rond : `kind` 0 et 1 chênes, 2 cerisier en fleurs, 3 pommier
fn tree(kit: &mut Kit, kind: i32) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let leaf = [GREEN, FRESH * 0.85, Vec3::new(0.88, 0.42, 0.52), GREEN * 1.25][kind as usize];
    let h = 2.4 + 0.5 * (kind % 2) as f32;
    kit.cube(s, [-0.34, -0.4, -0.34], [0.34, h + 1.0, 0.34], BARK);
    kit.cube(s, [-0.55, -0.4, -0.2], [0.55, 0.25, 0.2], BARK);
    kit.cube(s.moved(0.3, h * 0.75, 0.0).tilted(Quat::from_rotation_z(-0.8)), [-0.14, 0.0, -0.14], [0.14, 1.6, 0.14], BARK * 1.1);
    let balls = [(0.0, 2.0, 0.0, 2.1), (1.5, 1.2, 0.5, 1.45), (-1.4, 1.35, -0.5, 1.5), (0.2, 1.0, -1.6, 1.3), (-0.3, 0.9, 1.5, 1.35)];
    for (n, (x, y, z, r)) in balls.into_iter().enumerate() {
        let n = n as i32 + kind * 7;
        kit.ball(s.moved(x, h + y, z), Vec3::new(r, r * 0.85, r), 0.46, |p| {
            let q = (p * 3.0).as_ivec3();
            let bit = dice(q.x + n * 19, q.y, q.z + n);
            if kind == 3 && bit > 0.955 {
                RED
            } else {
                // (plus clair vers le haut)
                leaf * (0.72 + 0.30 * bit + 0.16 * p.y / r)
            }
        });
    }
}

fn poplar(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.cube(s, [-0.22, -0.4, -0.22], [0.22, 2.0, 0.22], BARK);
    kit.ball(s.moved(0.0, 5.4, 0.0), Vec3::new(1.15, 4.4, 1.15), 0.46, |p| {
        let q = (p * 3.0).as_ivec3();
        GREEN * (0.85 + 0.35 * dice(q.x, q.y, q.z) + 0.03 * p.y)
    });
}

/// Un massif de fleurs ou de blé : `kind` 0 coquelicots, 1 lavande, 2 blé,
/// 3 tournesols, 4 marguerites et bleuets
fn flowers(kit: &mut Kit, kind: i32) {
    let stem = [GREEN * 1.2, FRESH];
    match kind {
        0 => clump(kit, 2.3, 0.65, 60, 410, &stem, Some(Vec3::new(0.85, 0.05, 0.02))),
        1 => {
            clump(kit, 2.0, 0.75, 56, 411, &stem, Some(LILAC));
            clump(kit, 2.0, 0.95, 40, 412, &[LILAC * 0.9, LILAC * 1.2], None);
        }
        2 => clump(kit, 2.2, 1.25, 110, 413, &[GOLD, GOLD * 1.15, GOLD * 0.85], Some(Vec3::new(0.95, 0.62, 0.14))),
        3 => {
            let s = Spot::new(Vec3::ZERO, 0.0);
            for k in 0..11 {
                let p = Vec2::from_angle(dice(k, 1, 414) * TAU) * 1.9 * dice(k, 2, 414).sqrt();
                let h = 1.7 + 0.7 * dice(k, 3, 414);
                let t = s.moved(p.x, 0.0, p.y);
                kit.cube(t, [-0.05, -0.3, -0.05], [0.05, h, 0.05], GREEN * 1.2);
                kit.cube(t, [-0.42, h * 0.45, -0.1], [0.05, h * 0.45 + 0.06, 0.16], FRESH);
                kit.cube(t, [-0.05, h * 0.62, -0.12], [0.42, h * 0.62 + 0.06, 0.12], FRESH);
                let f = t.moved(0.0, h, 0.05).tilted(Quat::from_rotation_x(0.25));
                kit.cube(f, [-0.40, -0.18, 0.0], [0.40, 0.18, 0.07], YELLOW);
                kit.cube(f, [-0.18, -0.40, 0.0], [0.18, 0.40, 0.07], YELLOW);
                kit.cube(f, [-0.31, -0.31, 0.0], [0.31, 0.31, 0.06], YELLOW * 0.9);
                kit.cube(f, [-0.18, -0.18, 0.05], [0.18, 0.18, 0.13], BARK);
            }
        }
        _ => {
            clump(kit, 2.2, 0.45, 40, 415, &stem, Some(WHITE));
            clump(kit, 2.2, 0.50, 26, 416, &stem, Some(Vec3::new(0.10, 0.22, 0.85)));
            clump(kit, 2.2, 0.42, 22, 417, &stem, Some(YELLOW));
        }
    }
}

// ───────────────────────────── Bêtes et gens ─────────────────────────────

fn cow(w: &mut Maker, brown: bool) -> Beast {
    let (coat, spot) = if brown { (Vec3::new(0.40, 0.17, 0.065), WHITE) } else { (WHITE, DARK) };
    Beast {
        body: Model::new(w, |kit| {
            let s = Spot::new(Vec3::ZERO, 0.0);
            kit.cube(s, [-0.46, 0.78, -1.05], [0.46, 1.62, 1.05], coat);
            kit.cube(s, [-0.48, 1.05, -0.55], [0.48, 1.64, 0.05], spot);
            kit.cube(s, [-0.48, 0.80, 0.50], [0.10, 1.40, 0.92], spot);
            kit.cube(s, [-0.24, 0.62, 0.35], [0.24, 0.80, 0.80], PINK);
            kit.cube(s, [-0.05, 0.75, 1.05], [0.05, 1.55, 1.13], coat * 0.8);
            kit.cube(s, [-0.09, 0.55, 1.03], [0.09, 0.78, 1.15], DARK);
        }),
        leg: Model::new(w, |kit| {
            let s = Spot::new(Vec3::ZERO, 0.0);
            kit.cube(s, [-0.12, -0.80, -0.12], [0.12, 0.05, 0.12], coat * 0.92);
            kit.cube(s, [-0.13, -0.90, -0.14], [0.13, -0.76, 0.13], DARK);
        }),
        hips: vec![Vec3::new(-0.32, 0.8, -0.85), Vec3::new(0.32, 0.8, -0.85), Vec3::new(-0.32, 0.8, 0.85), Vec3::new(0.32, 0.8, 0.85)],
        head: Model::new(w, |kit| {
            let s = Spot::new(Vec3::ZERO, 0.0);
            kit.cube(s, [-0.24, -0.35, -0.38], [0.24, 0.22, 0.10], coat);
            kit.cube(s, [-0.24, -0.20, -0.86], [0.24, 0.26, -0.36], coat);
            kit.cube(s, [-0.26, -0.22, -1.02], [0.26, 0.06, -0.84], PINK * 0.9);
            kit.cube(s, [-0.10, 0.0, -0.89], [0.10, 0.28, -0.40], if brown { coat } else { spot });
            for x in [-0.46_f32, 0.24] {
                kit.cube(s, [x, 0.08, -0.52], [x + 0.22, 0.20, -0.40], coat * 0.8);
                kit.cube(s, [x + 0.05, 0.26, -0.50], [x + 0.15, 0.46, -0.42], CREAM);
            }
            for x in [-0.26, 0.20] {
                kit.cube(s, [x, 0.02, -0.72], [x + 0.06, 0.14, -0.62], DARK);
            }
            kit.cube(s, [-0.10, -0.55, -0.32], [0.10, -0.33, -0.14], YELLOW);
        }),
        neck: Vec3::new(0.0, 1.42, -1.0),
        nod: [-0.95, 0.05],
        step: 1.7,
    }
}

fn sheep(w: &mut Maker) -> Beast {
    let skin = Vec3::new(0.055, 0.045, 0.045);
    Beast {
        body: Model::new(w, |kit| {
            let s = Spot::new(Vec3::new(0.0, 0.82, 0.0), 0.0);
            kit.ball(s, Vec3::new(0.52, 0.46, 0.75), 0.17, |p| {
                let q = (p * 9.0).as_ivec3();
                WHITE * (0.82 + 0.20 * dice(q.x, q.y, q.z))
            });
        }),
        leg: Model::new(w, |kit| kit.cube(Spot::new(Vec3::ZERO, 0.0), [-0.07, -0.55, -0.07], [0.07, 0.1, 0.07], skin)),
        hips: vec![Vec3::new(-0.25, 0.5, -0.42), Vec3::new(0.25, 0.5, -0.42), Vec3::new(-0.25, 0.5, 0.42), Vec3::new(0.25, 0.5, 0.42)],
        head: Model::new(w, |kit| {
            let s = Spot::new(Vec3::ZERO, 0.0);
            kit.cube(s, [-0.16, -0.16, -0.50], [0.16, 0.18, 0.05], skin);
            kit.cube(s, [-0.20, 0.10, -0.24], [0.20, 0.32, 0.06], WHITE);
            for x in [-0.34, 0.16] {
                kit.cube(s, [x, 0.02, -0.18], [x + 0.18, 0.10, -0.06], skin);
            }
        }),
        neck: Vec3::new(0.0, 0.95, -0.68),
        nod: [-0.95, 0.05],
        step: 1.0,
    }
}

pub(super) fn horse(w: &mut Maker, coat: Vec3, mane: Vec3) -> Beast {
    Beast {
        body: Model::new(w, |kit| {
            let s = Spot::new(Vec3::ZERO, 0.0);
            kit.cube(s, [-0.36, 1.05, -0.95], [0.36, 1.78, 0.95], coat);
            kit.cube(s, [-0.33, 1.10, 0.85], [0.33, 1.74, 1.10], coat * 0.95);
            let tail = s.moved(0.0, 1.68, 1.08).tilted(Quat::from_rotation_x(0.55));
            kit.cube(tail, [-0.10, -0.95, -0.06], [0.10, 0.06, 0.12], mane);
        }),
        leg: Model::new(w, |kit| {
            let s = Spot::new(Vec3::ZERO, 0.0);
            kit.cube(s, [-0.11, -0.60, -0.13], [0.11, 0.1, 0.13], coat);
            kit.cube(s, [-0.08, -1.12, -0.08], [0.08, -0.55, 0.08], coat * 0.7);
            kit.cube(s, [-0.10, -1.20, -0.12], [0.10, -1.08, 0.10], DARK);
        }),
        hips: vec![Vec3::new(-0.24, 1.1, -0.75), Vec3::new(0.24, 1.1, -0.75), Vec3::new(-0.24, 1.1, 0.82), Vec3::new(0.24, 1.1, 0.82)],
        head: Model::new(w, |kit| {
            let s = Spot::new(Vec3::ZERO, 0.0);
            let n = s.tilted(Quat::from_rotation_x(-0.60));
            kit.cube(n, [-0.18, -0.15, -0.22], [0.18, 1.0, 0.26], coat);
            kit.cube(n, [-0.06, 0.0, 0.20], [0.06, 1.12, 0.40], mane);
            kit.cube(s, [-0.17, 0.62, -1.22], [0.17, 0.98, -0.42], coat);
            kit.cube(s, [-0.18, 0.60, -1.34], [0.18, 0.86, -1.18], coat * 0.6);
            for x in [-0.16, 0.06] {
                kit.cube(s, [x, 0.96, -0.62], [x + 0.10, 1.18, -0.52], coat);
            }
        }),
        neck: Vec3::new(0.0, 1.60, -0.80),
        nod: [-1.1, 0.0],
        step: 3.4,
    }
}

/// Un habitant de la vallée, les bras levés (1,7 m)
pub(super) fn person(kit: &mut Kit, shirt: Vec3, trousers: Vec3, hair: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let skin = Vec3::new(0.72, 0.45, 0.30);
    for x in [-0.22, 0.04] {
        kit.cube(s, [x, 0.0, -0.10], [x + 0.18, 0.72, 0.10], trousers);
    }
    kit.cube(s, [-0.26, 0.70, -0.14], [0.26, 1.28, 0.14], shirt);
    kit.cube(s, [-0.17, 1.30, -0.16], [0.17, 1.62, 0.16], skin);
    kit.cube(s, [-0.19, 1.54, -0.18], [0.19, 1.74, 0.14], hair);
    for a in [-1.0_f32, 1.0] {
        let arm = s.moved(0.28 * a, 1.20, 0.0).tilted(Quat::from_rotation_z(-0.45 * a));
        kit.cube(arm, [-0.07, 0.0, -0.07], [0.07, 0.45, 0.07], shirt);
        kit.cube(arm, [-0.06, 0.45, -0.06], [0.06, 0.62, 0.06], skin);
    }
}

fn duck(kit: &mut Kit, coat: Vec3, head: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.cube(s, [-0.17, -0.05, -0.28], [0.17, 0.18, 0.28], coat);
    kit.cube(s, [-0.10, 0.10, 0.24], [0.10, 0.26, 0.40], coat);
    kit.cube(s, [-0.09, 0.12, -0.36], [0.09, 0.48, -0.16], head);
    kit.cube(s, [-0.06, 0.28, -0.50], [0.06, 0.34, -0.34], GOLD);
}

fn butterfly(kit: &mut Kit, color: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    for a in [-1.0_f32, 1.0] {
        let (x0, x1) = (0.02 * a, 0.30 * a);
        kit.cube(s, [x0.min(x1), 0.0, -0.24], [x0.max(x1), 0.02, 0.0], color);
        kit.cube(s, [x0.min(x1 * 0.75), 0.0, 0.0], [x0.max(x1 * 0.75), 0.02, 0.18], color * 0.8);
        kit.cube(s, [(x1 * 0.8).min(x1 * 1.05), 0.002, -0.24], [(x1 * 0.8).max(x1 * 1.05), 0.025, -0.05], DARK);
    }
    kit.cube(s, [-0.025, -0.02, -0.20], [0.025, 0.04, 0.16], DARK);
}

// ───────────────────────────── Le train ─────────────────────────────

/// Locomotive à vapeur, tender et voitures (avant : -Z), longs de 7,6 m
fn train_car(kit: &mut Kit, k: i32) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let body = Vec3::new(0.030, 0.20, 0.10);
    let wheels: &[f32] = if k == 0 { &[-2.4, -0.7, 1.0, 2.7] } else { &[-2.6, -1.6, 1.6, 2.6] };
    for z in wheels {
        for x in [-0.95_f32, 0.75] {
            let r = if k == 0 { 0.55 } else { 0.40 };
            for q in 0..3 {
                let t = s.moved(x, r, *z).tilted(Quat::from_rotation_x(q as f32 * PI / 6.0));
                kit.cube(t, [0.0, -r, -r * 0.5], [0.2, r, r * 0.5], if k == 0 { RED } else { DARK });
                kit.cube(t, [0.0, -r * 0.5, -r], [0.2, r * 0.5, r], if k == 0 { RED } else { DARK });
            }
        }
    }
    kit.cube(s, [-0.85, 0.65, -3.5], [0.85, 0.95, 3.5], DARK);
    kit.cube(s, [-0.12, 0.65, 3.5], [0.12, 0.85, 4.1], DARK);
    match k {
        0 => {
            // chaudière ronde cerclée de laiton
            for (z0, z1, r, c) in [(-3.3, 0.8, 0.86, body), (-3.45, -3.2, 0.92, DARK), (-1.9, -1.75, 0.92, GOLD), (-0.4, -0.25, 0.92, GOLD)] {
                kit.cube(s, [-r, 1.0 + 0.86 - r * 0.6, z0], [r, 1.86 + r * 0.6, z1], c);
                kit.cube(s, [-r * 0.62, 1.86 - r, z0], [r * 0.62, 1.86 + r, z1], c);
            }
            kit.cube(s, [-0.28, 2.6, -2.95], [0.28, 3.7, -2.4], DARK);
            kit.cube(s, [-0.42, 3.6, -3.1], [0.42, 3.95, -2.25], GOLD);
            kit.cube(s, [-0.30, 2.6, -1.4], [0.30, 3.05, -0.8], GOLD);
            kit.light(s, [-0.25, 1.65, -3.62], [0.25, 2.15, -3.45], Vec3::new(1.5, 1.2, 0.7));
            kit.cube(s, [-1.05, 0.95, 0.8], [1.05, 2.0, 3.4], body);
            for (x, z) in [(-1.05, 0.8), (0.93, 0.8), (-1.05, 3.28), (0.93, 3.28)] {
                kit.cube(s, [x, 2.0, z], [x + 0.12, 3.35, z + 0.12], body);
            }
            kit.cube(s, [-1.2, 3.3, 0.6], [1.2, 3.5, 3.6], RED);
            kit.cube(s, [-1.0, 0.25, -4.05], [1.0, 0.60, -3.5], RED);
            kit.cube(s, [-1.07, 1.45, 0.85], [1.07, 1.55, 3.4], GOLD);
        }
        1 => {
            kit.cube(s, [-1.0, 0.95, -3.4], [1.0, 2.2, 3.4], body);
            kit.cube(s, [-1.02, 1.8, -3.42], [1.02, 1.92, 3.42], GOLD);
            for n in 0..16 {
                let (x, z) = (-0.8 + 1.3 * dice(n, 1, 420), -3.0 + 5.4 * dice(n, 2, 420));
                kit.cube(s, [x, 2.0, z], [x + 0.4, 2.35 + 0.2 * dice(n, 3, 420), z + 0.5], DARK * (0.8 + dice(n, 4, 420)));
            }
        }
        _ => {
            let c = [Vec3::new(0.60, 0.08, 0.04), Vec3::new(0.05, 0.18, 0.44), Vec3::new(0.68, 0.40, 0.05)][k as usize % 3];
            kit.cube(s, [-1.05, 0.95, -3.5], [1.05, 1.95, 3.5], c);
            kit.cube(s, [-1.07, 1.90, -3.52], [1.07, 2.02, 3.52], CREAM);
            kit.cube(s, [-0.98, 2.0, -3.42], [0.98, 2.95, 3.42], GLASS);
            for n in 0..8 {
                let z = -3.5 + 0.97 * n as f32;
                kit.cube(s, [-1.05, 2.0, z], [1.05, 2.95, z + 0.22], c);
            }
            kit.cube(s, [-1.2, 2.95, -3.7], [1.2, 3.12, 3.7], CREAM);
            kit.cube(s, [-0.85, 3.12, -3.6], [0.85, 3.32, 3.6], CREAM * 0.9);
        }
    }
}

fn railway(w: &mut Maker, kit: &mut Kit, f: (Vec2, Vec2), taken: &mut Vec<(Vec2, f32)>) {
    let (a, b) = (f.0 - RAILS, f.1 + RAILS);
    let around = 2.0 * (b.x - a.x + b.y - a.y) - 8.0 * 7.0 + TAU * 7.0;
    let ties = (around / 1.25) as i32;
    for k in 0..ties {
        let (p, d) = on_loop(a, b, k as f32 / ties as f32 * around);
        let t = Spot::new(Vec3::new(p.x, -0.1, p.y), (-d.x).atan2(-d.y));
        kit.cube(t, [-1.75, 0.0, -0.68], [1.75, 0.10, 0.68], STONE * (0.75 + 0.3 * dice(k, 1, 421)));
        kit.cube(t, [-1.3, 0.08, -0.2], [1.3, 0.24, 0.2], BARK);
        for x in [-0.90_f32, 0.78] {
            kit.cube(t, [x, 0.24, -0.70], [x + 0.12, 0.38, 0.70], Vec3::new(0.36, 0.35, 0.36));
        }
        if k % 4 == 0 {
            taken.push((p, 3.2));
        }
    }
    let speed = MEADOW_TRAIN.get();
    let puff = Model::new(w, |kit| kit.ball(Spot::new(Vec3::ZERO, 0.0), Vec3::splat(0.75), 0.36, |_| WHITE));
    for k in 0..6 {
        let car = Model::new(w, |kit| train_car(kit, k));
        let e = car.put(w, Transform::from_xyz(0.0, 0.28, 0.0), Some(Mover::Loop { lo: a, hi: b, start: -(k as f32) * 7.75, speed }), true);
        if k == 0 {
            let n = if light_scenery() { 7 } else { 14 };
            for i in 0..n {
                // (la fumée traîne derrière d'autant plus qu'il va vite)
                let drift = Vec3::new(0.0, 4.2, (speed * 1.15).clamp(-22.0, 22.0));
                let mover = Mover::Puff { from: Vec3::new(0.0, 4.1, -2.7), drift, speed: 0.42, seed: i as f32 / n as f32, size: 1.25 };
                puff.hang(w, e, Transform::from_scale(Vec3::ZERO), Some(mover), false);
            }
        }
    }
}

// ───────────────────────────── Les collines ─────────────────────────────

/// Hauteur des collines ; `flat` : places à garder plates (milieu, rayon)
fn hill(f: (Vec2, Vec2), flat: &[(Vec2, f32)], p: Vec2) -> f32 {
    let d = beyond(f, p) - HILLS;
    if d <= 0.0 {
        return 0.0;
    }
    let room = flat.iter().map(|(q, r)| soft_step((p.distance(*q) - r) / 22.0)).fold(1.0, f32::min);
    let h = soft_step(d / 75.0) * (3.0 + 17.0 * noise(p, 58.0, 430) + 5.0 * noise(p, 21.0, 431)) * room;
    (h / 0.9).floor() * 0.9
}

/// Le patchwork des champs
fn field_color(p: Vec2, h: f32, drop: f32) -> Vec3 {
    const SIZE: f32 = 27.0;
    let q = p + 9.0 * Vec2::new(noise(p, 30.0, 432), noise(p, 30.0, 433));
    let cell = (q / SIZE).floor().as_ivec2();
    // le champ le plus proche ; tout près de deux champs : une haie
    let (mut first, mut second, mut id) = (f32::MAX, f32::MAX, cell);
    for j in -1..=1 {
        for i in -1..=1 {
            let c = cell + IVec2::new(i, j);
            let at = (c.as_vec2() + 0.2 + 0.6 * Vec2::new(dice(c.x, c.y, 434), dice(c.x, c.y, 435))) * SIZE;
            let d = at.distance(q);
            if d < first {
                (second, first, id) = (first, d, c);
            } else {
                second = second.min(d);
            }
        }
    }
    let grain = 0.90 + 0.2 * dice(p.x as i32, p.y as i32, 436);
    if second - first < 3.0 && h > 0.5 {
        return GREEN * 0.62 * grain;
    }
    let row = if (p.x * (0.2 + 0.5 * dice(id.x, id.y, 437)) + p.y * 0.4).rem_euclid(9.0) < 4.5 { 1.0 } else { 0.88 };
    let c = match (dice(id.x, id.y, 438) * 9.0) as i32 {
        0 => GOLD * 0.95,
        1 => Vec3::new(0.78, 0.62, 0.050),
        2 => LILAC * 0.75,
        3 => Vec3::new(0.26, 0.15, 0.075),
        4 | 5 => FRESH * 0.85,
        _ => Vec3::new(0.10, 0.34, 0.055),
    };
    c * grain * row * if drop > 2.0 { 0.8 } else { 1.0 }
}

// ───────────────────────────── Tout poser ─────────────────────────────

pub(crate) fn spawn(w: &mut Maker) {
    let lay = w.lay.clone();
    let (lo, hi) = lay.bounds;
    let center = (lo + hi) * 0.5;
    let f = frame(&lay);
    let light = light_scenery();
    let mut kit = Kit::new(center);
    let at = |p: Vec2| Vec3::new(p.x, ground_height(Theme::Meadow, &lay, p), p.y);
    let facing = |p: Vec2| (center - p).x.atan2((center - p).y);
    let mut taken = colosseum::own_objects(&lay);
    taken.extend(crate::world::build::planted_trees(&lay).into_iter().map(|p| (p, 2.4)));
    let pool = widest(&lay, &taken);
    let mut smokes = Vec::new();

    railway(w, &mut kit, f, &mut taken);

    // les grands ensembles, un de chaque côté du circuit
    let side = sides(f);
    let square = |k: usize, along: f32, out: f32| {
        let p = site(f, side[k], along, out);
        let to = [Vec2::NEG_Y, Vec2::NEG_X, Vec2::Y, Vec2::X][side[k]];
        Spot::new(Vec3::new(p.x, -0.1, p.y), to.x.atan2(to.y))
    };
    let town = square(0, -0.15, 42.0);
    let farm = square(1, 0.25, 38.0);
    let mills = [square(2, 0.0, 36.0), square(3, 0.25, 40.0), square(1, -0.75, 44.0), square(0, 0.95, 46.0)];
    let mut flat = vec![(town.at.xz(), 44.0), (farm.p(8.0, 0.0, 0.0).xz(), 34.0)];
    flat.extend(mills.iter().map(|s| (s.at.xz(), 9.0)));

    village(w, &mut kit, town, &mut smokes);
    barn(&mut kit, farm.moved(-14.0, 0.0, -10.0));
    smokes.push(house(&mut kit, farm.moved(-27.0, 0.0, -4.0).tilted(Quat::from_rotation_y(0.4)), 7.5, 6.5, 4.6, 5));
    // le champ que laboure le tracteur
    let field = farm.moved(13.0, 0.0, -2.0);
    for k in 0..15 {
        let x = -11.0 + 1.5 * k as f32;
        kit.cube(field, [x, -0.1, -9.0], [x + 0.9, 0.13, 9.0], Vec3::new(0.24, 0.135, 0.065) * if k % 2 == 0 { 1.0 } else { 1.18 });
    }
    let (a, b) = (field.p(-9.5, 0.0, -7.0).xz(), field.p(9.5, 0.0, 7.0).xz());
    let mach = Model::new(w, tractor);
    mach.put(w, Transform::from_xyz(0.0, 0.0, 0.0), Some(Mover::Loop { lo: a.min(b), hi: a.max(b), start: 0.0, speed: 2.4 }), false);
    for k in 0..7 {
        let t = farm.moved(-6.0 + 1.9 * (k % 4) as f32, 1.35 * (k / 4) as f32, 2.0 + 0.4 * dice(k, 1, 440));
        bale(&mut kit, t);
    }
    let blades = Model::new(w, sails);
    for s in mills {
        mill(&mut kit, s);
        let axis = s.rot * Vec3::Z;
        let tf = Transform::from_translation(s.p(0.0, 12.15, 4.5)).with_rotation(s.rot);
        blades.put(w, tf, Some(Mover::Spin { axis, base: s.rot, speed: MEADOW_MILLS.get() }), false);
    }
    // la fête : manège et chapiteaux, devant le village
    let fair = town.moved(-24.0, 0.0, 13.0);
    let ride = Model::new(w, carousel);
    kit.cube(fair, [-4.2, -0.1, -4.2], [4.2, 0.3, 4.2], WOOD * 1.2);
    kit.cube(fair.tilted(Quat::from_rotation_y(PI * 0.25)), [-4.2, -0.1, -4.2], [4.2, 0.3, 4.2], WOOD * 1.2);
    ride.put(w, Transform::from_translation(fair.at), Some(Mover::Spin { axis: Vec3::Y, base: Quat::IDENTITY, speed: 0.09 }), false);
    tent(&mut kit, town.moved(24.0, 0.0, 13.5), RED);
    tent(&mut kit, town.moved(37.0, 0.0, 12.0), BLUE);

    // les collines, et leurs arbres
    let cell = if light { 9.0 } else { 5.0 };
    hills(&mut kit, f, if light { 130.0 } else { 185.0 }, cell, &|p| hill(f, &flat, p), &field_color);
    let mut trees: Vec<Model> = (0..4).map(|k| Model::new(w, |kit| tree(kit, k))).collect();
    trees.push(Model::new(w, poplar));
    let mut placed = 0;
    for k in 0..1500 {
        if placed >= if light { 40 } else { 120 } {
            break;
        }
        let p = f.0 - 130.0 + (f.1 - f.0 + 260.0) * Vec2::new(dice(k, 1, 441), dice(k, 2, 441));
        let d = beyond(f, p);
        // (au milieu d'une marche : ni dans le vide, ni enfoncé)
        let i = ((p - (f.0 - if light { 130.0 } else { 185.0 })) / cell).floor() + 0.5;
        let p = f.0 - if light { 130.0 } else { 185.0 } + i * cell;
        if !(24.0..125.0).contains(&d) || flat.iter().any(|(q, r)| q.distance(p) < *r) || noise(p, 30.0, 442) < 0.42 {
            continue;
        }
        let kind = if dice(k, 3, 441) < 0.35 { 4 } else { (dice(k, 4, 441) * 2.0) as usize };
        let tf = Transform::from_xyz(p.x, hill(f, &flat, p) - 0.1, p.y).with_scale(Vec3::splat(1.0 + 0.7 * dice(k, 5, 441))).with_rotation(Quat::from_rotation_y(dice(k, 6, 441) * TAU));
        trees[kind].put(w, tf, None, false);
        placed += 1;
    }

    // la mare et ses canards, au plus grand vide
    let (mid, room) = pool;
    if room > 11.0 {
        let r = ((room - 5.0) * 0.62).clamp(4.0, 15.0);
        pond(w, &mut kit, mid, r, Vec3::new(0.10, 0.36, 0.46), Vec3::new(0.24, 0.17, 0.085), 3);
        taken.push((mid, r * 1.25));
        let birds = [Model::new(w, |kit| duck(kit, WHITE, WHITE)), Model::new(w, |kit| duck(kit, BARK * 2.0, Vec3::new(0.02, 0.22, 0.10)))];
        for k in 0..8 {
            let p = mid + Vec2::from_angle(k as f32 * 2.4) * r * 0.5 * dice(k, 1, 443).sqrt();
            birds[k as usize % 2].put(w, Transform::default(), Some(Mover::Float { from: Vec3::new(p.x, 0.02, p.y), yaw: 0.0, drift: r * 0.22, seed: dice(k, 2, 443) }), false);
        }
        let reeds = Model::new(w, |kit| clump(kit, 0.9, 1.7, 22, 444, &[GREEN, FRESH], Some(BARK)));
        for k in 0..9 {
            let p = mid + Vec2::from_angle(k as f32 / 9.0 * TAU + dice(k, 3, 443)) * r * 0.98;
            reeds.put(w, Transform::from_translation(at(p)), Some(Mover::Sway { base: Quat::IDENTITY, seed: dice(k, 4, 443) }), false);
        }
    }

    // au bord de la piste
    let reach = 13.0;
    let many = |n: usize| crowd(&lay, n);
    for (k, p) in w.free_spots(many(MEADOW_TREES.get()), 2.6, reach, 450, &mut taken).into_iter().enumerate() {
        let k = k as i32;
        let kind = [0, 2, 1, 4, 3, 0, 2, 1][k as usize % 8];
        let tf = Transform::from_translation(at(p)).with_scale(Vec3::splat(0.85 + 0.45 * dice(k, 1, 451))).with_rotation(Quat::from_rotation_y(dice(k, 2, 451) * TAU));
        trees[kind].put(w, tf, None, true);
    }
    for (k, p) in w.free_spots(many(16), 3.4, reach, 452, &mut taken).into_iter().enumerate() {
        let s = Spot::new(at(p), facing(p));
        match k % 7 {
            0 => hives(&mut kit, s),
            1 | 5 => {
                bale(&mut kit, s);
                bale(&mut kit, s.moved(2.0, 0.0, 0.7).tilted(Quat::from_rotation_y(0.7)));
            }
            2 => scarecrow(&mut kit, s),
            3 => picnic(&mut kit, s),
            4 => stall(&mut kit, s, HAPPY[k % 5], k as i32),
            _ => fence(&mut kit, s, 3),
        }
    }
    let kinds: Vec<Model> = (0..5).map(|k| Model::new(w, |kit| flowers(kit, k))).collect();
    let patches = w.free_spots(many(MEADOW_FLOWERS.get()), 2.1, reach, 453, &mut taken);
    for (k, p) in patches.iter().enumerate() {
        // (par taches de la même fleur)
        let kind = ((noise(*p, 26.0, 454) * 7.0) as usize + k % 2) % 5;
        let base = Quat::from_rotation_y(facing(*p) + 0.5 * (dice(k as i32, 1, 455) - 0.5));
        kinds[kind].put(w, Transform::from_translation(at(*p)).with_rotation(base), Some(Mover::Sway { base, seed: dice(k as i32, 2, 455) }), kind == 3);
    }
    let herd = [cow(w, false), sheep(w), cow(w, true), sheep(w)];
    for (k, p) in w.free_spots(many(MEADOW_ANIMALS.get()), 1.6, reach, 456, &mut taken).into_iter().enumerate() {
        let k = k as i32;
        let tf = Transform::from_translation(at(p)).with_rotation(Quat::from_rotation_y(dice(k, 1, 457) * TAU)).with_scale(Vec3::splat(1.05 + 0.2 * dice(k, 2, 457)));
        herd[k as usize % 4].put(w, tf, None, 0.0, dice(k, 3, 457));
    }
    // les habitants encouragent les pilotes
    let folk: Vec<Model> = (0..5).map(|k| Model::new(w, |kit| person(kit, HAPPY[k], [BLUE * 0.7, WOOD, DARK * 3.0][k % 3], [BARK, GOLD, DARK][k % 3]))).collect();
    for (k, p) in w.free_spots(many(26), 0.8, 5.0, 458, &mut taken).into_iter().enumerate() {
        let i = k as i32;
        let hop = Mover::Hop { from: at(p), height: 0.35, every: 0.55 + 0.35 * dice(i, 1, 459), seed: dice(i, 2, 459) };
        folk[k % 5].put(w, Transform::from_translation(at(p)).with_rotation(Quat::from_rotation_y(facing(p))).with_scale(Vec3::splat(1.1)), Some(hop), true);
    }
    // deux chevaux au galop, entre la voie ferrée et les collines
    let lane = Vec2::splat(RAILS + 7.0);
    for (k, (coat, mane)) in [(Vec3::new(0.30, 0.13, 0.050), DARK), (WHITE * 0.95, GOLD), (DARK * 2.2, DARK)].into_iter().enumerate() {
        let b = horse(w, coat, mane);
        let off = Vec2::splat(1.5 * (k % 2) as f32);
        b.put(w, Transform::from_xyz(0.0, -0.1, 0.0).with_scale(Vec3::splat(1.1)), Some(Mover::Loop { lo: f.0 - lane - off, hi: f.1 + lane + off, start: 60.0 - 3.6 * k as f32, speed: -9.5 }), 9.5, 0.23 * k as f32);
    }

    // l'air : papillons, hirondelles, montgolfières et fumées des cheminées
    let wings: Vec<Model> = [YELLOW, WHITE, Vec3::new(0.10, 0.36, 0.85), PINK, GOLD].into_iter().map(|c| Model::new(w, |kit| butterfly(kit, c))).collect();
    for k in 0..many(MEADOW_BUTTERFLIES.get()).min(patches.len() * 6) {
        let i = k as i32;
        let c = at(patches[k * 7 % patches.len()]) + Vec3::Y * 1.5;
        let mover = Mover::Flutter { center: c, radius: 1.6 + 1.4 * dice(i, 1, 460), speed: 0.8 + 0.5 * dice(i, 2, 460), seed: dice(i, 3, 460), size: 1.0, flap: true };
        wings[k % 5].put(w, Transform::default(), Some(mover), false);
    }
    let swallow = Model::new(w, |kit| bird(kit, Vec3::new(0.030, 0.050, 0.16), DARK, RED));
    flocks(w, &swallow, many(MEADOW_BIRDS.get()) as i32, 1.0, 9.0, 461);
    let looks = [[RED, YELLOW], [BLUE, WHITE], [PINK, LILAC], [FRESH, YELLOW], [GOLD, RED], [WHITE, Vec3::new(0.05, 0.42, 0.36)]];
    let bags: Vec<Model> = looks.into_iter().map(|c| Model::new(w, |kit| lagoon::balloon(kit, c))).collect();
    let count = MEADOW_BALLOONS.get() as i32;
    for k in 0..count {
        let a = (k as f32 + 0.6 * dice(k, 1, 462)) / count as f32 * TAU;
        let p = center + Vec2::from_angle(a) * ((f.1 - f.0) * 0.5 + 48.0 + 45.0 * dice(k, 2, 462));
        let from = Vec3::new(p.x, 27.0 + 20.0 * dice(k, 3, 462), p.y);
        bags[k as usize % 6].put(w, Transform::from_scale(Vec3::splat(1.25)), Some(Mover::Float { from, yaw: a, drift: 11.0, seed: dice(k, 4, 462) }), false);
    }
    let puff = Model::new(w, |kit| kit.ball(Spot::new(Vec3::ZERO, 0.0), Vec3::splat(0.5), 0.25, |_| WHITE * 0.9));
    for (k, top) in smokes.into_iter().enumerate() {
        for i in 0..if light { 3 } else { 6 } {
            let mover = Mover::Puff { from: top, drift: Vec3::new(2.2, 5.0, 1.2), speed: 0.16, seed: i as f32 / 6.0 + 0.37 * k as f32, size: 0.95 };
            puff.put(w, Transform::from_scale(Vec3::ZERO), Some(mover), false);
        }
    }
    kit.spawn(w);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ni rails, ni collines sur la piste ou sur ce que l'auteur a posé
    #[test]
    fn la_vallee_laisse_la_piste_libre() {
        for (id, _) in list_circuits() {
            let Ok(data) = load_circuit(&id) else { continue };
            if data.planet {
                continue;
            }
            let lay = TrackLayout::build(&data);
            let f = frame(&lay);
            let (a, b) = (f.0 - RAILS, f.1 + RAILS);
            for k in 0..600 {
                let (p, _) = on_loop(a, b, k as f32 * 2.0);
                assert!(lay.edge_distance(p) > 8.0, "{id} : rails à {} m du muret", lay.edge_distance(p));
            }
            for k in 0..600 {
                let p = f.0 - HILLS + (f.1 - f.0 + 2.0 * HILLS) * Vec2::new(dice(k, 1, 1), dice(k, 2, 1));
                assert!(beyond(f, p) > HILLS || hill(f, &[], p) == 0.0);
            }
        }
    }
}

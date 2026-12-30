//! Le grenier : le circuit est un circuit de petites voitures, posé sur le
//! plancher. Tout le reste est à l'échelle d'une vraie maison (40 fois plus
//! grand que les voitures) : cartons, livres, malle, ours en peluche,
//! horloge, train électrique qui fait le tour.

use super::*;

const WOOD: Vec3 = Vec3::new(0.235, 0.115, 0.048);
const BEAM: Vec3 = Vec3::new(0.130, 0.060, 0.026);
const CARD: Vec3 = Vec3::new(0.42, 0.25, 0.115);
const TAPE: Vec3 = Vec3::new(0.60, 0.44, 0.22);
const BRASS: Vec3 = Vec3::new(0.62, 0.36, 0.08);
const CREAM: Vec3 = Vec3::new(0.72, 0.62, 0.44);
const DARK: Vec3 = Vec3::new(0.030, 0.022, 0.020);
const RED: Vec3 = Vec3::new(0.46, 0.035, 0.030);
const TEAL: Vec3 = Vec3::new(0.025, 0.20, 0.20);
const NAVY: Vec3 = Vec3::new(0.030, 0.055, 0.19);
const MUSTARD: Vec3 = Vec3::new(0.56, 0.30, 0.03);
const PLUM: Vec3 = Vec3::new(0.18, 0.035, 0.12);
const PAINTS: [Vec3; 6] = [RED, TEAL, MUSTARD, NAVY, PLUM, CREAM];
const BULB: Vec3 = Vec3::new(1.0, 0.70, 0.32);

/// Des murs au circuit (m), et hauteur des murs avant le toit
const MARGIN: f32 = 92.0;
const WALL: f32 = 34.0;

fn cardboard(kit: &mut Kit, s: Spot, size: Vec3, seed: i32) {
    let (x, y, z) = (size.x * 0.5, size.y, size.z * 0.5);
    let c = CARD * (0.8 + 0.35 * dice(seed, 1, 2));
    kit.cube(s, [-x, 0.0, -z], [x, y, z], c);
    // ruban adhésif, étiquette, poignées
    kit.cube(s, [-x - 0.05, y * 0.72, -1.0], [x + 0.05, y + 0.06, 1.0], TAPE);
    kit.cube(s, [-x * 0.7, y * 0.25, z], [-x * 0.05, y * 0.6, z + 0.08], CREAM);
    for k in 0..3 {
        kit.cube(s, [-x * 0.62, y * (0.32 + 0.08 * k as f32), z + 0.08], [-x * (0.15 + 0.1 * k as f32), y * (0.35 + 0.08 * k as f32), z + 0.12], DARK);
    }
    kit.cube(s, [x * 0.25, y * 0.72, z], [x * 0.7, y * 0.80, z + 0.08], DARK);
    if dice(seed, 3, 2) < 0.45 {
        // rabats ouverts
        for (side, turn) in [(1.0_f32, -0.6_f32), (-1.0, 0.6)] {
            let flap = s.moved(side * x, y, 0.0).tilted(Quat::from_rotation_z(turn));
            let (a, b) = if side > 0.0 { (0.0, x * 0.8) } else { (-x * 0.8, 0.0) };
            kit.cube(flap, [a, -0.12, -z], [b, 0.12, z], c * 1.1);
        }
    }
}

fn books(kit: &mut Kit, s: Spot, count: i32, seed: i32) {
    let mut y = 0.0;
    for k in 0..count {
        let (l, d, h) = (9.0 + 3.5 * dice(seed, k, 1), 6.5 + 2.0 * dice(seed, k, 2), 1.2 + 1.5 * dice(seed, k, 3));
        let b = s.moved(0.0, y, 0.0).tilted(Quat::from_rotation_y((dice(seed, k, 4) - 0.5) * 0.7));
        let c = PAINTS[(dice(seed, k, 5) * 4.99) as usize];
        let (x, z) = (l * 0.5, d * 0.5);
        kit.cube(b, [-x, 0.0, -z], [x, 0.2, z], c);
        kit.cube(b, [-x, h - 0.2, -z], [x, h, z], c);
        kit.cube(b, [-x, 0.0, z - 0.25], [x, h, z], c * 0.9);
        kit.cube(b, [-x + 0.3, 0.2, -z + 0.35], [x - 0.3, h - 0.2, z - 0.25], CREAM * 0.9);
        kit.cube(b, [-x * 0.6, h * 0.35, z], [x * 0.6, h * 0.65, z + 0.05], BRASS);
        y += h;
    }
}

/// Malle bombée, ferrures en laiton
fn trunk(kit: &mut Kit, s: Spot) {
    kit.cube(s, [-17.0, 0.0, -9.0], [17.0, 12.0, 9.0], Vec3::new(0.12, 0.055, 0.035));
    for k in 0..6 {
        let a = k as f32 / 6.0 * FRAC_PI_2;
        kit.cube(s, [-17.0, 12.0 + k as f32, -9.0 * a.cos()], [17.0, 13.0 + k as f32, 9.0 * a.cos()], Vec3::new(0.15, 0.07, 0.04));
    }
    for x in [-15.5_f32, -5.0, 5.0, 15.5] {
        kit.cube(s, [x - 0.8, 0.0, -9.3], [x + 0.8, 12.2, 9.3], BRASS * 0.7);
        for k in 0..6 {
            let a = k as f32 / 6.0 * FRAC_PI_2;
            kit.cube(s, [x - 0.8, 12.0 + k as f32, -9.3 * a.cos()], [x + 0.8, 13.25 + k as f32, 9.3 * a.cos()], BRASS * 0.7);
        }
    }
    kit.cube(s, [-2.0, 9.6, 9.0], [2.0, 13.6, 9.9], BRASS);
    kit.cube(s, [-0.4, 10.4, 9.9], [0.4, 11.8, 10.0], DARK);
}

/// Cube en bois avec une lettre en relief
fn block(kit: &mut Kit, s: Spot, letter: char, color: Vec3) {
    const H: f32 = 2.6;
    kit.cube(s, [-H, 0.0, -H], [H, 2.0 * H, H], CREAM);
    let rows = city::letter(letter);
    for a in 0..4 {
        let t = Spot { rot: s.rot * Quat::from_rotation_y(a as f32 * FRAC_PI_2), ..s };
        for (x0, y0, x1, y1) in [(-H, 0.0, H, 0.5), (-H, 2.0 * H - 0.5, H, 2.0 * H), (-H, 0.0, -H + 0.5, 2.0 * H), (H - 0.5, 0.0, H, 2.0 * H)] {
            kit.cube(t, [x0, y0, H - 0.05], [x1, y1, H + 0.12], color);
        }
        for (j, row) in rows.iter().enumerate() {
            for i in 0..5 {
                if row >> (4 - i) & 1 == 1 {
                    let (x, y) = (-1.75 + i as f32 * 0.7, 3.65 - j as f32 * 0.7);
                    kit.cube(t, [x, y, H - 0.05], [x + 0.7, y + 0.7, H + 0.12], color);
                }
            }
        }
    }
}

/// Ours en peluche assis
fn teddy(kit: &mut Kit, s: Spot) {
    let fur = |k: i32| move |p: Vec3| Vec3::new(0.27, 0.135, 0.050) * (0.85 + 0.3 * dice((p.x * 3.0) as i32 + k, (p.y * 3.0) as i32, (p.z * 3.0) as i32));
    kit.ball(s.moved(0.0, 7.0, 0.0), Vec3::new(6.5, 7.5, 5.5), 0.75, fur(0));
    kit.ball(s.moved(0.0, 6.6, 1.6), Vec3::new(4.4, 5.2, 4.8), 0.75, |_| CREAM * 0.75);
    kit.ball(s.moved(0.0, 17.6, 0.6), Vec3::new(5.4, 5.0, 4.8), 0.75, fur(3));
    kit.ball(s.moved(0.0, 16.4, 4.6), Vec3::new(2.5, 2.0, 2.0), 0.5, |_| CREAM * 0.8);
    kit.cube(s, [-0.8, 16.8, 6.3], [0.8, 17.8, 7.0], DARK);
    for x in [-1.0_f32, 1.0] {
        kit.ball(s.moved(4.6 * x, 21.8, 0.0), Vec3::new(2.1, 2.1, 1.2), 0.6, fur(5));
        kit.cube(s, [2.2 * x - 0.6, 18.4, 4.6], [2.2 * x + 0.6, 19.6, 5.5], DARK);
        kit.ball(s.moved(6.6 * x, 9.5, 2.2), Vec3::new(2.0, 4.6, 2.4), 0.75, fur(7));
        kit.ball(s.moved(4.4 * x, 2.4, 6.2), Vec3::new(2.5, 2.4, 5.2), 0.75, fur(9));
        kit.ball(s.moved(4.4 * x, 2.6, 11.0), Vec3::new(2.1, 2.1, 0.8), 0.6, |_| CREAM * 0.7);
    }
    // nœud papillon
    for x in [-1.0_f32, 1.0] {
        kit.cube(s, [1.9 * x - 1.6, 12.2, 5.2], [1.9 * x + 1.6, 14.4, 6.2], RED);
    }
    kit.cube(s, [-0.6, 12.7, 5.4], [0.6, 13.9, 6.6], RED * 0.6);
}

/// Horloge comtoise (le balancier, lui, est posé à part)
fn clock(kit: &mut Kit, s: Spot) {
    let c = Vec3::new(0.14, 0.055, 0.030);
    kit.cube(s, [-9.0, 0.0, -5.5], [9.0, 7.0, 5.5], c);
    kit.cube(s, [-6.5, 7.0, -4.5], [6.5, 38.0, 0.0], c * 0.8);
    for x in [-6.5_f32, 5.3] {
        kit.cube(s, [x, 7.0, 0.0], [x + 1.2, 38.0, 4.5], c);
    }
    kit.cube(s, [-9.0, 38.0, -5.5], [9.0, 56.0, 5.5], c);
    kit.cube(s, [-10.0, 56.0, -6.2], [10.0, 58.0, 6.2], c * 1.4);
    kit.cube(s, [-5.0, 58.0, -4.0], [5.0, 61.0, 4.0], c * 1.2);
    kit.voxels(s.moved(0.0, 47.0, 5.6), 0.8, IVec3::new(-9, -9, 0), IVec3::new(9, 9, 0), |p| {
        let d = (p.x as f32).hypot(p.y as f32);
        (d <= 9.2).then(|| if d > 8.0 { BRASS } else if d > 6.6 && (p.x == 0 || p.y == 0) { DARK } else { CREAM })
    });
    kit.cube(s, [-0.4, 46.6, 6.0], [0.4, 52.2, 6.4], DARK);
    kit.cube(s, [-0.4, 46.6, 6.0], [4.0, 47.4, 6.4], DARK);
}

fn armchair(kit: &mut Kit, s: Spot) {
    let c = Vec3::new(0.055, 0.12, 0.075).lerp(PLUM, 0.75);
    kit.cube(s, [-15.0, 4.0, -13.0], [15.0, 14.0, 13.0], c);
    kit.cube(s, [-10.5, 14.0, -8.0], [10.5, 18.0, 13.6], c * 1.35);
    kit.cube(s, [-14.0, 14.0, -14.0], [14.0, 40.0, -7.0], c);
    for x in [-1.0_f32, 1.0] {
        kit.cube(s, [13.0 * x - 3.0, 14.0, -13.0], [13.0 * x + 3.0, 24.0, 13.5], c * 1.15);
        for z in [-11.0_f32, 11.0] {
            kit.cube(s, [12.5 * x - 1.2, 0.0, z - 1.2], [12.5 * x + 1.2, 4.0, z + 1.2], BEAM);
        }
        for y in 0..3 {
            kit.cube(s, [5.0 * x - 0.5, 20.0 + y as f32 * 6.0, -7.0], [5.0 * x + 0.5, 21.0 + y as f32 * 6.0, -6.6], BRASS);
        }
    }
}

/// Locomotive et wagons en bois (avant : -Z), longs de 9 m
fn train_car(k: i32) -> Mesh {
    let mut m = Shape::default();
    let mut part = |lo: [f32; 3], hi: [f32; 3], c: Vec3| m.cube(Vec3::from(lo), Vec3::from(hi), c);
    for x in [-1.9_f32, 1.5] {
        for z in [-3.0_f32, 0.0, 3.0] {
            part([x, 0.0, z - 0.9], [x + 0.4, 1.8, z + 0.9], if k == 0 { RED } else { DARK });
        }
    }
    part([-1.6, 1.0, -4.2], [1.6, 1.8, 4.2], BEAM);
    part([-0.2, 1.1, 4.2], [0.2, 1.5, 5.4], BRASS);
    if k == 0 {
        part([-1.3, 1.8, -4.0], [1.3, 4.4, 1.0], TEAL);
        part([-1.8, 1.8, 1.0], [1.8, 6.0, 4.2], RED);
        part([-2.2, 6.0, 0.6], [2.2, 6.5, 4.6], MUSTARD);
        part([-0.6, 4.4, -3.2], [0.6, 6.6, -2.0], DARK);
        part([-0.9, 6.6, -3.5], [0.9, 7.2, -1.7], BRASS);
        part([-0.5, 4.4, -0.9], [0.5, 5.4, 0.1], BRASS);
        part([-0.8, 2.6, -4.4], [0.8, 3.8, -4.0], CREAM);
    } else if k % 2 == 1 {
        part([-1.8, 1.8, -4.0], [1.8, 2.6, 4.0], PAINTS[k as usize % 5]);
        for (n, z) in [-2.6_f32, 0.0, 2.6].into_iter().enumerate() {
            part([-1.2, 2.6, z - 1.1], [1.2, 4.8, z + 1.1], PAINTS[(k as usize + n + 1) % 6]);
        }
    } else {
        part([-1.8, 1.8, -4.0], [1.8, 5.2, 4.0], PAINTS[k as usize % 5]);
        part([-2.1, 5.2, -4.3], [2.1, 5.8, 4.3], CREAM);
        for z in [-2.4_f32, 0.0, 2.4] {
            part([-1.9, 3.4, z - 0.7], [1.9, 4.6, z + 0.7], BULB);
        }
    }
    m.mesh()
}

/// Murs en lattes, toit en pente, charpente, et les ouvertures d'où vient le jour
fn room(w: &mut Maker, kit: &mut Kit, lo: Vec2, hi: Vec2) -> Walls {
    let (lo, hi) = (lo - Vec2::splat(MARGIN), hi + Vec2::splat(MARGIN));
    // (`u` le long du faîte, `v` en travers)
    let along_x = hi.x - lo.x >= hi.y - lo.y;
    let c = (lo + hi) * 0.5;
    let (hu, hv) = if along_x { ((hi.x - lo.x) * 0.5, (hi.y - lo.y) * 0.5) } else { ((hi.y - lo.y) * 0.5, (hi.x - lo.x) * 0.5) };
    let at = |u: f32, v: f32, y: f32| if along_x { Vec3::new(c.x + u, y, c.y + v) } else { Vec3::new(c.x + v, y, c.y + u) };
    let slope = 0.72;
    let roof = |v: f32| WALL + (hv - v.abs()) * slope;
    let mut m = Shape::default();
    let mut board = |q: [Vec3; 4], tone: f32, base: Vec3| {
        let mid = (q[0] + q[2]) * 0.5;
        let n = (q[1] - q[0]).cross(q[3] - q[0]).normalize_or(Vec3::Y);
        // (éclairé du dedans)
        let n = if n.dot(Vec3::new(c.x, 12.0, c.y) - mid) < 0.0 { -n } else { n };
        m.face(q, n, [(base * tone).extend(1.0); 4], [[0.0; 2]; 4]);
    };
    const BOARD: f32 = 7.0;
    let count = (2.0 * hu / BOARD).ceil() as i32;
    for k in 0..count {
        let (a, b) = (-hu + k as f32 * 2.0 * hu / count as f32, -hu + (k as f32 + 0.96) * 2.0 * hu / count as f32);
        for s in [-1.0_f32, 1.0] {
            let t = |n: i32| 0.75 + 0.4 * dice(k, n + (s * 5.0) as i32, 90);
            board([at(a, s * hv, -1.0), at(b, s * hv, -1.0), at(b, s * hv, WALL), at(a, s * hv, WALL)], t(0), WOOD * 1.1);
            // le toit, en trois longueurs de planche
            for n in 0..3 {
                let (v0, v1) = (hv * (1.0 - n as f32 / 3.0), hv * (1.0 - (n as f32 + 0.99) / 3.0));
                board([at(a, s * v0, roof(v0)), at(b, s * v0, roof(v0)), at(b, s * v1, roof(v1)), at(a, s * v1, roof(v1))], t(n + 1), WOOD * 0.9);
            }
        }
    }
    // pignons
    let across = (2.0 * hv / BOARD).ceil() as i32;
    for k in 0..across {
        let (a, b) = (-hv + k as f32 * 2.0 * hv / across as f32, -hv + (k as f32 + 0.96) * 2.0 * hv / across as f32);
        for s in [-1.0_f32, 1.0] {
            let t = 0.75 + 0.4 * dice(k, (s * 3.0) as i32, 91);
            board([at(s * hu, a, -1.0), at(s * hu, b, -1.0), at(s * hu, b, roof(b)), at(s * hu, a, roof(a))], t, WOOD);
        }
    }
    // charpente
    let mut wood = |a: Vec3, b: Vec3, t: f32| {
        let d = (b - a) * 0.5;
        let side = d.cross(Vec3::Y).normalize_or(d.cross(Vec3::X).normalize_or(Vec3::Z));
        let up = side.cross(d).normalize_or(Vec3::Y);
        m.beam((a + b) * 0.5, d, side * t, up * t, BEAM);
    };
    let frames = (2.0 * hu / 62.0).round().max(2.0) as i32;
    for k in 0..=frames {
        let u = -hu + 2.0 + k as f32 / frames as f32 * (2.0 * hu - 4.0);
        for s in [-1.0_f32, 1.0] {
            wood(at(u, s * (hv - 2.0), -1.0), at(u, s * (hv - 2.0), WALL), 2.0);
            wood(at(u, s * (hv - 1.0), WALL - 1.0), at(u, 0.0, roof(0.0) - 2.0), 1.8);
        }
        let v = hv * 0.42;
        wood(at(u, -v, roof(v) - 1.0), at(u, v, roof(v) - 1.0), 1.8);
        wood(at(u, 0.0, roof(v)), at(u, 0.0, roof(0.0)), 1.4);
    }
    for v in [-hv * 0.5, 0.0, hv * 0.5] {
        wood(at(-hu, v, roof(v) - 1.5), at(hu, v, roof(v) - 1.5), 1.6);
    }
    let mesh = w.meshes.add(m.mesh());
    let mats = w.mats.clone();
    w.part(&mesh, &mats.inside, Transform::default(), None);

    // ── les ouvertures : elles seules éclairent la pièce ──
    let warm = Vec3::new(1.0, 0.84, 0.58);
    let cool = Vec3::new(0.80, 0.90, 1.0);
    let middle = Vec3::new(c.x, 0.0, c.y);
    let sun = sun_transform().translation;
    let sunny = if along_x { sun.z } else { sun.x }.signum();
    // un vélux par pan de toit, entre deux fermes de la charpente
    let pitch = (2.0 * hu - 4.0) / frames as f32;
    let u = if frames % 2 == 0 { pitch * 0.5 } else { 0.0 };
    let along = (at(1.0, 0.0, 0.0) - at(0.0, 0.0, 0.0)).normalize();
    for s in [-1.0_f32, 1.0] {
        let (low, high) = (at(u, s * hv * 0.93, roof(hv * 0.93)), at(u, s * hv * 0.56, roof(hv * 0.56)));
        let (mid, up) = ((low + high) * 0.5, (high - low).normalize());
        let inward = {
            let n = along.cross(up);
            if n.y > 0.0 { -n } else { n }
        };
        let half = Vec2::new((pitch * 0.5 - 5.0).min(23.0), ((high - low).length() * 0.5).min(32.0));
        glazing(kit, mid, (along, up, inward), half, false, (2, 2), false);
        let (color, power) = if s == sunny { (warm, 1.5) } else { (cool, 0.9) };
        daylight(w, kit, (mid, along, up, inward), half, middle.lerp(Vec3::new(mid.x, 0.0, mid.z), 0.35), color, power);
    }
    // les pignons : grande fenêtre ronde d'un côté, porte vitrée de l'autre
    // (taille d'après la poutre qui passe au-dessus)
    let f = ((roof(hv * 0.42) - 4.0) / 90.0).clamp(0.6, 1.5);
    let across = (at(0.0, 1.0, 0.0) - at(0.0, 0.0, 0.0)).normalize();
    let round = at(-hu, 0.0, 56.0 * f);
    let half = Vec2::splat(27.0 * f);
    glazing(kit, round, (across, Vec3::Y, along), half, true, (4, 4), true);
    daylight(w, kit, (round, across, Vec3::Y, along), half, middle.lerp(round.with_y(0.0), 0.35), warm.lerp(cool, 0.4), 1.2);
    let foot = at(hu, 0.0, 0.0);
    let half = door(kit, foot, across, -along, f);
    let glass = foot + Vec3::Y * (56.0 * f);
    daylight(w, kit, (glass, across, Vec3::Y, -along), half, middle.lerp(foot, 0.35), cool, 1.0);

    // l'horloge, contre le pignon de la porte
    let clock = at(hu - 9.0, hv * 0.36, -0.1);
    Walls { door: foot, clock: Spot::new(clock, (-along.x).atan2(-along.z)) }
}

/// Ce que `spawn` doit savoir des murs
struct Walls {
    door: Vec3,
    clock: Spot,
}

/// Une vitre et ce qu'on voit dehors (ciel, nuages, collines), ses petits-bois
/// et son cadre. Repère : (largeur, hauteur, vers la pièce)
fn glazing(kit: &mut Kit, c: Vec3, (x, y, n): (Vec3, Vec3, Vec3), half: Vec2, round: bool, bars: (i32, i32), hills: bool) {
    let count = (half * 2.0 / 1.5).round().as_ivec2();
    let cell = half * 2.0 / count.as_vec2();
    // (moitié de la vitre à cet endroit, dans l'autre sens)
    let reach = |a: f32, along: f32, other: f32| if round { other * (1.0 - (a / along).powi(2)).max(0.0).sqrt() } else { other };
    for j in 0..count.y {
        for i in 0..count.x {
            let p = (IVec2::new(i, j).as_vec2() + 0.5) * cell - half;
            if round && (p / half).length() > 1.0 {
                continue;
            }
            let t = (p.y / half.y + 1.0) * 0.5;
            let far = noise(Vec2::new(p.x + c.x, 7.0), 9.0, 71);
            let color = if hills && t < 0.16 + 0.16 * far {
                Vec3::new(0.10, 0.27, 0.07) * (0.8 + 0.5 * dice(i, j, 72))
            } else if hills && t < 0.30 + 0.12 * noise(Vec2::new(p.x, 90.0), 14.0, 73) {
                Vec3::new(0.22, 0.44, 0.34)
            } else if noise(p * Vec2::new(0.6, 1.3) + c.xz(), 9.0, 74) > 0.60 {
                Vec3::new(1.05, 1.05, 1.05)
            } else {
                Vec3::new(0.62, 0.84, 1.05).lerp(Vec3::new(0.24, 0.52, 1.0), t)
            };
            let o = c + x * p.x + y * p.y + n * 0.9;
            let (u, v) = (x * cell.x * 0.5, y * cell.y * 0.5);
            kit.bright.quad([o - u - v, o + u - v, o + u + v, o - u + v], [color.extend(1.0); 4]);
        }
    }
    let paint = CREAM * 0.85;
    let (o, shape) = (c + n * 1.4, kit.at(c));
    for k in 1..bars.0 {
        let a = half.x * (2.0 * k as f32 / bars.0 as f32 - 1.0);
        shape.beam(o + x * a, y * reach(a, half.x, half.y), x * 0.6, n * 0.7, paint);
    }
    for k in 1..bars.1 {
        let b = half.y * (2.0 * k as f32 / bars.1 as f32 - 1.0);
        shape.beam(o + y * b, x * reach(b, half.y, half.x), y * 0.6, n * 0.7, paint);
    }
    if round {
        const N: i32 = 36;
        for k in 0..N {
            let a = k as f32 / N as f32 * TAU;
            let (out, side) = (x * a.cos() + y * a.sin(), y * a.cos() - x * a.sin());
            shape.beam(o + out * (half.x + 1.0), side * (half.x * PI / N as f32 * 1.12), out * 1.8, n * 1.5, paint);
        }
    } else {
        for s in [-1.0_f32, 1.0] {
            shape.beam(o + x * (s * (half.x + 1.0)), y * (half.y + 2.4), x * 1.4, n * 1.5, paint);
            shape.beam(o + y * (s * (half.y + 1.0)), x * (half.x + 2.4), y * 1.4, n * 1.5, paint);
        }
    }
}

/// Porte à petits carreaux (2 m de haut dans la vraie vie, donc 80 m ici).
/// Renvoie la demi-taille de sa vitre
fn door(kit: &mut Kit, foot: Vec3, x: Vec3, n: Vec3, f: f32) -> Vec2 {
    let (w, h) = (19.0 * f, 82.0 * f);
    let half = Vec2::new(w - 5.0 * f, 21.0 * f);
    let leaf = Vec3::new(0.10, 0.26, 0.24);
    {
        let shape = kit.at(foot);
        let mut part = |a: f32, b: f32, hx: f32, hy: f32, out: f32, thick: f32, c: Vec3| shape.beam(foot + x * a + Vec3::Y * b + n * out, x * hx, Vec3::Y * hy, n * thick, c);
        part(0.0, h * 0.5, w, h * 0.5, 0.2, 0.5, leaf);
        // deux panneaux moulurés en bas
        for s in [-1.0_f32, 1.0] {
            part(s * w * 0.42, h * 0.19, w * 0.32, h * 0.125, 0.8, 0.4, leaf * 1.5);
            part(s * w * 0.42, h * 0.19, w * 0.25, h * 0.095, 1.3, 0.4, leaf);
        }
        // chambranle, seuil, poignée
        for s in [-1.0_f32, 1.0] {
            part(s * (w + 2.0), h * 0.5 + 1.0, 2.2, h * 0.5 + 3.0, 0.8, 1.6, CREAM * 0.85);
        }
        part(0.0, h + 2.0, w + 4.2, 2.2, 0.8, 1.6, CREAM * 0.85);
        part(0.0, 0.4, w + 4.0, 0.8, 2.0, 2.4, BEAM * 1.6);
        part(w * 0.84, h * 0.40, 1.1 * f, 4.0 * f, 1.0, 0.4, BRASS);
        part(w * 0.76, h * 0.415, 2.8 * f, 0.6 * f, 2.6, 0.6, BRASS);
        part(w * 0.84, h * 0.415, 0.6 * f, 0.6 * f, 1.8, 1.2, BRASS);
    }
    glazing(kit, foot + Vec3::Y * (56.0 * f), (x, Vec3::Y, n), half, false, (3, 4), true);
    half
}

/// Le jour qui entre par une ouverture : une vraie lumière large, tournée vers
/// `target`, un halo et des rayons
fn daylight(w: &mut Maker, kit: &mut Kit, (c, x, y, n): (Vec3, Vec3, Vec3, Vec3), half: Vec2, target: Vec3, color: Vec3, power: f32) {
    let force = power * ATTIC_DAYLIGHT.get();
    if force <= 0.0 {
        return;
    }
    let from = c + n * 4.0;
    // (réglée pour l'éclairement voulu à une distance normale : une grande
    // pièce reste plus sombre au milieu)
    let far = from.distance(target).clamp(90.0, 170.0);
    let light = SpotLight {
        color: Color::linear_rgb(color.x, color.y, color.z),
        intensity: 4200.0 * far * far * 4.0 * PI * force * SCENERY_LIGHT.get(),
        range: 700.0,
        radius: 4.0,
        inner_angle: 0.55,
        outer_angle: 1.35,
        shadows_enabled: false,
        ..default()
    };
    // (quatre lumières qui portent partout : la moitié du temps d'une image sur
    // téléphone. Allégé, le soleil et l'ambiance les remplacent)
    if !light_scenery() {
        w.commands.spawn((light, Transform::from_translation(from).looking_at(target, Vec3::Y), SceneryEntity, CircuitEntity));
    }
    // (à plat devant la vitre : le mur ou le toit ne le coupe pas)
    kit.glow.halo(c + n * 2.5, x * half.x * 2.1, y * half.y * 2.1, color, 0.14 * force.min(1.5));
    let down = target - c;
    for k in 0..5 {
        let a = (k as f32 / 4.0 - 0.5) * 1.8 * half.x;
        let (p, q) = (c + x * a - y * half.y * 0.8 + n * 2.0, c + x * a + y * half.y * 0.8 + n * 2.0);
        let (top, low) = (color.extend(0.05 * force.min(1.5)), color.extend(0.0));
        kit.glow.quad([p, q, q + down, p + down], [top, top, low, low]);
    }
}

pub(crate) fn spawn(w: &mut Maker) {
    let lay = w.lay.clone();
    let (lo, hi) = lay.bounds;
    let center = (lo + hi) * 0.5;
    let mut kit = Kit::new(center);
    let mats = w.mats.clone();
    let walls = room(w, &mut kit, lo, hi);

    let facing = |p: Vec2| (center - p).x.atan2((center - p).y);
    let on = |p: Vec2, turn: f32| Spot::new(Vec3::new(p.x, -0.1, p.y), facing(p) + turn);
    let mut taken: Vec<(Vec2, f32)> = Vec::new();

    // le train : un tour de rails au bord du circuit
    let (a, b) = (lo - Vec2::splat(15.0), hi + Vec2::splat(15.0));
    let around = 2.0 * (b.x - a.x + b.y - a.y) - 8.0 * 7.0 + TAU * 7.0;
    let ties = (around / 3.0) as i32;
    for k in 0..ties {
        let s = k as f32 / ties as f32 * around;
        let (p, d) = on_loop(a, b, s);
        let t = Spot::new(Vec3::new(p.x, -0.1, p.y), (-d.x).atan2(-d.y));
        kit.cube(t, [-2.6, 0.0, -0.5], [2.6, 0.25, 0.5], BEAM * 1.5);
        for x in [-1.75_f32, 1.45] {
            kit.cube(t, [x, 0.25, -1.65], [x + 0.3, 0.55, 1.65], Vec3::new(0.30, 0.30, 0.32));
        }
    }
    let speed = ATTIC_TRAIN_SPEED.get();
    for k in 0..6 {
        let mesh = w.meshes.add(train_car(k));
        // (le premier devant)
        let mover = Mover::Loop { lo: a, hi: b, start: -(k as f32) * 10.0, speed };
        w.part(&mesh, &mats.lit, Transform::from_xyz(0.0, 0.45, 0.0), Some(mover));
    }
    // rien d'autre sur les rails
    for k in 0..(around / 6.0) as i32 {
        taken.push((on_loop(a, b, k as f32 * 6.0).0, 4.0));
    }

    // les très gros objets, le long des murs
    let s = walls.clock;
    clock(&mut kit, s);
    taken.push((s.at.xz(), 14.0));
    // (rien de haut devant la porte)
    let to = (center - walls.door.xz()).normalize_or(Vec2::X);
    taken.push((walls.door.xz() + to * 34.0, 24.0));
    let mut pendulum = Shape::default();
    pendulum.cube(Vec3::new(-0.3, -1.0, -0.2), Vec3::new(0.3, 24.0, 0.2), BRASS);
    pendulum.cube(Vec3::new(-2.6, -2.6, -0.4), Vec3::new(2.6, 2.6, 0.4), BRASS);
    let mesh = w.meshes.add(pendulum.mesh());
    let hook = s.p(0.0, 37.0, 2.0);
    w.part(&mesh, &mats.lit, Transform::from_translation(hook), Some(Mover::Swing { hook, long: 24.0, angle: 0.10, speed: PI }));

    let big = w.free_spots(9, 24.0, 62.0, 40, &mut taken);
    for (k, p) in big.into_iter().enumerate() {
        let s = on(p, (dice(k as i32, 1, 41) - 0.5) * 0.7);
        match k % 5 {
            0 => teddy(&mut kit, s),
            1 => trunk(&mut kit, s),
            2 => armchair(&mut kit, s),
            _ => {
                // pile de cartons
                let k = k as i32;
                cardboard(&mut kit, s.moved(-9.0, 0.0, 0.0), Vec3::new(18.0, 14.0, 15.0), k);
                cardboard(&mut kit, s.moved(9.5, 0.0, 1.0), Vec3::new(15.0, 11.0, 14.0), k + 20);
                cardboard(&mut kit, Spot { rot: s.rot * Quat::from_rotation_y(0.3), ..s.moved(-6.0, 14.1, 0.0) }, Vec3::new(12.0, 9.0, 11.0), k + 40);
            }
        }
    }
    for (k, p) in w.free_spots(9, 8.0, 50.0, 42, &mut taken).into_iter().enumerate() {
        books(&mut kit, on(p, 0.6 * k as f32), 3 + k as i32 % 5, k as i32);
    }
    let word = ['R', 'I', 'N', 'G', 'A', 'C', 'E', 'R', 'S', 'T', 'O', 'U', 'P'];
    for (k, p) in w.free_spots(13, 5.0, 34.0, 43, &mut taken).into_iter().enumerate() {
        let s = on(p, (dice(k as i32, 1, 44) - 0.5) * 1.2);
        block(&mut kit, s, word[k % word.len()], PAINTS[k % 5]);
        if k % 4 == 0 {
            let up = Spot { rot: s.rot * Quat::from_rotation_y(0.4), ..s.moved(0.6, 5.2, 0.3) };
            block(&mut kit, up, word[(k + 5) % word.len()], PAINTS[(k + 2) % 5]);
        }
    }
    for (k, p) in w.free_spots(5, 7.0, 40.0, 45, &mut taken).into_iter().enumerate() {
        // ballon de plage
        let s = on(p, k as f32).moved(0.0, 5.0, 0.0);
        kit.ball(s, Vec3::splat(5.0), 0.5, |q| PAINTS[((q.x.atan2(q.z) / TAU + 0.5) * 5.99) as usize]);
    }
    // toupies qui tournent
    for (k, p) in w.free_spots(4, 4.0, 24.0, 46, &mut taken).into_iter().enumerate() {
        let mut m = Shape::default();
        for y in 0..12 {
            let r = if y < 7 { 0.3 + y as f32 * 0.42 } else { 3.2 - (y - 7) as f32 * 0.7 };
            m.cube(Vec3::new(-r, y as f32 * 0.5, -r), Vec3::new(r, y as f32 * 0.5 + 0.5, r), PAINTS[(k + y / 2) % 6]);
        }
        m.cube(Vec3::new(-0.25, 6.0, -0.25), Vec3::new(0.25, 8.0, 0.25), BRASS);
        let mesh = w.meshes.add(m.mesh());
        let base = Quat::from_rotation_x(0.12);
        w.part(&mesh, &mats.lit, Transform::from_xyz(p.x, 0.0, p.y), Some(Mover::Spin { axis: Vec3::Y, base, speed: 0.9 }));
    }

    // ampoules nues au bout de leur fil : éteintes, sauf si on le demande (F1)
    // (bac à sable, vu d'au-dessus : elles cacheraient les voitures)
    let bulbs = if lay.data.sandbox { 0 } else { ATTIC_BULBS.get() };
    let shine = ATTIC_BULB_LIGHT.get();
    let mut m = Shape::default();
    m.cube(Vec3::new(-0.12, 2.0, -0.12), Vec3::new(0.12, 60.0, 0.12), DARK);
    m.cube(Vec3::new(-0.8, 1.2, -0.8), Vec3::new(0.8, 2.6, 0.8), BRASS);
    m.cube(Vec3::new(-1.3, -1.3, -1.3), Vec3::new(1.3, 1.2, 1.3), if shine > 0.0 { Vec3::new(1.0, 0.86, 0.55) } else { Vec3::new(0.42, 0.40, 0.34) });
    let (bulb, mut halo) = (w.meshes.add(m.mesh()), Shape::default());
    halo.halo(Vec3::ZERO, Vec3::X * 7.0, Vec3::Y * 7.0, BULB, 0.35);
    halo.halo(Vec3::ZERO, Vec3::Z * 7.0, Vec3::Y * 7.0, BULB, 0.35);
    let halo = w.meshes.add(halo.mesh());
    for k in 0..bulbs {
        let u = (k as f32 + 0.5) / bulbs as f32 * TAU;
        let p = lay.point(u, lay.mid_r);
        let hook = Vec3::new(p.x, track_height(u).max(0.0) + 74.0, p.y);
        let swing = Mover::Swing { hook, long: 60.0, angle: 0.035 + 0.03 * dice(k as i32, 1, 47), speed: 0.7 + 0.2 * dice(k as i32, 2, 47) };
        let e = w.part(&bulb, if shine > 0.0 { &mats.bright } else { &mats.lit }, Transform::from_translation(hook - Vec3::Y * 60.0), Some(swing));
        if shine <= 0.0 {
            // (allumées, elles restent : cachées, elles n'éclaireraient plus)
            w.commands.entity(e).insert(super::OverTrack);
            continue;
        }
        let (color, power) = (Color::linear_rgb(BULB.x, BULB.y, BULB.z), 3800.0 * 1000.0 * SCENERY_LIGHT.get() * shine);
        let (halo, glow) = (halo.clone(), mats.glow.clone());
        w.commands.entity(e).with_children(|c| {
            c.spawn((PointLight { color, intensity: power, range: 60.0, radius: 1.0, shadows_enabled: false, ..default() }, Transform::from_xyz(0.0, -1.5, 0.0)));
            c.spawn((Mesh3d(halo), MeshMaterial3d(glow), Transform::default(), bevy::pbr::NotShadowCaster));
        });
    }
    // poussière dans la lumière
    let mut m = Shape::default();
    m.cube(Vec3::splat(-0.5), Vec3::splat(0.5), Vec3::new(0.75, 0.62, 0.40));
    let speck = w.meshes.add(m.mesh());
    for k in 0..ATTIC_DUST.get() as i32 / if light_scenery() { 3 } else { 1 } {
        let p = lo - 10.0 + (hi - lo + 20.0) * Vec2::new(dice(k, 1, 48), dice(k, 2, 48));
        let from = Vec3::new(p.x, 1.0 + 9.0 * dice(k, 3, 48), p.y);
        let mover = Mover::Mote { from, rise: 5.0, sway: 3.0, speed: 0.02 + 0.03 * dice(k, 4, 48), seed: dice(k, 5, 48), size: 0.05 + 0.05 * dice(k, 6, 48) };
        w.part(&speck, &mats.bright, Transform::from_scale(Vec3::ZERO), Some(mover));
    }
    kit.spawn(w);
}

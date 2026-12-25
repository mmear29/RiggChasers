//! La lune : plaine de poussière et cratères, base habitée, module posé,
//! fusée, astronautes qui bondissent, satellite. Des balises éclairent la
//! piste.

use super::*;

const DUST: Vec3 = Vec3::new(0.21, 0.21, 0.235);
const WHITE: Vec3 = Vec3::new(0.70, 0.71, 0.74);
const DARK: Vec3 = Vec3::new(0.045, 0.048, 0.06);
const FOIL: Vec3 = Vec3::new(0.62, 0.36, 0.07);
const RED: Vec3 = Vec3::new(0.55, 0.03, 0.03);
const BLUE: Vec3 = Vec3::new(0.02, 0.10, 0.42);
const ICE: Vec3 = Vec3::new(0.45, 0.78, 1.0);
const LAMP: Vec3 = Vec3::new(1.0, 0.78, 0.42);

/// La ville : son milieu, au coin du terrain, et son rayon
fn town(lay: &TrackLayout) -> (Vec2, f32) {
    (lay.bounds.0 - Vec2::splat(44.0), 50.0)
}

/// Circuit plus large que long ?
fn wide(lay: &TrackLayout) -> bool {
    let size = lay.bounds.1 - lay.bounds.0;
    size.x > size.y
}

/// Les deux grands cratères, toujours près du circuit : place et rayon
fn big_craters(lay: &TrackLayout) -> [(Vec2, f32); 2] {
    let ((lo, hi), c) = (lay.bounds, (lay.bounds.0 + lay.bounds.1) * 0.5);
    if wide(lay) {
        [(Vec2::new(hi.x + 50.0, lo.y - 34.0), 31.0), (Vec2::new(hi.x + 58.0, c.y + (hi.y - lo.y) * 0.35), 21.0)]
    } else {
        [(Vec2::new(lo.x - 34.0, hi.y + 50.0), 31.0), (Vec2::new(c.x + (hi.x - lo.x) * 0.35, hi.y + 58.0), 21.0)]
    }
}

/// Creux et bourrelet d'un cratère de rayon `r`, à `d` mètres de son milieu
fn crater(d: f32, r: f32) -> f32 {
    let q = d / r;
    let hole = if q < 1.0 { -r * 0.20 * (1.0 - q.powi(4)) } else { 0.0 };
    hole + r * 0.085 * (1.0 - ((q - 1.05) / 0.45).abs()).max(0.0)
}

/// Relief de la plaine : grandes ondulations, cratères, et le terrain plat de
/// la ville
pub(crate) fn relief(lay: &TrackLayout, p: Vec2) -> f32 {
    let mut h = (noise(p, 80.0, 1) - 0.5) * 5.0 + (noise(p, 23.0, 2) - 0.5) * 1.5;
    const GRID: f32 = 78.0;
    let cell = (p / GRID).floor().as_ivec2();
    for j in -1..=1 {
        for i in -1..=1 {
            let c = cell + IVec2::new(i, j);
            if dice(c.x, c.y, 50) < 0.25 {
                continue;
            }
            let at = (c.as_vec2() + 0.25 + 0.5 * Vec2::new(dice(c.x, c.y, 51), dice(c.x, c.y, 52))) * GRID;
            let r = 9.0 + 24.0 * dice(c.x, c.y, 53).powi(2);
            h += crater(p.distance(at), r);
        }
    }
    for (at, r) in big_craters(lay) {
        h += crater(p.distance(at), r) * 1.15;
    }
    let (at, r) = town(lay);
    let t = ((p.distance(at) - r) / 26.0).clamp(0.0, 1.0);
    (h - 0.4) * (t * t * (3.0 - 2.0 * t))
}

/// Côté d'une case de la plaine (m)
const SIZE: f32 = 8.0;

/// Relief au bord de la grille fine : celui des grandes cases de la plaine,
/// pour qu'aucune fente ne s'ouvre entre les deux
pub(crate) fn rim(lay: &TrackLayout, lo: Vec2, p: Vec2) -> f32 {
    let q = (p - lo) / SIZE;
    let (i, f) = ((q + 1e-3).floor(), (q - (q + 1e-3).floor()).max(Vec2::ZERO));
    let at = |x: f32, y: f32| relief(lay, lo + (i + Vec2::new(x, y)) * SIZE);
    at(0.0, 0.0).lerp(at(1.0, 0.0), f.x).lerp(at(0.0, 1.0).lerp(at(1.0, 1.0), f.x), f.y)
}

/// La plaine, au-delà de la grille fine
pub(crate) fn spawn_plain(w: &mut Maker, lo: Vec2, hi: Vec2, tile: f32, mat: &Handle<StandardMaterial>, g: &Graphics) {
    const RINGS: i32 = 44;
    let inside = ((hi - lo) / SIZE).round().as_ivec2();
    let n = inside + 2 * RINGS;
    let place = |i: i32, j: i32| lo + Vec2::new((i - RINGS) as f32, (j - RINGS) as f32) * SIZE;
    let mut pos = Vec::new();
    let mut uv = Vec::new();
    let mut index: Vec<u32> = Vec::new();
    for j in 0..=n.y {
        for i in 0..=n.x {
            let p = place(i, j);
            pos.push([p.x, relief(&w.lay, p), p.y]);
            uv.push((p / tile).to_array());
        }
    }
    for j in 0..n.y {
        for i in 0..n.x {
            let (a, b) = (i - RINGS, j - RINGS);
            if a >= 0 && b >= 0 && a < inside.x && b < inside.y {
                continue;
            }
            let at = |x: i32, y: i32| ((j + y) * (n.x + 1) + i + x) as u32;
            index.extend([at(0, 0), at(0, 1), at(1, 0), at(1, 0), at(0, 1), at(1, 1)]);
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(index));
    mesh.compute_smooth_normals();
    w.commands.spawn((Mesh3d(w.meshes.add(g.static_mesh(mesh))), MeshMaterial3d(mat.clone()), Transform::default(), SceneryEntity, CircuitEntity));
}

/// Dôme d'habitation, avec ses hublots allumés
fn dome(kit: &mut Kit, s: Spot, r: f32, lamp: bool) {
    kit.ball(s, Vec3::new(r, r * 0.8, r), 0.75, |p| if (p.y / 0.75).round() as i32 % 4 == 0 { WHITE * 0.55 } else { WHITE * 0.8 });
    for k in 0..8 {
        let a = k as f32 / 8.0 * TAU;
        let t = Spot { rot: s.rot * Quat::from_rotation_y(a), ..s };
        kit.light(t, [-0.9, 1.6, r * 0.96], [0.9, 2.8, r * 0.96 + 0.5], LAMP);
    }
    kit.aura(s.p(0.0, 2.5, 0.0), r * 1.8, LAMP, 0.10);
    if lamp {
        kit.lamps.push(Lamp { at: s.p(0.0, 5.0, r + 5.0), color: LAMP, power: 900.0, range: 30.0 });
    }
}

/// Barre d'un point à un autre
fn rod(kit: &mut Kit, a: Vec3, b: Vec3, t: f32, color: Vec3) {
    let d = (b - a) * 0.5;
    let side = d.cross(Vec3::Y).normalize_or(Vec3::X);
    let up = side.cross(d).normalize_or(Vec3::Y);
    kit.at(a).beam((a + b) * 0.5, d, side * t, up * t, color);
}

/// Grande serre : armature blanche, vitres, et un jardin dedans
fn greenhouse(kit: &mut Kit, s: Spot, r: f32) {
    const AROUND: i32 = 16;
    const UP: i32 = 6;
    let at = |m: i32, j: i32| {
        let (a, e) = (m as f32 / AROUND as f32 * TAU, j as f32 / UP as f32 * FRAC_PI_2);
        s.p(r * e.cos() * a.cos(), 1.5 + r * 0.85 * e.sin(), r * e.cos() * a.sin())
    };
    let glass = Vec3::new(0.30, 0.75, 0.80);
    for m in 0..AROUND {
        for j in 0..UP {
            let (a, b, c, d) = (at(m, j), at(m + 1, j), at(m + 1, j + 1), at(m, j + 1));
            // (de deux en deux près du sommet, sinon tout se touche)
            if j < 4 || m % 2 == 0 {
                rod(kit, a, d, 0.22, WHITE);
            }
            rod(kit, a, b, if j == 0 { 0.5 } else { 0.18 }, WHITE);
            let shine = 0.045 + 0.05 * dice(m, j, 60);
            kit.glow.quad([a, b, c, d], [glass.extend(shine); 4]);
        }
        // muret du pied
        let (a, b) = (at(m, 0), at(m + 1, 0));
        rod(kit, a - Vec3::Y * 0.9, b - Vec3::Y * 0.9, 0.7, WHITE * 0.55);
    }
    // planches de culture : une allée en croix, des rangs de légumes
    let n = r as i32 - 1;
    kit.voxels(s.moved(0.0, 0.4, 0.0), 1.0, IVec3::new(-n, 0, -n), IVec3::new(n, 1, n), |c| {
        let d = (c.x as f32).hypot(c.z as f32);
        if d > n as f32 {
            return None;
        }
        let path = c.x.abs() <= 1 || c.z.abs() <= 1 || (d - 8.0).abs() < 1.0;
        if c.y == 0 {
            return Some(if path { WHITE * 0.5 } else { Vec3::new(0.075, 0.040, 0.022) });
        }
        let kind = (dice(c.x.signum() + 5, c.z.signum() + 5, 61) * 3.9) as i32;
        let crop = [Vec3::new(0.06, 0.34, 0.04), Vec3::new(0.22, 0.42, 0.03), Vec3::new(0.03, 0.22, 0.05), Vec3::new(0.40, 0.10, 0.03)][kind as usize];
        (!path && d > 9.0 && c.z.rem_euclid(3) != 0 && dice(c.x, c.z, 62) > 0.12).then(|| crop * (0.8 + 0.5 * dice(c.x, c.z, 63)))
    });
    let mut tree = |x: f32, z: f32, h: f32, big: f32, k: i32| {
        let t = s.moved(x, 0.9, z);
        kit.cube(t, [-0.45, 0.0, -0.45], [0.45, h, 0.45], Vec3::new(0.13, 0.065, 0.03));
        kit.ball(t.moved(0.0, h, 0.0), Vec3::new(big, big * 0.85, big), 0.7, |p| {
            let v = dice((p.x * 5.0) as i32 + k, (p.y * 5.0) as i32, (p.z * 5.0) as i32);
            // (quelques fruits)
            if v > 0.95 { Vec3::new(0.75, 0.13, 0.02) } else { Vec3::new(0.05, 0.28, 0.05) * (0.7 + 0.7 * v) }
        });
    };
    tree(0.0, 0.0, r * 0.36, r * 0.24, 0);
    for k in 0..6 {
        let a = (k as f32 + 0.5) / 6.0 * TAU;
        tree(a.cos() * r * 0.66, a.sin() * r * 0.66, 3.6 + 2.0 * dice(k, 1, 64), 2.2 + 0.9 * dice(k, 2, 64), k + 1);
    }
    // rampes de culture
    for x in [-0.45_f32, 0.45] {
        kit.light(s, [x * r - 0.3, r * 0.62, -r * 0.35], [x * r + 0.3, r * 0.62 + 0.4, r * 0.35], Vec3::new(1.0, 0.85, 0.62));
    }
    kit.aura(s.p(0.0, r * 0.4, 0.0), r * 1.7, Vec3::new(0.65, 1.0, 0.62), 0.12);
    kit.lamps.push(Lamp { at: s.p(0.0, r * 0.62, 0.0), color: Vec3::new(1.0, 0.92, 0.70), power: 3000.0, range: r * 2.2 });
}

/// Tour d'habitation ronde, étages éclairés, coupole au sommet
fn tower(kit: &mut Kit, s: Spot, floors: i32, seed: i32) {
    let top = floors * 4;
    kit.voxels(s.moved(0.0, 0.5, 0.0), 1.0, IVec3::new(-5, -1, -5), IVec3::new(5, top + 4, 5), |c| {
        let r = if c.y <= top { 4.4 } else { (4.4_f32.powi(2) - ((c.y - top) as f32).powi(2)).max(0.0).sqrt() };
        ((c.x as f32).hypot(c.z as f32) <= r).then(|| WHITE * if c.y.rem_euclid(4) == 0 { 0.45 } else { 0.8 })
    });
    for f in 0..floors {
        for k in 0..8 {
            if dice(f, k, 65 + seed) < 0.3 {
                continue;
            }
            let t = Spot { rot: s.rot * Quat::from_rotation_y(k as f32 / 8.0 * TAU), ..s };
            let y = f as f32 * 4.0 + 2.2;
            kit.light(t, [-0.7, y, 4.0], [0.7, y + 1.2, 4.95], if dice(k, f, 66) < 0.25 { ICE } else { LAMP });
        }
    }
    let y = top as f32 + 4.8;
    kit.cube(s, [-0.12, y, -0.12], [0.12, y + 4.0, 0.12], DARK);
    kit.light(s, [-0.35, y + 4.0, -0.35], [0.35, y + 4.7, 0.35], RED * 1.8);
}

/// Points d'accroche des câbles d'un pylône (à droite ; et les mêmes à gauche)
const HOOKS: [(f32, f32); 2] = [(4.8, 14.9), (3.4, 18.9)];

/// Pylône électrique en treillis (la ligne suit son axe Z)
fn pylon(kit: &mut Kit, s: Spot) {
    let steel = WHITE * 0.45;
    let leg = |k: i32, y: f32| {
        let w = 2.6_f32.lerp(0.5, y / 22.0);
        let (a, b) = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)][k.rem_euclid(4) as usize];
        s.p(a * w, y, b * w)
    };
    for k in 0..4 {
        rod(kit, leg(k, -1.5), leg(k, 22.0), 0.17, steel);
        for f in 0..5 {
            let (y0, y1) = (f as f32 * 4.4, (f + 1) as f32 * 4.4);
            let (a, b) = if (f + k) % 2 == 0 { (k, k + 1) } else { (k + 1, k) };
            rod(kit, leg(a, y0), leg(b, y1), 0.09, steel);
            rod(kit, leg(k, y1), leg(k + 1, y1), 0.09, steel);
        }
    }
    for (x, y) in HOOKS {
        kit.cube(s, [-x - 0.2, y + 1.3, -0.25], [x + 0.2, y + 1.7, 0.25], steel);
        for side in [-1.0_f32, 1.0] {
            rod(kit, s.p(side * x, y + 1.5, 0.0), s.p(side * 0.6, y + 2.9, 0.0), 0.09, steel);
            // isolateurs
            for k in 0..3 {
                let y = y + 0.1 + k as f32 * 0.42;
                kit.cube(s, [side * x - 0.28, y, -0.28], [side * x + 0.28, y + 0.25, 0.28], ICE * 0.6);
            }
        }
    }
    kit.light(s, [-0.3, 22.0, -0.3], [0.3, 22.6, 0.3], RED * 1.8);
    kit.aura(s.p(0.0, 22.3, 0.0), 2.4, Vec3::new(1.0, 0.03, 0.02), 0.35);
}

/// Câbles entre deux pylônes, qui pendent un peu
fn cables(kit: &mut Kit, a: Spot, b: Spot) {
    const N: i32 = 8;
    let sag = a.at.distance(b.at) * 0.07;
    for (x, y) in HOOKS {
        for side in [-1.0_f32, 1.0] {
            let (p, q) = (a.p(side * x, y, 0.0), b.p(side * x, y, 0.0));
            let on = |k: i32| {
                let t = k as f32 / N as f32;
                p.lerp(q, t) - Vec3::Y * (4.0 * t * (1.0 - t) * sag)
            };
            for k in 0..N {
                rod(kit, on(k), on(k + 1), 0.07, DARK * 1.5);
            }
        }
    }
}

/// La ville : la serre au milieu, un anneau de dômes et de tours reliés par
/// des couloirs, et la ligne électrique jusqu'à la base (`end`)
fn build_town(w: &Maker, kit: &mut Kit, on: &dyn Fn(Vec2, f32) -> Spot, end: Vec2, taken: &mut Vec<(Vec2, f32)>) {
    let (c, r) = town(&w.lay);
    taken.push((c, r + 4.0));
    let big = 22.0;
    greenhouse(kit, on(c, 0.2), big);
    const HOMES: i32 = 8;
    for k in 0..HOMES {
        let a = k as f32 / HOMES as f32 * TAU + 0.3;
        let d = Vec2::from_angle(a);
        let size = 5.5 + 3.5 * dice(k, 1, 67);
        let at = c + d * (37.0 + 3.0 * dice(k, 2, 67));
        dome(kit, on(at, a), size, k % 3 == 0);
        let floor = |p: Vec2| on(p, 0.0).at + Vec3::Y * 0.6;
        corridor(kit, floor(c + d * (big - 0.5)), floor(at));
        if k % 2 == 0 {
            let d = Vec2::from_angle(a + 0.5 / HOMES as f32 * TAU);
            tower(kit, on(c + d * 35.0, a), 3 + (dice(k, 3, 67) * 4.0) as i32, k);
        }
    }
    // la ligne suit le bord du terrain, puis tourne vers la base
    let (lo, hi) = w.lay.bounds;
    let corner = if wide(&w.lay) { Vec2::new(c.x, hi.y + 64.0) } else { Vec2::new(hi.x + 58.0, c.y) };
    let start = c + (corner - c).normalize_or(Vec2::Y) * (r + 3.0);
    let _ = lo;
    let mut line: Vec<Vec2> = Vec::new();
    for (a, b) in [(start, corner), (corner, end)] {
        let n = (a.distance(b) / 44.0).ceil().max(1.0) as i32;
        line.extend((0..n).map(|k| a.lerp(b, k as f32 / n as f32)));
    }
    line.push(end);
    let last = line.len() - 1;
    let poles: Vec<Spot> = (0..=last)
        .map(|k| {
            // (dans l'axe de la ligne ; au coin, entre les deux directions)
            let d = line[(k + 1).min(last)] - line[k.saturating_sub(1)];
            on(line[k], d.x.atan2(d.y))
        })
        .collect();
    for (k, s) in poles.iter().enumerate() {
        pylon(kit, *s);
        taken.push((line[k], 4.0));
        if k > 0 {
            cables(kit, poles[k - 1], *s);
        }
    }
}

fn corridor(kit: &mut Kit, a: Vec3, b: Vec3) {
    let d = b - a;
    let s = Spot::new((a + b) * 0.5, d.x.atan2(d.z));
    let l = d.length() * 0.5;
    kit.cube(s, [-1.6, -2.0, -l], [1.6, 2.6, l], WHITE * 0.6);
    kit.cube(s, [-1.2, 2.6, -l], [1.2, 3.1, l], WHITE * 0.75);
    for k in -2..=2 {
        let z = k as f32 * l * 0.3;
        kit.light(s, [-1.7, 1.0, z - 0.7], [1.7, 1.8, z + 0.7], ICE);
    }
}

/// Module lunaire à quatre pattes
fn lander(kit: &mut Kit, s: Spot) {
    for k in 0..4 {
        let t = Spot { rot: s.rot * Quat::from_rotation_y((k as f32 + 0.5) * FRAC_PI_2), ..s };
        let leg = t.moved(0.0, 2.6, 4.2).tilted(Quat::from_rotation_x(-0.55));
        kit.cube(leg, [-0.18, -3.2, -0.18], [0.18, 2.2, 0.18], FOIL);
        kit.cube(t, [-1.0, -0.3, 5.2], [1.0, 0.1, 7.0], WHITE * 0.5);
    }
    kit.cube(s, [-3.4, 2.4, -2.2], [3.4, 4.9, 2.2], FOIL);
    kit.cube(s, [-2.2, 2.4, -3.4], [2.2, 4.9, 3.4], FOIL * 0.8);
    kit.cube(s, [-1.0, 0.9, -1.0], [1.0, 2.4, 1.0], DARK);
    kit.cube(s, [-2.4, 4.9, -2.0], [2.4, 8.0, 2.0], WHITE * 0.7);
    kit.cube(s, [-1.6, 5.4, -2.7], [1.6, 7.6, 2.7], WHITE * 0.55);
    kit.light(s, [-1.3, 6.3, 2.7], [-0.3, 7.2, 2.8], ICE);
    kit.light(s, [0.3, 6.3, 2.7], [1.3, 7.2, 2.8], ICE);
    kit.cube(s, [-0.1, 8.0, -0.1], [0.1, 10.5, 0.1], DARK);
    kit.cube(s, [-0.9, 10.0, -0.2], [0.9, 11.4, 0.1], WHITE);
}

fn flag(kit: &mut Kit, s: Spot) {
    kit.cube(s, [-0.1, -1.0, -0.1], [0.1, 6.0, 0.1], WHITE);
    for i in 0..8 {
        for j in 0..4 {
            let c = if (i + j) % 2 == 0 { DARK } else { WHITE };
            let (x, y) = (0.1 + i as f32 * 0.5, 4.0 + j as f32 * 0.5);
            let z = (i as f32 * 0.8).sin() * 0.15;
            kit.cube(s, [x, y, z - 0.04], [x + 0.5, y + 0.5, z + 0.04], c);
        }
    }
}

/// Fusée rétro sur sa table, à damier rouge et blanc
fn rocket(kit: &mut Kit, s: Spot) {
    kit.cube(s, [-9.0, -3.0, -9.0], [9.0, 0.8, 9.0], DARK * 1.6);
    let body = s.moved(0.0, 4.0, 0.0);
    kit.voxels(body, 1.0, IVec3::new(-9, 0, -9), IVec3::new(9, 36, 9), |c| {
        let y = c.y as f32;
        let r = if y < 22.0 { 4.4 } else { 4.4 * (1.0 - ((y - 22.0) / 14.5).powi(2)).max(0.0).sqrt() };
        let d = (c.x as f32).hypot(c.z as f32);
        if d <= r {
            return Some(if y > 27.0 || y < 2.0 { RED } else if (10.0..14.0).contains(&y) { if (c.x + c.z + c.y).rem_euclid(4) < 2 { RED } else { WHITE } } else { WHITE * 0.9 });
        }
        // ailerons
        let fin = (c.x == 0 || c.z == 0) && d < 9.0 - y * 0.55 && y < 12.0;
        fin.then_some(RED)
    });
    for a in 0..4 {
        let t = Spot { rot: s.rot * Quat::from_rotation_y(a as f32 * FRAC_PI_2 + 0.785), ..body };
        kit.light(t, [-1.0, 18.0, 4.0], [1.0, 20.0, 4.6], ICE);
    }
    kit.cube(body, [-2.6, -3.2, -2.6], [2.6, 0.0, 2.6], DARK);
    // portique
    for y in 0..9 {
        let y = y as f32 * 4.0;
        kit.cube(s, [9.0, y, -1.8], [12.6, y + 0.4, 1.8], RED * 0.8);
    }
    for (x, z) in [(9.0, -1.8), (12.3, -1.8), (9.0, 1.5), (12.3, 1.5)] {
        kit.cube(s, [x, 0.0, z], [x + 0.3, 36.0, z + 0.3], RED * 0.6);
    }
    kit.light(s, [10.4, 36.0, -0.4], [11.2, 36.8, 0.4], Vec3::new(1.0, 0.02, 0.02));
    kit.aura(s.p(10.8, 36.4, 0.0), 5.0, Vec3::new(1.0, 0.02, 0.02), 0.4);
}

fn rover(kit: &mut Kit, s: Spot) {
    for x in [-1.7, 1.7] {
        for z in [-2.2, 0.0, 2.2] {
            kit.cube(s, [x - 0.35, 0.0, z - 0.8], [x + 0.35, 1.6, z + 0.8], DARK);
        }
    }
    kit.cube(s, [-1.5, 1.0, -2.8], [1.5, 1.7, 2.8], WHITE * 0.6);
    kit.cube(s, [-1.1, 1.7, 0.2], [1.1, 2.6, 2.4], FOIL);
    kit.cube(s, [-0.1, 1.7, -1.6], [0.1, 4.2, -1.4], DARK);
    kit.cube(s, [-1.0, 3.8, -1.8], [1.0, 5.0, -1.6], WHITE);
}

fn solar(kit: &mut Kit, s: Spot) {
    kit.cube(s, [-0.25, -1.0, -0.25], [0.25, 3.4, 0.25], WHITE * 0.5);
    let panel = s.moved(0.0, 3.6, 0.0).tilted(Quat::from_rotation_x(0.7));
    kit.cube(panel, [-5.2, -0.12, -2.6], [5.2, 0.0, 2.6], WHITE * 0.5);
    for i in 0..8 {
        for j in 0..4 {
            let (x, z) = (-5.0 + i as f32 * 1.25, -2.5 + j as f32 * 1.25);
            kit.cube(panel, [x, 0.0, z], [x + 1.12, 0.08, z + 1.12], BLUE * (0.7 + 0.5 * dice(i, j, 5)));
        }
    }
}

/// Astronaute (2 m), à l'origine
fn astronaut() -> Mesh {
    let mut m = Shape::default();
    let mut part = |lo: [f32; 3], hi: [f32; 3], c: Vec3| m.cube(Vec3::from(lo), Vec3::from(hi), c);
    part([-0.45, 0.0, -0.2], [-0.08, 0.8, 0.2], WHITE);
    part([0.08, 0.0, -0.2], [0.45, 0.8, 0.2], WHITE);
    part([-0.5, 0.8, -0.3], [0.5, 1.6, 0.3], WHITE);
    part([-0.45, 0.85, -0.65], [0.45, 1.75, -0.3], WHITE * 0.7);
    part([-0.85, 0.9, -0.18], [-0.5, 1.55, 0.18], WHITE * 0.9);
    part([0.5, 1.2, -0.18], [0.85, 2.1, 0.18], WHITE * 0.9);
    part([-0.38, 1.6, -0.36], [0.38, 2.3, 0.36], WHITE);
    part([-0.3, 1.7, 0.34], [0.3, 2.15, 0.4], FOIL);
    part([-0.2, 1.1, 0.3], [0.2, 1.4, 0.36], RED);
    m.mesh()
}

pub(crate) fn spawn(w: &mut Maker) {
    let lay = w.lay.clone();
    let (lo, hi) = lay.bounds;
    let center = (lo + hi) * 0.5;
    let mut kit = Kit::new(center);
    let ground = |p: Vec2| ground_height(Theme::Moon, &lay, p);
    let on = |p: Vec2, yaw: f32| Spot::new(Vec3::new(p.x, ground(p), p.y), yaw);
    let facing = |p: Vec2| (center - p).x.atan2((center - p).y);
    let mut taken: Vec<(Vec2, f32)> = Vec::new();

    // la base, au bout de la ligne droite la plus longue du terrain
    let wide = wide(&lay);
    let base = if wide { Vec2::new(center.x - (hi.x - lo.x) * 0.18, hi.y + 42.0) } else { Vec2::new(hi.x + 42.0, center.y) };
    let domes = [(base, 11.0), (base + Vec2::new(27.0, 9.0), 7.5), (base + Vec2::new(-25.0, 12.0), 8.5), (base + Vec2::new(4.0, 30.0), 9.0)];
    for (p, r) in domes {
        dome(&mut kit, on(p, 0.3), r, true);
        taken.push((p, r + 6.0));
    }
    for (a, b) in [(0, 1), (0, 2), (0, 3)] {
        let v = |k: usize| Vec3::new(domes[k].0.x, ground(domes[k].0).max(-1.0) + 0.6, domes[k].0.y);
        corridor(&mut kit, v(a), v(b));
    }
    let end = if wide { base + Vec2::new(-42.0, 24.0) } else { base + Vec2::new(12.0, -26.0) };
    build_town(w, &mut kit, &on, end, &mut taken);
    // sa parabole, qui tourne (du côté où il n'y a pas la piste)
    let dish_at = base + if wide { Vec2::new(-44.0, 2.0) } else { Vec2::new(26.0, 40.0) };
    let s = on(dish_at, 0.0);
    taken.push((dish_at, 9.0));
    kit.cube(s, [-0.8, -2.0, -0.8], [0.8, 8.0, 0.8], WHITE * 0.5);
    let mut dish = Kit::new(center);
    let d = Spot::new(Vec3::ZERO, 0.0).tilted(Quat::from_rotation_x(-0.6));
    dish.voxels(d, 0.8, IVec3::new(-9, -9, 0), IVec3::new(9, 9, 9), |c| {
        let r2 = (c.x * c.x + c.y * c.y) as f32;
        let bowl = (r2 * 0.075).round() as i32;
        if r2 <= 72.0 && c.z == bowl { Some(WHITE) } else if c.x == 0 && c.y == 0 && c.z < 9 { Some(RED) } else { None }
    });
    let mats = w.mats.clone();
    for shape in dish.into_lit() {
        let mesh = w.meshes.add(shape.mesh());
        let spin = Mover::Spin { axis: Vec3::Y, base: Quat::IDENTITY, speed: 0.04 };
        w.part(&mesh, &mats.lit, Transform::from_translation(s.p(0.0, 9.0, 0.0)), Some(spin));
    }

    // grands objets autour du circuit
    let pad = if wide { Vec2::new(center.x + (hi.x - lo.x) * 0.24, hi.y + 58.0) } else { Vec2::new(hi.x + 50.0, center.y + 90.0) };
    rocket(&mut kit, on(pad, facing(pad)));
    taken.push((pad, 15.0));
    for p in w.free_spots(3, 8.0, 40.0, 5, &mut taken) {
        lander(&mut kit, on(p, facing(p)));
        let f = p + (center - p).normalize_or(Vec2::X) * 1.0 + Vec2::new(8.5, 0.0);
        if lay.edge_distance(f) > 3.0 {
            flag(&mut kit, on(f, facing(f)));
        }
    }
    for p in w.free_spots(9, 6.0, 55.0, 6, &mut taken) {
        solar(&mut kit, on(p, 0.4));
    }
    for (k, p) in w.free_spots(5, 4.0, 30.0, 7, &mut taken).into_iter().enumerate() {
        rover(&mut kit, on(p, k as f32 * 1.7));
    }
    let man = w.meshes.add(astronaut());
    for (k, p) in w.free_spots(14, 1.5, 26.0, 8, &mut taken).into_iter().enumerate() {
        let from = Vec3::new(p.x, ground(p), p.y);
        let hop = Mover::Hop { from, height: 2.5 + 2.0 * dice(k as i32, 1, 9), every: 3.4 + dice(k as i32, 2, 9), seed: dice(k as i32, 3, 9) };
        w.part(&man, &mats.lit, Transform::from_translation(from).with_rotation(Quat::from_rotation_y(facing(p))).with_scale(Vec3::splat(1.35)), Some(hop));
    }
    // rochers
    for (k, p) in w.free_spots(70, 2.5, 150.0, 9, &mut taken).into_iter().enumerate() {
        let k = k as i32;
        let r = 0.8 + 3.4 * dice(k, 1, 10).powi(3);
        let shape = Vec3::new(r, r * (0.6 + 0.4 * dice(k, 2, 10)), r * (0.7 + 0.5 * dice(k, 3, 10)));
        let s = on(p, dice(k, 4, 10) * TAU);
        kit.ball(s, shape, (r * 0.3).max(0.3), |q| DUST * (0.62 + 0.4 * dice((q.x * 9.0) as i32, (q.y * 9.0) as i32, (q.z * 9.0) as i32)));
    }
    // balises lumineuses : elles éclairent la piste
    let wanted = MOON_LAMPS.get();
    for k in 0..wanted {
        let u = (k as f32 + 0.5) / wanted as f32 * TAU;
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let p = lay.point(u, lay.mid_r + side * (lay.half_w + 2.0));
        if (lay.edge_distance(p) - 2.0).abs() > 1.0 {
            continue;
        }
        let color = if k % 4 < 2 { ICE } else { LAMP };
        let s = Spot::new(Vec3::new(p.x, outside_height(&lay, p) - 0.4, p.y), 0.0);
        kit.cube(s, [-0.25, 0.0, -0.25], [0.25, 5.0, 0.25], WHITE * 0.5);
        kit.light(s, [-0.5, 5.0, -0.5], [0.5, 5.9, 0.5], color);
        kit.aura(s.p(0.0, 5.4, 0.0), 2.2, color, 0.35);
        kit.lamps.push(Lamp { at: s.p(0.0, 6.4, 0.0), color, power: 700.0, range: 28.0 });
    }
    // étoiles filantes : deux, chacune à son rythme
    let every = MOON_METEORS.get();
    if every > 0.0 {
        let mut m = Shape::default();
        let (head, tail) = (Vec3::new(1.0, 0.97, 0.88), Vec3::new(0.50, 0.72, 1.0));
        for side in [Vec3::X, Vec3::Y] {
            // (tête à l'origine, traînée vers l'arrière)
            let (a, b) = (side * 1.3, side * 0.15);
            m.quad([-a, a, Vec3::Z * 80.0 + b, Vec3::Z * 80.0 - b], [head.extend(1.0), head.extend(1.0), tail.extend(0.0), tail.extend(0.0)]);
            m.halo(Vec3::ZERO, side * 3.5, Vec3::Z * 3.5, head, 0.7);
        }
        let mesh = w.meshes.add(m.mesh());
        for k in 0..2 {
            let fall = Mover::Meteor { center, every: every * (1.7 + 0.8 * k as f32), seed: 37 * (k + 1) };
            w.part(&mesh, &mats.glow, Transform::from_scale(Vec3::ZERO), Some(fall));
        }
    }
    // satellite, très haut
    let mut sat = Shape::default();
    sat.cube(Vec3::splat(-2.0), Vec3::splat(2.0), FOIL);
    for x in [-1.0_f32, 1.0] {
        sat.beam(Vec3::X * (x * 7.0), Vec3::X * 4.4, Vec3::Y * 0.15, Vec3::Z * 2.0, BLUE * 2.0);
    }
    let mesh = w.meshes.add(sat.mesh());
    let orbit = Mover::Loop { lo: center - 130.0, hi: center + 130.0, start: 0.0, speed: 14.0 };
    w.part(&mesh, &mats.lit, Transform::from_xyz(0.0, 95.0, 0.0), Some(orbit));
    kit.spawn(w);
}

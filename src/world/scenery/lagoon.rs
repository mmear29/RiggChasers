//! Le lagon : le circuit est un banc de sable au milieu d'une eau turquoise,
//! dans l'anneau d'une barrière de corail. Une grande île verte et sa cascade,
//! des îlots, des bungalows sur pilotis, des voiliers, un hydravion, des
//! dauphins. L'eau est animée par `assets/shaders/lagon.wgsl`.

use super::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};

/// Fond du lagon (m) ; le relief du fond, plus loin, n'est que peint
pub(crate) const FLOOR: f32 = -4.2;
/// Largeur de la pente entre la plage et le fond (m)
const SLOPE: f32 = 13.0;
const ISLETS: usize = 24;
/// La grande île : rayon, et distance de son milieu au circuit (m)
const ISLAND: f32 = 74.0;
const ISLAND_AWAY: f32 = 150.0;
/// Route des voiliers, ponton des bungalows, barrière de corail (m du circuit)
const SAILING: f32 = 31.0;
const PIER: f32 = 50.0;
const REEF: f32 = 235.0;

const SAND: Vec3 = Vec3::new(0.86, 0.70, 0.45);
const TRUNK: Vec3 = Vec3::new(0.32, 0.20, 0.105);
const LEAF: Vec3 = Vec3::new(0.075, 0.30, 0.040);
const WOOD: Vec3 = Vec3::new(0.38, 0.215, 0.105);
const STRAW: Vec3 = Vec3::new(0.60, 0.41, 0.17);
const WHITE: Vec3 = Vec3::new(0.86, 0.86, 0.82);
const DARK: Vec3 = Vec3::new(0.035, 0.035, 0.045);
const CORAL: Vec3 = Vec3::new(0.90, 0.16, 0.10);
const SUNNY: Vec3 = Vec3::new(0.95, 0.52, 0.03);
const AQUA: Vec3 = Vec3::new(0.02, 0.46, 0.50);
const PINK: Vec3 = Vec3::new(0.86, 0.09, 0.28);
const NAVY: Vec3 = Vec3::new(0.015, 0.07, 0.26);
const VIVID: [Vec3; 5] = [CORAL, SUNNY, AQUA, PINK, NAVY];
const FIRE: Vec3 = Vec3::new(1.8, 0.62, 0.03);

// ───────────────────────────── L'eau ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct Sea {
    params: Vec4,
    place: Vec4,
    sun: Vec4,
    lagoon: Vec4,
    ocean: Vec4,
    islets: [Vec4; ISLETS],
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct SeaMaterial {
    #[uniform(0)]
    sea: Sea,
}

impl Material for SeaMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/lagon.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/lagon.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    // (dessinée avant tous les autres effets transparents)
    fn depth_bias(&self) -> f32 {
        -100_000.0
    }
}

/// Ce que les réglages changent en direct
fn live() -> [Vec4; 4] {
    let color = |k: &crate::config::knobs::KC| k.col().to_linear().to_vec4();
    [
        Vec4::new(LAGOON_WAVES.get(), LAGOON_FOAM.get(), LAGOON_SPARKLE.get(), REEF),
        sun_transform().translation.normalize_or(Vec3::Y).extend(0.0),
        color(&LAGOON_WATER),
        color(&LAGOON_OCEAN),
    ]
}

pub(crate) fn update_sea(mut seas: ResMut<Assets<SeaMaterial>>, mut last: Local<Option<[Vec4; 4]>>) {
    let now = live();
    if last.replace(now) != Some(now) {
        for (_, m) in seas.iter_mut() {
            [m.sea.params, m.sea.sun, m.sea.lagoon, m.sea.ocean] = now;
        }
    }
}

/// Distance au bord de la piste, routes ajoutées au pinceau comprises, même
/// loin d'elles (`edge_distance` ne les connaît que tout près)
pub(super) fn from_track(lay: &TrackLayout, p: Vec2) -> f32 {
    let edge = lay.edge_distance(p);
    lay.mask.as_ref().map_or(edge, |m| edge.min(m.far_sd(p)))
}

/// Distance à la terre ferme : la piste, les stations, les objets posés
pub(super) fn shore(lay: &TrackLayout, p: Vec2) -> f32 {
    let props = lay.data.props.objects.iter().filter(|o| o.model != PROP_TREE).map(|o| p.distance(Vec2::new(o.pos[0], o.pos[2])) - 3.0 * o.scale.max(1.0));
    let stations = lay.data.stations.iter().map(|s| p.distance(Vec2::new(s.x, s.z)) - 13.0);
    props.chain(stations).fold(from_track(lay, p) - 0.6, f32::min)
}

/// La plage, puis le fond qui descend. `usual` : hauteur au pied du muret
pub(crate) fn beach(lay: &TrackLayout, p: Vec2, usual: f32) -> f32 {
    let smooth = |t: f32| {
        let t = t.clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let e = shore(lay, p);
    let sand = -0.28 + 0.34 * noise(p, 5.0, 5);
    let sand = usual.lerp(sand, smooth((from_track(lay, p) - 0.5) / 1.6));
    if lay.data.sandbox {
        // (bac à sable : plage étroite, qui descend vite : on voit l'eau autour)
        return sand.lerp(FLOOR, smooth((e - 1.6 - 0.9 * noise(p, 9.0, 6)) / 6.0));
    }
    let wide = LAGOON_BEACH.get() * (0.72 + 0.56 * noise(p, 17.0, 6));
    // (jamais noyée au ras du muret : pas d'eau à cet endroit)
    sand.lerp(FLOOR, smooth((e - wide.max(3.2) + 2.0) / SLOPE))
}

/// Le coin de la grille du sol : on y ajoute les objets posés au large
pub(crate) fn widen(lay: &TrackLayout, near: f32) -> (Vec2, Vec2) {
    let (lo, hi) = lay.bounds;
    let spots = lay.data.props.objects.iter().map(|o| Vec2::new(o.pos[0], o.pos[2])).chain(lay.data.stations.iter().map(|s| Vec2::new(s.x, s.z)));
    let (a, b) = spots.fold((lo, hi), |(a, b), p| {
        let p = p.clamp(lo - 100.0, hi + 100.0);
        (a.min(p - 8.0), b.max(p + 8.0))
    });
    (a - near, b + near)
}

/// L'eau : une grille fine autour de la piste (jamais dessous), et de grands
/// carreaux jusqu'à l'horizon
pub(crate) fn spawn_water(w: &mut Maker, lo: Vec2, hi: Vec2, scenery: bool) {
    const SIZE: f32 = 2.0;
    let lay = w.lay.clone();
    let y = LAGOON_LEVEL.get();
    let n = ((hi - lo) / SIZE).round().as_ivec2();
    let at = |i: i32, j: i32| lo + Vec2::new(i as f32, j as f32) * SIZE;
    // profondeur de chaque coin (None : trop près d'un muret)
    let row = (n.x + 1) as usize;
    let mut deep = Vec::with_capacity(row * (n.y + 1) as usize);
    for j in 0..=n.y {
        for i in 0..=n.x {
            let p = at(i, j);
            let rim = i == 0 || j == 0 || i == n.x || j == n.y;
            let d = if rim { y - FLOOR } else { y - ground_height(Theme::Lagoon, &lay, p) };
            deep.push((from_track(&lay, p) > 2.2).then_some((d, if rim { 0.0 } else { 1.0 })));
        }
    }
    let mut m = Shape::default();
    for j in 0..n.y {
        for i in 0..n.x {
            let k = (j as usize) * row + i as usize;
            let (Some(a), Some(b), Some(c), Some(d)) = (deep[k], deep[k + row], deep[k + row + 1], deep[k + 1]) else { continue };
            // (tout à sec : rien à dessiner)
            if [a, b, c, d].iter().all(|v| v.0 < -0.3) {
                continue;
            }
            let q = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
            m.face(q.map(|p| Vec3::new(p.x, y, p.y)), Vec3::Y, [Vec4::ONE; 4], [a, b, c, d].map(|v| [v.0, v.1]));
        }
    }
    let far = Vec2::splat(2500.0);
    for (a, b) in [
        (lo - far, Vec2::new(hi.x + far.x, lo.y)),
        (Vec2::new(lo.x - far.x, hi.y), hi + far),
        (Vec2::new(lo.x - far.x, lo.y), Vec2::new(lo.x, hi.y)),
        (Vec2::new(hi.x, lo.y), Vec2::new(hi.x + far.x, hi.y)),
    ] {
        let q = [a, Vec2::new(a.x, b.y), b, Vec2::new(b.x, a.y)];
        m.face(q.map(|p| Vec3::new(p.x, y, p.y)), Vec3::Y, [Vec4::ONE; 4], [[y - FLOOR, 0.0]; 4]);
    }
    let mut islets = [Vec4::ZERO; ISLETS];
    if scenery {
        for (slot, (p, r)) in islets.iter_mut().zip(islands(&lay)) {
            *slot = p.extend(r * 0.97).extend(0.0);
        }
    }
    let [params, sun, lagoon, ocean] = live();
    let (center, half) = middle(&lay);
    let mat = w.seas.add(SeaMaterial { sea: Sea { params, place: Vec4::new(center.x, center.y, half.x, half.y), sun, lagoon, ocean, islets } });
    w.commands.spawn((Mesh3d(w.meshes.add(m.mesh())), MeshMaterial3d(mat), Transform::default(), bevy::pbr::NotShadowCaster, bevy::pbr::NotShadowReceiver, SceneryEntity, CircuitEntity));
}

// ───────────────────────────── Le plan ─────────────────────────────

pub(super) fn middle(lay: &TrackLayout) -> (Vec2, Vec2) {
    ((lay.bounds.0 + lay.bounds.1) * 0.5, (lay.bounds.1 - lay.bounds.0) * 0.5)
}

/// Distance au rectangle du circuit
fn away(lay: &TrackLayout, p: Vec2) -> f32 {
    (lay.bounds.0 - p).max(p - lay.bounds.1).max(Vec2::ZERO).length()
}

/// Milieu de la grande île : en face du soleil, pour la voir bien éclairée
fn island_center(lay: &TrackLayout) -> Vec2 {
    let to = -sun_transform().translation.xz().normalize_or(Vec2::X);
    let center = middle(lay).0;
    let mut p = center;
    while away(lay, p) < ISLAND_AWAY {
        p += to * 4.0;
    }
    p
}

/// Le ponton des bungalows : un bout, sa direction, sa longueur ; et le côté
/// du large
fn pier(lay: &TrackLayout) -> (Vec2, Vec2, f32, Vec2) {
    let (center, half) = middle(lay);
    let to = island_center(lay) - center;
    // (sur un côté du circuit qui n'est pas celui de l'île)
    let (out, reach, along) = if to.x.abs() / half.x > to.y.abs() / half.y {
        (Vec2::new(0.0, -to.y.signum()), half.y, half.x)
    } else {
        (Vec2::new(-to.x.signum(), 0.0), half.x, half.y)
    };
    let dir = out.perp();
    let long = (along * 1.6).clamp(64.0, 110.0);
    (center + out * (reach + PIER) - dir * long * 0.5, dir, long, out)
}

/// Toutes les îles (la grande d'abord) : milieu et rayon
fn islands(lay: &TrackLayout) -> Vec<(Vec2, f32)> {
    let mut out = vec![(island_center(lay), ISLAND)];
    let (from, dir, long, _) = pier(lay);
    let (lo, hi) = (lay.bounds.0 - 190.0, lay.bounds.1 + 190.0);
    for k in 0..900 {
        if out.len() >= 15 {
            break;
        }
        let p = lo + (hi - lo) * Vec2::new(dice(k, 1, 200), dice(k, 2, 200));
        let r = 7.0 + 13.0 * dice(k, 3, 200).powi(2);
        let along = from + dir * (p - from).dot(dir).clamp(0.0, long);
        if away(lay, p) < SAILING + 12.0 + r || p.distance(along) < r + 26.0 || out.iter().any(|(q, s)| q.distance(p) < r + s + 16.0) {
            continue;
        }
        out.push((p, r));
    }
    out
}

/// Hauteur d'un îlot au-dessus de l'eau, à `d` (0 au milieu, 1 au bord)
fn mound(r: f32, d: f32) -> f32 {
    0.25 + (1.0 - d * d).max(0.0) * (0.7 + r * 0.055)
}

// ───────────────────────────── Les objets ─────────────────────────────

/// Des pièces prêtes à poser, partagées par tout le décor
struct Parts {
    crowns: Vec<Handle<Mesh>>,
    /// Les mêmes, plus simples, pour les îles
    far: Vec<Handle<Mesh>>,
}

/// Le bouquet de palmes d'un cocotier (il se balance, le tronc non)
fn crown(seed: i32, fine: bool) -> Mesh {
    let mut m = Shape::default();
    let leaves = if fine { 11 } else { 8 };
    for k in 0..leaves {
        let turn = Quat::from_rotation_y(k as f32 / leaves as f32 * TAU + 0.5 * dice(k, seed, 210));
        let rise = 0.55 + 0.75 * dice(k, seed, 211);
        let size = 0.9 + 0.3 * dice(k, seed, 212);
        let mut last = Vec3::new(0.0, 0.1, 0.0);
        for j in 1..=7 {
            let a = j as f32 * 0.62 * size;
            let now = Vec3::new(0.0, 0.1 + rise * a * 0.55 - 0.155 * a * a, a);
            let (mid, half) = ((last + now) * 0.5, (now - last) * 0.5);
            let lift = half.cross(Vec3::X).normalize_or(Vec3::Y);
            let wide = [0.30, 0.52, 0.62, 0.60, 0.50, 0.34, 0.16][j - 1];
            let green = LEAF * (0.72 + 0.10 * j as f32 + 0.25 * dice(k, j as i32, seed));
            // deux rangs de folioles qui retombent, et la nervure
            for side in [-1.0_f32, 1.0] {
                let flat = (Vec3::X * side - lift * 0.35).normalize();
                m.beam(turn * (mid + flat * wide * 0.5), turn * (flat * wide * 0.5), turn * (flat.cross(half).normalize_or(Vec3::Y) * 0.035), turn * (half * 0.80), green);
            }
            if !fine {
                last = now;
                continue;
            }
            m.beam(turn * (mid + lift * 0.03), turn * (Vec3::X * 0.05), turn * (lift * 0.05), turn * half, LEAF * 1.9 + Vec3::new(0.06, 0.05, 0.0));
            last = now;
        }
    }
    for k in 0..4 {
        let a = k as f32 * 1.7 + seed as f32;
        let c = Vec3::new(a.cos() * 0.30, -0.18, a.sin() * 0.30);
        m.cube(c - 0.17, c + 0.17, Vec3::new(0.20, 0.13, 0.03));
    }
    m.mesh()
}

fn palm(w: &mut Maker, kit: &mut Kit, parts: &Parts, s: Spot, h: f32, seed: i32, near: bool) {
    let lean = Vec2::new(dice(seed, 1, 60) - 0.5, dice(seed, 2, 60) - 0.5) * 0.75;
    let tall = if near { 0.55 } else { 1.1 };
    let n = (h / tall) as i32;
    let bend = |y: f32| lean * (y * y / h);
    for k in 0..n {
        let y = k as f32 * tall;
        let (b, f) = (bend(y), k as f32 / n as f32);
        let r = 0.27 - 0.11 * f + if k == 0 { 0.12 } else { 0.0 };
        kit.cube(s, [b.x - r, y - 0.3, b.y - r], [b.x + r, y + tall + 0.02, b.y + r], TRUNK * if k % 2 == 0 { 1.12 } else { 0.86 });
    }
    let top = bend(h);
    let kinds = if near { &parts.crowns } else { &parts.far };
    let mesh = kinds[seed as usize % kinds.len()].clone();
    let tf = Transform::from_translation(s.p(top.x, h, top.y)).with_scale(Vec3::splat(0.85 + 0.35 * dice(seed, 3, 60)));
    let mover = Mover::Sway { base: Quat::from_rotation_y(dice(seed, 4, 60) * TAU), seed: dice(seed, 5, 60) };
    let mut e = w.commands.spawn((Mesh3d(mesh), MeshMaterial3d(w.mats.lit.clone()), tf, mover, SceneryEntity, CircuitEntity));
    // (l'ombre des palmes : seulement près de la piste)
    if !near {
        e.insert(bevy::pbr::NotShadowCaster);
    }
}

fn rock(kit: &mut Kit, s: Spot, r: f32, seed: i32) {
    for k in 0..4 {
        let o = Vec2::new(dice(seed, k, 220) - 0.5, dice(seed, k, 221) - 0.5) * r * 1.3;
        let (a, h) = (r * (0.35 + 0.35 * dice(seed, k, 222)), r * (0.35 + 0.75 * dice(seed, k, 223)));
        kit.cube(s, [o.x - a, -0.5, o.y - a], [o.x + a, h, o.y + a], Vec3::new(0.27, 0.255, 0.235) * (0.75 + 0.4 * dice(seed, k, 224)));
    }
}

/// Parasol rayé, deux transats et une serviette
fn parasol(kit: &mut Kit, s: Spot, color: Vec3) {
    kit.cube(s, [-0.05, -0.3, -0.05], [0.05, 2.5, 0.05], WHITE);
    for (k, r) in [1.55_f32, 1.15, 0.7, 0.3].into_iter().enumerate() {
        let y = 2.15 + 0.17 * k as f32;
        for q in 0..4 {
            let t = Spot { rot: s.rot * Quat::from_rotation_y(q as f32 * FRAC_PI_2), ..s };
            kit.cube(t, [-r, y, 0.0], [0.0, y + 0.18, r], if q % 2 == 0 { color } else { WHITE });
        }
    }
    for x in [-1.15, 0.55] {
        kit.cube(s, [x, 0.22, -0.9], [x + 0.62, 0.32, 0.6], WHITE);
        kit.cube(s.moved(x + 0.31, 0.3, 0.6).tilted(Quat::from_rotation_x(-0.9)), [-0.31, 0.0, 0.0], [0.31, 0.1, 0.75], color);
        for (a, b) in [(0.03, -0.8), (0.55, -0.8), (0.03, 0.5), (0.55, 0.5)] {
            kit.cube(s, [x + a, -0.3, b], [x + a + 0.06, 0.22, b + 0.06], WOOD);
        }
    }
}

/// Planches de surf plantées dans le sable
fn surfboards(kit: &mut Kit, s: Spot, seed: i32) {
    for k in 0..3 {
        let c = VIVID[(seed + k) as usize % 5];
        let b = s.moved((k as f32 - 1.0) * 0.75, 0.0, 0.0).tilted(Quat::from_rotation_x(0.16) * Quat::from_rotation_z(0.08 * (k as f32 - 1.0)));
        for (y, r) in [(-0.3, 0.20_f32), (0.15, 0.27), (1.55, 0.21), (1.95, 0.12)].windows(2).map(|p| ((p[0].0, p[1].0), p[0].1.max(p[1].1))) {
            kit.cube(b, [-r, y.0, -0.04], [r, y.1, 0.04], c);
        }
        kit.cube(b, [-0.04, -0.3, -0.055], [0.04, 1.95, 0.055], WHITE);
        kit.cube(b, [-0.27, 0.75, -0.05], [0.27, 0.95, 0.05], WHITE);
    }
}

/// Tête de tiki en bois, ou torche (la flamme est rendue à part)
fn tiki(kit: &mut Kit, s: Spot, seed: i32) {
    let c = WOOD * (0.8 + 0.3 * dice(seed, 1, 230));
    kit.cube(s, [-0.42, -0.4, -0.38], [0.42, 1.9, 0.38], c);
    kit.cube(s, [-0.52, 1.9, -0.46], [0.52, 2.15, 0.46], c * 0.7);
    for k in 0..5 {
        let x = -0.4 + 0.2 * k as f32;
        kit.cube(s, [x - 0.08, 2.15, -0.1], [x + 0.08, 2.75 - 0.12 * (k as f32 - 2.0).abs(), 0.1], VIVID[k % 5]);
    }
    for x in [-0.22, 0.22] {
        kit.cube(s, [x - 0.14, 1.3, 0.36], [x + 0.14, 1.6, 0.42], WHITE);
        kit.cube(s, [x - 0.06, 1.35, 0.40], [x + 0.06, 1.5, 0.46], DARK);
    }
    kit.cube(s, [-0.12, 0.9, 0.36], [0.12, 1.3, 0.56], c * 0.75);
    kit.cube(s, [-0.32, 0.4, 0.36], [0.32, 0.75, 0.41], DARK);
    for k in 0..4 {
        kit.cube(s, [-0.27 + 0.15 * k as f32, 0.58, 0.38], [-0.17 + 0.15 * k as f32, 0.75, 0.44], WHITE);
    }
}

fn torch(kit: &mut Kit, s: Spot, fires: &mut Vec<Vec3>) {
    kit.cube(s, [-0.06, -0.3, -0.06], [0.06, 1.9, 0.06], WOOD);
    kit.cube(s, [-0.17, 1.8, -0.17], [0.17, 2.1, 0.17], STRAW);
    fires.push(s.p(0.0, 2.1, 0.0));
}

/// Paillote : le bar de la plage
fn bar(kit: &mut Kit, s: Spot) {
    for (x, z) in [(-1.7, -1.2), (1.7, -1.2), (-1.7, 1.2), (1.7, 1.2)] {
        kit.cube(s, [x - 0.1, -0.4, z - 0.1], [x + 0.1, 2.4, z + 0.1], WOOD);
    }
    for k in 0..12 {
        kit.cube(s, [-1.7 + k as f32 * 0.285, -0.3, 1.05], [-1.44 + k as f32 * 0.285, 1.0, 1.2], STRAW * if k % 2 == 0 { 1.0 } else { 0.8 });
    }
    kit.cube(s, [-1.95, 1.0, 0.85], [1.95, 1.12, 1.45], WOOD * 1.3);
    kit.cube(s, [-1.6, -0.2, -1.25], [1.6, 1.9, -1.1], WOOD * 0.8);
    for k in 0..9 {
        let x = -1.35 + 0.33 * k as f32;
        kit.cube(s, [x, 1.2, -1.1], [x + 0.13, 1.55, -0.95], VIVID[k % 5]);
    }
    for (x, c) in [(-1.2, SUNNY), (0.1, CORAL), (1.1, PINK)] {
        kit.cube(s, [x, 1.12, 1.0], [x + 0.16, 1.38, 1.16], c);
    }
    thatch(kit, s.moved(0.0, 2.3, 0.0), 2.3, 1.8, 4);
    for x in [-1.1, 0.0, 1.1] {
        kit.cube(s, [x - 0.2, 0.55, 1.75], [x + 0.2, 0.65, 2.1], WOOD * 1.2);
        kit.cube(s, [x - 0.05, -0.3, 1.87], [x + 0.05, 0.55, 1.97], WOOD);
    }
}

/// Toit de palmes en étages, demi-longueur et demi-largeur
fn thatch(kit: &mut Kit, s: Spot, a: f32, b: f32, steps: i32) {
    for k in 0..steps {
        let f = 1.0 - k as f32 / steps as f32;
        let y = k as f32 * 0.42;
        let c = STRAW * (0.82 + 0.10 * (k % 3) as f32);
        kit.cube(s, [-a * f - 0.12, y - 0.14, -b * f - 0.12], [a * f + 0.12, y + 0.10, b * f + 0.12], c * 0.72);
        kit.cube(s, [-a * f, y, -b * f], [a * f, y + 0.46, b * f], c);
    }
}

/// Bungalow sur pilotis, tourné vers +Z (le large)
fn bungalow(kit: &mut Kit, s: Spot, color: Vec3, fires: &mut Vec<Vec3>) {
    let deck = 1.5;
    for x in [-3.6_f32, 0.0, 3.6] {
        for z in [-3.4_f32, 0.2, 4.2] {
            kit.cube(s, [x - 0.16, -4.0, z - 0.16], [x + 0.16, deck, z + 0.16], WOOD * 0.65);
        }
    }
    for k in 0..19 {
        let z = -3.8 + k as f32 * 0.46;
        kit.cube(s, [-4.0, deck, z], [4.0, deck + 0.16, z + 0.42], WOOD * if k % 2 == 0 { 1.25 } else { 1.05 });
    }
    let s2 = s.moved(0.0, deck + 0.16, -0.9);
    kit.cube(s2, [-2.9, 0.0, -2.5], [2.9, 2.6, 2.2], STRAW * 1.15);
    for x in [-2.95, 2.75] {
        for z in [-2.55, 2.05] {
            kit.cube(s2, [x, 0.0, z], [x + 0.2, 2.7, z + 0.2], WOOD);
        }
    }
    // baie ouverte sur le large, rideaux, volets de couleur
    kit.cube(s2, [-1.3, 0.05, 2.18], [1.3, 2.2, 2.24], Vec3::new(0.05, 0.13, 0.16));
    kit.cube(s2, [-1.75, 0.05, 2.18], [-1.25, 2.25, 2.32], color);
    kit.cube(s2, [1.25, 0.05, 2.18], [1.75, 2.25, 2.32], color);
    for side in [-1.0_f32, 1.0] {
        let (a, b) = (2.88 * side, 2.96 * side);
        kit.cube(s2, [a.min(b), 0.9, -1.2], [a.max(b), 1.9, 0.6], Vec3::new(0.05, 0.13, 0.16));
        kit.cube(s2, [a.min(b * 1.01), 1.9, -1.3], [a.max(b * 1.01), 2.05, 0.7], color);
    }
    thatch(kit, s2.moved(0.0, 2.6, -0.1), 3.7, 3.3, 7);
    // terrasse : rambarde, échelle dans l'eau, transats
    for x in [-3.9, 3.8] {
        kit.cube(s, [x, deck + 0.85, 1.6], [x + 0.1, deck + 0.95, 4.8], WHITE);
        for z in [1.6, 3.2, 4.7] {
            kit.cube(s, [x, deck, z], [x + 0.1, deck + 0.95, z + 0.1], WHITE);
        }
    }
    for y in 0..6 {
        kit.cube(s, [-0.45, -0.9 + 0.4 * y as f32, 4.85], [0.45, -0.82 + 0.4 * y as f32, 5.0], WOOD * 1.3);
    }
    for x in [-2.6, 1.7] {
        kit.cube(s, [x, deck + 0.35, 2.3], [x + 0.7, deck + 0.47, 4.0], WHITE);
        kit.cube(s, [x, deck + 0.47, 2.0], [x + 0.7, deck + 1.0, 2.35], color);
    }
    torch(kit, s.moved(-3.7, deck - 0.6, 4.6), fires);
}

/// Un morceau de maillage par modèle qui bouge
pub(super) fn model(w: &mut Maker, build: impl FnOnce(&mut Kit)) -> Vec<Handle<Mesh>> {
    let mut kit = Kit::new(Vec2::new(0.0, 1000.0));
    build(&mut kit);
    kit.into_lit().map(|s| w.meshes.add(s.mesh())).collect()
}

fn moving(w: &mut Maker, meshes: &[Handle<Mesh>], size: f32, mover: &Mover) {
    let mat = w.mats.lit.clone();
    for m in meshes {
        w.part(m, &mat, Transform::from_scale(Vec3::splat(size)), Some(mover.clone()));
    }
}

/// Voilier à la coque claire et aux voiles de couleur (avant : -Z)
fn sailboat(kit: &mut Kit, color: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    for (z0, z1, r) in [(-3.6, -2.8, 0.35), (-2.8, -1.6, 0.75), (-1.6, 2.4, 1.05), (2.4, 3.1, 0.85)] {
        kit.cube(s, [-r, -0.5, z0], [r, 0.55, z1], WHITE);
        kit.cube(s, [-r - 0.04, 0.15, z0], [r + 0.04, 0.38, z1], color);
        kit.cube(s, [-r * 0.85, 0.55, z0], [r * 0.85, 0.62, z1], WOOD * 1.3);
    }
    kit.cube(s, [-0.6, 0.6, -0.9], [0.6, 1.05, 0.9], WHITE);
    kit.cube(s, [-0.07, 0.5, -0.8], [0.07, 8.2, -0.66], WOOD);
    kit.cube(s, [-0.05, 1.4, -0.7], [0.05, 1.52, 2.9], WOOD);
    // grand-voile et foc, en marches
    for k in 0..13 {
        let f = 1.0 - k as f32 / 13.0;
        let y = 1.55 + 0.5 * k as f32;
        kit.cube(s, [-0.03, y, -0.62], [0.03, y + 0.5, -0.62 + 3.4 * f], if k % 5 < 2 { color } else { WHITE });
        if k < 10 {
            let f = 1.0 - k as f32 / 10.0;
            kit.cube(s, [-0.03, y - 0.5, -0.95 - 2.4 * f], [0.03, y, -0.9], if k % 5 < 2 { WHITE } else { color });
        }
    }
    kit.cube(s, [-0.03, 8.2, -0.66], [0.03, 8.5, 0.1], CORAL);
}

/// Pirogue à balancier
fn canoe(kit: &mut Kit, color: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.cube(s, [-0.35, -0.2, -2.2], [0.35, 0.35, 2.2], color);
    kit.cube(s, [-0.22, 0.05, -2.9], [0.22, 0.6, -2.2], color);
    kit.cube(s, [-0.22, 0.05, 2.2], [0.22, 0.6, 2.9], color);
    kit.cube(s, [-0.37, 0.22, -2.2], [0.37, 0.3, 2.2], WHITE);
    kit.cube(s, [1.5, -0.15, -1.6], [1.75, 0.12, 1.6], WOOD * 1.3);
    for z in [-1.0, 1.0] {
        kit.cube(s, [0.0, 0.35, z - 0.05], [1.65, 0.43, z + 0.05], WOOD);
    }
}

fn dolphin(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let (back, belly) = (Vec3::new(0.10, 0.20, 0.30), Vec3::new(0.62, 0.70, 0.74));
    for (z0, z1, r, y) in [(-1.35, -0.95, 0.10, -0.06), (-0.95, -0.55, 0.26, 0.02), (-0.55, 0.45, 0.34, 0.0), (0.45, 0.95, 0.24, 0.02), (0.95, 1.35, 0.12, 0.05)] {
        kit.cube(s, [-r, y - 0.02, z0], [r, y + r, z1], back);
        kit.cube(s, [-r * 0.9, y - r, z0], [r * 0.9, y, z1], belly);
    }
    kit.cube(s, [-0.04, 0.3, -0.05], [0.04, 0.62, 0.28], back);
    kit.cube(s, [-0.45, 0.02, 1.3], [0.45, 0.10, 1.62], back);
    for x in [-0.5, 0.3] {
        kit.cube(s, [x, -0.16, -0.45], [x + 0.2, -0.10, -0.10], back);
    }
    for x in [-0.28, 0.24] {
        kit.cube(s, [x, 0.08, -0.82], [x + 0.04, 0.14, -0.74], DARK);
    }
}

fn turtle(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.cube(s, [-0.5, -0.1, -0.6], [0.5, 0.18, 0.6], Vec3::new(0.10, 0.20, 0.05));
    kit.cube(s, [-0.34, 0.18, -0.42], [0.34, 0.32, 0.42], Vec3::new(0.20, 0.17, 0.05));
    kit.cube(s, [-0.13, -0.05, -0.95], [0.13, 0.2, -0.6], Vec3::new(0.22, 0.36, 0.12));
    for (x, z) in [(-0.95, -0.45), (0.45, -0.45), (-0.8, 0.3), (0.45, 0.3)] {
        kit.cube(s, [x, -0.06, z], [x + 0.45, 0.02, z + 0.3], Vec3::new(0.22, 0.36, 0.12));
    }
}

fn seaplane(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.cube(s, [-0.65, -0.6, -2.6], [0.65, 0.75, 1.6], WHITE);
    kit.cube(s, [-0.45, -0.45, -3.3], [0.45, 0.45, -2.6], CORAL);
    kit.cube(s, [-0.4, -0.2, 1.6], [0.4, 0.6, 3.4], WHITE);
    kit.cube(s, [-0.22, 0.0, 3.4], [0.22, 0.5, 4.6], CORAL);
    kit.cube(s, [-0.67, -0.1, -2.6], [0.67, 0.12, 1.6], CORAL);
    kit.cube(s, [-0.58, 0.3, -2.0], [0.58, 1.0, 0.2], Vec3::new(0.06, 0.20, 0.26));
    kit.cube(s, [-6.0, 1.0, -1.5], [6.0, 1.18, 0.1], WHITE);
    for x in [-6.0, 5.0] {
        kit.cube(s, [x, 0.98, -1.52], [x + 1.0, 1.2, 0.12], CORAL);
    }
    kit.cube(s, [-1.9, 0.3, 3.9], [1.9, 0.42, 4.7], WHITE);
    kit.cube(s, [-0.07, 0.4, 3.8], [0.07, 2.0, 4.8], CORAL);
    for x in [-1.5, 1.2] {
        kit.cube(s, [x, -1.7, -3.2], [x + 0.34, -1.25, 1.8], WHITE);
        for z in [-1.6, 0.6] {
            kit.cube(s, [x + 0.1, -1.3, z], [x + 0.2, -0.4, z + 0.12], DARK);
        }
    }
}

pub(super) fn balloon(kit: &mut Kit, colors: [Vec3; 2]) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.ball(s, Vec3::new(4.6, 5.2, 4.6), 0.62, |p| {
        let slice = ((p.x.atan2(p.z) / TAU + 0.5) * 12.0) as i32;
        if p.y.abs() < 0.7 { WHITE } else { colors[(slice % 2) as usize] }
    });
    kit.cube(s, [-1.4, -6.0, -1.4], [1.4, -4.7, 1.4], colors[0]);
    for (x, z) in [(-0.7, -0.7), (0.65, -0.7), (-0.7, 0.65), (0.65, 0.65)] {
        kit.cube(s, [x, -8.2, z], [x + 0.06, -5.9, z + 0.06], DARK);
    }
    kit.cube(s, [-0.8, -9.2, -0.8], [0.8, -8.1, 0.8], WOOD);
    kit.cube(s, [-0.86, -8.25, -0.86], [0.86, -8.05, 0.86], STRAW);
}

fn gull() -> Mesh {
    let mut m = Shape::default();
    m.cube(Vec3::new(-0.10, -0.08, -0.42), Vec3::new(0.10, 0.10, 0.42), WHITE);
    m.cube(Vec3::new(-0.04, -0.02, -0.58), Vec3::new(0.04, 0.04, -0.42), SUNNY);
    for side in [-1.0_f32, 1.0] {
        // (l'aile monte vers le bout : l'écraser ou la retourner la fait battre)
        for (x0, x1, y0, y1, c) in [(0.08, 0.65, 0.0, 0.30, WHITE), (0.65, 1.20, 0.30, 0.36, Vec3::splat(0.55)), (1.20, 1.42, 0.36, 0.34, DARK)] {
            let (a, b) = (Vec3::new(x0 * side, y0, 0.0), Vec3::new(x1 * side, y1, 0.08));
            m.beam((a + b) * 0.5, (b - a) * 0.5, Vec3::Y * 0.02, Vec3::Z * (0.24 - x0 * 0.10), c);
        }
    }
    m.mesh()
}

// ───────────────────────────── La grande île ─────────────────────────────

/// Hauteur au-dessus de l'eau d'un point de la grande île (`q` : depuis son
/// milieu, axe x vers le circuit) ; la cascade descend le long de cet axe
fn island_height(q: Vec2) -> f32 {
    let edge = ISLAND * (0.88 + 0.20 * noise(q, 26.0, 240));
    let d = q.length() / edge;
    if d >= 1.0 {
        return -1.0;
    }
    if d > 0.80 {
        return 0.4 + (1.0 - d) * 5.0;
    }
    let slope = (1.0 - d / 0.80).powf(1.15) * 30.0;
    // deux pitons, comme à Bora-Bora
    let horn = |at: Vec2, r: f32, h: f32| h * (1.0 - q.distance(at) / r).max(0.0).powf(0.75);
    let peaks = horn(Vec2::new(-10.0, 9.0), 27.0, 46.0).max(horn(Vec2::new(-14.0, -16.0), 22.0, 33.0));
    1.4 + slope + peaks + (noise(q, 11.0, 241) - 0.4) * 9.0 * (1.0 - d)
}

fn island(w: &mut Maker, kit: &mut Kit, parts: &Parts) {
    const CELL: f32 = 3.0;
    const STEP: f32 = 1.5;
    let lay = w.lay.clone();
    let (c, level) = (island_center(&lay), LAGOON_LEVEL.get());
    let to = (middle(&lay).0 - c).normalize_or(Vec2::X);
    let world = |q: Vec2| c + to * q.x + to.perp() * q.y;
    let n = (ISLAND * 1.1 / CELL) as i32;
    let fall = |q: Vec2| q.y.abs() < 2.9 && q.x > 4.0 && q.x < ISLAND * 0.80;
    let at = |i: i32, j: i32| {
        let q = Vec2::new(i as f32, j as f32) * CELL;
        let h = island_height(q);
        // (le lit de la cascade : régulier, en grandes marches)
        let h = if fall(q) && h > 2.0 { ((h * 0.86) / 7.5).floor() * 7.5 + 0.8 } else { h };
        if h < 0.0 { -1.5 } else if h < 1.5 { h } else { (h / STEP).round() * STEP + if fall(q) { 0.0 } else { 1.1 * dice(i, j, 242) } }
    };
    let turn = Quat::from_rotation_y((-to.y).atan2(to.x));
    let mut drops = Vec::new();
    for j in -n..=n {
        for i in -n..=n {
            let h = at(i, j);
            if h < 0.0 {
                continue;
            }
            let q = Vec2::new(i as f32, j as f32) * CELL;
            let low = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|(a, b)| at(i + a, j + b)).fold(h, f32::min);
            let p = world(q);
            let s = Spot { at: Vec3::new(p.x, level, p.y), rot: turn };
            let k = 0.75 + 0.45 * dice(i, j, 243);
            let wet = fall(q) && h > 1.5;
            let color = if wet {
                Vec3::new(0.50, 0.80, 0.88)
            } else if h < 2.0 {
                SAND * (0.9 + 0.12 * k)
            } else if (h - low > 7.5 || h > 52.0) && dice(i, j, 244) < 0.75 {
                Vec3::new(0.20, 0.20, 0.17) * k
            } else {
                LEAF.lerp(Vec3::new(0.13, 0.36, 0.05), noise(q, 9.0, 245)) * k
            };
            let half = CELL * 0.5;
            kit.cube(s, [-half, (low - 1.6).max(-1.5), -half], [half, h, half], color);
            if wet && h - low > 3.0 {
                drops.push((s.p(half + 0.2, h, 0.0), h - low, i + j * 7));
            }
            if h < 2.0 && h > 0.7 && dice(i, j, 246) < 0.10 {
                palm(w, kit, parts, Spot { at: s.at + Vec3::Y * h, ..s }, 6.0 + 4.0 * dice(i, j, 247), i * 31 + j + 5000, false);
            }
        }
    }
    // la cascade : un rideau blanc, des gouttes qui tombent, un nuage d'embruns
    let mut m = Shape::default();
    m.cube(Vec3::new(-0.5, -0.9, -0.5), Vec3::new(0.5, 0.9, 0.5), Vec3::new(0.80, 0.93, 0.97));
    let drop = w.meshes.add(m.mesh());
    let mat = w.mats.lit.clone();
    for (from, tall, k) in drops {
        kit.cube(Spot { at: from, rot: turn }, [-0.3, -tall, -1.5], [0.1, 0.1, 1.5], Vec3::new(0.72, 0.90, 0.95));
        for e in 0..9 {
            let side = turn * Vec3::Z * ((dice(k, e, 250) - 0.5) * 3.0);
            let mover = Mover::Mote { from: from + side + turn * Vec3::X * 0.4, rise: -tall, sway: 0.25, speed: 0.55 + 0.3 * dice(k, e, 251), seed: dice(k, e, 252), size: 0.45 + 0.4 * dice(k, e, 253) };
            w.part(&drop, &mat, Transform::from_scale(Vec3::ZERO), Some(mover));
        }
        kit.aura(from + turn * Vec3::X * 1.5 - Vec3::Y * tall, 4.0, Vec3::new(0.7, 0.9, 1.0), 0.25);
    }
}

/// Îlot de sable, ses cocotiers et ses rochers
fn islet(w: &mut Maker, kit: &mut Kit, parts: &Parts, c: Vec2, r: f32, seed: i32) {
    const CELL: f32 = 1.25;
    let level = LAGOON_LEVEL.get();
    let n = (r / CELL).ceil() as i32 + 1;
    let height = |i: i32, j: i32| {
        let q = Vec2::new(i as f32, j as f32) * CELL;
        let d = q.length() / (r * (0.86 + 0.24 * noise(q + c, r * 0.6, 260)));
        if d < 1.0 { Some(((mound(r, d)) / 0.3).ceil() * 0.3) } else { None }
    };
    for j in -n..=n {
        for i in -n..=n {
            let Some(h) = height(i, j) else { continue };
            let q = Vec2::new(i as f32, j as f32) * CELL;
            let bush = q.length() < r * 0.62 && dice(i, j, seed + 261) < 0.35;
            let green = q.length() < r * 0.66;
            let s = Spot::new(Vec3::new(c.x + q.x, level, c.y + q.y), 0.0);
            let color = if green { Vec3::new(0.20, 0.42, 0.07) } else { SAND } * (0.88 + 0.2 * dice(i, j, 262));
            kit.cube(s, [-CELL * 0.5, -0.9, -CELL * 0.5], [CELL * 0.5, h, CELL * 0.5], color);
            if bush {
                let b = 0.35 + 0.3 * dice(i, j, 263);
                kit.cube(s, [-b, h, -b], [b, h + b * 1.7, b], LEAF * (0.8 + 0.6 * dice(i, j, 264)));
                if dice(i, j, 265) < 0.4 {
                    kit.cube(s, [-0.13, h + b * 1.7, -0.13], [0.13, h + b * 1.7 + 0.2, 0.13], VIVID[(i + j).rem_euclid(5) as usize]);
                }
            }
        }
    }
    for k in 0..(r * 0.55) as i32 {
        let p = Vec2::from_angle(dice(seed, k, 266) * TAU) * r * 0.70 * dice(seed, k, 267).sqrt();
        let y = level + mound(r, p.length() / r);
        palm(w, kit, parts, Spot::new(Vec3::new(c.x + p.x, y, c.y + p.y), 0.0), 5.5 + 4.5 * dice(seed, k, 268), seed * 17 + k, false);
    }
    for k in 0..3 {
        let p = Vec2::from_angle(dice(seed, k, 269) * TAU) * r * 0.98;
        rock(kit, Spot::new(Vec3::new(c.x + p.x, level, c.y + p.y), k as f32), 1.0 + 1.3 * dice(seed, k, 270), seed + k);
    }
}

// ───────────────────────────── Tout poser ─────────────────────────────

pub(crate) fn spawn(w: &mut Maker) {
    let lay = w.lay.clone();
    let (lo, hi) = lay.bounds;
    let (center, half) = middle(&lay);
    let level = LAGOON_LEVEL.get();
    let mats = w.mats.clone();
    let mut kit = Kit::new(center);
    let mut fires: Vec<Vec3> = Vec::new();
    let parts = Parts { crowns: (0..4).map(|k| w.meshes.add(crown(k, true))).collect(), far: (0..3).map(|k| w.meshes.add(crown(k, false))).collect() };

    // les îles
    island(w, &mut kit, &parts);
    for (k, (p, r)) in islands(&lay).into_iter().enumerate().skip(1) {
        islet(w, &mut kit, &parts, p, r, k as i32);
    }

    // le ponton et ses bungalows
    let (from, dir, long, out) = pier(&lay);
    let along = Quat::from_rotation_y(dir.x.atan2(dir.y));
    let walk = Spot { at: Vec3::new(from.x, level, from.y), rot: along };
    for k in 0..(long / 0.5) as i32 {
        let z = k as f32 * 0.5;
        kit.cube(walk, [-1.0, 1.5, z], [1.0, 1.64, z + 0.45], WOOD * if k % 2 == 0 { 1.25 } else { 1.05 });
        if k % 8 == 0 {
            for x in [-1.05, 0.9] {
                kit.cube(walk, [x, -4.0, z], [x + 0.16, 2.3, z + 0.16], WOOD * 0.7);
            }
        }
        if k % 32 == 16 {
            torch(&mut kit, walk.moved(-0.95, 1.0, z), &mut fires);
        }
    }
    let count = (long / 13.0) as i32;
    for k in 0..count {
        // (côté large et côté circuit à tour de rôle ; la baie tourne le dos au ponton)
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let p = from + dir * ((k as f32 + 0.5) * long / count as f32) + out * side * 6.0;
        let face = out * side;
        bungalow(&mut kit, Spot::new(Vec3::new(p.x, level, p.y), face.x.atan2(face.y)), VIVID[k as usize % 5], &mut fires);
    }

    // la plage, au bord de la piste
    let mut taken = colosseum::own_objects(&lay);
    let reach = LAGOON_BEACH.get();
    let mut spots = Vec::new();
    for k in 0..6000 {
        if spots.len() >= 190 {
            break;
        }
        let p = lo - reach + (hi - lo + 2.0 * reach) * Vec2::new(dice(k, 1, 280), dice(k, 2, 280));
        let (e, r) = (from_track(&lay, p), 1.9);
        let y = ground_height(Theme::Lagoon, &lay, p);
        if e < r + 1.4 || y < level + 0.22 || taken.iter().any(|(q, s)| q.distance(p) < r + s) {
            continue;
        }
        taken.push((p, r));
        spots.push(Vec3::new(p.x, y, p.y));
    }
    for (k, at) in spots.into_iter().enumerate() {
        let (k, n) = (k as i32, k);
        // (tourné vers la mer)
        let g = |d: Vec2| lay.edge_distance(at.xz() + d);
        let sea = Vec2::new(g(Vec2::X) - g(Vec2::NEG_X), g(Vec2::Y) - g(Vec2::NEG_Y)).normalize_or(Vec2::Y);
        let to_sea = Spot::new(at, sea.x.atan2(sea.y));
        let to_track = Spot::new(at, (-sea.x).atan2(-sea.y));
        let any = Spot::new(at, dice(k, 3, 281) * TAU);
        match n % 12 {
            0 | 2 | 4 | 7 | 9 => palm(w, &mut kit, &parts, any, 5.5 + 4.0 * dice(k, 4, 281), k, true),
            1 | 8 => parasol(&mut kit, to_sea, VIVID[n / 3 % 5]),
            3 => surfboards(&mut kit, to_track, k),
            5 => tiki(&mut kit, to_track, k),
            6 => torch(&mut kit, any, &mut fires),
            10 if n % 24 == 10 => bar(&mut kit, to_track),
            10 => {
                // pirogue tirée au sec
                let c = VIVID[n / 5 % 5];
                kit.cube(to_track, [-0.4, 0.0, -1.7], [0.4, 0.5, 1.7], c);
                kit.cube(to_track, [-0.3, 0.45, -1.5], [0.3, 0.52, 1.5], WOOD * 0.6);
                kit.cube(to_track, [-0.42, 0.36, -1.7], [0.42, 0.44, 1.7], WHITE);
            }
            _ => {
                // château de sable, ballon et étoile de mer
                kit.cube(any, [-0.6, -0.2, -0.6], [0.6, 0.35, 0.6], SAND * 0.9);
                for (x, z) in [(-0.6, -0.6), (0.3, -0.6), (-0.6, 0.3), (0.3, 0.3)] {
                    kit.cube(any, [x, 0.0, z], [x + 0.3, 0.65, z + 0.3], SAND * 0.95);
                }
                kit.cube(any, [-0.15, 0.3, -0.15], [0.15, 0.85, 0.15], SAND);
                kit.cube(any, [-0.02, 0.85, -0.02], [0.02, 1.2, 0.02], WOOD);
                kit.cube(any, [0.0, 1.02, -0.01], [0.24, 1.2, 0.01], CORAL);
                let c = VIVID[n % 5];
                kit.ball(any.moved(1.25, 0.28, 0.2), Vec3::splat(0.32), 0.08, |p| if p.x * p.z > 0.0 { c } else { WHITE });
            }
        }
    }

    // les flammes des torches
    let mut m = Shape::default();
    for (k, (r, h, c)) in [(0.16_f32, 0.35_f32, Vec3::new(1.5, 0.20, 0.01)), (0.11, 0.52, FIRE), (0.06, 0.68, Vec3::new(2.0, 1.3, 0.2))].into_iter().enumerate() {
        let q = Quat::from_rotation_y(k as f32 * 0.6);
        m.beam(Vec3::Y * h * 0.5, q * Vec3::X * r, Vec3::Y * h * 0.5, q * Vec3::Z * r, c);
    }
    let flame = w.meshes.add(m.mesh());
    for (k, at) in fires.iter().enumerate() {
        let spin = Mover::Spin { axis: Vec3::Y, base: Quat::from_rotation_y(k as f32), speed: 1.2 + dice(k as i32, 1, 282) };
        w.part(&flame, &mats.bright, Transform::from_translation(*at), Some(spin));
    }

    // les voiliers font le tour du circuit, dans les deux sens
    let boats = LAGOON_BOATS.get() as i32;
    for k in 0..boats {
        let hull = model(w, |kit| sailboat(kit, VIVID[k as usize % 5]));
        let lane = Vec2::splat(SAILING + if k % 2 == 0 { -4.5 } else { 4.5 });
        let speed = (3.2 + 1.6 * dice(k, 1, 290)) * if k % 2 == 0 { 1.0 } else { -1.0 };
        let round = 4.0 * (half.x + half.y) + 8.0 * SAILING;
        moving(w, &hull, 1.0, &Mover::Sail { lo: lo - lane, hi: hi + lane, y: level, start: (k as f32 + 0.4 * dice(k, 2, 290)) / boats as f32 * round, speed });
    }
    // au large du ponton et des plages : pirogues à l'ancre et tortues
    let canoes = [CORAL, SUNNY, AQUA].map(|c| model(w, |kit| canoe(kit, c)));
    for k in 0..8 {
        let p = from + dir * (long * dice(k, 1, 291)) + out * (14.0 + 5.0 * dice(k, 2, 291)) * if k % 2 == 0 { 1.0 } else { -0.95 };
        moving(w, &canoes[k as usize % 3], 1.0, &Mover::Float { from: Vec3::new(p.x, level, p.y), yaw: dice(k, 3, 291) * TAU, drift: 0.0, seed: dice(k, 4, 291) });
    }

    // au large de la plage, dans l'eau assez profonde
    let deep = |w: &Maker, count: usize, salt: i32| -> Vec<Vec2> {
        let mut free = Vec::new();
        w.free_spots(count * 4, 2.0, 24.0, salt, &mut free).into_iter().filter(|p| ground_height(Theme::Lagoon, &lay, *p) < level - 2.4).take(count).collect()
    };
    let shell = model(w, turtle);
    for (k, p) in deep(w, 9, 292).into_iter().enumerate() {
        let k = k as i32;
        moving(w, &shell, 1.0, &Mover::Float { from: Vec3::new(p.x, level - 0.12, p.y), yaw: 0.0, drift: 2.5, seed: dice(k, 1, 293) });
    }
    let body = model(w, dolphin);
    let mut m = Shape::default();
    m.cube(Vec3::splat(-0.5), Vec3::splat(0.5), Vec3::new(0.88, 0.97, 1.0));
    let splash = w.meshes.add(m.mesh());
    let pods = LAGOON_DOLPHINS.get() as i32;
    for (k, p) in deep(w, pods as usize, 294).into_iter().enumerate() {
        let k = k as i32;
        // (parallèle au bord : jamais vers la plage)
        let g = |d: Vec2| lay.edge_distance(p + d);
        let sea = Vec2::new(g(Vec2::X) - g(Vec2::NEG_X), g(Vec2::Y) - g(Vec2::NEG_Y)).normalize_or(Vec2::X);
        let dir = sea.perp();
        let every = 7.0 + 6.0 * dice(k, 1, 295);
        for n in 0..2 + k % 2 {
            const TIME: f32 = 1.25;
            let seed = dice(k, 2, 295) + n as f32 * 0.34 / every;
            let start = p + sea * (1.3 * n as f32) - dir * (2.8 + 0.9 * n as f32);
            let from = Vec3::new(start.x, level, start.y);
            let ahead = Vec3::new(dir.x, 0.0, dir.y);
            moving(w, &body, 1.25, &Mover::Leap { from, dir: ahead, length: 5.6, height: 2.3 + 0.5 * dice(k, n, 296), time: TIME, every, seed });
            // les gerbes, à la sortie puis au plongeon
            for e in 0..12 {
                let a = dice(k * 9 + n, e, 297) * TAU;
                let (at, late) = if e < 5 { (from + ahead * 0.5, 0.05) } else { (from + ahead * 5.2, TIME * 0.92) };
                let vel = Vec3::new(a.cos() * 1.3, 2.2 + 2.6 * dice(k, e, 298), a.sin() * 1.3);
                w.part(&splash, &mats.lit, Transform::from_scale(Vec3::ZERO), Some(Mover::Drop { from: at, vel, every, seed: seed - late / every, size: 0.14 + 0.16 * dice(n, e, 299) }));
            }
        }
    }

    // le ciel : mouettes, hydravion et montgolfières
    let bird = w.meshes.add(gull());
    for k in 0..LAGOON_BIRDS.get() as i32 {
        let flock = k / 5;
        let at = lo - 20.0 + (hi - lo + 40.0) * Vec2::new(dice(flock, 1, 300), dice(flock, 2, 300));
        let mover = Mover::Glide {
            center: at + Vec2::new(dice(k, 3, 300) - 0.5, dice(k, 4, 300) - 0.5) * 14.0,
            radius: 16.0 + 16.0 * dice(flock, 5, 300) + 4.0 * dice(k, 5, 300),
            y: 9.0 + 12.0 * dice(flock, 6, 300) + 3.0 * dice(k, 6, 300),
            start: dice(flock, 7, 300) + 0.05 * (k % 5) as f32,
            speed: (6.0 + 1.5 * dice(flock, 8, 300)) * if flock % 2 == 0 { 1.0 } else { -1.0 },
            flap: 1.0,
        };
        w.part(&bird, &mats.lit, Transform::from_scale(Vec3::splat(1.15)), Some(mover));
    }
    if LAGOON_PLANE.get() > 0.0 {
        let plane = model(w, seaplane);
        let mover = Mover::Glide { center, radius: half.length() + 62.0, y: 40.0, start: 0.1, speed: LAGOON_PLANE.get(), flap: 0.0 };
        let mut blade = Shape::default();
        blade.cube(Vec3::new(-1.35, -0.09, -0.04), Vec3::new(1.35, 0.09, 0.04), DARK);
        blade.cube(Vec3::new(-0.16, -0.16, -0.2), Vec3::new(0.16, 0.16, 0.1), SUNNY);
        let blade = w.meshes.add(blade.mesh());
        let hull = w.commands.spawn((Transform::default(), Visibility::default(), mover, SceneryEntity, CircuitEntity)).id();
        for m in &plane {
            let e = w.part(m, &mats.lit, Transform::default(), None);
            w.commands.entity(hull).add_child(e);
        }
        let e = w.part(&blade, &mats.lit, Transform::from_xyz(0.0, 0.0, -3.4), Some(Mover::Spin { axis: Vec3::Z, base: Quat::IDENTITY, speed: 3.7 }));
        w.commands.entity(hull).add_child(e);
    }
    for (k, colors) in [[CORAL, SUNNY], [AQUA, WHITE], [PINK, SUNNY]].into_iter().enumerate() {
        let k = k as i32;
        let bag = model(w, |kit| balloon(kit, colors));
        let a = (k as f32 + 0.6 * dice(k, 1, 301)) / 3.0 * TAU;
        let p = center + Vec2::from_angle(a) * (half + 85.0 + 40.0 * dice(k, 2, 301));
        moving(w, &bag, 1.0, &Mover::Float { from: Vec3::new(p.x, 34.0 + 16.0 * dice(k, 3, 301), p.y), yaw: a, drift: 9.0, seed: dice(k, 4, 301) });
    }
    kit.spawn(w);
}

// ───────────────────────────── La mer s'entend ─────────────────────────────

#[derive(Component)]
pub(crate) struct SeaNoise;

/// Vagues et mouettes : une boucle, présente seulement dans ce décor
pub(crate) fn sea_noise(
    mut commands: Commands,
    real: Res<Time<Real>>,
    asset_server: Res<AssetServer>,
    (settings, screen): (Res<Settings>, Res<State<AppState>>),
    noise: Query<(Entity, Option<&AudioSink>), With<SeaNoise>>,
    mut loud: Local<f32>,
) {
    let here = theme() == Theme::Lagoon;
    let target = if here && *screen.get() == AppState::Playing { 0.55 * LAGOON_SEA_VOLUME.get() } else { 0.0 };
    *loud += (target - *loud) * (1.0 - (-2.0 * real.delta_secs().min(0.05)).exp());
    if noise.is_empty() && here {
        commands.spawn((AudioPlayer::new(asset_server.load("sounds/vagues.ogg")), PlaybackSettings::LOOP.with_volume(Volume::new(0.0)), SeaNoise));
    }
    for (e, sink) in &noise {
        if !here && *loud < 0.01 {
            commands.entity(e).despawn_recursive();
        } else if let Some(s) = sink {
            s.set_volume(*loud * settings.sfx_gain());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Du sable sec au pied du muret, de l'eau plus loin, sur chaque circuit
    #[test]
    fn la_plage_entoure_la_piste() {
        let lay = TrackLayout::build(&CircuitData::base());
        let (lo, hi) = lay.bounds;
        let (mut dry, mut wet) = (0, 0);
        for k in 0..4000 {
            let p = lo - 24.0 + (hi - lo + 48.0) * Vec2::new(dice(k, 1, 1), dice(k, 2, 1));
            let e = from_track(&lay, p);
            let y = ground_height(Theme::Lagoon, &lay, p);
            if (2.2..3.4).contains(&e) {
                assert!(y > LAGOON_LEVEL.get(), "eau au pied du muret : {y} à {e} m");
                dry += 1;
            }
            if e > 23.0 {
                assert!(y < LAGOON_LEVEL.get() - 1.0, "sable au large : {y} à {e} m");
                wet += 1;
            }
        }
        assert!(dry > 10 && wet > 10);
    }

    #[test]
    fn les_ilots_laissent_passer_les_voiliers() {
        let lay = TrackLayout::build(&CircuitData::base());
        let all = islands(&lay);
        assert!(all.len() > 5 && all.len() <= ISLETS);
        for (p, r) in all {
            assert!(away(&lay, p) - r > SAILING + 8.0);
        }
    }
}

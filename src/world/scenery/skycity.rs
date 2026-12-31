//! La cité alien : le circuit est posé sur une plateforme volante, au-dessus
//! d'une mer de nuages animée (`assets/shaders/nuages.wgsl`). Autour : des îles
//! qui flottent avec leurs tours à disques, des soucoupes, des méduses et des
//! baleines du ciel, des hologrammes, des cristaux et de petits habitants.

use super::*;
use super::nature::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};

/// Dessous de la plateforme, caché par les nuages (m)
pub(crate) const FLOOR: f32 = -12.0;
/// Taille d'un carreau de plaques (m)
pub(crate) const PLATES: f32 = 16.0;
/// Couloirs des soucoupes, et première rangée d'îles (m du cadre)
const LANES: f32 = 27.0;
const ISLES: f32 = 44.0;

const HULL: Vec3 = Vec3::new(0.13, 0.095, 0.27);
const STEEL: Vec3 = Vec3::new(0.36, 0.34, 0.50);
const WHITE: Vec3 = Vec3::new(0.80, 0.78, 0.88);
const DARK: Vec3 = Vec3::new(0.030, 0.024, 0.060);
const ROCK: Vec3 = Vec3::new(0.19, 0.105, 0.30);
const MOSS: Vec3 = Vec3::new(0.030, 0.42, 0.36);
const BLUE: Vec3 = Vec3::new(0.055, 0.15, 0.52);
const SKIN: Vec3 = Vec3::new(0.16, 0.62, 0.16);
const GOLD: Vec3 = Vec3::new(0.86, 0.50, 0.06);
/// Néons
const CYAN: Vec3 = Vec3::new(0.10, 1.35, 1.30);
const ROSE: Vec3 = Vec3::new(1.55, 0.16, 0.85);
const AMBER: Vec3 = Vec3::new(1.55, 0.95, 0.12);
const LIME: Vec3 = Vec3::new(0.40, 1.45, 0.20);
const NEON: [Vec3; 4] = [CYAN, ROSE, AMBER, LIME];

// ───────────────────────────── La plateforme ─────────────────────────────

/// Le sol : une plateforme qui épouse la piste, puis le vide
pub(crate) fn ground(lay: &TrackLayout, p: Vec2, usual: f32) -> f32 {
    let e = lagoon::shore(lay, p);
    // (bords droits, en grands pans, comme une coque)
    let wide = if lay.data.sandbox { 2.6 } else { ALIEN_EDGE.get().max(4.0) * (0.85 + 0.30 * (noise(p, 26.0, 600) * 3.0).round() / 3.0) };
    let flat = usual.lerp(-0.12, soft_step((lagoon::from_track(lay, p) - 0.5) / 1.6));
    flat.lerp(FLOOR, soft_step((e - wide) / 3.5))
}

/// Des plaques de métal violet, leurs joints clairs et leurs rivets
pub(crate) fn plate(x: i32, y: i32, ring: &impl Fn(i32, i32, i32, i32) -> f32) -> Vec3 {
    let (i, j) = (x.div_euclid(64), y.div_euclid(64));
    let long = dice(i.rem_euclid(4), j.rem_euclid(4), 601) < 0.4;
    let (u, v) = (x.rem_euclid(64), y.rem_euclid(64));
    let v2 = if long { v.rem_euclid(32) } else { v };
    let tone = 0.80 + 0.32 * dice(i.rem_euclid(4), j.rem_euclid(4) * 2 + if long { v / 32 } else { 0 }, 602);
    let k = tone * (0.86 + 0.16 * ring(x, y, 16, 1) + 0.06 * dice(x, y, 603));
    let top = if long { 32 } else { 64 };
    if u < 2 || v2 < 2 {
        return Vec3::new(0.16, 0.12, 0.27);
    }
    if u == 2 || v2 == 2 {
        return Vec3::new(0.62, 0.55, 0.80);
    }
    let rivet = |a: i32, n: i32| a == 6 || a == 7 || a == n - 7 || a == n - 6;
    if rivet(u, 64) && rivet(v2, top) {
        return Vec3::new(0.66, 0.60, 0.82);
    }
    // une grille d'aération, un liseré turquoise de temps en temps
    let kind = dice(i.rem_euclid(4), j.rem_euclid(4), 604);
    if kind > 0.82 && (18..46).contains(&u) && (18..46).contains(&v) {
        return if v % 6 < 3 { Vec3::new(0.13, 0.10, 0.22) } else { Vec3::new(0.44, 0.38, 0.60) };
    }
    if kind < 0.16 && !long && (u == 12 || u == 51 || v == 12 || v == 51) && (12..52).contains(&u) && (12..52).contains(&v) {
        return Vec3::new(0.20, 0.72, 0.74);
    }
    Vec3::new(0.40, 0.335, 0.575) * k
}

// ───────────────────────────── La mer de nuages ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct Clouds {
    /// vitesse, lueur des éclairs, -, -
    params: Vec4,
    sun: Vec4,
    light: Vec4,
    dark: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct CloudMaterial {
    #[uniform(0)]
    clouds: Clouds,
}

impl Material for CloudMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/nuages.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/nuages.wgsl".into()
    }
}

/// Ce que les réglages changent en direct
fn live() -> Clouds {
    let color = |k: &crate::config::knobs::KC| k.col().to_linear().to_vec4();
    Clouds {
        params: Vec4::new(ALIEN_CLOUD_SPEED.get(), 1.0, 0.0, 0.0),
        sun: sun_transform().translation.normalize_or(Vec3::Y).extend(0.0),
        light: color(&ALIEN_CLOUD_LIGHT),
        dark: color(&ALIEN_CLOUD_DARK),
    }
}

pub(crate) fn update_clouds(mut mats: ResMut<Assets<CloudMaterial>>, mut last: Local<Option<Clouds>>) {
    let now = live();
    if last.replace(now) != Some(now) {
        for (_, m) in mats.iter_mut() {
            m.clouds = now;
        }
    }
}

/// Les nuages : une grille qui ondule autour de la plateforme (jamais dessous)
/// et de grands carreaux jusqu'à l'horizon
pub(crate) fn spawn_clouds(w: &mut Maker, lo: Vec2, hi: Vec2) {
    const SIZE: f32 = 2.0;
    let lay = w.lay.clone();
    let y = ALIEN_CLOUDS.get();
    let n = ((hi - lo) / SIZE).round().as_ivec2();
    let at = |i: i32, j: i32| lo + Vec2::new(i as f32, j as f32) * SIZE;
    let row = (n.x + 1) as usize;
    // hauteur des nuages au-dessus du sol de chaque coin
    let mut deep = Vec::with_capacity(row * (n.y + 1) as usize);
    for j in 0..=n.y {
        for i in 0..=n.x {
            let rim = i == 0 || j == 0 || i == n.x || j == n.y;
            let d = if rim { y - FLOOR } else { y - ground_height(Theme::Skycity, &lay, at(i, j)) };
            deep.push([d, if rim { 0.0 } else { 1.0 }]);
        }
    }
    let mut m = Shape::default();
    for j in 0..n.y {
        for i in 0..n.x {
            let k = (j as usize) * row + i as usize;
            let uv = [deep[k], deep[k + row], deep[k + row + 1], deep[k + 1]];
            // (sous la plateforme : rien à dessiner)
            if uv.iter().all(|v| v[0] < -2.2) {
                continue;
            }
            let q = [at(i, j), at(i, j + 1), at(i + 1, j + 1), at(i + 1, j)];
            m.face(q.map(|p| Vec3::new(p.x, y, p.y)), Vec3::Y, [Vec4::ONE; 4], uv);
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
    let mat = w.clouds.add(CloudMaterial { clouds: live() });
    w.commands.spawn((Mesh3d(w.meshes.add(m.mesh())), MeshMaterial3d(mat), Transform::default(), bevy::pbr::NotShadowCaster, bevy::pbr::NotShadowReceiver, SceneryEntity, CircuitEntity));
}

// ───────────────────────────── Les îles et leurs tours ─────────────────────────────

/// Un disque épais, octogonal (deux boîtes croisées et leurs diagonales)
fn disc(kit: &mut Kit, s: Spot, r: f32, y0: f32, y1: f32, color: Vec3, neon: bool) {
    let a = r * 0.414;
    let mut put = |t: Spot| {
        if neon { kit.light(t, [-r, y0, -a], [r, y1, a], color) } else { kit.cube(t, [-r, y0, -a], [r, y1, a], color) }
    };
    for q in 0..4 {
        put(s.tilted(Quat::from_rotation_y(q as f32 * PI / 4.0)));
    }
}

/// Des fenêtres allumées au hasard sur les quatre faces d'un fût carré
fn windows(kit: &mut Kit, s: Spot, r: f32, y0: f32, y1: f32, seed: i32) {
    let rows = ((y1 - y0) / 1.3) as i32;
    let cols = ((r * 2.0) / 0.95) as i32;
    for q in 0..4 {
        let t = s.tilted(Quat::from_rotation_y(q as f32 * FRAC_PI_2));
        for j in 0..rows {
            for i in 0..cols {
                let d = dice(i + 40 * q, j, seed);
                if d < 0.52 {
                    continue;
                }
                let (x, y) = (-r + 0.30 + 0.95 * i as f32, y0 + 0.4 + 1.3 * j as f32);
                let c = if d > 0.93 { ROSE * 0.8 } else if d > 0.80 { CYAN * 0.7 } else { Vec3::new(1.05, 0.80, 0.42) };
                kit.light(t, [x, y, r], [x + 0.42, y + 0.55, r + 0.06], c);
            }
        }
    }
}

/// Une tour : fût, disques empilés cerclés de néon, antenne
fn tower(kit: &mut Kit, s: Spot, r: f32, h: f32, seed: i32) {
    let neon = NEON[seed as usize % 3];
    let coat = [HULL * 1.5, STEEL * 0.8, BLUE * 0.75, Vec3::new(0.26, 0.10, 0.36)][(dice(seed, 1, 610) * 3.99) as usize];
    disc(kit, s, r * 1.35, -1.0, 1.2, STEEL, false);
    kit.cube(s, [-r, 0.0, -r], [r, h, r], coat);
    windows(kit, s, r, 1.4, h - 0.5, seed);
    for (x, z) in [(-1.0_f32, -1.0_f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        kit.cube(s, [x * r - 0.16, 0.0, z * r - 0.16], [x * r + 0.16, h, z * r + 0.16], STEEL);
    }
    let floors = 1 + (h / 11.0) as i32;
    for k in 0..floors {
        let y = h * (0.45 + 0.55 * (k + 1) as f32 / floors as f32);
        let wide = r * (2.5 - 0.5 * k as f32 / floors as f32) + 1.2 * dice(seed, k, 611);
        disc(kit, s, wide * 0.7, y - 1.1, y - 0.5, coat * 0.8, false);
        disc(kit, s, wide, y - 0.5, y + 0.35, STEEL * 0.9, false);
        disc(kit, s, wide + 0.08, y - 0.22, y + 0.06, neon, true);
        disc(kit, s, wide * 0.8, y + 0.35, y + 0.9, coat, false);
        kit.aura(s.p(0.0, y, 0.0), wide * 2.0, neon, 0.13);
    }
    // le dôme du haut
    kit.ball(s.moved(0.0, h + 0.7, 0.0), Vec3::new(r * 1.15, r * 1.0, r * 1.15), (r * 0.30).max(0.45), |p| if p.y > 0.0 { BLUE * 1.3 } else { STEEL });
    kit.cube(s, [-0.09, h, -0.09], [0.09, h + r + 4.5, 0.09], STEEL);
    kit.light(s, [-0.24, h + r + 4.3, -0.24], [0.24, h + r + 4.8, 0.24], ROSE);
}

/// Serre sphérique sur son socle
fn dome(kit: &mut Kit, s: Spot, r: f32, seed: i32) {
    disc(kit, s, r * 1.15, -0.6, 0.9, STEEL, false);
    disc(kit, s, r * 1.18, 0.35, 0.65, NEON[seed as usize % 4], true);
    kit.ball(s.moved(0.0, 0.8, 0.0), Vec3::new(r, r * 0.85, r), (r * 0.16).max(0.4), |p| {
        let rib = (p.x.atan2(p.z) / TAU * 8.0).rem_euclid(1.0) < 0.12;
        if rib { STEEL } else { BLUE * (0.9 + 0.8 * p.y.max(0.0) / r) }
    });
    windows(kit, s.moved(0.0, 0.8, 0.0), r * 0.90, 0.2, r * 0.45, seed + 3);
}

/// Arbre-champignon lumineux
fn mushroom(kit: &mut Kit, s: Spot, h: f32, seed: i32) {
    let c = [CYAN, ROSE, LIME][seed as usize % 3];
    let cap = [Vec3::new(0.03, 0.40, 0.44), Vec3::new(0.52, 0.06, 0.34), Vec3::new(0.16, 0.42, 0.08)][seed as usize % 3];
    let r = h * 0.42;
    kit.cube(s, [-h * 0.07, -0.4, -h * 0.07], [h * 0.07, h * 0.8, h * 0.07], WHITE * 0.8);
    for (k, f) in [1.0_f32, 0.86, 0.60, 0.30].into_iter().enumerate() {
        disc(kit, s, r * f, h * (0.74 + 0.10 * k as f32), h * (0.845 + 0.10 * k as f32), cap * (0.8 + 0.2 * k as f32), false);
    }
    disc(kit, s, r * 0.82, h * 0.70, h * 0.74, c, true);
    for k in 0..6 {
        let a = Vec2::from_angle(k as f32 * 1.05 + seed as f32) * r * 0.62;
        let q = h * 0.045;
        kit.light(s, [a.x - q, h * 0.845, a.y - q], [a.x + q, h * 0.96, a.y + q], c * 0.9);
    }
    kit.aura(s.p(0.0, h * 0.75, 0.0), r * 1.5, c, 0.16);
}

/// Grappe de cristaux lumineux
fn crystals(kit: &mut Kit, s: Spot, h: f32, seed: i32) {
    let c = NEON[(seed as usize) % 2];
    for k in 0..6 {
        let lean = Quat::from_rotation_y(k as f32 * 1.05 + dice(seed, k, 612)) * Quat::from_rotation_x(if k == 0 { 0.0 } else { 0.30 + 0.35 * dice(seed, k, 613) });
        let t = s.tilted(lean);
        let (r, tall) = (h * (0.07 + 0.05 * dice(seed, k, 614)), h * if k == 0 { 1.0 } else { 0.45 + 0.35 * dice(seed, k, 615) });
        kit.light(t, [-r, -0.4, -r], [r, tall * 0.8, r], c * 0.62);
        kit.light(t, [-r * 0.6, tall * 0.8, -r * 0.6], [r * 0.6, tall, r * 0.6], c);
        kit.light(t, [-r * 1.03, -0.4, r * 0.55], [-r * 0.55, tall * 0.8, r * 1.03], c * 1.15);
    }
    kit.aura(s.p(0.0, h * 0.4, 0.0), h * 1.1, c, 0.24);
}

/// Une île volante : dessus de mousse, dessous en pointe, `r` de rayon
fn island(kit: &mut Kit, s: Spot, r: f32, seed: i32) {
    let size = (r / 9.0).max(1.0);
    let n = (r / size).ceil() as i32 + 1;
    let deep = (r * 1.15 / size) as i32;
    kit.voxels(s, size, IVec3::new(-n, -deep, -n), IVec3::new(n, 0, n), |c| {
        let p = Vec2::new(c.x as f32, c.z as f32) * size;
        let k = -c.y as f32 / deep as f32;
        let shape = r * (1.0 - k).powf(0.62) * (0.82 + 0.30 * noise(p + s.at.xz(), r * 0.45, 616 + seed));
        (p.length() <= shape).then(|| {
            let bit = 0.82 + 0.36 * dice(c.x, c.y * 31 + c.z, 617);
            match c.y {
                0 => MOSS * bit,
                -1 => MOSS * 0.55 * bit,
                _ if dice(c.x, c.z * 17 + c.y, 618) > 0.975 => Vec3::new(0.10, 0.62, 0.66),
                y => ROCK * bit * if y.rem_euclid(4) == 0 { 0.72 } else { 1.0 },
            }
        })
    });
    // les réacteurs qui la portent
    let tip = -(deep as f32) * size;
    kit.light(s, [-0.9, tip - 1.2, -0.9], [0.9, tip, 0.9], CYAN);
    kit.aura(s.p(0.0, tip - 0.5, 0.0), r * 0.7, CYAN, 0.30);
}

/// Où flottent les îles : milieu (dessus) et rayon. La première est la grande
fn islands(f: (Vec2, Vec2), count: usize) -> Vec<(Vec3, f32)> {
    let (lo, hi) = (f.0 - 165.0, f.1 + 165.0);
    let mut out: Vec<(Vec3, f32)> = Vec::new();
    for k in 0..1500 {
        if out.len() >= count {
            break;
        }
        let r = if out.is_empty() { 27.0 } else { 7.0 + 14.0 * dice(k, 3, 620).powf(1.4) };
        let p = lo + (hi - lo) * Vec2::new(dice(k, 1, 620), dice(k, 2, 620));
        let d = beyond(f, p) - r;
        if d < ISLES || (out.is_empty() && d > ISLES + 25.0) || out.iter().any(|(q, s)| q.xz().distance(p) < r + s + 14.0) {
            continue;
        }
        // (les proches un peu plus bas que la piste : on voit leur dessus)
        let y = -2.5 + (d - ISLES) * 0.09 + 12.0 * (dice(k, 4, 620) - 0.35);
        out.push((Vec3::new(p.x, if out.is_empty() { -2.0 } else { y }, p.y), r));
    }
    out
}

// ───────────────────────────── Ce qui vole ─────────────────────────────

/// Soucoupe (avant : -Z), 3 m de large
fn saucer(kit: &mut Kit, coat: Vec3, neon: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    disc(kit, s, 0.95, -0.42, -0.20, coat * 0.6, false);
    disc(kit, s, 1.60, -0.20, 0.10, coat, false);
    disc(kit, s, 1.63, -0.09, 0.01, neon, true);
    disc(kit, s, 1.10, 0.10, 0.30, coat * 1.2, false);
    kit.ball(s.moved(0.0, 0.32, 0.0), Vec3::new(0.72, 0.62, 0.72), 0.17, |p| if p.z < -0.15 && p.y < 0.45 { Vec3::new(0.08, 0.34, 0.44) } else { BLUE * 1.5 });
    for k in 0..8 {
        let t = s.tilted(Quat::from_rotation_y(k as f32 * PI / 4.0 + 0.39));
        kit.light(t, [-0.11, -0.27, 1.05], [0.11, -0.17, 1.27], if k % 2 == 0 { AMBER } else { neon });
    }
    disc(kit, s, 0.45, -0.52, -0.42, neon, true);
    kit.glow.halo(Vec3::new(0.0, -0.55, 0.0), Vec3::X * 2.4, Vec3::Z * 2.4, neon, 0.35);
}

/// Un taxi volant tout simple
fn hovercar(kit: &mut Kit, coat: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.cube(s, [-0.75, -0.25, -1.7], [0.75, 0.20, 1.6], coat);
    kit.cube(s, [-0.60, 0.20, -0.8], [0.60, 0.68, 1.0], Vec3::new(0.05, 0.16, 0.26));
    kit.cube(s, [-0.55, 0.64, -0.5], [0.55, 0.74, 0.8], coat * 1.2);
    kit.cube(s, [-0.95, -0.1, 0.9], [0.95, 0.05, 1.7], coat * 0.7);
    kit.light(s, [-0.65, -0.05, -1.76], [-0.30, 0.12, -1.68], Vec3::new(1.5, 1.4, 1.1));
    kit.light(s, [0.30, -0.05, -1.76], [0.65, 0.12, -1.68], Vec3::new(1.5, 1.4, 1.1));
    kit.light(s, [-0.65, -0.05, 1.58], [0.65, 0.10, 1.66], ROSE);
    kit.light(s, [-0.5, -0.36, -1.2], [0.5, -0.26, 1.2], CYAN);
}

/// Méduse du ciel : cloche translucide et tentacules
fn jellyfish(kit: &mut Kit, neon: Vec3, coat: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    kit.voxels(s, 0.42, IVec3::new(-6, -1, -6), IVec3::new(6, 5, 6), |c| {
        let p = c.as_vec3() * 0.42;
        let d = (p / Vec3::new(2.4, 2.0, 2.4)).length();
        (d <= 1.0 && d > 0.72 && c.y >= 0).then(|| if (p.x.atan2(p.z) / TAU * 8.0).rem_euclid(1.0) < 0.3 { coat * 1.7 } else { coat })
    });
    disc(kit, s, 2.42, -0.30, -0.05, neon, true);
    for k in 0..10 {
        let a = k as f32 / 10.0 * TAU;
        let (r, long) = (if k % 2 == 0 { 1.8 } else { 1.0 }, if k % 2 == 0 { 3.4 } else { 4.8 });
        for j in 0..7 {
            let y = -0.3 - long * j as f32 / 7.0;
            let q = 0.13 * (1.0 - 0.10 * j as f32);
            let x = a.cos() * r * (1.0 - 0.05 * j as f32) + 0.16 * (j as f32 * 1.1 + a).sin();
            let z = a.sin() * r * (1.0 - 0.05 * j as f32) + 0.16 * (j as f32 * 1.3).cos();
            let (lo, hi) = ([x - q, y - long / 7.0, z - q], [x + q, y, z + q]);
            if j % 3 == 2 { kit.light(s, lo, hi, neon * 0.8) } else { kit.cube(s, lo, hi, coat * 1.3) }
        }
    }
    kit.glow.halo(Vec3::new(0.0, 0.4, 0.0), Vec3::X * 4.0, Vec3::Y * 3.4, neon, 0.12);
    kit.glow.halo(Vec3::new(0.0, 0.4, 0.0), Vec3::Z * 4.0, Vec3::Y * 3.4, neon, 0.12);
}

/// Baleine du ciel (avant : -Z), 15 m ; la queue bat à part
fn whale(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let (back, belly) = (Vec3::new(0.13, 0.12, 0.40), Vec3::new(0.62, 0.50, 0.74));
    kit.voxels(s, 0.62, IVec3::new(-5, -5, -13), IVec3::new(5, 5, 11), |c| {
        let p = c.as_vec3() * 0.62;
        let k = (p.z + 8.0) / 15.0;
        let r = 2.9 * (1.0 - (k * 1.75 - 0.72).powi(2)).max(0.0).sqrt() * (1.0 - 0.55 * k.max(0.0));
        let q = Vec2::new(p.x, p.y * 1.15).length();
        (q <= r && k > 0.0).then(|| {
            if p.y < -0.5 {
                if c.x % 2 == 0 { belly * 0.75 } else { belly }
            } else if dice(c.x, c.y * 13 + c.z, 621) > 0.93 {
                Vec3::new(0.16, 0.66, 0.76)
            } else {
                back
            }
        })
    });
    for a in [-1.0_f32, 1.0] {
        let fin = s.moved(2.2 * a, -0.9, -2.2).tilted(Quat::from_rotation_z(-0.35 * a) * Quat::from_rotation_y(-0.45 * a));
        let (x0, x1) = (0.0_f32, 3.6 * a);
        kit.cube(fin, [x0.min(x1), -0.18, -0.7], [x0.max(x1), 0.18, 0.9], back * 1.25);
        kit.light(s, [2.35 * a - 0.18, -0.1, -5.9], [2.35 * a + 0.18, 0.35, -5.45], AMBER);
        for k in 0..6 {
            let z = -4.2 + 1.5 * k as f32;
            kit.light(s, [2.72 * a - 0.35 - 0.12 * k as f32 * a, -0.2, z], [2.72 * a + 0.10 - 0.16 * k as f32 * a, 0.05, z + 0.55], CYAN);
        }
    }
}

fn fluke(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let back = Vec3::new(0.13, 0.12, 0.40);
    kit.cube(s, [-0.55, -0.40, -0.4], [0.55, 0.40, 2.2], back);
    for a in [-1.0_f32, 1.0] {
        let t = s.moved(0.0, 0.0, 1.9).tilted(Quat::from_rotation_y(-0.45 * a));
        let (x0, x1) = (0.0_f32, 3.2 * a);
        kit.cube(t, [x0.min(x1), -0.16, -0.2], [x0.max(x1), 0.16, 1.2], back * 1.25);
        kit.light(t, [(2.9 * a).min(3.25 * a), -0.17, 0.9], [(2.9 * a).max(3.25 * a), 0.17, 1.25], CYAN);
    }
}

/// Croiseur de la cité (avant : -Z), 34 m
fn cruiser(kit: &mut Kit) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    for (r, y0, y1, z0, z1, c) in [(3.4_f32, -1.6_f32, 0.6_f32, -14.0_f32, 14.0_f32, STEEL * 0.9), (2.2, -2.4, -1.6, -10.0, 11.0, HULL * 1.6), (2.6, 0.6, 1.5, -9.0, 12.0, HULL * 2.0), (1.6, 1.5, 3.1, 3.0, 10.0, STEEL), (1.9, 3.1, 3.7, 2.4, 9.0, HULL * 2.0), (2.2, -1.2, 0.3, -17.0, -13.0, STEEL * 1.1)] {
        kit.cube(s, [-r, y0, z0], [r, y1, z1], c);
    }
    for a in [-1.0_f32, 1.0] {
        let (x0, x1) = (3.3 * a, 6.8 * a);
        kit.cube(s, [x0.min(x1), -0.8, 4.0], [x0.max(x1), -0.3, 12.0], HULL * 2.0);
        kit.cube(s, [6.0 * a - 1.0, -1.5, 3.0], [6.0 * a + 1.0, 0.5, 13.0], STEEL);
        kit.light(s, [6.0 * a - 0.7, -1.2, 13.0], [6.0 * a + 0.7, 0.2, 13.25], CYAN);
        kit.glow.halo(Vec3::new(6.0 * a, -0.5, 13.6), Vec3::X * 3.0, Vec3::Y * 3.0, CYAN, 0.55);
        kit.light(s, [(3.4 * a).min(3.46 * a), -0.35, -13.5], [(3.4 * a).max(3.46 * a), -0.15, 13.5], ROSE);
        for k in 0..18 {
            if dice(k, a as i32, 622) > 0.3 {
                let z = -12.5 + 1.4 * k as f32;
                kit.light(s, [(3.4 * a).min(3.46 * a), 0.05, z], [(3.4 * a).max(3.46 * a), 0.38, z + 0.6], Vec3::new(1.1, 0.85, 0.45));
            }
        }
    }
    kit.light(s, [-1.4, 2.0, 2.94], [1.4, 2.7, 3.02], CYAN * 0.8);
}

/// Petit habitant à grosse tête, bras levés (1,3 m)
fn alien(kit: &mut Kit, skin: Vec3, suit: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    for x in [-0.17, 0.05] {
        kit.cube(s, [x, 0.0, -0.08], [x + 0.12, 0.36, 0.08], suit * 0.7);
    }
    kit.cube(s, [-0.19, 0.34, -0.12], [0.19, 0.72, 0.12], suit);
    kit.cube(s, [-0.30, 0.72, -0.24], [0.30, 1.18, 0.24], skin);
    kit.cube(s, [-0.22, 1.18, -0.18], [0.22, 1.28, 0.18], skin * 1.1);
    for x in [-0.22_f32, 0.06] {
        kit.cube(s, [x, 0.84, 0.22], [x + 0.17, 1.06, 0.27], DARK);
        kit.cube(s, [x + 0.03, 0.97, 0.26], [x + 0.08, 1.03, 0.285], WHITE);
    }
    for a in [-1.0_f32, 1.0] {
        kit.cube(s, [0.15 * a - 0.02, 1.26, -0.02], [0.15 * a + 0.02, 1.52, 0.02], skin);
        kit.light(s, [0.15 * a - 0.06, 1.48, -0.06], [0.15 * a + 0.06, 1.60, 0.06], AMBER);
        let arm = s.moved(0.20 * a, 0.64, 0.0).tilted(Quat::from_rotation_z(-0.6 * a));
        kit.cube(arm, [-0.05, 0.0, -0.05], [0.05, 0.44, 0.05], skin);
    }
}

/// Hologramme : un motif en pixels de lumière, qui tourne au-dessus du socle
fn hologram(kit: &mut Kit, kind: usize) {
    let rows: &[&str] = match kind % 4 {
        // coupe
        0 => &["#######", "#.###.#", "#.###.#", ".#####.", "...#...", "...#...", ".#####."],
        // petit envahisseur
        1 => &["..#.#..", ".#####.", "##.#.##", "#######", "#.###.#", "#.#.#.#", "..#.#.."],
        // voiture
        2 => &[".......", "..####.", ".#..#.#", "#######", "#######", ".#...#.", "......."],
        // éclair
        _ => &["...###.", "..###..", ".###...", "#####..", "..###..", ".##....", "#......"],
    };
    let c = NEON[kind % 4];
    let s = Spot::new(Vec3::ZERO, 0.0);
    for (j, row) in rows.iter().enumerate() {
        for (i, ch) in row.chars().enumerate() {
            if ch == '#' {
                let (x, y) = (-1.40 + 0.40 * i as f32, 1.20 - 0.40 * j as f32);
                kit.light(s, [x, y, -0.06], [x + 0.34, y + 0.34, 0.06], c);
            }
        }
    }
    kit.glow.halo(Vec3::ZERO, Vec3::X * 2.6, Vec3::Y * 2.4, c, 0.20);
}

// ───────────────────────────── Tout poser ─────────────────────────────

/// Places libres sur la plateforme, pour un objet de rayon `r`
fn deck_spots(lay: &TrackLayout, count: usize, r: f32, salt: i32, taken: &mut Vec<(Vec2, f32)>) -> Vec<Vec2> {
    let (lo, hi) = (lay.bounds.0 - 12.0, lay.bounds.1 + 12.0);
    let mut out = Vec::new();
    for k in 0..count as i32 * 60 {
        if out.len() >= count {
            break;
        }
        let p = lo + (hi - lo) * Vec2::new(dice(k, 1, salt), dice(k, 2, salt));
        if lagoon::from_track(lay, p) < r + 2.0 || taken.iter().any(|(q, s)| q.distance(p) < r + s) {
            continue;
        }
        let firm = |q: Vec2| ground_height(Theme::Skycity, lay, q) > -0.6;
        if !firm(p) || !(0..4).all(|a| firm(p + Vec2::from_angle(a as f32 * FRAC_PI_2) * r * 0.8)) {
            continue;
        }
        taken.push((p, r));
        out.push(p);
    }
    out
}

pub(crate) fn spawn(w: &mut Maker) {
    let lay = w.lay.clone();
    let (lo, hi) = lay.bounds;
    let center = (lo + hi) * 0.5;
    let f = frame(&lay);
    let light = light_scenery();
    let half = |n: usize| if light { n.div_ceil(2) } else { n };
    let many = |n: usize| crowd(&lay, n);
    let mut kit = Kit::new(center);
    let at = |p: Vec2| Vec3::new(p.x, ground_height(Theme::Skycity, &lay, p), p.y);
    let facing = |p: Vec2| (center - p).x.atan2((center - p).y);
    let mut taken = colosseum::own_objects(&lay);

    // les îles et leurs quartiers
    let isles = islands(f, half(ALIEN_ISLES.get()));
    for (k, (p, r)) in isles.iter().enumerate() {
        let i = k as i32;
        let s = Spot::new(*p, facing(p.xz()));
        island(&mut kit, s, *r, i);
        if k == 0 {
            // la capitale : une grande tour, sa cour de tours et de dômes
            tower(&mut kit, s, 3.6, 34.0, 0);
            for q in 0..7 {
                let a = q as f32 / 7.0 * TAU + 0.3;
                let t = s.moved(a.cos() * r * 0.60, 0.4, a.sin() * r * 0.60);
                if q % 3 == 2 { dome(&mut kit, t, 3.6, q) } else { tower(&mut kit, t, 1.7 + 0.7 * dice(q, 1, 630), 11.0 + 12.0 * dice(q, 2, 630), q + 1) }
            }
        } else {
            match k % 4 {
                0 | 2 => {
                    tower(&mut kit, s, r * 0.15 + 0.5, r * (1.0 + 0.6 * dice(i, 1, 631)), i);
                    dome(&mut kit, s.moved(r * 0.45, 0.3, r * 0.30), r * 0.20, i);
                }
                1 => dome(&mut kit, s, r * 0.38, i),
                _ => mushroom(&mut kit, s, r * 0.85, i),
            }
        }
        for n in 0..if light { 2 } else { 5 } {
            let a = dice(i, n, 632) * TAU;
            let t = s.moved(a.cos() * r * 0.70, 0.3, a.sin() * r * 0.70);
            if n % 2 == 0 { mushroom(&mut kit, t, 2.0 + 2.2 * dice(i, n, 633), i + n) } else { crystals(&mut kit, t, 1.6 + 1.6 * dice(i, n, 634), i + n) }
        }
    }
    // des ponts de lumière entre l'île principale et ses voisines
    if let Some((first, rest)) = isles.split_first() {
        let mut near: Vec<_> = rest.iter().collect();
        near.sort_by(|a, b| a.0.distance(first.0).total_cmp(&b.0.distance(first.0)));
        for (p, r) in near.into_iter().take(3) {
            let to = (*p - first.0).normalize_or(Vec3::X);
            let (a, b) = (first.0 + to * first.1 * 0.80, *p - to * *r * 0.80);
            let side = to.cross(Vec3::Y).normalize_or(Vec3::Z);
            let half = (b - a) * 0.5;
            let up = side.cross(to);
            kit.at(a).beam((a + b) * 0.5 + up * 0.55, side * 1.1, up * 0.10, half, STEEL);
            for e in [-1.1, 1.1] {
                kit.bright.beam((a + b) * 0.5 + up * 0.72 + side * e, side * 0.09, up * 0.09, half, CYAN);
            }
        }
    }

    // sur la plateforme
    let mut signs = Vec::new();
    for (k, p) in deck_spots(&lay, many(60), 1.25, 640, &mut taken).into_iter().enumerate() {
        let i = k as i32;
        let s = Spot::new(at(p), facing(p));
        match k % 8 {
            0 | 3 => crystals(&mut kit, s, 1.5 + 1.5 * dice(i, 1, 641), i),
            1 | 5 | 6 => mushroom(&mut kit, s, 2.0 + 2.2 * dice(i, 2, 641), i),
            2 => {
                disc(&mut kit, s, 0.95, -0.2, 0.35, STEEL, false);
                disc(&mut kit, s, 0.97, 0.12, 0.24, NEON[k / 8 % 4], true);
                signs.push((s.p(0.0, 2.6, 0.0), k / 8));
            }
            4 => {
                // générateur : une bille qui flotte entre deux griffes
                disc(&mut kit, s, 1.0, -0.2, 0.5, HULL * 2.0, false);
                for a in 0..3 {
                    let t = s.tilted(Quat::from_rotation_y(a as f32 * TAU / 3.0));
                    kit.cube(t, [-0.12, 0.4, 0.70], [0.12, 1.9, 0.95], STEEL);
                    kit.cube(t, [-0.12, 1.8, 0.35], [0.12, 2.05, 0.95], STEEL);
                }
                kit.light(s, [-0.32, 1.0, -0.32], [0.32, 1.64, 0.32], NEON[k / 8 % 3]);
                kit.aura(s.p(0.0, 1.3, 0.0), 2.2, NEON[k / 8 % 3], 0.35);
            }
            _ => {
                // caisses et tonneau
                kit.cube(s, [-0.8, -0.1, -0.5], [0.2, 0.9, 0.5], HULL * 2.2);
                kit.light(s, [-0.82, 0.35, -0.52], [0.22, 0.45, 0.52], AMBER * 0.8);
                kit.cube(s, [0.35, -0.1, -0.35], [1.0, 0.7, 0.35], STEEL);
                kit.cube(s, [-0.65, 0.9, -0.35], [-0.05, 1.45, 0.3], BLUE);
            }
        }
    }
    let shapes: Vec<Model> = (0..4).map(|k| Model::new(w, |kit| hologram(kit, k))).collect();
    for (p, k) in signs {
        shapes[k % 4].put(w, Transform::from_translation(p), Some(Mover::Spin { axis: Vec3::Y, base: Quat::IDENTITY, speed: 0.12 }), false);
    }
    let crowd: Vec<Model> = [(SKIN, STEEL), (Vec3::new(0.50, 0.20, 0.62), GOLD), (Vec3::new(0.10, 0.46, 0.62), Vec3::new(0.62, 0.08, 0.20)), (Vec3::new(0.62, 0.52, 0.12), BLUE)].into_iter().map(|(a, b)| Model::new(w, |kit| alien(kit, a, b))).collect();
    for (k, p) in deck_spots(&lay, many(ALIEN_PEOPLE.get()), 0.6, 642, &mut taken).into_iter().enumerate() {
        let i = k as i32;
        let hop = Mover::Hop { from: at(p), height: 0.45, every: 0.55 + 0.4 * dice(i, 1, 643), seed: dice(i, 2, 643) };
        crowd[k % 4].put(w, Transform::from_translation(at(p)).with_rotation(Quat::from_rotation_y(facing(p))).with_scale(Vec3::splat(1.25)), Some(hop), true);
    }

    // la circulation : trois couloirs à des hauteurs différentes
    let looks = [(STEEL, CYAN), (Vec3::new(0.46, 0.08, 0.36), ROSE), (Vec3::new(0.05, 0.30, 0.34), AMBER)];
    let discs: Vec<Model> = looks.into_iter().map(|(a, b)| Model::new(w, |kit| saucer(kit, a, b))).collect();
    let taxis: Vec<Model> = [GOLD, WHITE, Vec3::new(0.60, 0.06, 0.14)].into_iter().map(|c| Model::new(w, |kit| hovercar(kit, c))).collect();
    let around = |a: Vec2, b: Vec2| 2.0 * (b.x - a.x + b.y - a.y);
    for k in 0..half(ALIEN_SAUCERS.get()) {
        let i = k as i32;
        let lane = k % 3;
        let out = LANES + 5.5 * lane as f32;
        let (a, b) = (f.0 - out, f.1 + out);
        let speed = [11.0, -15.0, 8.0][lane];
        let y = [1.6, 5.4, -1.2][lane] + 1.2 * dice(i, 1, 650);
        let start = around(a, b) * (k as f32 + 0.7 * dice(i, 2, 650)) / half(ALIEN_SAUCERS.get()) as f32;
        let model = if dice(i, 3, 650) < 0.55 { &discs[k % 3] } else { &taxis[k / 3 % 3] };
        model.put(w, Transform::from_xyz(0.0, y, 0.0).with_scale(Vec3::splat(1.15)), Some(Mover::Loop { lo: a, hi: b, start, speed }), false);
    }
    // deux grandes soucoupes qui tournent, un croiseur
    for k in 0..2 {
        let p = center + Vec2::from_angle(1.0 + 2.9 * k as f32) * ((f.1 - f.0) * 0.5 + 75.0);
        let from = Vec3::new(p.x, 27.0 + 7.0 * k as f32, p.y);
        discs[k].put(w, Transform::from_scale(Vec3::splat(6.0)), Some(Mover::Float { from, yaw: 0.0, drift: 9.0, seed: 0.37 * k as f32 }), false);
    }
    let ship = Model::new(w, cruiser);
    let out = Vec2::splat(120.0);
    ship.put(w, Transform::from_xyz(0.0, 24.0, 0.0), Some(Mover::Loop { lo: f.0 - out, hi: f.1 + out, start: 40.0, speed: 6.0 }), false);

    // la faune du ciel
    let jellies = [Model::new(w, |kit| jellyfish(kit, ROSE, Vec3::new(0.46, 0.12, 0.42))), Model::new(w, |kit| jellyfish(kit, CYAN, Vec3::new(0.07, 0.30, 0.46)))];
    let count = half(ALIEN_JELLYFISH.get());
    for k in 0..count {
        let i = k as i32;
        let p = center + Vec2::from_angle((k as f32 + 0.6 * dice(i, 1, 660)) / count as f32 * TAU) * ((f.1 - f.0) * 0.5 + 24.0 + 26.0 * dice(i, 2, 660));
        let mover = Mover::Pulse { from: Vec3::new(p.x, 6.0 + 9.0 * dice(i, 3, 660), p.y), drift: 4.0, every: 2.6 + 1.5 * dice(i, 4, 660), seed: dice(i, 5, 660), size: 0.9 + 0.7 * dice(i, 6, 660) };
        jellies[k % 2].put(w, Transform::default(), Some(mover), false);
    }
    let (body, tail) = (Model::new(w, whale), Model::new(w, fluke));
    for k in 0..ALIEN_WHALES.get() as i32 {
        let radius = (f.1 - f.0).max_element() * 0.5 + 52.0 + 17.0 * k as f32;
        let speed = 5.0 * if k % 2 == 0 { 1.0 } else { -1.0 };
        let e = body.put(w, Transform::from_scale(Vec3::splat(1.0 + 0.35 * dice(k, 1, 661))), Some(Mover::Glide { center, radius, y: 13.0 + 6.0 * k as f32, start: 0.33 * k as f32 + 0.1, speed, flap: 0.0 }), false);
        tail.hang(w, e, Transform::from_xyz(0.0, 0.0, 6.4), Some(Mover::Stride { angle: 0.32, speed: 0.28, phase: k as f32 }), false);
    }
    // des spores lumineuses, de petits nuages et des étoiles filantes
    let spores: Vec<Model> = [CYAN, ROSE].into_iter().map(|c| Model::new(w, |kit| kit.bright.cube(Vec3::splat(-0.5), Vec3::splat(0.5), c))).collect();
    for k in 0..if light { 30 } else { 90 } {
        let p = lo - 12.0 + (hi - lo + 24.0) * Vec2::new(dice(k, 1, 662), dice(k, 2, 662));
        if lay.edge_distance(p) < 1.5 {
            continue;
        }
        let mover = Mover::Mote { from: at(p).max(Vec3::splat(-4.0).with_x(p.x).with_z(p.y)), rise: 9.0, sway: 1.4, speed: 0.05 + 0.05 * dice(k, 3, 662), seed: dice(k, 4, 662), size: 0.11 };
        spores[k as usize % 2].put(w, Transform::from_scale(Vec3::ZERO), Some(mover), false);
    }
    let puffs: Vec<Model> = (0..3)
        .map(|k| {
            Model::plain(w, |kit| {
                let (top, low) = (ALIEN_CLOUD_LIGHT.col().to_linear().to_vec3(), ALIEN_CLOUD_DARK.col().to_linear().to_vec3());
                let s = Spot::new(Vec3::ZERO, 0.0);
                for n in 0..4 {
                    let r = 2.4 + 2.2 * dice(k, n, 663);
                    kit.ball(s.moved(-6.0 + 4.0 * n as f32, r * 0.35, 2.0 * dice(k, n, 664)), Vec3::new(r * 1.2, r * 0.75, r), 0.9, |p| low.lerp(top * 1.12, ((0.80 + p.y / r * 0.60 + 0.12 * (p.x + p.z) / r) * 6.0).round().clamp(0.0, 6.0) / 6.0));
                }
            })
        })
        .collect();
    for k in 0..if light { 10 } else { 26 } {
        let p = center + Vec2::from_angle(dice(k, 1, 665) * TAU) * ((f.1 - f.0) * 0.5 + 34.0 + 110.0 * dice(k, 2, 665));
        let from = Vec3::new(p.x, ALIEN_CLOUDS.get() + 0.4 + 5.0 * dice(k, 3, 665).powi(2), p.y);
        puffs[k as usize % 3].put(w, Transform::from_scale(Vec3::splat(0.8 + 1.0 * dice(k, 4, 665))), Some(Mover::Float { from, yaw: dice(k, 5, 665) * TAU, drift: 7.0, seed: dice(k, 6, 665) }), false);
    }
    let star = Model::new(w, |kit| {
        kit.bright.beam(Vec3::ZERO, Vec3::X * 0.8, Vec3::Y * 0.8, Vec3::Z * 1.6, Vec3::new(1.6, 1.6, 1.4));
        for k in 0..6 {
            let r = 0.65 - 0.10 * k as f32;
            kit.bright.beam(Vec3::Z * (3.5 + 5.0 * k as f32), Vec3::X * r, Vec3::Y * r, Vec3::Z * 2.6, CYAN.lerp(ROSE, k as f32 / 5.0) * (1.0 - 0.14 * k as f32));
        }
    });
    for k in 0..4 {
        star.put(w, Transform::from_scale(Vec3::ZERO), Some(Mover::Meteor { center, every: 6.5 + 2.3 * k as f32, seed: 670 + k }), false);
    }

    // pylônes de néon, qui éclairent la piste
    track_lamps(&mut kit, &lay, ALIEN_LAMPS.get() as usize, 3000.0, 32.0, |kit, s, k| {
        let c = NEON[k / 2 % 3];
        disc(kit, s, 0.55, 0.0, 0.55, STEEL, false);
        kit.cube(s, [-0.16, 0.4, -0.16], [0.16, 4.2, 0.16], HULL * 2.0);
        let t = s.moved(0.0, 4.1, 0.0).tilted(Quat::from_rotation_x(0.75));
        kit.cube(t, [-0.14, 0.0, -0.14], [0.14, 1.5, 0.14], HULL * 2.0);
        for x in [-0.20, 0.16] {
            kit.light(s, [x, 0.7, -0.05], [x + 0.04, 4.0, 0.05], c);
        }
        let head = s.p(0.0, 5.1, 1.25);
        let h = Spot { at: head, rot: s.rot };
        disc(kit, h, 0.52, 0.0, 0.16, STEEL, false);
        disc(kit, h, 0.42, -0.12, 0.0, c, true);
        kit.aura(head, 2.2, c, 0.36);
        (head - Vec3::Y * 0.6, (c / c.max_element()).lerp(Vec3::ONE, 0.18))
    });
    kit.spawn(w);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// La plateforme porte le muret partout, et les îles restent au large
    #[test]
    fn la_plateforme_entoure_la_piste() {
        for (id, _) in list_circuits() {
            let Ok(data) = load_circuit(&id) else { continue };
            if data.planet {
                continue;
            }
            let lay = TrackLayout::build(&data);
            let f = frame(&lay);
            let mut void = 0;
            for k in 0..4000 {
                let p = lay.bounds.0 - 40.0 + (lay.bounds.1 - lay.bounds.0 + 80.0) * Vec2::new(dice(k, 1, 1), dice(k, 2, 1));
                let (e, h) = (lagoon::from_track(&lay, p), ground_height(Theme::Skycity, &lay, p));
                if e > 1.5 && e < 3.0 {
                    assert!(h > -1.2, "{id} : un trou au pied du muret ({h} m)");
                }
                void += (h < FLOOR + 0.1) as u32;
            }
            assert!(void > 200, "{id} : la plateforme ne flotte pas");
            for (p, r) in islands(f, 40) {
                assert!(lay.edge_distance(p.xz()) > r + 25.0, "{id} : île trop près");
            }
        }
    }
}

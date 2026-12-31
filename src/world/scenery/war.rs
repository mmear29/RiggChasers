//! Le champ de bataille (ciel « Post-apocalyptique ») : une ville en ruine où
//! des hélicoptères affrontent des chars. Feux, fumées et drapeaux sont dans
//! `assets/shaders/guerre.wgsl`.
//!
//! La bataille n'est qu'un spectacle : elle reste à l'écart de la piste, ne
//! touche aucune voiture, et chacun voit la sienne (rien en réseau).

use super::lagoon::{from_track, middle, model, shore};
use super::*;
use bevy::render::render_resource::{AsBindGroup, ShaderRef, ShaderType};

/// Files des chars proches, et premier rang des immeubles (m au-delà du circuit)
const LANES: [f32; 2] = [25.0, 41.0];
const CITY: f32 = 60.0;
/// Aucune explosion plus près que ça des murets (m)
pub(super) const SAFE: f32 = 15.0;

pub(super) const CONCRETE: Vec3 = Vec3::new(0.235, 0.205, 0.165);
pub(super) const PALE: Vec3 = Vec3::new(0.34, 0.30, 0.235);
pub(super) const SOOT: Vec3 = Vec3::new(0.030, 0.027, 0.026);
const RUST: Vec3 = Vec3::new(0.27, 0.075, 0.024);
pub(super) const STEEL: Vec3 = Vec3::new(0.075, 0.078, 0.082);
pub(super) const OLIVE: Vec3 = Vec3::new(0.095, 0.105, 0.045);
pub(super) const DESERT: Vec3 = Vec3::new(0.34, 0.225, 0.105);
pub(super) const SACK: Vec3 = Vec3::new(0.36, 0.27, 0.15);
const FLAME: Vec3 = Vec3::new(1.0, 0.42, 0.11);

// ───────────────────────────── Feux et fumées ─────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
pub(crate) struct War {
    params: Vec4,
    sun: Vec4,
    haze: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct WarMaterial {
    #[uniform(0)]
    war: War,
}

impl Material for WarMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/guerre.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/guerre.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

/// D'où vient le vent : les fumées penchent toutes du même côté
fn wind() -> Vec2 {
    let sun = sun_transform().translation.xz().normalize_or(Vec2::X);
    (sun.perp() - sun * 0.35).normalize()
}

fn live() -> War {
    let w = wind() * WAR_WIND.get();
    War {
        params: Vec4::new(w.x, w.y, WAR_FIRE_GLOW.get(), WAR_SMOKE.get()),
        sun: sun_transform().translation.normalize_or(Vec3::Y).extend(WAR_HAZE.get()),
        haze: WAR_HAZE_COLOR.col().to_linear().to_vec4(),
    }
}

pub(crate) fn update_war_material(mut mats: ResMut<Assets<WarMaterial>>, mut last: Local<Option<War>>) {
    if theme() != Theme::War {
        return;
    }
    let now = live();
    if last.replace(now) != Some(now) {
        for (_, m) in mats.iter_mut() {
            m.war = now;
        }
    }
}

/// La brume, qui donne sa profondeur à l'image : poussière dorée du champ de
/// bataille, air bleuté de la vallée, or du Far West, mauve de la cité
pub(crate) fn war_haze(
    mut commands: Commands,
    cams: Query<(Entity, Has<DistanceFog>, &GlobalTransform), (With<Camera3d>, Without<booth::ThumbCamera>)>,
    loading: Res<crate::ui::loading::Loading>,
    (screen, ret, blast): (Res<State<AppState>>, Res<SettingsReturn>, Res<war_sky::SkyBlast>),
    (mut seen, mut last, mut high): (Local<Option<(u64, Theme)>>, Local<f32>, Local<bool>),
) {
    // (portée, couleur, lueur du côté du soleil)
    let (far, air, glow) = match theme() {
        Theme::War => (WAR_HAZE.get(), WAR_HAZE_COLOR.col(), Color::srgba(1.0, 0.72, 0.38, 0.30)),
        Theme::Meadow => (MEADOW_HAZE.get(), MEADOW_HAZE_COLOR.col(), Color::srgba(1.0, 0.98, 0.90, 0.10)),
        Theme::West => (WEST_HAZE.get(), WEST_HAZE_COLOR.col(), Color::srgba(1.0, 0.70, 0.34, 0.45)),
        Theme::Skycity => (ALIEN_HAZE.get(), ALIEN_HAZE_COLOR.col(), Color::srgba(1.0, 0.70, 0.80, 0.20)),
        _ => (0.0, Color::WHITE, Color::WHITE),
    };
    let wanted = far > 0.0 && in_match(screen.get(), &ret);
    // (l'explosion géante illumine toute la poussière)
    let flash = blast.flash() * 0.55;
    let now = Some((knobs_generation(), theme()));
    let fresh = std::mem::replace(&mut *seen, now) != now || (std::mem::replace(&mut *last, flash) - flash).abs() > 0.0005;
    let color = air.mix(&Color::srgb(1.0, 0.72, 0.40), flash);
    // (départ : vue du ciel, la brume s'écarte pour montrer le circuit)
    let descent = loading.descent().is_some();
    let fresh = fresh || descent || std::mem::replace(&mut *high, descent) != descent;
    for (e, has, tf) in &cams {
        let reach = if descent { far.max(tf.translation().y * 8.0) } else { far };
        if !wanted {
            if has {
                commands.entity(e).remove::<DistanceFog>();
            }
        } else if !has || fresh {
            commands.entity(e).insert(DistanceFog {
                color,
                directional_light_color: glow,
                directional_light_exponent: 9.0,
                // (la même courbe que dans guerre.wgsl)
                falloff: FogFalloff::ExponentialSquared { density: 1.732 / reach },
            });
        }
    }
}

/// Une image de feu (0) ou de fumée (1), posée à l'origine
fn sheet(kind: f32, seed: f32, wide: f32, high: f32) -> Mesh {
    let mut m = Shape::default();
    let c = Vec4::new(kind, seed, wide, high);
    let (w, h) = (wide * 0.5, high);
    m.face([Vec3::new(-w, 0.0, 0.0), Vec3::new(w, 0.0, 0.0), Vec3::new(w, h, 0.0), Vec3::new(-w, h, 0.0)], Vec3::Z, [c; 4], [[-1.0, 0.0], [1.0, 0.0], [1.0, 1.0], [-1.0, 1.0]]);
    // (assez de bandes pour que la fumée se courbe)
    if kind == 1.0 {
        m = Shape::default();
        const N: usize = 10;
        for k in 0..N {
            let (a, b) = (k as f32 / N as f32, (k + 1) as f32 / N as f32);
            m.face([Vec3::new(-w, h * a, 0.0), Vec3::new(w, h * a, 0.0), Vec3::new(w, h * b, 0.0), Vec3::new(-w, h * b, 0.0)], Vec3::Z, [c; 4], [[-1.0, a], [1.0, a], [1.0, b], [-1.0, b]]);
        }
    }
    m.mesh()
}

/// Une étoffe, hampe en x = 0
fn cloth(seed: f32, wide: f32, high: f32) -> Mesh {
    let mut m = Shape::default();
    const N: usize = 14;
    for k in 0..N {
        let (a, b) = (k as f32 / N as f32, (k + 1) as f32 / N as f32);
        let q = [(a, 0.0), (b, 0.0), (b, 1.0), (a, 1.0)];
        for n in [Vec3::Z, Vec3::NEG_Z] {
            m.face(q.map(|(x, y)| Vec3::new(x * wide, y * high, 0.0)), n, [Vec4::new(2.0, seed, wide, high); 4], q.map(|(x, y)| [x * 2.0 - 1.0, y]));
        }
    }
    m.mesh()
}

struct Fires {
    mat: Handle<WarMaterial>,
    /// Places des petits feux qui éclairent la piste
    near: Vec<Vec3>,
}

impl Fires {
    fn put(&mut self, w: &mut Maker, mesh: Mesh, at: Vec3) -> Entity {
        let mesh = w.meshes.add(mesh);
        self.put_shared(w, mesh, Transform::from_translation(at))
    }
    fn put_shared(&mut self, w: &mut Maker, mesh: Handle<Mesh>, tf: Transform) -> Entity {
        let e = (Mesh3d(mesh), MeshMaterial3d(self.mat.clone()), tf, bevy::pbr::NotShadowCaster, bevy::pbr::NotShadowReceiver, bevy::render::view::NoFrustumCulling);
        w.commands.spawn((e, SceneryEntity, CircuitEntity)).id()
    }
    /// Un feu ou une fumée fixe : pas dessiné hors de la vue (le shader le
    /// tourne et le vent le couche, d'où une boîte large)
    fn put_sheet(&mut self, w: &mut Maker, kind: f32, seed: f32, at: Vec3, wide: f32, high: f32) {
        let e = self.put(w, sheet(kind, seed, wide, high), at);
        let lean = if kind > 0.5 { 0.55 } else { 0.10 } * high * WAR_WIND.get().max(1.0);
        let half = Vec3::new(wide * 0.5 + lean, high * 0.5, wide * 0.5 + lean);
        let aabb = bevy::render::primitives::Aabb { center: (Vec3::Y * high * 0.5).into(), half_extents: half.into() };
        w.commands.entity(e).remove::<bevy::render::view::NoFrustumCulling>().insert(aabb);
    }
    fn fire(&mut self, w: &mut Maker, at: Vec3, wide: f32, high: f32) {
        let seed = (at.x * 0.137 + at.z * 0.311).fract().abs();
        self.put_sheet(w, 0.0, seed, at, wide, high);
    }
    fn smoke(&mut self, w: &mut Maker, at: Vec3, wide: f32, high: f32) {
        let seed = (at.x * 0.093 + at.z * 0.271).fract().abs();
        self.put_sheet(w, 1.0, seed, at, wide, high);
    }
}

/// Lumière d'un feu : elle tremble
#[derive(Component)]
pub(crate) struct Flicker {
    power: f32,
    seed: f32,
}

pub(crate) fn flicker(time: Res<Time>, mut q: Query<(&Flicker, &mut PointLight)>) {
    let t = time.elapsed_secs_wrapped();
    for (f, mut l) in &mut q {
        let k = 0.78 + 0.13 * (t * 11.0 + f.seed * 40.0).sin() + 0.09 * (t * 23.0 + f.seed * 90.0).sin() + 0.10 * (t * 5.3 + f.seed * 70.0).sin();
        l.intensity = f.power * k * WAR_FIRE_GLOW.get();
    }
}

// ───────────────────────────── Le terrain ─────────────────────────────

/// Terre retournée et trous d'obus, plate au pied des murets et sous les files
pub(crate) fn ground(lay: &TrackLayout, p: Vec2, usual: f32) -> f32 {
    let e = shore(lay, p);
    if e <= 0.4 {
        return usual;
    }
    let t = ((e - 0.4) / 5.0).clamp(0.0, 1.0);
    let mut y = -0.1 + 0.9 * (noise(p, 8.0, 5) - 0.45) + 0.25 * (noise(p, 3.0, 6) - 0.5);
    const CELL: f32 = 17.0;
    let cell = (p / CELL).floor();
    for j in -1..=1 {
        for i in -1..=1 {
            let c = (cell.x as i32 + i, cell.y as i32 + j);
            if dice(c.0, c.1, 310) > 0.62 {
                continue;
            }
            let mid = (Vec2::new(c.0 as f32, c.1 as f32) + 0.2 + 0.6 * Vec2::new(dice(c.0, c.1, 311), dice(c.0, c.1, 312))) * CELL;
            let r = 2.2 + 2.8 * dice(c.0, c.1, 313);
            let d = p.distance(mid) / r;
            if d < 1.7 {
                y += if d < 1.0 { -0.30 * r * (1.0 - d * d) + 0.10 * r * d } else { 0.10 * r * (1.7 - d) / 0.7 };
            }
        }
    }
    usual + (y - usual) * t * t * (3.0 - 2.0 * t)
}

/// Distance au rectangle du circuit
pub(super) fn away(lay: &TrackLayout, p: Vec2) -> f32 {
    (lay.bounds.0 - p).max(p - lay.bounds.1).max(Vec2::ZERO).length()
}

pub(super) fn floor_at(lay: &TrackLayout, p: Vec2) -> f32 {
    if away(lay, p) < 24.0 { ground_height(Theme::War, lay, p) } else { -0.1 }
}

/// Endroits libres, entre `near` et `far` mètres du circuit
pub(super) fn spots(lay: &TrackLayout, count: usize, r: f32, (near, far): (f32, f32), salt: i32, taken: &mut Vec<(Vec2, f32)>) -> Vec<Vec2> {
    let (lo, hi) = (lay.bounds.0 - far, lay.bounds.1 + far);
    let mut out = Vec::new();
    for k in 0..count as i32 * 60 {
        if out.len() >= count {
            break;
        }
        let p = lo + (hi - lo) * Vec2::new(dice(k, 1, salt), dice(k, 2, salt));
        let d = away(lay, p);
        if d < near || d > far || shore(lay, p) < r + 2.6 || LANES.iter().any(|l| (d - l).abs() < r + 4.5) || taken.iter().any(|(q, s)| q.distance(p) < r + s) {
            continue;
        }
        taken.push((p, r));
        out.push(p);
    }
    out
}

// ───────────────────────────── La ville détruite ─────────────────────────────

/// Immeuble éventré : poteaux, planchers et pans de façade par travées de 3 m
/// `simple` : au loin sur téléphone, façades sans épaisseur et planchers d'un
/// seul tenant (dix fois moins de faces, même silhouette)
fn ruin(kit: &mut Kit, s: Spot, (nx, nz): (i32, i32), floors: i32, seed: i32, simple: bool) {
    const BAY: f32 = 3.0;
    const UP: f32 = 3.1;
    let (hx, hz) = (nx as f32 * BAY * 0.5, nz as f32 * BAY * 0.5);
    let tone = [CONCRETE, PALE, Vec3::new(0.25, 0.155, 0.10), Vec3::new(0.20, 0.20, 0.19)][seed as usize % 4] * (0.85 + 0.3 * dice(seed, 1, 320));
    // un coin s'est effondré
    let corner = Vec2::new(if dice(seed, 2, 320) < 0.5 { -hx } else { hx }, if dice(seed, 3, 320) < 0.5 { -hz } else { hz });
    let worst = 0.35 + 0.55 * dice(seed, 4, 320);
    let reach = (hx + hz) * 1.25;
    let top = |x: f32, z: f32| -> i32 {
        let near = (1.0 - Vec2::new(x, z).distance(corner) / reach).clamp(0.0, 1.0);
        let k = 1.0 - worst * near * 1.4 - 0.32 * dice((x * 2.0) as i32 + seed, (z * 2.0) as i32, 321);
        ((floors as f32 * k).round() as i32).clamp(if floors > 2 { 1 } else { 0 }, floors)
    };
    let shade = |k: i32, i: i32| tone * (0.80 + 0.30 * dice(k, i, seed)) * if dice(k * 3, i, seed + 7) > 0.86 { 0.35 } else { 1.0 };
    // planchers, travée par travée
    for i in 0..nx {
        for j in 0..nz {
            let (x, z) = (-hx + i as f32 * BAY, -hz + j as f32 * BAY);
            let h = top(x + BAY * 0.5, z + BAY * 0.5);
            for k in 1..=h {
                if simple {
                    // (une seule face : on ne voit pas l'épaisseur)
                    let q = [(x, z), (x + BAY, z), (x + BAY, z + BAY), (x, z + BAY)].map(|(a, b)| s.p(a, k as f32 * UP, b));
                    let c = (shade(k, i * 9 + j) * 0.72).extend(1.0);
                    kit.at(s.at).face(q, Vec3::Y, [c; 4], [[0.0; 2]; 4]);
                    continue;
                }
                kit.cube(s, [x, k as f32 * UP - 0.28, z], [x + BAY, k as f32 * UP, z + BAY], shade(k, i * 9 + j) * 0.72);
            }
            // le dernier étage : ferrailles tordues et gravats
            if h < floors {
                let y = h as f32 * UP;
                for n in 0..2 {
                    let (a, b) = (x + BAY * dice(i * 7 + n, j, seed), z + BAY * dice(i, j * 7 + n, seed));
                    kit.cube(s, [a, y, b], [a + 0.09, y + 0.7 + 1.6 * dice(n, i + j, seed), b + 0.09], RUST);
                }
                let r = 0.4 + 0.7 * dice(i, j, seed + 3);
                kit.cube(s, [x + 0.4, y, z + 0.5], [x + 0.4 + r, y + r * 0.6, z + 0.5 + r], tone * 0.6);
            }
        }
    }
    // façades : (départ, sens, travées, dehors)
    for (side, n) in [(0, nx), (1, nx), (2, nz), (3, nz)] {
        for i in 0..n {
            let a = i as f32 * BAY;
            let (x, z) = match side {
                0 => (-hx + a + BAY * 0.5, -hz),
                1 => (-hx + a + BAY * 0.5, hz),
                2 => (-hx, -hz + a + BAY * 0.5),
                _ => (hx, -hz + a + BAY * 0.5),
            };
            let turn = if side < 2 { 0.0 } else { FRAC_PI_2 };
            let t = Spot { at: s.p(x, 0.0, z), rot: s.rot * Quat::from_rotation_y(turn) };
            let h = top(x, z);
            for k in 0..h {
                let y = k as f32 * UP;
                let c = shade(k, i + side * 11);
                if simple {
                    let out = t.rot * Vec3::Z * if side % 2 == 0 { -1.0 } else { 1.0 };
                    let shape = kit.at(s.at);
                    let mut pane = |lo: [f32; 2], hi: [f32; 2], c: Vec3| {
                        let q = [(lo[0], lo[1]), (hi[0], lo[1]), (hi[0], hi[1]), (lo[0], hi[1])].map(|(a, b)| t.p(a, b, 0.0));
                        shape.face(q, out, [c.extend(1.0); 4], [[0.0; 2]; 4]);
                    };
                    pane([-1.62, y], [-1.26, y + UP], c * 0.92);
                    if dice(k * 5 + side, i, seed + 11) <= 0.84 {
                        pane([-1.26, y], [1.38, y + 0.95], c);
                        pane([-1.26, y + 2.35], [1.38, y + UP], if dice(k, i + side, seed + 13) > 0.72 { SOOT * 1.3 } else { c });
                    }
                    continue;
                }
                kit.cube(t, [-1.62, y, -0.17], [-1.26, y + UP - 0.02, 0.17], c * 0.92);
                // (un pan de mur sur six a disparu)
                if dice(k * 5 + side, i, seed + 11) > 0.84 {
                    continue;
                }
                kit.cube(t, [-1.3, y, -0.11], [1.5, y + 0.95, 0.11], c);
                kit.cube(t, [-1.3, y + 2.35, -0.11], [1.5, y + UP - 0.02, 0.11], c);
                if dice(k, i * 3 + side, seed + 12) > 0.55 {
                    kit.cube(t, [-0.06, y + 0.95, -0.05], [0.06, y + 2.35, 0.05], SOOT * 1.6);
                }
                // suie au-dessus des fenêtres
                if dice(k, i + side, seed + 13) > 0.72 {
                    kit.cube(t, [-1.1, y + 2.3, -0.125], [1.2, y + UP, 0.125], SOOT * 1.3);
                }
            }
        }
    }
    // l'éboulis, du côté effondré
    for n in 0..16 {
        let o = corner * (0.75 + 0.65 * dice(n, 1, seed)) + Vec2::new(dice(n, 2, seed) - 0.5, dice(n, 3, seed) - 0.5) * 7.0;
        let r = 0.35 + 1.1 * dice(n, 4, seed);
        let tilt = Quat::from_euler(EulerRot::XYZ, dice(n, 5, seed) - 0.5, dice(n, 6, seed) * 3.0, dice(n, 7, seed) - 0.5);
        kit.cube(s.moved(o.x, 0.0, o.y).tilted(tilt), [-r, -0.4, -r * 0.7], [r, r * 0.55, r * 0.7], tone * (0.55 + 0.4 * dice(n, 8, seed)));
    }
}

/// Voiture calcinée
fn burnt_car(kit: &mut Kit, s: Spot, seed: i32) {
    let c = [RUST, SOOT * 1.8, Vec3::new(0.13, 0.10, 0.085)][seed as usize % 3];
    let s = s.tilted(Quat::from_rotation_z(0.10 * (dice(seed, 1, 330) - 0.5)));
    kit.cube(s, [-0.95, 0.18, -2.1], [0.95, 0.80, 2.1], c);
    kit.cube(s, [-0.80, 0.80, -0.85], [0.80, 0.90, 1.4], SOOT);
    for (x, z) in [(-0.82, -0.85), (0.74, -0.85), (-0.82, 1.3), (0.74, 1.3), (-0.82, 0.2), (0.74, 0.2)] {
        kit.cube(s, [x, 0.8, z], [x + 0.08, 1.4, z + 0.09], c * 0.8);
    }
    kit.cube(s, [-0.82, 1.38, -0.85], [0.82, 1.46, 1.4], c * 0.9);
    for (x, z) in [(-1.0, -1.4), (0.78, -1.4), (-1.0, 1.35)] {
        kit.cube(s, [x, -0.1, z - 0.3], [x + 0.22, 0.45, z + 0.3], SOOT);
    }
    kit.cube(s, [-0.35, 0.8, -1.9], [0.35, 1.0, -1.2], STEEL);
}

/// Hérisson antichar : trois poutrelles croisées
fn hedgehog(kit: &mut Kit, s: Spot) {
    for r in [Quat::from_rotation_z(0.78), Quat::from_rotation_z(-0.78), Quat::from_rotation_x(0.9) * Quat::from_rotation_z(0.3)] {
        kit.cube(s.moved(0.0, 0.65, 0.0).tilted(r), [-0.09, -1.15, -0.09], [0.09, 1.15, 0.09], RUST * 0.8);
    }
}

/// Muret de sacs de sable en arc
fn sandbags(kit: &mut Kit, s: Spot, seed: i32) {
    for row in 0..4 {
        for k in 0..9 - row % 2 {
            let a = -0.9 + (k as f32 + 0.5 * (row % 2) as f32) * 0.225;
            let t = Spot { at: s.p(a.sin() * 2.7, row as f32 * 0.26 - 0.1, -a.cos() * 2.7), rot: s.rot * Quat::from_rotation_y(-a) };
            kit.cube(t, [-0.31, 0.0, -0.2], [0.31, 0.27, 0.2], SACK * (0.75 + 0.4 * dice(k, row, seed)));
        }
    }
}

/// Barbelés entre des piquets
fn wire(kit: &mut Kit, s: Spot) {
    for k in 0..4 {
        let x = -3.0 + 2.0 * k as f32;
        for t in [0.5, -0.5] {
            kit.cube(s.moved(x, 0.5, 0.0).tilted(Quat::from_rotation_x(t)), [-0.05, -0.75, -0.05], [0.05, 0.75, 0.05], SOOT * 2.0);
        }
    }
    for k in 0..26 {
        let a = k as f32 * 1.1;
        let x = -3.0 + 6.0 * k as f32 / 26.0;
        kit.cube(s.moved(x, 0.55 + 0.32 * a.sin(), 0.32 * a.cos()).tilted(Quat::from_rotation_x(-a) * Quat::from_rotation_z(0.6)), [-0.03, -0.24, -0.03], [0.03, 0.24, 0.03], STEEL * 1.6);
    }
}

/// Lampadaire plié
fn bent_lamp(kit: &mut Kit, s: Spot, seed: i32) {
    let bend = 0.25 + 0.5 * dice(seed, 1, 331);
    kit.cube(s, [-0.09, -0.3, -0.09], [0.09, 3.0, 0.09], STEEL);
    let t = s.moved(0.0, 2.95, 0.0).tilted(Quat::from_rotation_z(bend));
    kit.cube(t, [-0.08, 0.0, -0.08], [0.08, 2.4, 0.08], STEEL);
    kit.cube(t, [-1.3, 2.3, -0.07], [0.08, 2.45, 0.07], STEEL);
    kit.cube(t, [-1.7, 2.18, -0.18], [-1.1, 2.36, 0.18], SOOT * 2.0);
}

/// Fût : un feu brûle dedans
fn barrel(kit: &mut Kit, s: Spot) {
    kit.cube(s, [-0.36, -0.2, -0.36], [0.36, 0.95, 0.36], RUST * 0.8);
    for y in [0.15, 0.55] {
        kit.cube(s, [-0.40, y, -0.40], [0.40, y + 0.08, 0.40], RUST * 0.5);
    }
    kit.light(s, [-0.28, 0.93, -0.28], [0.28, 0.97, 0.28], FLAME);
}

/// Morceau d'autoroute écroulée, sur ses piles
fn overpass(kit: &mut Kit, s: Spot, spans: i32, seed: i32) {
    for k in 0..spans {
        let z = (k as f32 - spans as f32 * 0.5) * 13.0;
        let fallen = k == spans / 2;
        for x in [-2.6, 2.6] {
            let h = if fallen { 3.0 } else { 7.6 };
            kit.cube(s, [x - 0.75, -0.5, z - 0.75], [x + 0.75, h, z + 0.75], CONCRETE * (0.8 + 0.2 * dice(k, x as i32, seed)));
        }
        let t = s.moved(0.0, if fallen { 3.6 } else { 7.9 }, z + 6.5).tilted(if fallen { Quat::from_rotation_x(0.52) } else { Quat::IDENTITY });
        kit.cube(t, [-4.6, -0.5, -6.4], [4.6, 0.35, 6.4], CONCRETE * 0.85);
        kit.cube(t, [-4.2, 0.35, -6.4], [4.2, 0.40, 6.4], SOOT * 2.6);
        for x in [-4.6, 4.3] {
            for q in 0..4 {
                if dice(k * 5 + q, x as i32, seed) < 0.75 {
                    kit.cube(t, [x, 0.35, -6.2 + 3.1 * q as f32], [x + 0.3, 1.15, -3.3 + 3.1 * q as f32], PALE);
                }
            }
        }
        for q in 0..5 {
            kit.cube(t, [-3.8 + 1.8 * q as f32, -0.2, 6.3], [-3.7 + 1.8 * q as f32, -0.1, 7.0 + dice(q, k, seed)], RUST);
        }
    }
}

// ───────────────────────────── Les engins ─────────────────────────────

/// Char d'assaut (avant : -Z) : 0 la caisse, 1 la tourelle, 2 le canon
fn tank_part(kit: &mut Kit, part: i32, c: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let dark = c * 0.6;
    match part {
        0 => {
            for x in [-1.75_f32, 1.15] {
                kit.cube(s, [x, 0.0, -2.9], [x + 0.6, 0.95, 2.9], SOOT * 1.5);
                kit.cube(s, [x - 0.03, 0.18, -3.2], [x + 0.63, 0.75, 3.2], SOOT * 1.5);
                for k in 0..6 {
                    let z = -2.5 + k as f32 * 0.95;
                    let out = if x < 0.0 { x - 0.07 } else { x + 0.6 };
                    kit.cube(s, [out, 0.12, z], [out + 0.07, 0.72, z + 0.62], dark);
                    kit.cube(s, [out - 0.02, 0.33, z + 0.2], [out + 0.09, 0.52, z + 0.42], STEEL);
                }
                kit.cube(s, [x - 0.08, 0.95, -3.05], [x + 0.68, 1.10, 3.05], c);
            }
            kit.cube(s, [-1.2, 0.35, -2.8], [1.2, 1.25, 2.9], c);
            kit.cube(s.moved(0.0, 0.8, -2.9).tilted(Quat::from_rotation_x(-0.6)), [-1.2, -0.45, -0.25], [1.2, 0.45, 0.25], c * 1.12);
            kit.cube(s, [-0.9, 1.25, 1.5], [0.9, 1.42, 2.7], dark);
            for k in 0..4 {
                kit.cube(s, [-0.75, 1.42, 1.6 + 0.27 * k as f32], [0.75, 1.46, 1.74 + 0.27 * k as f32], SOOT);
            }
            for x in [-1.3, 1.1] {
                kit.cube(s, [x, 1.10, -3.0], [x + 0.2, 1.28, -2.85], PALE);
            }
        }
        1 => {
            kit.cube(s, [-1.15, 0.0, -1.2], [1.15, 0.75, 1.4], c * 1.05);
            kit.cube(s, [-0.85, 0.1, -1.6], [0.85, 0.65, -1.2], c);
            kit.cube(s, [-0.95, 0.1, 1.4], [0.95, 0.6, 2.0], dark);
            kit.cube(s, [-0.75, 0.75, -0.1], [-0.05, 0.98, 0.6], dark);
            kit.cube(s, [0.3, 0.75, 0.2], [0.75, 0.88, 0.65], dark);
            kit.cube(s, [0.45, 0.88, -0.5], [0.55, 1.05, 0.5], SOOT * 1.4);
            kit.cube(s, [-1.0, 0.75, 1.1], [-0.96, 2.6, 1.14], SOOT * 2.0);
            // bande de reconnaissance
            kit.cube(s, [-1.17, 0.28, -0.3], [1.17, 0.46, 0.1], PALE * 1.6);
        }
        _ => {
            kit.cube(s, [-0.13, -0.13, -3.4], [0.13, 0.13, 0.0], c * 0.85);
            kit.cube(s, [-0.19, -0.19, -3.7], [0.19, 0.19, -3.25], SOOT * 1.8);
            kit.cube(s, [-0.18, -0.18, -1.6], [0.18, 0.18, -1.0], dark);
        }
    }
}

/// Hélicoptère d'attaque (avant : -Z), origine sous le rotor
fn chopper_body(kit: &mut Kit, c: Vec3) {
    let s = Spot::new(Vec3::ZERO, 0.0);
    let glass = Vec3::new(0.05, 0.10, 0.12);
    kit.cube(s, [-0.75, -1.6, -1.8], [0.75, 0.0, 1.6], c);
    kit.cube(s, [-0.6, -1.45, -2.6], [0.6, -0.45, -1.8], c);
    kit.cube(s, [-0.5, -0.55, -2.4], [0.5, 0.02, -1.2], glass);
    kit.cube(s, [-0.46, -1.0, -3.5], [0.46, -0.42, -2.4], glass);
    kit.cube(s, [-0.48, -1.55, -3.7], [0.48, -0.95, -2.5], c * 0.9);
    // turbines, mât
    for x in [-1.0, 0.45] {
        kit.cube(s, [x, -0.5, -0.8], [x + 0.55, 0.15, 1.5], c * 0.8);
        kit.cube(s, [x + 0.08, -0.38, 1.5], [x + 0.47, 0.02, 1.75], SOOT);
    }
    kit.cube(s, [-0.25, 0.0, -0.3], [0.25, 0.45, 0.4], STEEL);
    // poutre de queue
    kit.cube(s, [-0.38, -0.95, 1.6], [0.38, -0.15, 3.6], c);
    kit.cube(s, [-0.24, -0.75, 3.6], [0.24, -0.20, 6.3], c * 0.95);
    kit.cube(s, [-0.10, -0.75, 5.9], [0.10, 1.05, 6.8], c);
    kit.cube(s, [-1.1, -0.45, 5.6], [1.1, -0.35, 6.1], c * 0.85);
    // ailettes, paniers à roquettes et missiles
    kit.cube(s, [-2.1, -1.0, -0.4], [2.1, -0.85, 0.5], c * 0.85);
    for x in [-2.1, 1.55] {
        kit.cube(s, [x, -1.5, -0.9], [x + 0.55, -1.0, 0.8], SOOT * 2.4);
        for (a, b) in [(0.06, 0.06), (0.31, 0.06), (0.06, 0.28), (0.31, 0.28)] {
            kit.cube(s, [x + a, -1.5 + b, -0.98], [x + a + 0.17, -1.33 + b, -0.9], RUST);
        }
    }
    for x in [-1.35, 1.05] {
        kit.cube(s, [x, -1.4, -0.8], [x + 0.28, -1.12, 0.9], STEEL);
    }
    // patins de roues et canon de nez
    for x in [-0.95, 0.75] {
        kit.cube(s, [x, -2.1, -1.3], [x + 0.2, -1.5, -0.9], SOOT * 1.6);
    }
    kit.cube(s, [-0.14, -2.0, 5.0], [0.14, -0.7, 5.2], SOOT * 1.6);
    kit.cube(s, [-0.09, -1.85, -3.7], [0.09, -1.67, -2.3], SOOT);
}

/// Rotor : pales larges, et un disque flou
fn rotor(reach: f32, wide: f32, blades: i32) -> Mesh {
    let mut m = Shape::default();
    for k in 0..blades {
        let q = Quat::from_rotation_y(k as f32 / blades as f32 * TAU);
        m.beam(q * Vec3::new(reach * 0.5, 0.0, 0.0), q * Vec3::X * reach * 0.5, Vec3::Y * 0.035, q * Vec3::Z * wide, SOOT * 1.2);
    }
    m.beam(Vec3::ZERO, Vec3::X * 0.22, Vec3::Y * 0.14, Vec3::Z * 0.22, STEEL);
    m.mesh()
}

// ───────────────────────────── La bataille ─────────────────────────────

/// Ce dont la bataille a besoin en cours de route
#[derive(Resource)]
pub(crate) struct Arsenal {
    burnt: Handle<StandardMaterial>,
    lit: Handle<StandardMaterial>,
    pub(super) bright: Handle<StandardMaterial>,
    shell: Handle<Mesh>,
    rocket: Handle<Mesh>,
    pub(super) bullet: Handle<Mesh>,
    pub(super) cannon: Handle<AudioSource>,
}

#[derive(Component)]
pub(crate) struct Tank {
    /// Place sur son chemin (m), vitesse (signée) et chemin
    s: f32,
    speed: f32,
    route: Route,
    turret: Entity,
    barrel: Entity,
    /// Cap de la tourelle, hausse et recul du canon
    aim: f32,
    lift: f32,
    kick: f32,
    cool: f32,
    hp: i32,
    /// Détruit : temps avant qu'un autre prenne sa place (s)
    dead: f32,
    plume: [Entity; 2],
    parts: Vec<Entity>,
}

#[derive(Component)]
pub(crate) struct Chopper {
    s: f32,
    speed: f32,
    route: Route,
    high: f32,
    /// Il arrive de loin (m)
    out: f32,
    yaw: f32,
    cool: f32,
    /// Roquettes encore à tirer dans cette salve, puis balles
    salvo: i32,
    burst: i32,
    next: f32,
    hp: i32,
    /// Touché à mort : vitesse de chute ; puis attente avant le suivant
    fall: Option<f32>,
    gone: f32,
    seed: f32,
}

impl Tank {
    pub(crate) fn alive(&self) -> bool {
        self.dead <= 0.0
    }
}

impl Chopper {
    pub(crate) fn alive(&self) -> bool {
        self.fall.is_none() && self.gone <= 0.0
    }
}

#[derive(Component)]
pub(crate) struct Turning;

#[derive(Clone, Copy, PartialEq)]
enum Ammo {
    Shell,
    Rocket,
    Bullet,
}

#[derive(Component)]
pub(crate) struct Shot {
    ammo: Ammo,
    dir: Vec3,
    speed: f32,
    left: f32,
    target: Entity,
    hit: bool,
    smoke: f32,
}

pub(super) fn heading(d: Vec2) -> f32 {
    (-d.x).atan2(-d.y)
}

pub(super) fn turn_to(from: f32, to: f32, most: f32) -> f32 {
    let d = (to - from + PI).rem_euclid(TAU) - PI;
    from + d.clamp(-most, most)
}

/// Boucle suivie par un char ou un hélicoptère : un rectangle aux coins ronds
#[derive(Clone, Copy)]
struct Route {
    lo: Vec2,
    hi: Vec2,
}

impl Route {
    /// Tout autour du circuit, à `lane` mètres
    fn lane(lay: &TrackLayout, lane: f32) -> Self {
        Route { lo: lay.bounds.0 - lane, hi: lay.bounds.1 + lane }
    }
    fn point(&self, grow: f32, s: f32) -> (Vec2, Vec2) {
        on_loop(self.lo - grow, self.hi + grow, s)
    }
    fn length(&self) -> f32 {
        let d = self.hi - self.lo;
        2.0 * (d.x + d.y)
    }
}

/// Place dégagée pour un front, au milieu de la ville (m autour de son centre)
const FRONT: f32 = 42.0;

/// Les fronts, à l'écart du circuit : centre, et moitié du terrain des chars
fn fronts(lay: &TrackLayout) -> Vec<(Vec2, Vec2)> {
    let (n, far) = (WAR_FRONTS.get(), WAR_FRONT_FAR.get());
    (0..n)
        .map(|k| {
            let (p, d) = lane_point(lay, far, (k as f32 + 0.55) / n as f32 * lane_length(lay, far));
            (p, if d.x.abs() > d.y.abs() { Vec2::new(31.0, 17.0) } else { Vec2::new(17.0, 31.0) })
        })
        .collect()
}

pub(super) fn lane_point(lay: &TrackLayout, lane: f32, s: f32) -> (Vec2, Vec2) {
    on_loop(lay.bounds.0 - lane, lay.bounds.1 + lane, s)
}

pub(super) fn lane_length(lay: &TrackLayout, lane: f32) -> f32 {
    let d = lay.bounds.1 - lay.bounds.0 + 2.0 * lane;
    2.0 * (d.x + d.y)
}

/// Explosion de décor : image, lueur, étincelles et bruit, sans autre effet
pub(super) struct Blast<'a> {
    pub(super) fx: &'a FxAssets,
    pub(super) sounds: &'a ItemSounds,
    pub(super) listener: &'a Listener,
    pub(super) gain: f32,
}

impl Blast<'_> {
    pub(super) fn at(&self, commands: &mut Commands, p: Vec3, power: f32, seed: &mut u32) {
        spawn_boom_volute(commands, p, power, seed, false);
        spark_burst(commands, self.fx, p + Vec3::Y, Vec3::Y * 9.0 * power, (5.0 * power) as usize, seed);
        self.sound(commands, &self.sounds.rocket_bang, p, 0.75 * power.sqrt(), 0.62 + 0.16 * rand01(seed));
    }
    fn sound(&self, commands: &mut Commands, sound: &Handle<AudioSource>, p: Vec3, volume: f32, speed: f32) {
        play_at(commands, sound, volume * self.gain * self.listener.gain_at(p).sqrt(), speed);
    }
}

type OnlyTank = (Without<Chopper>, Without<Turning>, Without<Shot>);
type OnlyChopper = (Without<Tank>, Without<Turning>, Without<Shot>);
type OnlyTurning = (With<Turning>, Without<Tank>, Without<Chopper>, Without<Shot>);

/// Chars, hélicoptères et tirs, tant que le décor est là
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn battle(
    mut commands: Commands,
    time: Res<Time>,
    arsenal: Option<Res<Arsenal>>,
    (fx, sounds, listener, settings): (Option<Res<FxAssets>>, Option<Res<ItemSounds>>, Option<Res<Listener>>, Res<Settings>),
    mut tanks: Query<(Entity, &mut Tank, &mut Transform), OnlyTank>,
    mut choppers: Query<(Entity, &mut Chopper, &mut Transform, &mut Visibility), OnlyChopper>,
    mut pieces: Query<&mut Transform, OnlyTurning>,
    mut shots: Query<(Entity, &mut Shot, &mut Transform), (Without<Tank>, Without<Chopper>, Without<Turning>)>,
    mut plumes: Query<&mut Visibility, Without<Chopper>>,
    eyes: Query<&GlobalTransform, (With<Camera3d>, With<PlayerView>)>,
    (mut seed, mut barrage): (Local<u32>, Local<f32>),
) {
    let dt = time.delta_secs().min(0.05);
    let (Some(arms), Some(fx), Some(sounds), Some(listener)) = (arsenal, fx, sounds, listener) else { return };
    if tanks.is_empty() && choppers.is_empty() && shots.is_empty() || dt <= 0.0 {
        return;
    }
    let lay = layout();
    let blast = Blast { fx: &fx, sounds: &sounds, listener: &listener, gain: settings.sfx_gain() * WAR_VOLUME.get() };
    let seed = &mut *seed;
    let ground: Vec<(Entity, Vec3)> = tanks.iter().filter(|t| t.1.dead <= 0.0).map(|(e, _, t)| (e, t.translation)).collect();
    let air: Vec<(Entity, Vec3)> = choppers.iter().filter(|c| c.1.fall.is_none() && c.1.gone <= 0.0).map(|(e, _, t, _)| (e, t.translation)).collect();
    let closest = |list: &[(Entity, Vec3)], p: Vec3| list.iter().copied().min_by(|a, b| a.1.distance_squared(p).total_cmp(&b.1.distance_squared(p)));
    let seen = |p: Vec3| eyes.iter().any(|e| (p - e.translation()).normalize_or(Vec3::X).dot(*e.forward()) > 0.35);
    let shoot = |commands: &mut Commands, ammo: Ammo, from: Vec3, to: Vec3, target: Entity, hit: bool| {
        let d = to - from;
        let dir = d.normalize_or(Vec3::NEG_Z);
        let (mesh, speed) = match ammo {
            Ammo::Shell => (&arms.shell, 120.0),
            Ammo::Rocket => (&arms.rocket, 52.0),
            Ammo::Bullet => (&arms.bullet, 140.0),
        };
        // (un obus manqué file un peu plus loin avant d'éclater)
        let left = d.length() + if ammo == Ammo::Shell && !hit { 14.0 } else { 0.0 };
        commands.spawn((
            (Mesh3d(mesh.clone()), MeshMaterial3d(arms.bright.clone()), bevy::pbr::NotShadowCaster),
            Transform::from_translation(from).looking_to(dir, Vec3::Y),
            Shot { ammo, dir, speed, left, target, hit, smoke: 0.0 },
            (SceneryEntity, CircuitEntity),
        ));
    };

    // ── les chars ──
    for (_, mut t, mut tf) in &mut tanks {
        if t.dead > 0.0 {
            t.dead -= dt;
            // (un char neuf n'arrive que dans le dos des joueurs)
            if t.dead <= 0.0 {
                let long = t.route.length();
                let spot = (0..8).map(|_| rand01(seed) * long).find(|s| {
                    let p = t.route.point(0.0, *s).0;
                    !seen(Vec3::new(p.x, 1.0, p.y)) && !seen(tf.translation)
                });
                let Some(s) = spot else {
                    t.dead = 0.8;
                    continue;
                };
                (t.s, t.hp, t.cool) = (s, 3, 3.0);
                for e in &t.parts {
                    commands.entity(*e).insert(MeshMaterial3d(arms.lit.clone()));
                }
                for e in t.plume {
                    if let Ok(mut v) = plumes.get_mut(e) {
                        *v = Visibility::Hidden;
                    }
                }
            }
            continue;
        }
        t.s += t.speed * dt;
        let (p, d) = t.route.point(0.0, t.s);
        let yaw = heading(d * t.speed.signum());
        tf.translation = Vec3::new(p.x, -0.1, p.y);
        tf.rotation = Quat::from_rotation_y(yaw) * Quat::from_rotation_x(0.015 * (t.s * 1.3).sin()) * Quat::from_rotation_z(0.012 * (t.s * 0.9).sin());
        let muzzle = tf.translation + Vec3::Y * 1.75 * tf.scale.y;
        let foe = closest(&air, muzzle).filter(|f| f.1.distance(muzzle) < 110.0);
        t.cool -= dt;
        t.kick = (t.kick - dt * 2.2).max(0.0);
        if let Some((e, at)) = foe {
            let to = at - muzzle;
            let want = heading(to.xz());
            t.aim = turn_to(t.aim, want, 1.1 * dt);
            t.lift += (to.y.atan2(to.xz().length()).clamp(-0.1, 0.9) - t.lift) * (3.0 * dt).min(1.0);
            if t.cool <= 0.0 && (turn_to(t.aim, want, 9.0) - t.aim).abs() < 0.06 {
                t.cool = (3.0 + 4.0 * rand01(seed)) / WAR_INTENSITY.get().max(0.05);
                t.kick = 1.0;
                let dir = Quat::from_rotation_y(t.aim) * Quat::from_rotation_x(t.lift) * Vec3::NEG_Z;
                let from = muzzle + dir * 5.4 * tf.scale.y;
                let hit = rand01(seed) < WAR_HIT.get();
                let miss = if hit { Vec3::ZERO } else { (Vec3::new(rand01(seed), rand01(seed), rand01(seed)) - 0.5) * 13.0 };
                shoot(&mut commands, Ammo::Shell, from, at + miss, e, hit);
                spawn_boom_volute(&mut commands, from - Vec3::Y * 1.4, 0.65, seed, false);
                blast.sound(&mut commands, &arms.cannon, from, 0.8, 0.9 + 0.2 * rand01(seed));
            }
        } else {
            t.aim = turn_to(t.aim, yaw, 0.6 * dt);
        }
        if let Ok(mut u) = pieces.get_mut(t.turret) {
            u.rotation = Quat::from_rotation_y(t.aim - yaw);
        }
        if let Ok(mut u) = pieces.get_mut(t.barrel) {
            let r = Quat::from_rotation_x(t.lift);
            u.rotation = r;
            u.translation = Vec3::new(0.0, 0.40, -1.5) + r * Vec3::Z * t.kick * 0.7;
        }
    }

    // ── les hélicoptères ──
    for (_, mut c, mut tf, mut show) in &mut choppers {
        let t = time.elapsed_secs_wrapped() + c.seed * 90.0;
        if c.gone > 0.0 {
            c.gone -= dt;
            if c.gone <= 0.0 {
                (c.hp, c.fall, c.out, c.s, c.cool) = (3, None, 190.0, rand01(seed) * 1000.0, 5.0);
                *show = Visibility::Inherited;
            }
            continue;
        }
        if let Some(v) = c.fall.as_mut() {
            // il tombe en vrille, en feu
            *v += 7.0 * dt;
            let v = *v;
            tf.translation.y -= v * dt;
            tf.rotation = Quat::from_rotation_y(4.2 * dt) * tf.rotation * Quat::from_rotation_z(0.5 * dt);
            c.next -= dt;
            if c.next <= 0.0 {
                c.next = 0.05;
                let mut puff = Volute::puff(tf.translation, Vec3::Y * 2.0, *seed);
                rand01(seed);
                (puff.life, puff.size, puff.tint) = (1.7, (2.4, 7.5), Vec3::splat(0.02));
                commands.spawn(puff);
            }
            if tf.translation.y < 1.0 {
                let p = Vec3::new(tf.translation.x, -0.1, tf.translation.z);
                blast.at(&mut commands, p, 3.8, seed);
                c.gone = 6.0 + 8.0 * rand01(seed);
                *show = Visibility::Hidden;
            }
            continue;
        }
        // il file le long du front, ralentit pour tirer
        let target = closest(&ground, tf.translation).filter(|g| g.1.distance(tf.translation) < 95.0);
        let busy = c.salvo > 0 || c.burst > 0;
        let pace = if busy { 0.35 } else { 1.0 };
        c.s += c.speed * pace * dt;
        c.out = (c.out - 24.0 * dt).max(0.0);
        let (p, d) = c.route.point(c.out + 9.0 * (t * 0.13).sin(), c.s);
        let high = c.high + 3.0 * (t * 0.41).sin() + 0.5 * (t * 1.9).sin() + c.out * 0.12;
        let old = tf.translation;
        let at = Vec3::new(p.x, high, p.y);
        tf.translation = if old.distance(at) > 60.0 { at } else { old.lerp(at, (2.5 * dt).min(1.0)) };
        let going = heading(d * c.speed.signum());
        let want = target.map_or(going, |g| heading((g.1 - tf.translation).xz()));
        c.yaw = turn_to(c.yaw, want, 1.3 * dt);
        // (penché vers là où il va, nez vers la cible)
        let way = Quat::from_rotation_y(-c.yaw) * Vec3::new(d.x, 0.0, d.y) * c.speed.signum() * pace;
        let nose = target.map_or(0.10, |g| ((tf.translation.y - g.1.y).atan2((g.1 - tf.translation).xz().length()) * 0.55).min(0.45));
        let tilt = Quat::from_rotation_y(c.yaw) * Quat::from_rotation_x(-nose + 0.10 * way.z) * Quat::from_rotation_z(-0.24 * way.x + 0.03 * (t * 1.1).sin());
        tf.rotation = tf.rotation.slerp(tilt, (4.0 * dt).min(1.0));
        c.cool -= dt;
        c.next -= dt;
        let Some((foe, goal)) = target else {
            (c.salvo, c.burst) = (0, 0);
            continue;
        };
        if c.cool <= 0.0 && !busy && c.out <= 0.0 && (turn_to(c.yaw, want, 9.0) - c.yaw).abs() < 0.12 {
            c.cool = (5.0 + 5.0 * rand01(seed)) / WAR_INTENSITY.get().max(0.05);
            (c.burst, c.salvo) = if rand01(seed) < 0.6 { (0, 4 + (rand01(seed) * 3.0) as i32) } else { (14, 0) };
        }
        if c.next <= 0.0 && busy {
            let off = |k: f32, seed: &mut u32| Vec3::new(rand01(seed) - 0.5, 0.0, rand01(seed) - 0.5) * k;
            if c.salvo > 0 {
                c.salvo -= 1;
                c.next = 0.22;
                let side = if c.salvo % 2 == 0 { 1.8 } else { -1.8 };
                let from = tf.transform_point(Vec3::new(side, -1.3, -1.2));
                let miss = off(9.0, seed);
                let hit = miss.length() < 3.0;
                shoot(&mut commands, Ammo::Rocket, from, goal + miss, foe, hit);
                blast.sound(&mut commands, &sounds.rocket_launch, from, 0.35, 0.8);
            } else {
                c.burst -= 1;
                c.next = 0.07;
                let from = tf.transform_point(Vec3::new(0.0, -1.8, -3.8));
                shoot(&mut commands, Ammo::Bullet, from, goal + off(5.0, seed), foe, false);
            }
        }
    }

    // ── les tirs ──
    for (e, mut s, mut tf) in &mut shots {
        let step = s.speed * dt;
        tf.translation += s.dir * step.min(s.left);
        s.left -= step;
        if s.ammo == Ammo::Rocket {
            s.smoke += step;
            if s.smoke > 1.7 {
                s.smoke = 0.0;
                let mut puff = Volute::puff(tf.translation - s.dir * 0.8, Vec3::ZERO, *seed);
                rand01(seed);
                (puff.life, puff.size, puff.tint, puff.opacity) = (0.8, (0.5, 1.7), Vec3::splat(0.30), 0.6);
                commands.spawn(puff);
            }
        }
        if s.left > 0.0 {
            continue;
        }
        commands.entity(e).despawn();
        let p = tf.translation;
        // (jamais au-dessus de la piste : on croirait à un tir de la course)
        if from_track(&lay, p.xz()) < SAFE {
            continue;
        }
        match s.ammo {
            Ammo::Bullet => spark_burst(&mut commands, &fx, Vec3::new(p.x, 0.3, p.z), Vec3::Y * 5.0, 2, seed),
            Ammo::Rocket => {
                blast.at(&mut commands, Vec3::new(p.x, -0.1, p.z), 1.6 + 0.6 * rand01(seed), seed);
                let Some((_, mut t, _)) = tanks.get_mut(s.target).ok().filter(|t| s.hit && t.1.dead <= 0.0) else { continue };
                t.hp -= 1;
                if t.hp <= 0 {
                    blast.at(&mut commands, Vec3::new(p.x, -0.1, p.z), 3.4, seed);
                    t.dead = 16.0 + 12.0 * rand01(seed);
                    for e in &t.parts {
                        commands.entity(*e).insert(MeshMaterial3d(arms.burnt.clone()));
                    }
                    for e in t.plume {
                        if let Ok(mut v) = plumes.get_mut(e) {
                            *v = Visibility::Inherited;
                        }
                    }
                }
            }
            Ammo::Shell => {
                blast.at(&mut commands, p - Vec3::Y * 2.0, if s.hit { 1.5 } else { 1.0 }, seed);
                if let Some((_, mut c, ..)) = choppers.get_mut(s.target).ok().filter(|c| s.hit && c.1.fall.is_none() && c.1.gone <= 0.0) {
                    c.hp -= 1;
                    if c.hp <= 0 {
                        (c.fall, c.next) = (Some(1.0), 0.0);
                    }
                }
            }
        }
    }

    // ── l'artillerie, un peu partout au-delà ──
    *barrage -= dt;
    if *barrage <= 0.0 && WAR_BARRAGE.get() > 0.0 {
        *barrage = 60.0 / WAR_BARRAGE.get() * (0.3 + 1.4 * rand01(seed));
        let far = 24.0 + 95.0 * rand01(seed);
        let s = rand01(seed) * lane_length(&lay, far);
        let p = lane_point(&lay, far, s).0;
        if from_track(&lay, p) > SAFE + 4.0 {
            blast.at(&mut commands, Vec3::new(p.x, -0.1, p.y), 2.0 + 2.2 * rand01(seed), seed);
        }
    }
}

// ───────────────────────────── La mise en place ─────────────────────────────

pub(crate) fn spawn(w: &mut Maker, fires: Handle<WarMaterial>, materials: &mut Assets<StandardMaterial>, asset_server: &AssetServer) {
    let lay = w.lay.clone();
    let (center, half) = middle(&lay);
    let mut kit = Kit::new(center);
    // (tours côté soleil : leur ombre, très longue, couvrirait la piste)
    let mut towers = Kit::new(center);
    towers.shadeless = true;
    let mut fires = Fires { mat: fires, near: Vec::new() };
    let mut taken: Vec<(Vec2, f32)> = Vec::new();
    let place = |p: Vec2, yaw: f32| Spot::new(Vec3::new(p.x, floor_at(&lay, p), p.y), yaw);
    let face = |p: Vec2| {
        let to = center - p;
        to.x.atan2(to.y)
    };

    // les fronts : de grandes places dégagées, où l'on se bat loin de la piste
    let fronts = fronts(&lay);
    taken.extend(fronts.iter().map(|(p, _)| (*p, FRONT)));
    let posts = war_flak::places(&lay, WAR_FLAK_GUNS.get(), &mut taken);
    war_flak::spawn(w, &mut kit, &posts, asset_server);
    let sun = sun_transform().translation.xz().normalize_or(Vec2::X);
    let light = light_scenery();
    for (k, p) in spots(&lay, 12, 8.5, (3.0, 17.0), 340, &mut taken).into_iter().enumerate() {
        let k = k as i32;
        // (soleil rasant : aucun immeuble ne met la piste à l'ombre)
        if (1..=6).any(|n| from_track(&lay, p - sun * 4.0 * n as f32) < 1.0) {
            continue;
        }
        let n = (2 + (dice(k, 1, 341) * 2.0) as i32, 2 + (dice(k, 2, 341) * 2.0) as i32);
        ruin(&mut kit, place(p, dice(k, 3, 341) * TAU), n, 1 + (dice(k, 4, 341) * 1.7) as i32, k * 7 + 1, false);
    }
    for (k, p) in spots(&lay, 54, 12.5, (CITY, 185.0), 342, &mut taken).into_iter().enumerate() {
        let k = k as i32;
        let far = away(&lay, p);
        let n = (4 + (dice(k, 1, 343) * 3.0) as i32, 4 + (dice(k, 2, 343) * 2.0) as i32);
        let tall = 3.0 + 4.0 * dice(k, 4, 343) + 15.0 * dice(k, 5, 343).powi(2) * ((far - CITY) / 40.0).clamp(0.25, 1.0);
        let quarter = (dice(k, 3, 343) - 0.5) * 0.35 + (dice(k, 6, 343) * 4.0).floor() * FRAC_PI_2;
        let sun3 = sun_transform().translation.normalize_or(Vec3::Y);
        let long = tall * 3.1 * sun3.xz().length() / sun3.y.max(0.05);
        let shades = (0..=(long / 4.0) as i32).any(|n| from_track(&lay, p - sun * 4.0 * n as f32) < 8.0);
        ruin(if shades { &mut towers } else { &mut kit }, place(p, quarter), n, tall as i32, k * 5 + 2, light);
        // un immeuble sur trois brûle
        if k % 3 == 0 {
            let to = (center - p).normalize_or(Vec2::X);
            let at = Vec3::new(p.x + to.x * 7.5, 1.0 + 3.1 * (k % 2) as f32, p.y + to.y * 7.5);
            fires.fire(w, at, 6.0 + 4.0 * dice(k, 7, 343), 8.0 + 5.0 * dice(k, 8, 343));
            if !light || k % 2 == 0 {
                fires.smoke(w, Vec3::new(p.x, 5.0, p.y), 26.0, 58.0 + 30.0 * dice(k, 9, 343));
            }
            kit.aura(at + Vec3::Y * 4.0, 15.0, FLAME, 0.20);
        }
    }
    for k in 0..2 {
        let side = if k == 0 { 1.0 } else { -1.0 };
        for x in [0.35, -0.35, 0.9, -0.9, 0.0] {
            let p = center + Vec2::new(half.x * x * side, side * (half.y + 54.0));
            if from_track(&lay, p) > 40.0 && taken.iter().all(|(q, r)| q.distance(p) > r + 16.0) {
                overpass(&mut kit, place(p, FRAC_PI_2 + 0.12), 5, 350 + k);
                taken.push((p, 24.0));
                break;
            }
        }
    }
    // sur les fronts : carcasses, sacs de sable et hérissons, au bord
    for (f, (mid, _)) in fronts.iter().enumerate() {
        for n in 0..7 {
            let k = f as i32 * 10 + n;
            let p = *mid + Vec2::from_angle((n as f32 + dice(k, 1, 362)) / 7.0 * TAU) * (FRONT * 0.88);
            if away(&lay, p) < 47.0 {
                continue; // (la file des chars proches passe là)
            }
            let s = place(p, dice(k, 2, 362) * TAU);
            match n % 3 {
                0 => {
                    burnt_car(&mut kit, s, k);
                    fires.fire(w, s.p(0.0, 0.7, 0.2), 3.0, 4.2);
                    fires.smoke(w, s.p(0.0, 1.6, 0.0), 10.0, 30.0);
                }
                1 => sandbags(&mut kit, s, k),
                _ => {
                    hedgehog(&mut kit, s);
                    hedgehog(&mut kit, s.moved(2.2, 0.0, 0.7));
                    hedgehog(&mut kit, s.moved(-1.9, 0.0, 1.1));
                }
            }
        }
    }

    // au bord de la piste
    let bits = WAR_PROPS.get();
    for (k, p) in spots(&lay, bits, 2.2, (0.0, 21.0), 344, &mut taken).into_iter().enumerate() {
        let k = k as i32;
        let s = place(p, dice(k, 1, 345) * TAU);
        match k % 9 {
            0 | 5 => {
                burnt_car(&mut kit, s, k);
                if k % 2 == 0 {
                    fires.fire(w, s.p(0.0, 0.7, 0.2), 2.2, 2.9);
                    fires.smoke(w, s.p(0.0, 1.6, 0.0), 6.0, 16.0);
                    fires.near.push(s.p(0.0, 2.2, 0.0));
                }
            }
            1 => sandbags(&mut kit, place(p, face(p) + PI), k),
            2 | 6 => {
                hedgehog(&mut kit, s);
                hedgehog(&mut kit, s.moved(2.0, 0.0, 0.7));
            }
            3 => {
                barrel(&mut kit, s);
                fires.fire(w, s.p(0.0, 0.9, 0.0), 1.1, 1.9);
                fires.near.push(s.p(0.0, 2.0, 0.0));
            }
            4 => wire(&mut kit, place(p, face(p))),
            7 => bent_lamp(&mut kit, s, k),
            _ => {
                for n in 0..7 {
                    let o = Vec2::new(dice(k, n, 346) - 0.5, dice(k, n, 347) - 0.5) * 3.6;
                    let r = 0.25 + 0.65 * dice(k, n, 348);
                    let q = Quat::from_euler(EulerRot::XYZ, dice(n, k, 349), dice(n, k, 350) * 3.0, dice(n, k, 351));
                    kit.cube(s.moved(o.x, r * 0.3, o.y).tilted(q), [-r, -r * 0.5, -r * 0.7], [r, r * 0.5, r * 0.7], if n % 3 == 0 { PALE } else { CONCRETE } * (0.6 + 0.5 * dice(n, k, 352)));
                }
            }
        }
    }
    // épave d'hélicoptère, couchée tout près
    if let Some(p) = spots(&lay, 1, 5.0, (0.0, 20.0), 353, &mut taken).first() {
        let s = place(*p, 0.9);
        let wreck = model(w, |k| chopper_body(k, SOOT * 2.2));
        let mats = w.mats.clone();
        for m in &wreck {
            w.part(m, &mats.lit, Transform { translation: s.p(0.0, 1.35, 0.0), rotation: s.rot * Quat::from_rotation_z(0.55) * Quat::from_rotation_x(-0.16), scale: Vec3::ONE }, None);
        }
        fires.fire(w, s.p(0.6, 0.9, 1.0), 3.0, 3.8);
        fires.smoke(w, s.p(0.4, 2.0, 1.0), 8.0, 24.0);
        fires.near.push(s.p(0.0, 2.8, 0.0));
    }
    // drapeaux qui tiennent encore debout
    for (k, p) in spots(&lay, WAR_FLAGS.get(), 1.0, (0.0, 14.0), 354, &mut taken).into_iter().enumerate() {
        let k = k as i32;
        let s = place(p, 0.0);
        let tall = 6.5 + 2.0 * dice(k, 1, 355);
        kit.cube(s, [-0.07, -0.4, -0.07], [0.07, tall, 0.07], STEEL * 1.5);
        kit.cube(s, [-0.13, tall, -0.13], [0.13, tall + 0.22, 0.13], Vec3::new(0.75, 0.42, 0.05));
        kit.cube(s, [-0.5, -0.3, -0.5], [0.5, 0.35, 0.5], CONCRETE);
        let blow = wind();
        let tf = Transform::from_translation(s.p(0.0, tall - 2.3, 0.0)).with_rotation(Quat::from_rotation_y((-blow.y).atan2(blow.x)));
        let mesh = w.meshes.add(cloth(dice(k, 2, 355), 3.6, 2.1));
        fires.put_shared(w, mesh, tf);
    }

    // lumière tremblante des feux sur la piste
    let near = std::mem::take(&mut fires.near);
    for (k, at) in near.into_iter().enumerate() {
        if k < WAR_LIGHTS.get().min(if light { 2 } else { usize::MAX }) {
            let light = PointLight { color: Color::linear_rgb(1.0, 0.36, 0.08), intensity: 0.0, range: 26.0, radius: 0.5, shadows_enabled: false, ..default() };
            w.commands.spawn((light, Transform::from_translation(at + Vec3::Y), Flicker { power: 6.0e5, seed: dice(k as i32, 1, 356) }, SceneryEntity, CircuitEntity));
        }
    }

    // cendres et braises
    let mats = w.mats.clone();
    let bit = |c: Vec3, w: &mut Maker| {
        let mut m = Shape::default();
        m.cube(Vec3::splat(-0.5), Vec3::splat(0.5), c);
        w.meshes.add(m.mesh())
    };
    let ash = [bit(Vec3::new(1.0, 0.36, 0.05), w), bit(Vec3::splat(0.05), w), bit(Vec3::new(1.0, 0.60, 0.14), w)];
    let (lo, hi) = lay.bounds;
    for k in 0..WAR_ASH.get() as i32 / if light { 3 } else { 1 } {
        let p = lo - 15.0 + (hi - lo + 30.0) * Vec2::new(dice(k, 1, 357), dice(k, 2, 357));
        let mover = Mover::Mote { from: Vec3::new(p.x, 0.0, p.y), rise: 9.0 + 9.0 * dice(k, 3, 357), sway: 4.0, speed: 0.04 + 0.06 * dice(k, 4, 357), seed: dice(k, 5, 357), size: 0.05 + 0.08 * dice(k, 6, 357) };
        w.part(&ash[k as usize % 3], &mats.bright, Transform::from_scale(Vec3::ZERO), Some(mover));
    }
    // projecteurs qui fouillent la fumée
    for k in 0..3 {
        let a = (k as f32 + 0.35) / 3.0 * TAU;
        let p = center + Vec2::from_angle(a) * (half + 78.0);
        let mut m = Shape::default();
        for u in [Vec3::X, Vec3::Z] {
            let c = Vec3::new(1.0, 0.86, 0.62);
            m.quad([u * -0.7, u * 0.7, u * 6.5 + Vec3::Y * 130.0, u * -6.5 + Vec3::Y * 130.0], [c.extend(0.20), c.extend(0.20), c.extend(0.0), c.extend(0.0)]);
        }
        let m = w.meshes.add(m.mesh());
        w.part(&m, &mats.glow, Transform::default(), Some(Mover::Swing { hook: Vec3::new(p.x, 1.0, p.y), long: 0.0, angle: 0.55, speed: 0.23 + 0.06 * k as f32 }));
        kit.cube(place(p, 0.0), [-1.1, 0.0, -1.1], [1.1, 1.3, 1.1], STEEL);
    }

    // ── les combattants ──
    let sharp = |lo: Vec3, hi: Vec3, c: Vec3, w: &mut Maker| {
        let mut m = Shape::default();
        m.cube(lo, hi, c);
        w.meshes.add(m.mesh())
    };
    let arms = Arsenal {
        burnt: materials.add(StandardMaterial { base_color: Color::srgb(0.32, 0.28, 0.26), perceptual_roughness: 1.0, reflectance: 0.05, cull_mode: None, ..default() }),
        lit: mats.lit.clone(),
        bright: mats.bright.clone(),
        shell: sharp(Vec3::new(-0.10, -0.10, -1.6), Vec3::new(0.10, 0.10, 1.6), Vec3::new(1.0, 0.62, 0.16), w),
        rocket: sharp(Vec3::new(-0.13, -0.13, -0.5), Vec3::new(0.13, 0.13, 0.6), Vec3::new(1.0, 0.50, 0.12), w),
        bullet: sharp(Vec3::new(-0.05, -0.05, -1.3), Vec3::new(0.05, 0.05, 1.3), Vec3::new(1.0, 0.78, 0.30), w),
        cannon: asset_server.load("sounds/canon.ogg"),
    };
    let colors = [OLIVE, DESERT];
    let bodies: Vec<_> = colors.iter().map(|c| [0, 1, 2].map(|part| model(w, |k| tank_part(k, part, *c)))).collect();
    let flame = w.meshes.add(sheet(0.0, 0.4, 6.0, 7.5));
    let soot = w.meshes.add(sheet(1.0, 0.7, 17.0, 52.0));
    const TANK: f32 = 1.9;
    let count = WAR_TANKS.get();
    for k in 0..count {
        // un char sur quatre longe le circuit, les autres sont sur les fronts
        let route = if k % 4 == 0 || fronts.is_empty() {
            Route::lane(&lay, LANES[k / 4 % 2])
        } else {
            let (mid, half) = fronts[(k - k / 4 - 1) % fronts.len()];
            let half = half - 6.0 * dice(k as i32, 4, 360);
            Route { lo: mid - half, hi: mid + half }
        };
        let s = (k as f32 + 0.5 * dice(k as i32, 1, 360)) / count as f32 * route.length();
        let parts = &bodies[k % 2];
        let hull = w.commands.spawn((Transform::from_scale(Vec3::splat(TANK)), Visibility::default(), SceneryEntity, CircuitEntity)).id();
        let turret = w.commands.spawn((Transform::from_xyz(0.0, 1.25, -0.1), Visibility::default(), Turning)).id();
        let barrel = w.commands.spawn((Transform::from_xyz(0.0, 0.40, -1.5), Visibility::default(), Turning)).id();
        w.commands.entity(hull).add_child(turret);
        w.commands.entity(turret).add_child(barrel);
        let mut all = Vec::new();
        for (meshes, owner) in parts.iter().zip([hull, turret, barrel]) {
            for m in meshes {
                let e = w.commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(mats.lit.clone()), Transform::default())).id();
                w.commands.entity(owner).add_child(e);
                all.push(e);
            }
        }
        let plume = [(&flame, 1.2), (&soot, 1.8)].map(|(m, y)| {
            let e = w.commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(fires.mat.clone()), Transform::from_xyz(0.0, y, 0.0), Visibility::Hidden, bevy::pbr::NotShadowCaster, bevy::render::view::NoFrustumCulling)).id();
            w.commands.entity(hull).add_child(e);
            e
        });
        let speed = (2.0 + 1.6 * dice(k as i32, 2, 360)) * if k % 2 == 0 { 1.0 } else { -1.0 };
        w.commands.entity(hull).insert(Tank { s, speed, route, turret, barrel, aim: 0.0, lift: 0.0, kick: 0.0, cool: 1.0 + 4.0 * dice(k as i32, 3, 360), hp: 3, dead: 0.0, plume, parts: all });
    }
    let body = model(w, |k| chopper_body(k, Vec3::new(0.060, 0.070, 0.062)));
    let blades = w.meshes.add(rotor(5.2, 0.24, 4));
    let tail = w.meshes.add(rotor(1.0, 0.10, 4));
    let blur = {
        let mut m = Shape::default();
        m.halo(Vec3::ZERO, Vec3::X * 5.4, Vec3::Z * 5.4, Vec3::new(0.8, 0.7, 0.55), 0.10);
        w.meshes.add(m.mesh())
    };
    let count = WAR_CHOPPERS.get();
    for k in 0..count {
        let i = k as i32;
        // un seul hélicoptère sur cinq près du circuit
        let route = if k % 5 == 0 || fronts.is_empty() {
            Route::lane(&lay, 24.0 + 13.0 * dice(i, 1, 361))
        } else {
            let (mid, half) = fronts[(k - k / 5 - 1) % fronts.len()];
            Route { lo: mid - half * 0.8, hi: mid + half * 0.8 }
        };
        let s = (k as f32 + 0.3) / count as f32 * route.length();
        let (p, _) = route.point(0.0, s);
        let high = 11.0 + 6.0 * dice(i, 2, 361);
        let speed = (9.0 + 4.0 * dice(i, 3, 361)) * if k % 2 == 0 { 1.0 } else { -1.0 };
        let c = Chopper { s, speed, route, high, out: 0.0, yaw: 0.0, cool: 1.0 + 3.0 * dice(i, 4, 361), salvo: 0, burst: 0, next: 0.0, hp: 3, fall: None, gone: 0.0, seed: dice(i, 5, 361) };
        let hull = w.commands.spawn((Transform::from_xyz(p.x, high, p.y).with_scale(Vec3::splat(2.1)), Visibility::default(), c, SceneryEntity, CircuitEntity)).id();
        let mut parts: Vec<Entity> = body.iter().map(|m| w.commands.spawn((Mesh3d(m.clone()), MeshMaterial3d(mats.lit.clone()), Transform::default())).id()).collect();
        // (vitesse choisie pour que l'œil voie les pales tourner)
        let spin = |axis: Vec3, speed: f32| Mover::Spin { axis, base: if axis == Vec3::X { Quat::from_rotation_z(FRAC_PI_2) } else { Quat::IDENTITY }, speed };
        parts.push(w.commands.spawn((Mesh3d(blades.clone()), MeshMaterial3d(mats.lit.clone()), Transform::from_xyz(0.0, 0.5, 0.0), spin(Vec3::Y, 4.3), bevy::pbr::NotShadowCaster)).id());
        parts.push(w.commands.spawn((Mesh3d(blur.clone()), MeshMaterial3d(mats.glow.clone()), Transform::from_xyz(0.0, 0.52, 0.0), bevy::pbr::NotShadowCaster)).id());
        parts.push(w.commands.spawn((Mesh3d(tail.clone()), MeshMaterial3d(mats.lit.clone()), Transform::from_xyz(0.22, 0.55, 6.4), spin(Vec3::X, 6.1), bevy::pbr::NotShadowCaster)).id());
        for e in parts {
            w.commands.entity(hull).add_child(e);
        }
    }
    w.commands.insert_resource(arms);
    war_sky::spawn_dogfights(w);
    towers.spawn(w);
    kit.spawn(w);
}

pub(crate) fn material() -> WarMaterial {
    WarMaterial { war: live() }
}

// ───────────────────────────── On entend la guerre ─────────────────────────────

/// Boucles du décor : le front au loin (0), l'hélicoptère le plus proche (1)
#[derive(Component)]
pub(crate) struct WarNoise(pub(crate) usize);

#[allow(clippy::type_complexity)]
pub(crate) fn war_noise(
    mut commands: Commands,
    real: Res<Time<Real>>,
    asset_server: Res<AssetServer>,
    (settings, screen, listener): (Res<Settings>, Res<State<AppState>>, Res<Listener>),
    noise: Query<(Entity, &WarNoise, Option<&AudioSink>)>,
    choppers: Query<(&Chopper, &Transform)>,
    mut loud: Local<[f32; 2]>,
) {
    let here = theme() == Theme::War;
    let playing = here && *screen.get() == AppState::Playing;
    let close = choppers.iter().filter(|(c, _)| c.gone <= 0.0).filter_map(|(_, t)| listener.distance(t.translation)).fold(f32::INFINITY, f32::min);
    let rotor = 1.0 / (1.0 + (close / 32.0).powi(2));
    let targets = if playing { [0.9, 0.75 * rotor].map(|v| v * WAR_VOLUME.get()) } else { [0.0; 2] };
    let k = 1.0 - (-2.0 * real.delta_secs().min(0.05)).exp();
    for (l, t) in loud.iter_mut().zip(targets) {
        *l += (t - *l) * k;
    }
    if noise.is_empty() && here {
        for (n, file) in ["sounds/front.ogg", "sounds/helico.ogg"].into_iter().enumerate() {
            commands.spawn((AudioPlayer::new(asset_server.load(file)), PlaybackSettings::LOOP.with_volume(Volume::new(0.0)), WarNoise(n)));
        }
    }
    for (e, n, sink) in &noise {
        if !here && loud[n.0] < 0.01 {
            commands.entity(e).despawn_recursive();
        } else if let Some(s) = sink {
            s.set_volume(loud[n.0] * settings.sfx_gain());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les chars et la ville restent loin des murets, et rien ne traîne dessus
    #[test]
    fn la_bataille_reste_hors_de_la_piste() {
        let lay = TrackLayout::build(&CircuitData::base());
        for lane in LANES {
            for k in 0..400 {
                let (p, _) = lane_point(&lay, lane, k as f32 * 3.0);
                assert!(from_track(&lay, p) > SAFE, "char à {} m du muret", from_track(&lay, p));
            }
        }
        for (p, half) in fronts(&lay) {
            assert!(from_track(&lay, p) - half.length() > 45.0, "front trop près");
        }
        let mut taken = Vec::new();
        for p in spots(&lay, 60, 2.2, (0.0, 21.0), 344, &mut taken) {
            assert!(from_track(&lay, p) > 4.0);
            assert!(LANES.iter().all(|l| (away(&lay, p) - l).abs() > 6.0));
        }
        assert!(taken.len() > 20);
    }

    /// Le terrain ne monte pas contre les murets
    #[test]
    fn les_trous_d_obus_ne_touchent_pas_les_murets() {
        let lay = TrackLayout::build(&CircuitData::base());
        let (lo, hi) = lay.bounds;
        for k in 0..4000 {
            let p = lo - 20.0 + (hi - lo + 40.0) * Vec2::new(dice(k, 1, 1), dice(k, 2, 1));
            let usual = outside_height(&lay, p);
            let y = ground(&lay, p, usual);
            if from_track(&lay, p) < 1.0 {
                assert_eq!(y, usual);
            }
            assert!((-3.0..2.0).contains(&(y - usual)), "{y} au lieu de {usual}");
        }
    }
}

//! Le volcan : le circuit est une île de basalte sur un lac de lave, au fond
//! du cratère. Des rivières de magma descendent des falaises en cascades et
//! l'alimentent.

use super::*;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::render::mesh::MeshVertexBufferLayoutRef;
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderRef, ShaderType, SpecializedMeshPipelineError, TextureViewDescriptor, TextureViewDimension};

/// Côté d'une case des falaises, et hauteur d'une marche (m)
const CELL: f32 = 6.0;
const STEP: f32 = 3.0;
/// Le pied des falaises, et jusqu'où elles vont (m au-delà du circuit)
const FOOT: f32 = 62.0;
const REACH: f32 = 230.0;
/// Rivières : direction (tours), largeur (m)
const RIVERS: [(f32, f32); 7] = [(0.03, 11.0), (0.17, 8.0), (0.30, 13.0), (0.45, 9.0), (0.58, 12.0), (0.74, 8.0), (0.88, 14.0)];

const HOT: Vec3 = Vec3::new(1.0, 0.30, 0.04);

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct LavaMaterial {
    /// Vitesse du lac, vitesse des rivières, éclat, part de croûte sombre
    #[uniform(0)]
    params: Vec4,
}

impl Material for LavaMaterial {
    fn fragment_shader() -> ShaderRef {
        "shaders/lave.wgsl".into()
    }
}

fn params() -> Vec4 {
    Vec4::new(LAVA_LAKE_SPEED.get(), LAVA_RIVER_SPEED.get(), LAVA_GLOW.get(), LAVA_CRUST.get())
}

pub(crate) fn update_lava(mut lavas: ResMut<Assets<LavaMaterial>>, mut last: Local<Vec4>) {
    let now = params();
    if *last != now {
        *last = now;
        for (_, m) in lavas.iter_mut() {
            m.params = now;
        }
    }
}

// ───────────────────────── La lave peinte dans le ciel ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, ShaderType)]
struct SkyLava {
    params: Vec4,
    turn: Vec4,
}

/// Les coulées et les veines du panorama, qui se mettent à couler et à luire
/// (assets/shaders/ciel_lave.wgsl)
#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct SkyLavaMaterial {
    #[uniform(0)]
    lava: SkyLava,
    #[texture(1, dimension = "cube")]
    #[sampler(2)]
    chart: Handle<Image>,
}

impl Material for SkyLavaMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/ciel_lave.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/ciel_lave.wgsl".into()
    }
    // (la lave remplace le ciel, sa lueur s'y ajoute)
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    // (avant tous les autres effets transparents)
    fn depth_bias(&self) -> f32 {
        -200_000.0
    }
    fn specialize(_: &MaterialPipeline<Self>, d: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Component)]
pub(crate) struct SkyLavaCube;

/// La carte d'un ciel animé (6 faces empilées, comme le panorama), prête à
/// servir ; None tant qu'elle charge
pub(super) fn sky_chart(asset_server: &AssetServer, images: &mut Assets<Image>, chart: &mut Option<Handle<Image>>, file: &'static str) -> Option<Handle<Image>> {
    let handle = chart.get_or_insert_with(|| {
        asset_server.load_with_settings(file, |s: &mut bevy::image::ImageLoaderSettings| {
            s.is_srgb = false;
            s.sampler = ImageSampler::nearest();
        })
    });
    if images.get(&*handle)?.texture_descriptor.array_layer_count() == 1 {
        let img = images.get_mut(&*handle)?;
        if img.height() == img.width() * 6 {
            img.reinterpret_stacked_2d_as_array(6);
            img.texture_view_descriptor = Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
        }
        return None;
    }
    Some(handle.clone())
}

/// Pose la lave du ciel quand le panorama est celui du volcan
pub(crate) fn update_sky_lava(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    (mut images, mut meshes, mut mats): (ResMut<Assets<Image>>, ResMut<Assets<Mesh>>, ResMut<Assets<SkyLavaMaterial>>),
    (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>),
    cube: Query<(Entity, &MeshMaterial3d<SkyLavaMaterial>), With<SkyLavaCube>>,
    mut chart: Local<Option<Handle<Image>>>,
) {
    let wanted = theme() == Theme::Lava && LAVA_SKY.get() && in_match(screen.get(), &ret);
    if !wanted {
        for (e, _) in &cube {
            commands.entity(e).despawn();
        }
        *chart = None;
        return;
    }
    let turn = SUN_AZIMUTH.get().to_radians();
    let lava = SkyLava {
        params: Vec4::new(LAVA_SKY_SPEED.get(), LAVA_GLOW.get(), LAVA_SKY_GLOW.get(), SKY_BRIGHTNESS.get()),
        turn: Vec4::new(turn.cos(), turn.sin(), 0.0, 0.0),
    };
    if let Ok((_, m)) = cube.get_single() {
        if mats.get(&m.0).is_some_and(|m| m.lava != lava) {
            if let Some(m) = mats.get_mut(&m.0) {
                m.lava = lava;
            }
        }
        return;
    }
    let Some(chart) = sky_chart(&asset_server, &mut images, &mut chart, "skies/volcan_lave.png") else { return };
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_length(2.0))),
        MeshMaterial3d(mats.add(SkyLavaMaterial { lava, chart })),
        Transform::default(),
        bevy::pbr::NotShadowCaster,
        bevy::pbr::NotShadowReceiver,
        bevy::render::view::NoFrustumCulling,
        SkyLavaCube,
    ));
}

/// Le lac : tout ce qui n'est ni la piste ni sa berge
pub(crate) fn spawn_lake(w: &mut Maker, lo: Vec2, hi: Vec2) {
    const SIZE: f32 = 4.0;
    let y = LAVA_LEVEL.get();
    let lay = w.lay.clone();
    let mut m = Shape::default();
    let mut tile = |a: Vec2, b: Vec2| {
        let q = [Vec2::new(a.x, a.y), Vec2::new(a.x, b.y), Vec2::new(b.x, b.y), Vec2::new(b.x, a.y)];
        m.face(q.map(|p| Vec3::new(p.x, y, p.y)), Vec3::Y, [Vec4::ONE; 4], q.map(|p| p.to_array()));
    };
    let n = ((hi - lo) / SIZE).as_ivec2();
    // (jamais au ras d'un muret : la piste peut descendre plus bas que le lac)
    let shore = (LAVA_SHORE.get() * 0.6).max(2.0);
    let wet = |p: Vec2| lay.edge_distance(p) > shore;
    for j in 0..n.y {
        for i in 0..n.x {
            let a = lo + Vec2::new(i as f32, j as f32) * SIZE;
            if [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].iter().all(|(x, z)| wet(a + Vec2::new(*x, *z) * SIZE)) {
                tile(a, a + SIZE);
            }
        }
    }
    let far = Vec2::splat(300.0);
    tile(lo - far, Vec2::new(hi.x + far.x, lo.y));
    tile(Vec2::new(lo.x - far.x, hi.y), hi + far);
    tile(Vec2::new(lo.x - far.x, lo.y), Vec2::new(lo.x, hi.y));
    tile(Vec2::new(hi.x, lo.y), Vec2::new(hi.x + far.x, hi.y));
    spawn_lava(w, m);
}

fn spawn_lava(w: &mut Maker, m: Shape) {
    let mat = w.lavas.add(LavaMaterial { params: params() });
    w.commands.spawn((Mesh3d(w.meshes.add(m.mesh())), MeshMaterial3d(mat), Transform::default(), bevy::pbr::NotShadowCaster, bevy::pbr::NotShadowReceiver, SceneryEntity, CircuitEntity));
}

/// La rivière qui passe en `p` : place en travers (-1 à 1)
fn river(center: Vec2, half: Vec2, p: Vec2, away: f32) -> Option<f32> {
    // (angles mesurés sur un cercle : sinon elles seraient toutes sur les
    // grands côtés d'un circuit allongé)
    let q = (p - center) / half;
    let a = q.x.atan2(q.y) / TAU + 0.5;
    RIVERS.iter().enumerate().find_map(|(k, (at, wide))| {
        let bend = 9.0 * (away * 0.035 + k as f32 * 2.1).sin();
        let off = (a - at + 0.5).rem_euclid(1.0) - 0.5;
        let along = off * TAU * (p - center).length() + bend;
        let reach = wide * 0.72 + (1.0 - away / REACH).max(0.0) * 4.0;
        (along.abs() < reach).then_some(along / reach)
    })
}

/// Les falaises du cratère et leurs rivières, puis îlots et colonnes
pub(crate) fn spawn(w: &mut Maker) {
    let lay = w.lay.clone();
    let (lo, hi) = lay.bounds;
    let (center, half) = ((lo + hi) * 0.5, (hi - lo) * 0.5 + 40.0);
    let level = LAVA_LEVEL.get();
    let mut kit = Kit::new(center);
    let mut flow = Shape::default();
    let away = |p: Vec2| (lo - p).max(p - hi).max(Vec2::ZERO).length();
    let base = lo - Vec2::splat(REACH);
    let n = ((hi - lo + 2.0 * REACH) / CELL).ceil().as_ivec2();
    // hauteur d'une case, et si c'est une rivière
    let cell = |i: i32, j: i32| -> (f32, bool) {
        let p = base + (Vec2::new(i as f32, j as f32) + 0.5) * CELL;
        let d = away(p);
        let foot = FOOT + 26.0 * (noise(p, 46.0, 3) - 0.4);
        if d < foot || d > REACH {
            return (level - 2.0, false);
        }
        let rise = d - foot;
        let up = rise * 0.42 + (noise(p, 22.0, 4) - 0.35) * 15.0 * (rise / 20.0).min(1.0) + (noise(p, 60.0, 7) - 0.4) * 26.0 * (rise / 60.0).min(1.0);
        if river(center, half, p, d).is_some() {
            // le lit : régulier, creusé dans la falaise
            return (level + ((rise * 0.34 / STEP).floor() * STEP).max(0.0) + 0.35, true);
        }
        (level + (up / STEP).round().max(0.0) * STEP + 0.6, false)
    };
    let mut cells = Vec::with_capacity((n.x * n.y) as usize);
    for j in 0..n.y {
        for i in 0..n.x {
            cells.push(cell(i, j));
        }
    }
    let at = |i: i32, j: i32| if i < 0 || j < 0 || i >= n.x || j >= n.y { (-99.0, false) } else { cells[(j * n.x + i) as usize] };
    let rock = |i: i32, j: i32, h: f32| {
        let k = 0.75 + 0.5 * dice(i, j, 11);
        let warm = (1.0 - (h - level) / 26.0).clamp(0.0, 1.0).powi(2);
        // (rougi par la lave, tout en bas)
        rgb(0.36, 0.225, 0.18) * k + Vec3::new(0.10, 0.018, 0.0) * warm
    };
    for j in 0..n.y {
        for i in 0..n.x {
            let (h, wet) = at(i, j);
            if h < level {
                continue;
            }
            let a = base + Vec2::new(i as f32, j as f32) * CELL;
            let b = a + CELL;
            let top = [Vec3::new(a.x, h, a.y), Vec3::new(a.x, h, b.y), Vec3::new(b.x, h, b.y), Vec3::new(b.x, h, a.y)];
            let mid = (a + b) * 0.5;
            // le courant va vers le circuit
            let down = (center - mid).normalize_or(Vec2::X);
            let uv = |p: Vec3, drop: f32| [p.xz().dot(Vec2::new(-down.y, down.x)), 1000.0 - p.xz().distance(center) + drop];
            let color = rock(i, j, h);
            if wet {
                flow.face(top, Vec3::Y, [Vec4::new(0.0, 1.0, 1.0, 1.0); 4], top.map(|p| uv(p, 0.0)));
            } else {
                kit.at(Vec3::new(mid.x, 0.0, mid.y)).face(top, Vec3::Y, [color.extend(1.0); 4], [[0.0; 2]; 4]);
            }
            for (di, dj, p, q) in [(-1, 0, top[0], top[1]), (0, 1, top[1], top[2]), (1, 0, top[2], top[3]), (0, -1, top[3], top[0])] {
                let (g, _) = at(i + di, j + dj);
                let g = g.max(level - 1.0);
                if g >= h || (di as f32 * down.x + dj as f32 * down.y) < -0.75 {
                    continue; // caché, ou tourne le dos au circuit
                }
                let side = [p, q, Vec3::new(q.x, g, q.z), Vec3::new(p.x, g, p.z)];
                let out = Vec3::new(di as f32, 0.0, dj as f32);
                if wet && at(i + di, j + dj).1 {
                    let c = Vec4::new(0.0, 1.0, 1.0, 1.0);
                    flow.face(side, out, [c; 4], [uv(p, 0.0), uv(q, 0.0), uv(q, h - g), uv(p, h - g)]);
                } else {
                    let low = (color * 0.6 + Vec3::new(0.12, 0.02, 0.0) * (1.0 - (g - level) / 9.0).clamp(0.0, 1.0)).extend(1.0);
                    let high = (color * 0.85).extend(1.0);
                    kit.at(Vec3::new(mid.x, 0.0, mid.y)).face(side, out, [high, high, low, low], [[0.0; 2]; 4]);
                }
            }
            // lueur au-dessus des cascades
            if wet && (i + j) % 3 == 0 {
                kit.aura(Vec3::new(mid.x, h + 1.5, mid.y), 11.0, HOT, 0.13);
            }
        }
    }
    spawn_lava(w, flow);

    // colonnes de basalte et îlots, dans le lac
    let mut taken = Vec::new();
    for (k, p) in w.free_spots(34, 4.5, 46.0, 21, &mut taken).into_iter().enumerate() {
        let k = k as i32;
        for n in 0..5 + (dice(k, 1, 60) * 5.0) as i32 {
            let q = p + Vec2::new(dice(k, n, 61) - 0.5, dice(k, n, 62) - 0.5) * 7.0;
            let r = 0.9 + dice(k, n, 63);
            let h = 1.0 + dice(k, n, 64).powi(2) * if k % 3 == 0 { 15.0 } else { 5.0 };
            let c = rgb(0.24, 0.17, 0.16) * (0.7 + 0.6 * dice(k, n, 65));
            let s = Spot::new(Vec3::new(q.x, level - 1.0, q.y), 0.0);
            kit.cube(s, [-r, 0.0, -r], [r, h, r], c);
            kit.cube(s, [-r - 0.15, 0.0, -r - 0.15], [r + 0.15, 1.25, r + 0.15], rgb(0.55, 0.14, 0.05));
        }
    }

    // étincelles, jets de lave, et lueur du lac sur la piste
    let mats = w.mats.clone();
    let spark = |c: Vec3| {
        let mut m = Shape::default();
        m.cube(Vec3::splat(-0.5), Vec3::splat(0.5), c);
        m.mesh()
    };
    let embers = [Vec3::new(1.0, 0.35, 0.05), Vec3::new(1.0, 0.62, 0.15)].map(|c| w.meshes.add(spark(c)));
    for k in 0..LAVA_EMBERS.get() as i32 {
        let p = lo - 20.0 + (hi - lo + 40.0) * Vec2::new(dice(k, 1, 70), dice(k, 2, 70));
        let mover = Mover::Mote { from: Vec3::new(p.x, level, p.y), rise: 14.0 + 16.0 * dice(k, 3, 70), sway: 2.5, speed: 0.05 + 0.08 * dice(k, 4, 70), seed: dice(k, 5, 70), size: 0.10 + 0.14 * dice(k, 6, 70) };
        w.part(&embers[k as usize % 2], &mats.bright, Transform::from_scale(Vec3::ZERO), Some(mover));
    }
    for (k, p) in w.free_spots(9, 2.0, 40.0, 33, &mut taken).into_iter().enumerate() {
        let k = k as i32;
        for n in 0..7 {
            let a = dice(k, n, 80) * TAU;
            let vel = Vec3::new(a.cos() * 1.6, 7.0 + 5.0 * dice(k, n, 81), a.sin() * 1.6);
            let mover = Mover::Drop { from: Vec3::new(p.x, level, p.y), vel, every: 5.0 + 4.0 * dice(k, 0, 82), seed: dice(k, 0, 83) + n as f32 * 0.012, size: 0.35 + 0.4 * dice(k, n, 84) };
            w.part(&embers[n as usize % 2], &mats.bright, Transform::from_scale(Vec3::ZERO), Some(mover));
        }
    }
    let wanted = LAVA_LIGHTS.get();
    for k in 0..wanted {
        let u = (k as f32 + 0.5) / wanted as f32 * TAU;
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let p = lay.point(u, lay.mid_r + side * (lay.half_w + 6.0));
        if lay.edge_distance(p) > 3.0 {
            kit.lamps.push(Lamp { at: Vec3::new(p.x, 3.0, p.y), color: HOT, power: 900.0, range: 32.0 });
        }
    }
    kit.spawn(w);
}

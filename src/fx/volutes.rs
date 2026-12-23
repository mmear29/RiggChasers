//! Fumées et flammes en volutes : des simulations de fluide calculées une
//! fois pour toutes par `outils/fumees.rs`, rangées en planches de 8 x 8
//! images (assets/textures/volutes_*.png), et rejouées ici face à la caméra.
//!
//! Pour un nouvel effet : créer un [`Volute`] (planche, taille, durée,
//! teinte...), rien d'autre. Toutes les volutes de la scène sont dessinées
//! d'un seul coup : un maillage refait à chaque image, trié du plus loin au
//! plus près. La lumière du soleil et du ciel est dans
//! assets/shaders/volutes.wgsl.
//!
//! Réglage `VOLUTE_STYLE` : 0 = anciennes boules, 1 = réaliste, 2 = voxel.

use crate::world::surface::layered;
use crate::*;
use bevy::image::ImageLoaderSettings;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, NotShadowCaster};
use bevy::render::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderRef, ShaderType, SpecializedMeshPipelineError};
use bevy::render::view::NoFrustumCulling;

/// Les planches, dans l'ordre de [`Sheet`]
const SHEETS: [&str; 2] = ["textures/volutes_explosion.png", "textures/volutes_bouffee.png"];
const FRAMES: f32 = 63.0;
/// Les images d'une planche sont plus serrées au début (comme dans l'outil)
const PACE: f32 = 1.4;
/// Jamais plus de volutes que ça à l'écran (les plus vieilles s'en vont)
const MAX: usize = 400;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Sheet {
    /// Boule de feu qui monte en champignon, posée au sol (`pos` : le sol)
    Explosion,
    /// Une bouffée de fumée (`pos` : son milieu)
    Puff,
}

#[derive(Component, Clone)]
pub(crate) struct Volute {
    pub(crate) sheet: Sheet,
    pub(crate) pos: Vec3,
    pub(crate) drift: Vec3,
    pub(crate) age: f32,
    pub(crate) life: f32,
    /// Côté de l'image (m) au début et à la fin ; la fumée en occupe les deux tiers
    pub(crate) size: (f32, f32),
    pub(crate) turn: f32,
    /// Image retournée (deux fois plus de formes différentes)
    pub(crate) flip: bool,
    pub(crate) tint: Vec3,
    pub(crate) opacity: f32,
}

impl Volute {
    pub(crate) fn explosion(ground: Vec3, power: f32, seed: u32) -> Self {
        let size = VOLUTE_BOOM_SIZE.get() * power;
        Volute {
            sheet: Sheet::Explosion,
            pos: ground,
            drift: Vec3::ZERO,
            age: 0.0,
            life: VOLUTE_BOOM_LIFE.get(),
            size: (size, size),
            turn: 0.0,
            flip: seed % 2 == 0,
            tint: Vec3::splat(0.075),
            opacity: 1.0,
        }
    }
    /// Une bouffée ; `seed` en change la forme
    pub(crate) fn puff(pos: Vec3, drift: Vec3, seed: u32) -> Self {
        let r = |k: u32| (seed.wrapping_mul(2654435761).wrapping_add(k.wrapping_mul(1013904223)) >> 8 & 0xffff) as f32 / 65535.0;
        let k = 0.8 + 0.4 * r(1);
        Volute {
            sheet: Sheet::Puff,
            pos,
            drift,
            age: 0.0,
            life: VOLUTE_SMOKE_LIFE.get() * k,
            size: (1.3 * k, VOLUTE_SMOKE_SIZE.get() * k),
            turn: (r(2) - 0.5) * 1.6,
            flip: r(3) < 0.5,
            tint: Vec3::splat(0.05),
            opacity: 0.85,
        }
    }
}

/// Lueur d'une explosion sur le décor : vive, puis elle s'éteint
#[derive(Component)]
pub(crate) struct BoomGlow {
    age: f32,
    power: f32,
}

pub(crate) fn spawn_boom_volute(commands: &mut Commands, ground: Vec3, power: f32, seed: u32) {
    commands.spawn(Volute::explosion(ground, power, seed));
    commands.spawn((
        PointLight { color: Color::srgb(1.0, 0.62, 0.25), intensity: 0.0, range: 24.0 * power, shadows_enabled: false, ..default() },
        Transform::from_translation(ground + Vec3::Y * 2.0 * power),
        BoomGlow { age: 0.0, power },
    ));
}

pub(crate) fn fade_boom_glow(time: Res<Time>, mut commands: Commands, mut q: Query<(Entity, &mut BoomGlow, &mut PointLight)>) {
    for (e, mut g, mut light) in &mut q {
        g.age += time.delta_secs();
        let k = 1.0 - g.age / (VOLUTE_BOOM_LIFE.get() * 0.45);
        if k <= 0.0 {
            commands.entity(e).despawn();
            continue;
        }
        light.intensity = VOLUTE_BOOM_LIGHT.get() * 1.0e6 * g.power * k * k * (g.age * 25.0).min(1.0);
    }
}

// ───────────────────────────── Matière ─────────────────────────────

#[derive(ShaderType, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct VoluteParams {
    /// Direction du soleil, et style (1 réaliste, 2 voxel)
    sun_dir: Vec4,
    sun: Vec4,
    ambient: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub(crate) struct VoluteMaterial {
    #[uniform(0)]
    params: VoluteParams,
    #[texture(1, dimension = "2d_array")]
    #[sampler(2)]
    sheets: Handle<Image>,
}

impl Material for VoluteMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/volutes.wgsl".into()
    }
    fn fragment_shader() -> ShaderRef {
        "shaders/volutes.wgsl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn specialize(_: &MaterialPipeline<Self>, d: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_1.at_shader_location(2),
            Mesh::ATTRIBUTE_TANGENT.at_shader_location(3),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(4),
        ])?];
        d.primitive.cull_mode = None;
        Ok(())
    }
}

/// Le maillage qui dessine toutes les volutes
#[derive(Resource)]
pub(crate) struct VoluteCloud {
    entity: Entity,
    mesh: Handle<Mesh>,
    material: Handle<VoluteMaterial>,
    /// Planches en cours de chargement
    loading: Vec<Handle<Image>>,
}

fn empty_mesh() -> Mesh {
    // (toujours tous les attributs : la matière les attend)
    fill(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()), &[])
}

/// Quatre sommets par volute : tous à son centre, c'est la matière qui les
/// écarte face à la caméra (chaque caméra a sa vue, le reflet de la vitrine aussi)
fn fill(mut mesh: Mesh, list: &[&Volute]) -> Mesh {
    let n = list.len().max(1) * 4;
    let (mut pos, mut corner, mut frame, mut shape, mut tint) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    let pixel = VOLUTE_PIXEL.get().max(0.02);
    for v in list {
        let k = (v.age / v.life).clamp(0.0, 1.0);
        let size = v.size.0 + (v.size.1 - v.size.0) * (1.0 - (1.0 - k) * (1.0 - k));
        // (nombre de gros carrés fixe pendant toute la vie de la volute : ils
        // ne glissent pas les uns sur les autres)
        let cells = ((v.size.0 + v.size.1) * 0.5 / pixel).round().clamp(6.0, 96.0);
        // apparition et effacement en douceur
        let shown = v.opacity * if v.sheet == Sheet::Puff { (k * 9.0).min(1.0) } else { 1.0 } * ((1.0 - k) / 0.45).min(1.0);
        for c in [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]] {
            pos.push(v.pos.to_array());
            corner.push(c);
            frame.push([k.powf(1.0 / PACE) * FRAMES, v.sheet as u8 as f32]);
            shape.push([if v.flip { -size } else { size }, v.turn, cells, 0.0]);
            tint.push([v.tint.x, v.tint.y, v.tint.z, shown]);
        }
    }
    if list.is_empty() {
        pos = vec![[0.0; 3]; 4];
        corner = vec![[0.0; 2]; 4];
        frame = vec![[0.0; 2]; 4];
        shape = vec![[0.0; 4]; 4];
        tint = vec![[0.0; 4]; 4];
    }
    let idx: Vec<u32> = (0..pos.len() as u32 / 4).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| q * 4 + i)).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, corner);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, frame);
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, shape);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, tint);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

pub(crate) fn setup_volutes(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<VoluteMaterial>>,
) {
    let loading = SHEETS
        .map(|f| {
            asset_server.load_with_settings(f, |s: &mut ImageLoaderSettings| {
                s.is_srgb = false;
                s.asset_usage = RenderAssetUsages::MAIN_WORLD;
            })
        })
        .to_vec();
    let mesh = meshes.add(empty_mesh());
    // (en attendant les planches : rien de visible)
    let material = materials.add(VoluteMaterial { params: default(), sheets: images.add(layered(1, SHEETS.len() as u32, &[0; 4 * SHEETS.len()])) });
    let entity = commands
        .spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::default(), Visibility::Hidden, NoFrustumCulling, NotShadowCaster))
        .id();
    commands.insert_resource(VoluteCloud { entity, mesh, material, loading });
}

/// Planches arrivées, ciel ou réglages changés : la matière suit
pub(crate) fn update_volute_material(
    mut cloud: ResMut<VoluteCloud>,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<VoluteMaterial>>,
    ambient: Res<AmbientLight>,
    suns: Query<(&DirectionalLight, &Transform)>,
    mut last: Local<Option<VoluteParams>>,
) {
    let mut sheets = None;
    if cloud.loading.iter().any(|h| asset_server.load_state(h).is_failed()) {
        warn!("planches de fumée introuvables : pas de volutes");
        cloud.loading.clear();
    } else if !cloud.loading.is_empty() && cloud.loading.iter().all(|h| images.contains(h)) {
        let all: Vec<&Image> = cloud.loading.iter().filter_map(|h| images.get(h)).collect();
        let s = all[0].width();
        if s.is_power_of_two() && all.iter().all(|i| i.width() == s && i.data.len() == (s * s * 4) as usize) {
            let data: Vec<u8> = all.iter().flat_map(|i| i.data.iter().copied()).collect();
            sheets = Some(layered(s, SHEETS.len() as u32, &data));
        } else {
            warn!("planches de fumée : taille ou format inattendu");
        }
        cloud.loading.clear();
    }
    // (l'image finale n'est pas en HDR : le plein jour vaut ici environ 1)
    let color = |c: Color, k: f32| {
        let c = c.to_linear();
        Vec4::new(c.red * k, c.green * k, c.blue * k, 0.0)
    };
    let mut p = VoluteParams { ambient: color(ambient.color, ambient.brightness / 400.0), ..default() };
    if let Ok((light, tf)) = suns.get_single() {
        p.sun_dir = tf.back().extend(0.0);
        p.sun = color(light.color, light.illuminance / 12000.0);
    }
    p.sun_dir.w = VOLUTE_STYLE.get() as f32;
    if sheets.is_none() && *last == Some(p) {
        return;
    }
    let sheets = sheets.map(|i| images.add(i));
    let Some(m) = materials.get_mut(&cloud.material) else { return };
    if let Some(h) = sheets {
        m.sheets = h;
    }
    m.params = p;
    *last = Some(p);
}

/// Fait vivre les volutes et refait le maillage qui les dessine toutes
pub(crate) fn update_volutes(
    time: Res<Time>,
    mut commands: Commands,
    cloud: Res<VoluteCloud>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<(Entity, &mut Volute)>,
    cam: Query<&Transform, (With<Camera3d>, Without<crate::world::station_lights::MirrorCamera>)>,
    mut place: Query<(&mut Transform, &mut Visibility), (With<MeshMaterial3d<VoluteMaterial>>, Without<Camera3d>)>,
) {
    let dt = time.delta_secs();
    let extra = q.iter().len().saturating_sub(MAX);
    if extra > 0 {
        let mut ages: Vec<_> = q.iter().map(|(e, v)| (v.age, e)).collect();
        ages.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, e) in &ages[..extra] {
            commands.entity(*e).despawn();
        }
    }
    for (e, mut v) in &mut q {
        v.age += dt;
        if v.age >= v.life {
            commands.entity(e).despawn();
            continue;
        }
        let step = v.drift * dt;
        v.pos += step;
        v.drift *= (-1.5 * dt).exp();
        if v.sheet == Sheet::Puff {
            v.pos.y += 0.8 * dt;
        }
    }
    let eye = cam.get_single().map_or(Vec3::ZERO, |t| t.translation);
    let mut list: Vec<&Volute> = q.iter().map(|(_, v)| v).filter(|v| v.age < v.life).collect();
    let Ok((mut tf, mut vis)) = place.get_mut(cloud.entity) else { return };
    let want = if list.is_empty() { Visibility::Hidden } else { Visibility::Inherited };
    if *vis != want {
        *vis = want;
    }
    if list.is_empty() {
        return;
    }
    list.sort_by(|a, b| b.pos.distance_squared(eye).total_cmp(&a.pos.distance_squared(eye)));
    // (sert seulement au tri avec les autres objets transparents : vitres, halos)
    tf.translation = list.iter().map(|v| v.pos).sum::<Vec3>() / list.len() as f32;
    meshes.insert(&cloud.mesh, fill(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()), &list));
}

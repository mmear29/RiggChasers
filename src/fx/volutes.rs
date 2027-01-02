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
//! Réglage `VOLUTE_STYLE` : 1 = réaliste, 2 = voxel.

use crate::world::surface::layered;
use crate::*;
use bevy::image::{ImageSampler, ImageType};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey, NotShadowCaster};
use bevy::render::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::render::render_resource::{AsBindGroup, RenderPipelineDescriptor, ShaderRef, ShaderType, SpecializedMeshPipelineError};
use bevy::render::view::NoFrustumCulling;
use bevy::tasks::futures_lite::future::{block_on, poll_once};
use bevy::tasks::{AsyncComputeTaskPool, Task};

/// Les planches, dans l'ordre de [`Sheet`]. Elles sont dans le programme
/// lui-même, comme la matière : sur un autre PC, un fichier manquant ou abîmé
/// ferait disparaître toutes les flammes
const SHEETS: [&[u8]; 9] = [
    include_bytes!("../../assets/textures/volutes_explosion.png"),
    include_bytes!("../../assets/textures/volutes_gerbe.png"),
    include_bytes!("../../assets/textures/volutes_chapelet.png"),
    include_bytes!("../../assets/textures/volutes_couronne.png"),
    include_bytes!("../../assets/textures/volutes_bouffee.png"),
    include_bytes!("../../assets/textures/volutes_jet_droit.png"),
    include_bytes!("../../assets/textures/volutes_jet_fou.png"),
    include_bytes!("../../assets/textures/volutes_jet_pulse.png"),
    // les quatre explosions vues d'en haut, un quart de la planche chacune
    // (la matière les choisit toute seule pour une caméra qui regarde vers le bas)
    include_bytes!("../../assets/textures/volutes_dessus.png"),
];
/// La matière (assets/shaders/volutes.wgsl), voir `setup_shader`
const SHADER: Handle<Shader> = Handle::weak_from_u128(0x5269_6e67_566f_6c75_7465_7301);

pub(crate) fn setup_shader(app: &mut App) {
    bevy::asset::load_internal_asset!(app, SHADER, "../../assets/shaders/volutes.wgsl", Shader::from_wgsl);
}
/// Explosions et flammes de pot différentes : une est tirée au sort à chaque fois
pub(crate) const BOOMS: u8 = 4;
pub(crate) const JETS: u8 = 3;
const FRAMES: f32 = 63.0;
/// Les images d'une planche sont plus serrées au début (comme dans l'outil)
const PACE: f32 = 1.4;
/// Jamais plus de volutes que ça à l'écran (les plus vieilles s'en vont)
const MAX: usize = 400;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Sheet {
    /// Une des explosions, posée au sol (`pos` : le sol)
    Explosion(u8),
    /// Une bouffée de fumée (`pos` : son milieu)
    Puff,
    /// Flamme en boucle qui sort de `pos` dans la direction `axis`, deux fois
    /// moins large que longue ; elle ne s'arrête que si on la retire
    Jet(u8),
}

impl Sheet {
    /// Sa couche dans la texture
    fn layer(self) -> f32 {
        (match self {
            Sheet::Explosion(k) => k % BOOMS,
            Sheet::Puff => BOOMS,
            Sheet::Jet(k) => BOOMS + 1 + k % JETS,
        }) as f32
    }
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
    pub(crate) axis: Vec3,
    /// Explosion : seulement le feu (la fumée est faite en volume)
    pub(crate) fire_only: bool,
}

impl Volute {
    /// `kind` : laquelle des explosions (0 à `BOOMS` - 1)
    pub(crate) fn explosion(kind: u8, ground: Vec3, power: f32, seed: u32) -> Self {
        let size = VOLUTE_BOOM_SIZE.get() * power;
        Volute {
            sheet: Sheet::Explosion(kind),
            pos: ground,
            drift: Vec3::ZERO,
            age: 0.0,
            life: VOLUTE_BOOM_LIFE.get(),
            size: (size, size),
            turn: 0.0,
            flip: seed % 2 == 0,
            tint: Vec3::splat(0.075),
            opacity: 1.0,
            axis: Vec3::ZERO,
            fire_only: false,
        }
    }
    /// Flamme d'un pot d'échappement ; place, direction et taille sont à
    /// donner à chaque image
    pub(crate) fn jet(kind: u8, phase: f32) -> Self {
        Volute { sheet: Sheet::Jet(kind), age: phase, life: f32::MAX, flip: phase > 0.5, ..Self::explosion(0, Vec3::ZERO, 1.0, 0) }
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
            life: 1.9 * k,
            size: (1.3 * k, VOLUTE_SMOKE_SIZE.get() * k),
            turn: (r(2) - 0.5) * 1.6,
            flip: r(3) < 0.5,
            tint: Vec3::splat(0.05),
            opacity: 0.85,
            axis: Vec3::ZERO,
            fire_only: false,
        }
    }
}

/// Lueur d'une explosion sur le décor : vive, puis elle s'éteint
#[derive(Component)]
pub(crate) struct BoomGlow {
    age: f32,
    power: f32,
}

pub(crate) fn spawn_boom_volute(commands: &mut Commands, ground: Vec3, power: f32, seed: &mut u32, fire_only: bool) {
    let kind = (rand01(seed) * BOOMS as f32) as u8 % BOOMS;
    commands.spawn(Volute { fire_only, ..Volute::explosion(kind, ground, power, *seed >> 8) });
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

/// Style voxel : les blocs sont francs, ils cachent ce qui est derrière eux
/// (la fumée en volume se mêle ainsi vraiment aux flammes)
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct VoluteKey {
    solid: bool,
}

impl From<&VoluteMaterial> for VoluteKey {
    fn from(m: &VoluteMaterial) -> Self {
        VoluteKey { solid: m.params.sun_dir.w > 1.5 }
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(VoluteKey)]
pub(crate) struct VoluteMaterial {
    #[uniform(0)]
    params: VoluteParams,
    #[texture(1, dimension = "2d_array")]
    #[sampler(2)]
    sheets: Handle<Image>,
}

impl Material for VoluteMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
    fn specialize(_: &MaterialPipeline<Self>, d: &mut RenderPipelineDescriptor, layout: &MeshVertexBufferLayoutRef, key: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        d.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_1.at_shader_location(2),
            Mesh::ATTRIBUTE_TANGENT.at_shader_location(3),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(4),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(5),
        ])?];
        if let Some(depth) = d.depth_stencil.as_mut().filter(|_| key.bind_group_data.solid) {
            depth.depth_write_enabled = true;
        }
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
    /// Planches en préparation, à côté du jeu
    loading: Option<Task<Option<Image>>>,
    /// Le maillage ne contient aucune volute
    empty: bool,
}

fn empty_mesh() -> Mesh {
    // (toujours tous les attributs : la matière les attend)
    fill(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()), &[])
}

/// Quatre sommets par volute : tous à son centre, c'est la matière qui les
/// écarte face à la caméra (chaque caméra a sa vue, le reflet de la vitrine aussi)
fn fill(mut mesh: Mesh, list: &[&Volute]) -> Mesh {
    let n = list.len().max(1) * 4;
    let (mut pos, mut corner, mut frame, mut shape, mut tint, mut axis) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    let pixel = VOLUTE_PIXEL.get().max(0.02);
    for v in list {
        let k = (v.age / v.life).clamp(0.0, 1.0);
        let size = v.size.0 + (v.size.1 - v.size.0) * (1.0 - (1.0 - k) * (1.0 - k));
        // (nombre de gros carrés fixe pendant toute la vie de la volute : ils
        // ne glissent pas les uns sur les autres)
        let jet = matches!(v.sheet, Sheet::Jet(_));
        let cells = if jet {
            // (d'après sa longueur réglée : elle s'allume sans que ses carrés changent)
            (ECHAP_FLAME_SIZE.get() / ECHAP_FLAME_PIXEL.get().max(0.01)).round().clamp(8.0, 256.0)
        } else {
            ((v.size.0 + v.size.1) * 0.5 / pixel).round().clamp(6.0, 200.0)
        };
        // apparition et effacement en douceur
        let shown = v.opacity * if v.sheet == Sheet::Puff { (k * 9.0).min(1.0) } else { 1.0 } * ((1.0 - k) / 0.45).min(1.0);
        // (une flamme tourne en boucle, 60 images par seconde)
        let image = if jet { v.age * 60.0 % 64.0 } else { k.powf(1.0 / PACE) * FRAMES };
        for c in [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]] {
            pos.push((v.pos - Vec3::Y * crate::sphere::drop_at(v.pos.xz())).to_array());
            corner.push(c);
            frame.push([image, v.sheet.layer()]);
            shape.push([if v.flip { -size } else { size }, v.turn, cells, if jet { ECHAP_FLAME_WIDTH.get() } else { v.fire_only as u8 as f32 }]);
            axis.push(v.axis.to_array());
            tint.push([v.tint.x, v.tint.y, v.tint.z, shown]);
        }
    }
    if list.is_empty() {
        pos = vec![[0.0; 3]; 4];
        corner = vec![[0.0; 2]; 4];
        frame = vec![[0.0; 2]; 4];
        shape = vec![[0.0; 4]; 4];
        tint = vec![[0.0; 4]; 4];
        axis = vec![[0.0; 3]; 4];
    }
    let idx: Vec<u32> = (0..pos.len() as u32 / 4).flat_map(|q| [0, 1, 2, 0, 2, 3].map(|i| q * 4 + i)).collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, corner);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, frame);
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, shape);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, tint);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, axis);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

pub(crate) fn setup_volutes(
    mut commands: Commands,
    graphics: Res<Graphics>,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<VoluteMaterial>>,
) {
    // (petites configurations : images deux fois plus petites, quatre fois
    // moins de mémoire graphique)
    let small = graphics.smoke != SmokeSystem::Volumes;
    let loading = Some(AsyncComputeTaskPool::get().spawn(async move { read_sheets(small) }));
    // (jamais caché, même vide : la carte graphique prépare ainsi la matière dès
    // le menu ; sinon, sur un PC lent, le premier booster finit avant ses flammes)
    let mesh = meshes.add(empty_mesh());
    // (en attendant les planches : rien de visible)
    let material = materials.add(VoluteMaterial { params: default(), sheets: images.add(layered(1, SHEETS.len() as u32, &[0; 4 * SHEETS.len()])) });
    let entity = commands
        .spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), Transform::default(), NoFrustumCulling, NotShadowCaster))
        .id();
    commands.insert_resource(VoluteCloud { entity, mesh, material, loading, empty: true });
}

/// Des images carrées RGBA de côté `s`, réduites de moitié
fn halved(data: &[u8], s: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 4);
    for image in data.chunks_exact(s * s * 4) {
        for (y, x) in (0..s / 2).flat_map(|y| (0..s / 2).map(move |x| (y, x))) {
            let at = |dy: usize, dx: usize| ((y * 2 + dy) * s + x * 2 + dx) * 4;
            let four = [at(0, 0), at(0, 1), at(1, 0), at(1, 1)];
            out.extend((0..4).map(|c| (four.iter().map(|i| image[i + c] as u32).sum::<u32>() / 4) as u8));
        }
    }
    out
}

/// Toutes les planches, prêtes pour la carte graphique
fn read_sheets(small: bool) -> Option<Image> {
    let mut data = Vec::new();
    let mut side = 0;
    for (n, bytes) in SHEETS.iter().enumerate() {
        let img = Image::from_buffer(bytes, ImageType::Extension("png"), default(), false, ImageSampler::Default, RenderAssetUsages::MAIN_WORLD).ok()?;
        let s = img.width();
        if !s.is_power_of_two() || (n > 0 && s != side) || img.data.len() != (s * s * 4) as usize {
            return None;
        }
        side = s;
        if small {
            data.extend(halved(&img.data, s as usize));
        } else {
            data.extend(img.data);
        }
    }
    Some(layered(if small { side / 2 } else { side }, SHEETS.len() as u32, &data))
}

/// Planches arrivées, ciel ou réglages changés : la matière suit
pub(crate) fn update_volute_material(
    mut cloud: ResMut<VoluteCloud>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<VoluteMaterial>>,
    ambient: Res<AmbientLight>,
    suns: Query<(&DirectionalLight, &Transform)>,
    mut last: Local<Option<VoluteParams>>,
) {
    let mut sheets = None;
    if let Some(done) = cloud.loading.as_mut().and_then(|t| block_on(poll_once(t))) {
        cloud.loading = None;
        if done.is_none() {
            warn!("planches de fumée : taille ou format inattendu");
        }
        sheets = done;
    }
    // (couleurs telles qu'à l'écran, même en HDR : le plein jour vaut environ 1)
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
    mut cloud: ResMut<VoluteCloud>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut q: Query<(Entity, &mut Volute)>,
    cam: Query<&Transform, (With<Camera3d>, With<PlayerView>)>,
    mut place: Query<&mut Transform, (With<MeshMaterial3d<VoluteMaterial>>, Without<Camera3d>)>,
) {
    let dt = time.delta_secs();
    let extra = q.iter().len().saturating_sub(MAX);
    if extra > 0 {
        // (pas les flammes : elles durent tant que leur booster ou leur roquette)
        let mut ages: Vec<_> = q.iter().filter(|(_, v)| !matches!(v.sheet, Sheet::Jet(_))).map(|(e, v)| (v.age, e)).collect();
        ages.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, e) in ages.iter().take(extra) {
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
            // (elle monte de moins en moins)
            v.pos.y += 0.8 * (-v.age * 0.6).exp() * dt;
        }
    }
    // (plusieurs vues : du plus loin au plus près de la caméra la plus proche)
    let eyes: Vec<Vec3> = cam.iter().map(|t| t.translation).collect();
    let far = |p: Vec3| eyes.iter().map(|e| e.distance_squared(p)).min_by(f32::total_cmp).unwrap_or(0.0);
    let mut list: Vec<&Volute> = q.iter().map(|(_, v)| v).filter(|v| v.age < v.life).collect();
    if list.is_empty() {
        if !std::mem::replace(&mut cloud.empty, true) {
            meshes.insert(&cloud.mesh, empty_mesh());
        }
        return;
    }
    cloud.empty = false;
    let Ok(mut tf) = place.get_mut(cloud.entity) else { return };
    list.sort_by(|a, b| far(b.pos).total_cmp(&far(a.pos)));
    // (sert seulement au tri avec les autres objets transparents : vitres, halos)
    tf.translation = list.iter().map(|v| v.pos).sum::<Vec3>() / list.len() as f32;
    meshes.insert(&cloud.mesh, fill(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default()), &list));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Les neuf planches du programme se lisent, en grand et en petit
    #[test]
    fn les_planches_se_lisent() {
        let img = read_sheets(true).expect("planches illisibles");
        assert_eq!(img.texture_descriptor.size.depth_or_array_layers, SHEETS.len() as u32);
        assert!(img.width() >= 512);
    }
}

//! Affichage de la fumée volumétrique (calculée dans smoke_field.rs) : une
//! seule passe en plein écran, après le décor. Chaque pixel suit son rayon de
//! bloc en bloc (assets/shaders/fumigene.wgsl) et s'arrête sur le décor grâce
//! à sa profondeur. Rien n'est dessiné quand il n'y a pas de fumée.
//!
//! Deux textures 3D : `table` dit où est rangé chaque paquet de cases autour
//! de la caméra (0 : pas de fumée), `atlas` contient leurs densités et `tint`
//! leurs couleurs et leur chaleur.

use crate::fx::smoke_field::{in_parallel, SmokeField, B, MAX_BRICKS};
use crate::*;
use bevy::core_pipeline::core_3d::graph::{Core3d, Node3d};
use bevy::core_pipeline::fullscreen_vertex_shader::fullscreen_shader_vertex_state;
use bevy::ecs::query::QueryItem;
use bevy::render::camera::ExtractedCamera;
use bevy::render::extract_resource::{ExtractResource, ExtractResourcePlugin};
use bevy::render::render_graph::{NodeRunError, RenderGraphApp, RenderGraphContext, RenderLabel, ViewNode, ViewNodeRunner};
use bevy::render::render_resource::binding_types::{sampler, texture_3d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue};
use bevy::render::view::{ViewDepthTexture, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Render, RenderApp, RenderSet};
use std::sync::Arc;

const SHADER: &str = "shaders/fumigene.wgsl";
/// Paquets rangés dans `table`, en x, y, z (au-delà : trop loin pour être vu)
const TABLE: UVec3 = UVec3::new(128, 16, 128);
/// Paquets rangés dans `atlas`, en x et y ; chacun a une case de bord
const SHELF: usize = 16;
const PAD: usize = B + 2;
const EMPTY: u16 = u16::MAX;

#[derive(ShaderType, Clone, Copy, Default)]
struct SmokeParams {
    /// Direction du soleil ; w : côté d'une case (m)
    sun_dir: Vec4,
    /// Couleurs ; w : opacité par mètre / finesse
    sun: Vec4,
    ambient: Vec4,
    /// Irrégularité des bords, opacité des fumées légères devant sa voiture,
    /// vue de haut : rayon dégagé autour d'elle
    more: Vec4,
    /// Boîte qui contient toute la fumée ; w : distance dégagée / relief
    lo: Vec4,
    hi: Vec4,
    /// Sphère : la voiture (x, z), courbure du sol (1 / m ; 0 : plat)
    bend: Vec4,
}

#[derive(Resource, Clone, Default, ExtractResource)]
pub(crate) struct SmokeFrame {
    shown: bool,
    version: u32,
    params: SmokeParams,
    table: Arc<Vec<u16>>,
    atlas: Arc<Vec<[u8; 2]>>,
    tint: Arc<Vec<[u8; 4]>>,
    /// Couches d'atlas utilisées
    layers: u32,
}

pub(crate) struct SmokeRenderPlugin;

#[derive(RenderLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct SmokeLabel;

impl Plugin for SmokeRenderPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<SmokeFrame>()
            .add_plugins(ExtractResourcePlugin::<SmokeFrame>::default())
            .add_systems(Update, read_depth)
            // (tout à la fin : la caméra ne bougera plus)
            .add_systems(Last, prepare_frame);
        // (chargé dès le départ, pour ne pas hoqueter à la première fumée)
        let shader = app.world().resource::<AssetServer>().load::<Shader>(SHADER);
        app.insert_resource(SmokeShader(shader));
    }
    fn finish(&self, app: &mut App) {
        let Some(shader) = app.world().get_resource::<SmokeShader>().map(|s| s.0.clone()) else { return };
        // (pas de carte graphique dans la simulation sans fenêtre)
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        if render.world().get_resource::<RenderDevice>().is_none() {
            return;
        }
        let gpu = SmokeGpu::new(render.world(), shader);
        render
            .insert_resource(gpu)
            .init_resource::<SpecializedRenderPipelines<SmokeGpu>>()
            .add_systems(Render, (choose_pipelines.in_set(RenderSet::Prepare), upload.in_set(RenderSet::PrepareResources)))
            .add_render_graph_node::<ViewNodeRunner<SmokeNode>>(Core3d, SmokeLabel)
            .add_render_graph_edges(Core3d, (Node3d::MainTransparentPass, SmokeLabel, Node3d::EndMainPass));
    }
}

#[derive(Resource)]
struct SmokeShader(Handle<Shader>);

/// La caméra du jeu laisse lire sa profondeur (pas celle du reflet de la
/// vitrine : pas de fumée dans le miroir)
fn read_depth(mut cams: Query<&mut Camera3d, (Added<Camera3d>, With<PlayerView>)>) {
    for mut cam in &mut cams {
        let usages: TextureUsages = cam.depth_texture_usages.into();
        cam.depth_texture_usages = (usages | TextureUsages::TEXTURE_BINDING).into();
    }
}

/// Range la fumée pour la carte graphique, et suit la lumière du ciel
fn prepare_frame(
    field: Res<SmokeField>,
    mut frame: ResMut<SmokeFrame>,
    graphics: Res<Graphics>,
    ambient: Res<AmbientLight>,
    suns: Query<(&DirectionalLight, &Transform), Without<Camera3d>>,
    cams: Query<(&PlayerView, &Transform), With<Camera3d>>,
    screen: Res<State<AppState>>,
    (views, cars): (Res<Views>, Query<&Transform, (Or<(With<DrivenCar>, With<RemoteCar>)>, Without<Camera3d>)>),
) {
    let shown = !field.is_empty() && graphics.smoke == SmokeSystem::Volumes;
    if frame.shown != shown {
        frame.shown = shown;
    }
    if !shown {
        return;
    }
    let color = |c: Color, k: f32, w: f32| {
        let c = c.to_linear();
        Vec4::new(c.red * k, c.green * k, c.blue * k, w)
    };
    let side = field.cell * B as f32;
    // (au Garage, la voiture suivie est celle du bac à sable, loin en dessous)
    let garage = *screen.get() == AppState::Garage;
    let watched = |v: &PlayerView| match views.0[v.0 as usize % MAX_SEATS] {
        Watch::Car(e, _) if !garage => cars.get(e).ok(),
        _ => None,
    };
    // (hors de toutes les vues, avec une bonne marge : pas la peine de l'envoyer)
    let half = IVec3::new(31, TABLE.y as i32 / 2 - 1, 31);
    // (en hauteur, autour de la voiture suivie plutôt que de la caméra : en vue
    // de haut, elle est bien plus loin du sol que ce que contient la table)
    let eyes: Vec<(Vec3, Vec3, IVec3)> = cams
        .iter()
        .map(|(v, t)| {
            let mut center = (t.translation / side).floor().as_ivec3();
            if let Some(car) = watched(v) {
                center.y = center.y.min((car.translation.y / side).floor() as i32 + half.y - 3);
            }
            (t.translation, t.forward().as_vec3(), center)
        })
        .collect();
    // (sur la sphère, tout est un peu plus bas à mesure qu'on s'éloigne)
    let curve = crate::sphere::curve();
    let sink = |p: Vec3| p - Vec3::Y * crate::sphere::drop_at(p.xz());
    let in_view = |k: IVec3| {
        eyes.iter().any(|(eye, ahead, center)| {
            let v = sink((k.as_vec3() + 0.5) * side) - eye;
            let d = v.dot(*ahead);
            (k - center).abs().cmple(half).all() && d > -2.0 * side && (v - ahead * d).length() < d.max(0.0) * 1.9 + 2.5 * side
        })
    };
    let (mut lo, mut hi) = (IVec3::MAX, IVec3::MIN);
    let mut near: Vec<(usize, IVec3)> = field.keys().enumerate().filter(|(_, k)| in_view(*k)).collect();
    if eyes.len() > 1 {
        // plusieurs joueurs loin les uns des autres : la table ne couvre que
        // TABLE paquets de large, on garde les plus proches des caméras
        let far = |k: IVec3| eyes.iter().map(|(_, _, c)| k.distance_squared(*c)).min().unwrap_or(0);
        near.sort_by_key(|(_, k)| far(*k));
        let (mut a, mut b) = (IVec3::MAX, IVec3::MIN);
        near.retain(|(_, k)| {
            let (na, nb) = (a.min(*k), b.max(*k));
            let fits = (nb - na).cmplt(TABLE.as_ivec3()).all();
            if fits {
                (a, b) = (na, nb);
            }
            fits
        });
    }
    for (_, k) in &near {
        lo = lo.min(*k);
        hi = hi.max(*k + 1);
    }
    if near.is_empty() {
        frame.shown = false;
        return;
    }
    // (jamais plus de 16 m : la caméra peut être loin de la voiture)
    let clear = cams
        .iter()
        .filter_map(|(v, cam)| Some(watched(v)?.translation.distance(cam.translation)))
        .min_by(f32::total_cmp)
        .map_or(0.0, |d| (d + FUMI_CLEAR.get()).clamp(0.0, 16.0));
    let mut p = SmokeParams {
        ambient: color(ambient.color, ambient.brightness / 400.0, FUMI_DETAIL.get() as f32),
        more: Vec4::new(FUMI_ROUGH.get(), FUMI_NEAR_OPACITY.get(), TOP_CLEAR.get(), 0.0),
        lo: (lo.as_vec3() * side).extend(clear),
        hi: (hi.as_vec3() * side).extend(FUMI_BEVEL.get()),
        ..default()
    };
    if let Some((at, radius)) = curve {
        p.bend = Vec4::new(at.x, at.y, 1.0 / radius, 0.0);
        // (la boîte descend aussi bas que la fumée la plus lointaine)
        let far = [(p.lo.x, p.lo.z), (p.lo.x, p.hi.z), (p.hi.x, p.lo.z), (p.hi.x, p.hi.z)];
        p.lo.y -= far.map(|(x, z)| crate::sphere::drop_at(Vec2::new(x, z))).into_iter().fold(0.0, f32::max);
    }
    if let Ok((light, tf)) = suns.get_single() {
        p.sun_dir = tf.back().extend(0.0);
        p.sun = color(light.color, light.illuminance / 12000.0, 0.0);
    }
    p.sun_dir.w = field.cell;
    p.sun.w = FUMI_OPACITY.get();
    frame.params = p;
    if frame.version == field.version {
        return;
    }
    frame.version = field.version;
    // (EMPTY : rien non plus dans tout le bloc de 4 x 4 x 4 paquets, que le
    // rayon saute d'un coup)
    let mut table = vec![EMPTY; (TABLE.x * TABLE.y * TABLE.z) as usize];
    for (_, k) in &near {
        let g = k.rem_euclid(TABLE.as_ivec3()).as_uvec3() / 4 * 4;
        for n in 0..64 {
            let t = g + UVec3::new(n % 4, n / 4 % 4, n / 16);
            table[(t.x + TABLE.x * (t.y + TABLE.y * t.z)) as usize] = 0;
        }
    }
    let row = SHELF * PAD;
    let shelf = row * SHELF * PAD;
    let layers = near.len().div_ceil(SHELF * SHELF);
    let mut atlas = vec![[0u8; 2]; shelf * PAD * layers];
    let mut tint = vec![[0u8; 4]; shelf * PAD * layers];
    let mut packed: Vec<(usize, Vec<[u8; 2]>, Vec<[u8; 4]>)> = near.iter().map(|(i, _)| (*i, Vec::new(), Vec::new())).collect();
    in_parallel(&mut packed, |_, (i, thin, tint)| field.padded(*i, thin, tint));
    for (slot, ((_, k), (_, thin, colors))) in near.iter().zip(&packed).enumerate() {
        let t = k.rem_euclid(TABLE.as_ivec3()).as_uvec3();
        table[(t.x + TABLE.x * (t.y + TABLE.y * t.z)) as usize] = slot as u16 + 1;
        let at = (slot % SHELF) * PAD + (slot / SHELF % SHELF) * PAD * row + slot / (SHELF * SHELF) * PAD * shelf;
        for n in 0..PAD * PAD {
            let (from, to) = (n * PAD, at + n % PAD * row + n / PAD * shelf);
            atlas[to..to + PAD].copy_from_slice(&thin[from..from + PAD]);
            tint[to..to + PAD].copy_from_slice(&colors[from..from + PAD]);
        }
    }
    frame.table = Arc::new(table);
    frame.atlas = Arc::new(atlas);
    frame.tint = Arc::new(tint);
    frame.layers = (layers * PAD) as u32;
}

// ───────────────────────── Côté carte graphique ─────────────────────────

#[derive(Resource)]
struct SmokeGpu {
    shader: Handle<Shader>,
    layout: BindGroupLayout,
    layout_msaa: BindGroupLayout,
    table: Texture,
    atlas: Texture,
    tint: Texture,
    table_view: TextureView,
    atlas_view: TextureView,
    tint_view: TextureView,
    sampler: Sampler,
    params: UniformBuffer<SmokeParams>,
    sent: Option<u32>,
}

impl SmokeGpu {
    fn new(world: &World, shader: Handle<Shader>) -> Self {
        let device = world.resource::<RenderDevice>();
        let layout = |msaa: bool| {
            device.create_bind_group_layout(
                "smoke_layout",
                &BindGroupLayoutEntries::sequential(
                    ShaderStages::FRAGMENT,
                    (
                        uniform_buffer::<ViewUniform>(true),
                        uniform_buffer::<SmokeParams>(false),
                        texture_3d(TextureSampleType::Uint),
                        texture_3d(TextureSampleType::Float { filterable: true }),
                        sampler(SamplerBindingType::Filtering),
                        if msaa { texture_depth_2d_multisampled() } else { texture_depth_2d() },
                        texture_3d(TextureSampleType::Float { filterable: true }),
                    ),
                ),
            )
        };
        let texture = |label, size: Extent3d, format| {
            device.create_texture(&TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D3,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let table = texture("smoke_table", Extent3d { width: TABLE.x, height: TABLE.y, depth_or_array_layers: TABLE.z }, TextureFormat::R16Uint);
        let wide = (SHELF * PAD) as u32;
        let deep = (MAX_BRICKS.div_ceil(SHELF * SHELF) * PAD) as u32;
        let room = Extent3d { width: wide, height: wide, depth_or_array_layers: deep };
        let atlas = texture("smoke_atlas", room, TextureFormat::Rg8Unorm);
        let tint = texture("smoke_tint", room, TextureFormat::Rgba8Unorm);
        SmokeGpu {
            shader,
            layout: layout(false),
            layout_msaa: layout(true),
            table_view: table.create_view(&default()),
            atlas_view: atlas.create_view(&default()),
            tint_view: tint.create_view(&default()),
            tint,
            table,
            atlas,
            sampler: device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() }),
            params: UniformBuffer::default(),
            sent: None,
        }
    }
}

impl SpecializedRenderPipeline for SmokeGpu {
    /// (points d'anticrénelage, format de l'image, style néon)
    type Key = (u32, TextureFormat, bool);
    fn specialize(&self, (samples, format, neon): Self::Key) -> RenderPipelineDescriptor {
        // (néon : la transparence de l'image retient ce que la fumée laisse voir,
        // voir fx/neon.rs, qui la remet à 1)
        let alpha = if neon { BlendComponent { src_factor: BlendFactor::Zero, dst_factor: BlendFactor::OneMinusSrcAlpha, operation: BlendOperation::Add } } else { BlendComponent::OVER };
        RenderPipelineDescriptor {
            label: Some("smoke_pipeline".into()),
            layout: vec![if samples > 1 { self.layout_msaa.clone() } else { self.layout.clone() }],
            push_constant_ranges: vec![],
            vertex: fullscreen_shader_vertex_state(),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState { count: samples, ..default() },
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs: [(samples > 1, "MULTISAMPLED"), (format == ViewTarget::TEXTURE_FORMAT_HDR, "HALO")].into_iter().filter(|d| d.0).map(|d| d.1.into()).collect(),
                entry_point: "fragment".into(),
                targets: vec![Some(ColorTargetState { format, blend: Some(BlendState { alpha, ..BlendState::PREMULTIPLIED_ALPHA_BLENDING }), write_mask: ColorWrites::ALL })],
            }),
            zero_initialize_workgroup_memory: false,
        }
    }
}

#[derive(Component)]
struct SmokePipeline(CachedRenderPipelineId);

fn choose_pipelines(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    gpu: Res<SmokeGpu>,
    mut pipelines: ResMut<SpecializedRenderPipelines<SmokeGpu>>,
    views: Query<(Entity, &ViewTarget, &Msaa, Has<crate::fx::neon::Neon>)>,
) {
    // (jamais de fumée en volumes sur téléphone, dont la carte graphique plante
    // rien qu'en préparant ce programme)
    if cfg!(target_os = "android") {
        return;
    }
    for (e, target, msaa, neon) in &views {
        let id = pipelines.specialize(&cache, &gpu, (msaa.samples(), target.main_texture_format(), neon));
        commands.entity(e).insert(SmokePipeline(id));
    }
}

fn upload(mut gpu: ResMut<SmokeGpu>, frame: Res<SmokeFrame>, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    if !frame.shown || frame.layers == 0 {
        return;
    }
    gpu.params.set(frame.params);
    let gpu = &mut *gpu;
    gpu.params.write_buffer(&device, &queue);
    if gpu.sent == Some(frame.version) {
        return;
    }
    gpu.sent = Some(frame.version);
    let send = |t: &Texture, data: &[u8], size: Extent3d, bytes: u32| {
        queue.write_texture(
            t.as_image_copy(),
            data,
            ImageDataLayout { offset: 0, bytes_per_row: Some(size.width * bytes), rows_per_image: Some(size.height) },
            size,
        );
    };
    let table: Vec<u8> = frame.table.iter().flat_map(|v| v.to_le_bytes()).collect();
    send(&gpu.table, &table, Extent3d { width: TABLE.x, height: TABLE.y, depth_or_array_layers: TABLE.z }, 2);
    let wide = (SHELF * PAD) as u32;
    let room = Extent3d { width: wide, height: wide, depth_or_array_layers: frame.layers };
    send(&gpu.atlas, frame.atlas.as_flattened(), room, 2);
    send(&gpu.tint, frame.tint.as_flattened(), room, 4);
}

#[derive(Default)]
struct SmokeNode;

impl ViewNode for SmokeNode {
    type ViewQuery = (&'static ExtractedCamera, &'static ViewTarget, &'static ViewDepthTexture, &'static ViewUniformOffset, &'static Msaa, &'static SmokePipeline);

    fn run<'w>(
        &self,
        _: &mut RenderGraphContext,
        context: &mut RenderContext<'w>,
        (camera, target, depth, view, msaa, pipeline): QueryItem<'w, Self::ViewQuery>,
        world: &'w World,
    ) -> Result<(), NodeRunError> {
        let frame = world.resource::<SmokeFrame>();
        // (le miroir de la station ne donne pas sa profondeur : pas de fumée)
        if !frame.shown || !depth.texture.usage().contains(TextureUsages::TEXTURE_BINDING) {
            return Ok(());
        }
        let gpu = world.resource::<SmokeGpu>();
        let (Some(pipeline), Some(views), Some(params)) =
            (world.resource::<PipelineCache>().get_render_pipeline(pipeline.0), world.resource::<ViewUniforms>().uniforms.binding(), gpu.params.binding())
        else {
            return Ok(());
        };
        let layout = if msaa.samples() > 1 { &gpu.layout_msaa } else { &gpu.layout };
        let group = context.render_device().create_bind_group(
            "smoke_group",
            layout,
            &BindGroupEntries::sequential((views, params, &gpu.table_view, &gpu.atlas_view, &gpu.sampler, depth.view(), &gpu.tint_view)),
        );
        let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("smoke_pass"),
            color_attachments: &[Some(target.get_color_attachment())],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        if let Some(v) = camera.viewport.as_ref() {
            pass.set_camera_viewport(v);
        }
        pass.set_render_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[view.offset]);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}

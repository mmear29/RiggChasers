//! Affichage de la fumée volumétrique (calculée dans smoke_field.rs) : une
//! seule passe en plein écran, après le décor. Chaque pixel suit son rayon de
//! bloc en bloc (assets/shaders/fumigene.wgsl) et s'arrête sur le décor grâce
//! à sa profondeur. Rien n'est dessiné quand il n'y a pas de fumée.
//!
//! Deux textures 3D : `table` dit où est rangé chaque paquet de cases autour
//! de la caméra (0 : pas de fumée), `atlas` contient leurs densités.

use crate::fx::smoke_field::{SmokeField, B, MAX_BRICKS};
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
const TABLE: UVec3 = UVec3::new(64, 16, 64);
/// Paquets rangés dans `atlas`, en x et y ; chacun a une case de bord
const SHELF: usize = 16;
const PAD: usize = B + 2;

#[derive(ShaderType, Clone, Copy, Default)]
struct SmokeParams {
    /// Direction du soleil ; w : côté d'une case (m)
    sun_dir: Vec4,
    /// Couleurs ; w : opacité par mètre / finesse / irrégularité des bords
    sun: Vec4,
    ambient: Vec4,
    color: Vec4,
    /// Boîte qui contient toute la fumée ; w : distance dégagée / relief
    lo: Vec4,
    hi: Vec4,
}

#[derive(Resource, Clone, Default, ExtractResource)]
pub(crate) struct SmokeFrame {
    shown: bool,
    version: u32,
    params: SmokeParams,
    table: Arc<Vec<u16>>,
    atlas: Arc<Vec<u8>>,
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
            .add_systems(Update, (read_depth, prepare_frame.after(crate::fx::smoke_field::update_smoke_field).after(GameSet::Camera)));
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
fn read_depth(mut cams: Query<&mut Camera3d, (Added<Camera3d>, Without<crate::world::station_lights::MirrorCamera>)>) {
    for mut cam in &mut cams {
        let usages: TextureUsages = cam.depth_texture_usages.into();
        cam.depth_texture_usages = (usages | TextureUsages::TEXTURE_BINDING).into();
    }
}

/// Range la fumée pour la carte graphique, et suit la lumière du ciel
fn prepare_frame(
    field: Res<SmokeField>,
    mut frame: ResMut<SmokeFrame>,
    ambient: Res<AmbientLight>,
    suns: Query<(&DirectionalLight, &Transform), Without<Camera3d>>,
    cam: Query<&Transform, (With<Camera3d>, Without<crate::world::station_lights::MirrorCamera>)>,
    me: Query<&Transform, (With<LocalCar>, Without<Camera3d>)>,
) {
    let shown = !field.is_empty();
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
    let eye = cam.get_single().map_or(Vec3::ZERO, |t| t.translation);
    let center = (eye / side).floor().as_ivec3();
    let (mut lo, mut hi) = (IVec3::MAX, IVec3::MIN);
    let half = TABLE.as_ivec3() / 2 - 1;
    let near: Vec<(usize, IVec3)> = field.keys().enumerate().filter(|(_, k)| (*k - center).abs().cmple(half).all()).collect();
    for (_, k) in &near {
        lo = lo.min(*k);
        hi = hi.max(*k + 1);
    }
    if near.is_empty() {
        frame.shown = false;
        return;
    }
    // (jamais plus de 16 m : la caméra peut être loin de la voiture)
    let clear = me.get_single().map_or(0.0, |t| (t.translation.distance(eye) + FUMI_CLEAR.get()).clamp(0.0, 16.0));
    let mut p = SmokeParams {
        ambient: color(ambient.color, ambient.brightness / 400.0, FUMI_DETAIL.get() as f32),
        color: color(FUMI_COLOR.col(), 1.0, FUMI_ROUGH.get()),
        lo: (lo.as_vec3() * side).extend(clear),
        hi: (hi.as_vec3() * side).extend(FUMI_BEVEL.get()),
        ..default()
    };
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
    let mut table = vec![0u16; (TABLE.x * TABLE.y * TABLE.z) as usize];
    let row = SHELF * PAD;
    let shelf = row * SHELF * PAD;
    let layers = near.len().div_ceil(SHELF * SHELF);
    let mut atlas = vec![0u8; shelf * PAD * layers];
    for (slot, (i, k)) in near.iter().enumerate() {
        let t = k.rem_euclid(TABLE.as_ivec3()).as_uvec3();
        table[(t.x + TABLE.x * (t.y + TABLE.y * t.z)) as usize] = slot as u16 + 1;
        let at = (slot % SHELF) * PAD + (slot / SHELF % SHELF) * PAD * row + slot / (SHELF * SHELF) * PAD * shelf;
        field.padded(*i, &mut |x, y, z, d| atlas[at + x + y * row + z * shelf] = d);
    }
    frame.table = Arc::new(table);
    frame.atlas = Arc::new(atlas);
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
    table_view: TextureView,
    atlas_view: TextureView,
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
        let atlas = texture("smoke_atlas", Extent3d { width: wide, height: wide, depth_or_array_layers: deep }, TextureFormat::R8Unorm);
        SmokeGpu {
            shader,
            layout: layout(false),
            layout_msaa: layout(true),
            table_view: table.create_view(&default()),
            atlas_view: atlas.create_view(&default()),
            table,
            atlas,
            sampler: device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() }),
            params: UniformBuffer::default(),
            sent: None,
        }
    }
}

impl SpecializedRenderPipeline for SmokeGpu {
    /// (points d'anticrénelage, format de l'image)
    type Key = (u32, TextureFormat);
    fn specialize(&self, (samples, format): Self::Key) -> RenderPipelineDescriptor {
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
                shader_defs: if samples > 1 { vec!["MULTISAMPLED".into()] } else { vec![] },
                entry_point: "fragment".into(),
                targets: vec![Some(ColorTargetState { format, blend: Some(BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: ColorWrites::ALL })],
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
    views: Query<(Entity, &ViewTarget, &Msaa)>,
) {
    for (e, target, msaa) in &views {
        let id = pipelines.specialize(&cache, &gpu, (msaa.samples(), target.main_texture_format()));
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
    send(&gpu.atlas, &frame.atlas, Extent3d { width: wide, height: wide, depth_or_array_layers: frame.layers }, 1);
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
            &BindGroupEntries::sequential((views, params, &gpu.table_view, &gpu.atlas_view, &gpu.sampler, depth.view())),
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

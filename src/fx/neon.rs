//! Style néon (option graphique du même nom) : nuit violette, contours qui
//! brillent, carreaux de lumière au sol de la couleur de chaque zone.
//!
//! Une seule passe après la finition (fx/finish.rs), avant le HUD, qui reste
//! donc net. Elle ne se sert que de l'image, de sa profondeur et de la place
//! des voitures (gardées claires) : aucun modèle ni aucune matière ne change.
//! Éteinte, elle n'existe pas. Shader : assets/shaders/neon.wgsl.
//!
//! Les fumées en volumes ne sont pas dans la profondeur : quand le néon est
//! allumé, elles notent leur épaisseur dans la transparence de l'image
//! (`smoke_render.rs`), sinon contours et carreaux passeraient au travers.

use crate::*;
use bevy::core_pipeline::core_3d::graph::{Core3d, Node3d};
use bevy::core_pipeline::fullscreen_vertex_shader::fullscreen_shader_vertex_state;
use bevy::ecs::query::QueryItem;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::render_graph::{NodeRunError, RenderGraphApp, RenderGraphContext, ViewNode, ViewNodeRunner};
use bevy::render::render_resource::binding_types::{texture_2d, texture_depth_2d, texture_depth_2d_multisampled, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice};
use bevy::render::view::{ViewDepthTexture, ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Render, RenderApp, RenderSet};

const SHADER: &str = "shaders/neon.wgsl";

/// Voitures gardées claires, au plus (le camion en compte trois)
const LIT: usize = 16;

#[derive(Component, ShaderType, Clone, Copy, PartialEq)]
pub(crate) struct Neon {
    /// Épaisseur des traits (0 : néon éteint), côté des carreaux (m), lueur,
    /// clarté du sol
    main: Vec4,
    /// Planète : rotation du monde vers elle
    turn: Vec4,
    /// Planète : centre et rayon (0 : circuit plat)
    planet: Vec4,
    /// Voitures et camion : milieu, rayon (0 : personne)
    lit: [Vec4; LIT],
    /// Leur dessus : direction du haut, et hauteur du bas des roues sur elle
    ups: [Vec4; LIT],
}

impl ExtractComponent for Neon {
    type QueryData = &'static Neon;
    type QueryFilter = ();
    type Out = Neon;
    fn extract_component(n: QueryItem<'_, Self::QueryData>) -> Option<Neon> {
        (n.main.x > 0.0).then_some(*n)
    }
}

/// (tout à la fin : caméras et voitures sont à leur place à l'écran)
#[allow(clippy::type_complexity)]
fn update_neon(
    mut commands: Commands,
    graphics: Res<Graphics>,
    (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>),
    cars: Query<&GlobalTransform, Or<(With<DrivenCar>, With<RemoteCar>)>>,
    trucks: Query<&GlobalTransform, With<Truck>>,
    event: Res<TruckEvent>,
    mut cams: Query<(Entity, Option<&mut Neon>), (With<PlayerView>, With<Camera3d>)>,
) {
    let on = graphics.neon && world_running(screen, ret);
    let mut new = Neon { main: Vec4::ZERO, turn: Quat::IDENTITY.into(), planet: Vec4::ZERO, lit: [Vec4::ZERO; LIT], ups: [Vec4::ZERO; LIT] };
    if on {
        // (planète : un nombre entier de carreaux en fait le tour)
        let mut side = NEON_GRID.get();
        if crate::sphere::on() {
            let f = crate::sphere::frame();
            new.turn = f.perch.rotation().into();
            new.planet = Vec4::new(f.at.x, -f.radius, f.at.y, f.radius);
            if side > 0.0 {
                let around = TAU * f.radius;
                side = around / (around / side).round().max(1.0);
            }
        }
        new.main = Vec4::new(NEON_LINE.get(), side, NEON_GLOW.get(), NEON_GROUND.get());
        // (camion invisible : rien ne doit le trahir)
        let truck = trucks.iter().filter(|_| !event.ghost()).flat_map(|t| [-5.0, 0.0, 5.0].map(|z| (t, Vec3::new(0.0, 1.8, z), 3.6)));
        let all = truck.chain(cars.iter().map(|t| (t, Vec3::Y * 0.7, 2.7)));
        for (n, (t, at, radius)) in all.take(LIT).enumerate() {
            let up = t.up().as_vec3();
            new.lit[n] = t.transform_point(at).extend(radius);
            new.ups[n] = up.extend(t.translation().dot(up));
        }
    }
    for (e, old) in &mut cams {
        match old {
            Some(mut old) => {
                old.set_if_neq(new);
            }
            None => {
                commands.entity(e).insert(new);
            }
        }
    }
}

// ───────────────────────── Côté carte graphique ─────────────────────────

pub(crate) struct NeonPlugin;

#[derive(bevy::render::render_graph::RenderLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct NeonLabel;

#[derive(Resource)]
struct NeonShader(Handle<Shader>);

impl Plugin for NeonPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((ExtractComponentPlugin::<Neon>::default(), UniformComponentPlugin::<Neon>::default())).add_systems(Last, update_neon);
        let shader = app.world().resource::<AssetServer>().load::<Shader>(SHADER);
        app.insert_resource(NeonShader(shader));
    }
    fn finish(&self, app: &mut App) {
        let Some(shader) = app.world().get_resource::<NeonShader>().map(|s| s.0.clone()) else { return };
        // (pas de carte graphique dans la simulation sans fenêtre)
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        if render.world().get_resource::<RenderDevice>().is_none() {
            return;
        }
        let gpu = NeonGpu::new(render.world(), shader);
        render
            .insert_resource(gpu)
            .init_resource::<SpecializedRenderPipelines<NeonGpu>>()
            .add_systems(Render, choose_pipelines.in_set(RenderSet::Prepare))
            .add_render_graph_node::<ViewNodeRunner<NeonNode>>(Core3d, NeonLabel)
            .add_render_graph_edges(Core3d, (Node3d::Tonemapping, crate::fx::finish::FinishLabel, NeonLabel, Node3d::EndMainPassPostProcessing));
    }
}

#[derive(Resource)]
struct NeonGpu {
    shader: Handle<Shader>,
    layout: BindGroupLayout,
    layout_msaa: BindGroupLayout,
}

impl NeonGpu {
    fn new(world: &World, shader: Handle<Shader>) -> Self {
        let device = world.resource::<RenderDevice>();
        let layout = |msaa: bool| {
            device.create_bind_group_layout(
                "neon_layout",
                &BindGroupLayoutEntries::sequential(
                    ShaderStages::FRAGMENT,
                    (
                        texture_2d(TextureSampleType::Float { filterable: false }),
                        uniform_buffer::<ViewUniform>(true),
                        uniform_buffer::<Neon>(true),
                        if msaa { texture_depth_2d_multisampled() } else { texture_depth_2d() },
                    ),
                ),
            )
        };
        NeonGpu { shader, layout: layout(false), layout_msaa: layout(true) }
    }
}

impl SpecializedRenderPipeline for NeonGpu {
    /// (points d'anticrénelage, format de l'image)
    type Key = (u32, TextureFormat);
    fn specialize(&self, (samples, format): Self::Key) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("neon_pipeline".into()),
            layout: vec![if samples > 1 { self.layout_msaa.clone() } else { self.layout.clone() }],
            push_constant_ranges: vec![],
            vertex: fullscreen_shader_vertex_state(),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs: if samples > 1 { vec!["MULTISAMPLED".into()] } else { vec![] },
                entry_point: "fragment".into(),
                targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
            }),
            zero_initialize_workgroup_memory: false,
        }
    }
}

#[derive(Component)]
struct NeonPipeline(CachedRenderPipelineId);

/// (programme préparé seulement quand le néon est allumé)
fn choose_pipelines(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    gpu: Res<NeonGpu>,
    mut pipelines: ResMut<SpecializedRenderPipelines<NeonGpu>>,
    views: Query<(Entity, &ViewTarget, &Msaa), With<Neon>>,
) {
    for (e, target, msaa) in &views {
        let id = pipelines.specialize(&cache, &gpu, (msaa.samples(), target.main_texture_format()));
        commands.entity(e).insert(NeonPipeline(id));
    }
}

#[derive(Default)]
struct NeonNode;

impl ViewNode for NeonNode {
    // (Neon : demandé pour que la passe s'arrête dès que le néon est éteint)
    type ViewQuery = (&'static ViewTarget, &'static ViewDepthTexture, &'static ViewUniformOffset, &'static Msaa, &'static NeonPipeline, &'static DynamicUniformIndex<Neon>, &'static Neon);

    fn run<'w>(
        &self,
        _: &mut RenderGraphContext,
        context: &mut RenderContext<'w>,
        (target, depth, view, msaa, pipeline, index, _): QueryItem<'w, Self::ViewQuery>,
        world: &'w World,
    ) -> Result<(), NodeRunError> {
        if !depth.texture.usage().contains(TextureUsages::TEXTURE_BINDING) {
            return Ok(());
        }
        let gpu = world.resource::<NeonGpu>();
        let (Some(pipeline), Some(views), Some(settings)) = (
            world.resource::<PipelineCache>().get_render_pipeline(pipeline.0),
            world.resource::<ViewUniforms>().uniforms.binding(),
            world.resource::<ComponentUniforms<Neon>>().uniforms().binding(),
        ) else {
            return Ok(());
        };
        let image = target.post_process_write();
        let layout = if msaa.samples() > 1 { &gpu.layout_msaa } else { &gpu.layout };
        let group = context.render_device().create_bind_group("neon_group", layout, &BindGroupEntries::sequential((image.source, views, settings, depth.view())));
        let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("neon_pass"),
            color_attachments: &[Some(RenderPassColorAttachment { view: image.destination, resolve_target: None, ops: Operations::default() })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        pass.set_render_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[view.offset, index.index()]);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}

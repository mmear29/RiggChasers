//! Vision brouillée de qui a roulé dans l'huile multicolore : un vieil écran
//! mal réglé (couleurs décalées, flou, neige, lignes, bandes qui sautent).
//!
//! Une passe par vue, tout à la fin de l'image 3D : le HUD, dessiné après, reste
//! net, et en écran partagé seul le joueur touché voit trouble. Elle n'existe
//! que pendant l'effet. Durée et force : `RAINBOW_BLUR_...`. Rien en réseau ;
//! les PNJ, eux, zigzaguent (`ai/mod.rs`). Shader : assets/shaders/brouillage.wgsl
//! (sans « sampler », voir `neon.rs`).

use crate::*;
use bevy::core_pipeline::core_3d::graph::{Core3d, Node3d};
use bevy::core_pipeline::fullscreen_vertex_shader::fullscreen_shader_vertex_state;
use bevy::ecs::query::QueryItem;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::render_graph::{NodeRunError, RenderGraphApp, RenderGraphContext, ViewNode, ViewNodeRunner};
use bevy::render::render_resource::binding_types::{texture_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice};
use bevy::render::view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Render, RenderApp, RenderSet};

const SHADER: &str = "shaders/brouillage.wgsl";

#[derive(Component, ShaderType, Clone, Copy, PartialEq)]
pub(crate) struct Glitch {
    /// Force (0 : rien), temps (s), tirage propre à la vue
    main: Vec4,
}

impl ExtractComponent for Glitch {
    type QueryData = &'static Glitch;
    type QueryFilter = ();
    type Out = Glitch;
    fn extract_component(n: QueryItem<'_, Self::QueryData>) -> Option<Glitch> {
        (n.main.x > 0.0).then_some(*n)
    }
}

/// Ce que voit chaque joueur, d'après la voiture qu'il suit
fn update_glitch(
    mut commands: Commands,
    time: Res<Time>,
    (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>),
    views: Res<Views>,
    cars: Query<&ActiveEffects>,
    mut cams: Query<(Entity, &PlayerView, Option<&mut Glitch>), With<Camera3d>>,
) {
    let on = world_running(screen, ret);
    for (e, view, old) in &mut cams {
        let left = match views.0[view.0 as usize % MAX_SEATS] {
            Watch::Car(car, _) if on => cars.get(car).map_or(0.0, |e| e.dazzled),
            _ => 0.0,
        };
        // (il s'efface en douceur sur la fin)
        let wanted = (left / (RAINBOW_BLUR_TIME.get() * 0.45).max(0.01)).min(1.0) * RAINBOW_BLUR_FORCE.get();
        let before = old.as_ref().map_or(0.0, |g| g.main.x);
        let force = if wanted > before { before + (wanted - before) * (1.0 - (-14.0 * time.delta_secs()).exp()) } else { wanted };
        let new = Glitch { main: Vec4::new(if force < 0.004 { 0.0 } else { force }, time.elapsed_secs_wrapped(), view.0 as f32 * 17.0, 0.0) };
        match old {
            Some(mut old) => {
                if new.main.x > 0.0 || old.main.x > 0.0 {
                    *old = new;
                }
            }
            None => {
                commands.entity(e).insert(new);
            }
        }
    }
}

// ───────────────────────── Côté carte graphique ─────────────────────────

pub(crate) struct GlitchPlugin;

#[derive(bevy::render::render_graph::RenderLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct GlitchLabel;

#[derive(Resource)]
struct GlitchShader(Handle<Shader>);

impl Plugin for GlitchPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((ExtractComponentPlugin::<Glitch>::default(), UniformComponentPlugin::<Glitch>::default())).add_systems(Last, update_glitch);
        let shader = app.world().resource::<AssetServer>().load::<Shader>(SHADER);
        app.insert_resource(GlitchShader(shader));
    }
    fn finish(&self, app: &mut App) {
        let Some(shader) = app.world().get_resource::<GlitchShader>().map(|s| s.0.clone()) else { return };
        // (pas de carte graphique dans la simulation sans fenêtre)
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        if render.world().get_resource::<RenderDevice>().is_none() {
            return;
        }
        let gpu = GlitchGpu::new(render.world(), shader);
        render
            .insert_resource(gpu)
            .init_resource::<SpecializedRenderPipelines<GlitchGpu>>()
            .add_systems(Render, choose_pipelines.in_set(RenderSet::Prepare))
            .add_render_graph_node::<ViewNodeRunner<GlitchNode>>(Core3d, GlitchLabel)
            .add_render_graph_edges(Core3d, (Node3d::Tonemapping, crate::fx::finish::FinishLabel, crate::fx::neon::NeonLabel, GlitchLabel, Node3d::EndMainPassPostProcessing));
    }
}

#[derive(Resource)]
struct GlitchGpu {
    shader: Handle<Shader>,
    layout: BindGroupLayout,
}

impl GlitchGpu {
    fn new(world: &World, shader: Handle<Shader>) -> Self {
        let device = world.resource::<RenderDevice>();
        let layout = device.create_bind_group_layout(
            "glitch_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (texture_2d(TextureSampleType::Float { filterable: false }), uniform_buffer::<ViewUniform>(true), uniform_buffer::<Glitch>(true)),
            ),
        );
        GlitchGpu { shader, layout }
    }
}

impl SpecializedRenderPipeline for GlitchGpu {
    type Key = TextureFormat;
    fn specialize(&self, format: Self::Key) -> RenderPipelineDescriptor {
        RenderPipelineDescriptor {
            label: Some("glitch_pipeline".into()),
            layout: vec![self.layout.clone()],
            push_constant_ranges: vec![],
            vertex: fullscreen_shader_vertex_state(),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs: vec![],
                entry_point: "fragment".into(),
                targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
            }),
            zero_initialize_workgroup_memory: false,
        }
    }
}

#[derive(Component)]
struct GlitchPipeline(CachedRenderPipelineId);

/// (programme préparé à la première flaque multicolore)
fn choose_pipelines(
    mut commands: Commands,
    cache: Res<PipelineCache>,
    gpu: Res<GlitchGpu>,
    mut pipelines: ResMut<SpecializedRenderPipelines<GlitchGpu>>,
    views: Query<(Entity, &ViewTarget), With<Glitch>>,
) {
    for (e, target) in &views {
        let id = pipelines.specialize(&cache, &gpu, target.main_texture_format());
        commands.entity(e).insert(GlitchPipeline(id));
    }
}

#[derive(Default)]
struct GlitchNode;

impl ViewNode for GlitchNode {
    // (Glitch : demandé pour que la passe s'arrête avec l'effet)
    type ViewQuery = (&'static ViewTarget, &'static ViewUniformOffset, &'static GlitchPipeline, &'static DynamicUniformIndex<Glitch>, &'static Glitch);

    fn run<'w>(
        &self,
        _: &mut RenderGraphContext,
        context: &mut RenderContext<'w>,
        (target, view, pipeline, index, _): QueryItem<'w, Self::ViewQuery>,
        world: &'w World,
    ) -> Result<(), NodeRunError> {
        let gpu = world.resource::<GlitchGpu>();
        let (Some(pipeline), Some(views), Some(settings)) = (
            world.resource::<PipelineCache>().get_render_pipeline(pipeline.0),
            world.resource::<ViewUniforms>().uniforms.binding(),
            world.resource::<ComponentUniforms<Glitch>>().uniforms().binding(),
        ) else {
            return Ok(());
        };
        let image = target.post_process_write();
        let group = context.render_device().create_bind_group("glitch_group", &gpu.layout, &BindGroupEntries::sequential((image.source, views, settings)));
        let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("glitch_pass"),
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

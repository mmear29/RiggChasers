//! Dernière retouche de l'image 3D, en une seule passe avant le HUD :
//! - couleurs propres à chaque ciel (option « Couleurs du ciel ») : ombres et
//!   lumières teintées, contraste, couleurs plus vives (`SkyDef::grade`) ;
//! - flou de vitesse léger (option « Flou de vitesse ») : l'image file vers
//!   les bords quand on roule vite, un peu plus sous booster. Le milieu, la
//!   route loin devant et la voiture suivie restent nets.
//!
//! Sans aucune des deux options, la passe n'existe pas. En écran partagé,
//! chaque vue ne touche qu'à sa part. Shader : assets/shaders/finition.wgsl.

use crate::*;
use bevy::core_pipeline::core_3d::graph::{Core3d, Node3d};
use bevy::core_pipeline::fullscreen_vertex_shader::fullscreen_shader_vertex_state;
use bevy::ecs::query::QueryItem;
use bevy::render::extract_component::{ComponentUniforms, DynamicUniformIndex, ExtractComponent, ExtractComponentPlugin, UniformComponentPlugin};
use bevy::render::render_graph::{NodeRunError, RenderGraphApp, RenderGraphContext, RenderLabel, ViewNode, ViewNodeRunner};
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice};
use bevy::render::view::{ViewTarget, ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::RenderApp;

const SHADER: &str = "shaders/finition.wgsl";

/// Retouche des couleurs d'un ciel (1, 1, 1 et 0 : rien ne change)
#[derive(Clone, Copy)]
pub(crate) struct Grade {
    /// Teinte des ombres et des lumières
    pub(crate) low: [f32; 3],
    pub(crate) high: [f32; 3],
    /// Contraste et couleurs plus vives (0 : comme avant)
    pub(crate) contrast: f32,
    pub(crate) vivid: f32,
}

/// Réglages d'une vue, tels que le shader les lit (`on` : à dessiner)
#[derive(ShaderType, Clone, Copy, Default, PartialEq, Debug)]
pub(crate) struct FinishData {
    low: Vec4,
    high: Vec4,
    blur: Vec4,
    car: Vec4,
}

#[derive(Component, Clone, Copy, Default)]
pub(crate) struct Finish {
    on: bool,
    data: FinishData,
    /// Force du flou, qui monte et descend en douceur
    force: f32,
}

/// Ce que reçoit la carte graphique
#[derive(Component, ShaderType, Clone, Copy)]
pub(crate) struct FinishUniform {
    data: FinishData,
}

impl ExtractComponent for Finish {
    type QueryData = &'static Finish;
    type QueryFilter = ();
    type Out = FinishUniform;
    fn extract_component(f: QueryItem<'_, Self::QueryData>) -> Option<FinishUniform> {
        f.on.then_some(FinishUniform { data: f.data })
    }
}

/// Teintes et contraste, dosés par les réglages
fn graded(sky: Option<Grade>) -> (Vec4, Vec4) {
    let Some(g) = sky else { return (Vec4::new(1.0, 1.0, 1.0, 0.0), Vec4::new(1.0, 1.0, 1.0, 0.0)) };
    let tint = |c: [f32; 3]| Vec3::ONE + (Vec3::from(c) - 1.0) * GRADE_TINT.get();
    (tint(g.low).max(Vec3::ZERO).extend(g.contrast * GRADE_CONTRAST.get()), tint(g.high).max(Vec3::ZERO).extend(g.vivid * GRADE_VIVID.get()))
}

/// Force du flou à cette vitesse (m/s)
fn blur_force(speed: f32, boost: bool) -> f32 {
    let (from, full) = (BLUR_FROM.get(), BLUR_FULL.get());
    let t = ((speed - from) / (full - from).max(0.1)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t) * BLUR_FORCE.get() * if boost { BLUR_BOOST.get() } else { 1.0 }
}

/// Prépare la retouche de chaque vue, une fois la caméra à sa place
pub(crate) fn update_finish(
    mut commands: Commands,
    real: Res<Time<Real>>,
    graphics: Res<Graphics>,
    (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>),
    views: Res<Views>,
    cars: Query<(&Transform, &VehicleBody, Option<&ActiveEffects>), Without<Camera3d>>,
    mut cams: Query<(Entity, &PlayerView, &Camera, &Transform, Option<&mut Finish>), With<Camera3d>>,
) {
    // (menus et Garage : les couleurs exactes)
    let playing = world_running(screen, ret);
    let sky = current_sky().filter(|_| graphics.grading && playing).map(|s| s.grade);
    for (e, view, cam, tf, finish) in &mut cams {
        let Some(mut finish) = finish else {
            commands.entity(e).insert(Finish::default());
            continue;
        };
        let (low, high) = graded(sky);
        let mut data = FinishData { low, high, blur: Vec4::new(0.5, 0.5, 0.0, BLUR_CLEAR.get()), car: Vec4::new(0.5, 0.6, 0.1, 0.1) };
        let car = match views.0[view.0 as usize % MAX_SEATS] {
            Watch::Car(car, _) if graphics.speed_blur && playing => cars.get(car).ok(),
            _ => None,
        };
        let mut wanted = 0.0;
        // (la caméra vient de bouger : sa place toute fraîche)
        let eye = GlobalTransform::from(*tf);
        if let (Some((car, body, effects)), Some(size)) = (car, cam.logical_viewport_size().filter(|s| s.min_element() > 1.0)) {
            let speed = body.vel.length();
            let along = body.vel.normalize_or_zero().dot(tf.forward().as_vec3());
            // vu de devant, tout file depuis le point dans notre dos
            let way = body.vel.normalize_or_zero() * along.signum();
            let place = |p: Vec3| cam.world_to_ndc(&eye, p).map(|n| Vec2::new(n.x * 0.5 + 0.5, 0.5 - n.y * 0.5));
            if let (Some(aim), Some(at)) = (place(tf.translation + way * 100.0), place(car.translation + Vec3::Y * 0.8)) {
                // (vu de côté, ce point sort de l'image : le flou s'efface)
                wanted = blur_force(speed, effects.is_some_and(|e| e.boost.is_some() || e.donut_kick > 0.0)) * ((along.abs() - 0.5) * 2.5).clamp(0.0, 1.0);
                data.blur = aim.clamp(Vec2::splat(-0.5), Vec2::splat(1.5)).extend(0.0).extend(BLUR_CLEAR.get());
                // demi-largeur de la voiture dans l'image
                let focal = cam.clip_from_view().y_axis.y * 0.5;
                let high = 1.7 * focal / tf.translation.distance(car.translation).max(1.0);
                data.car = Vec4::new(at.x, at.y, high * size.y / size.x, high);
            }
        }
        let k = 1.0 - (-6.0 * real.delta_secs()).exp();
        let force = finish.force + (wanted - finish.force) * k;
        finish.force = if force < 0.001 { 0.0 } else { force };
        data.blur.z = finish.force;
        finish.data = data;
        finish.on = sky.is_some() || finish.force > 0.0;
    }
}

// ───────────────────────── Côté carte graphique ─────────────────────────

pub(crate) struct FinishPlugin;

#[derive(RenderLabel, Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct FinishLabel;

#[derive(Resource)]
struct FinishShader(Handle<Shader>);

impl Plugin for FinishPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((ExtractComponentPlugin::<Finish>::default(), UniformComponentPlugin::<FinishUniform>::default()))
            .add_systems(PostUpdate, update_finish);
        let shader = app.world().resource::<AssetServer>().load::<Shader>(SHADER);
        app.insert_resource(FinishShader(shader));
    }
    fn finish(&self, app: &mut App) {
        let Some(shader) = app.world().get_resource::<FinishShader>().map(|s| s.0.clone()) else { return };
        // (pas de carte graphique dans la simulation sans fenêtre)
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        if render.world().get_resource::<RenderDevice>().is_none() {
            return;
        }
        let gpu = FinishGpu::new(render.world(), shader);
        render
            .insert_resource(gpu)
            .add_render_graph_node::<ViewNodeRunner<FinishNode>>(Core3d, FinishLabel)
            .add_render_graph_edges(Core3d, (Node3d::Tonemapping, FinishLabel, Node3d::EndMainPassPostProcessing));
    }
}

#[derive(Resource)]
struct FinishGpu {
    layout: BindGroupLayout,
    sampler: Sampler,
    /// Image ordinaire, image HDR
    pipelines: [CachedRenderPipelineId; 2],
}

impl FinishGpu {
    fn new(world: &World, shader: Handle<Shader>) -> Self {
        let device = world.resource::<RenderDevice>();
        let layout = device.create_bind_group_layout(
            "finish_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (texture_2d(TextureSampleType::Float { filterable: true }), sampler(SamplerBindingType::Filtering), uniform_buffer::<ViewUniform>(true), uniform_buffer::<FinishUniform>(true)),
            ),
        );
        let cache = world.resource::<PipelineCache>();
        let pipelines = [TextureFormat::bevy_default(), ViewTarget::TEXTURE_FORMAT_HDR].map(|format| {
            cache.queue_render_pipeline(RenderPipelineDescriptor {
                label: Some("finish_pipeline".into()),
                layout: vec![layout.clone()],
                push_constant_ranges: vec![],
                vertex: fullscreen_shader_vertex_state(),
                primitive: PrimitiveState::default(),
                depth_stencil: None,
                multisample: MultisampleState::default(),
                fragment: Some(FragmentState {
                    shader: shader.clone(),
                    shader_defs: vec![],
                    entry_point: "fragment".into(),
                    targets: vec![Some(ColorTargetState { format, blend: None, write_mask: ColorWrites::ALL })],
                }),
                zero_initialize_workgroup_memory: false,
            })
        });
        let sampler = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() });
        FinishGpu { layout, sampler, pipelines }
    }
}

#[derive(Default)]
struct FinishNode;

impl ViewNode for FinishNode {
    type ViewQuery = (&'static ViewTarget, &'static ViewUniformOffset, &'static DynamicUniformIndex<FinishUniform>, &'static FinishUniform);

    fn run<'w>(
        &self,
        _: &mut RenderGraphContext,
        context: &mut RenderContext<'w>,
        (target, view, index, _): QueryItem<'w, Self::ViewQuery>,
        world: &'w World,
    ) -> Result<(), NodeRunError> {
        let gpu = world.resource::<FinishGpu>();
        let (Some(pipeline), Some(views), Some(settings)) = (
            world.resource::<PipelineCache>().get_render_pipeline(gpu.pipelines[target.is_hdr() as usize]),
            world.resource::<ViewUniforms>().uniforms.binding(),
            world.resource::<ComponentUniforms<FinishUniform>>().uniforms().binding(),
        ) else {
            return Ok(());
        };
        let image = target.post_process_write();
        let group = context.render_device().create_bind_group("finish_group", &gpu.layout, &BindGroupEntries::sequential((image.source, &gpu.sampler, views, settings)));
        let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
            label: Some("finish_pass"),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_only_when_fast() {
        assert_eq!(blur_force(0.0, true), 0.0);
        assert_eq!(blur_force(BLUR_FROM.get(), false), 0.0);
        assert!(blur_force(30.0, false) < blur_force(38.0, false));
        assert!(blur_force(38.0, true) > blur_force(38.0, false));
    }

    /// Les teintes ne changent presque pas la clarté : on voit toujours où on va
    #[test]
    fn grades_stay_gentle() {
        for s in &SKIES {
            for c in [s.grade.low, s.grade.high] {
                let light = c[0] * 0.2126 + c[1] * 0.7152 + c[2] * 0.0722;
                assert!((0.92..1.08).contains(&light), "{} : {light}", s.id);
            }
            assert!((0.0..0.6).contains(&s.grade.contrast) && (0.0..0.4).contains(&s.grade.vivid), "{}", s.id);
        }
    }
}

//! Téléphone debout : l'image n'arrive à l'écran que terminée.
//!
//! L'écran d'un téléphone Android peut lire l'image du jeu pendant que la
//! carte graphique la dessine encore (certains la prennent sans attendre).
//! Bevy y écrit en plusieurs fois : d'abord une couche unie bleu ciel, puis la
//! course, puis la console. Le bleu apparaissait alors par endroits, le temps
//! d'une image. Ici, tout se dessine dans une image à part, puis est recopié
//! en une seule fois : au pire, on voit un bout de l'image d'avant.
//! (Téléphone couché, Android recompose l'image lui-même : pas besoin.)

use crate::*;
use bevy::render::render_resource::*;
use bevy::render::graph::CameraDriverLabel;
use bevy_egui::render_systems::EguiPass;
use bevy::render::render_graph::{Node, RenderGraphError, NodeRunError, RenderGraph, RenderGraphContext, RenderLabel};
use bevy::render::renderer::{RenderContext, RenderDevice};
use bevy::render::view::{prepare_view_attachments, prepare_windows, ExtractedWindows};
use bevy::render::{Render, RenderApp, RenderSet};
use std::sync::Mutex;

const SHADER: &str = "
@group(0) @binding(0) var image: texture_2d<f32>;
@vertex fn vertex(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
@fragment fn fragment(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(textureLoad(image, vec2<i32>(at.xy), 0).rgb, 1.0);
}";

/// Banc : dessine droit à l'écran, pour mesurer ce que coûte la copie
#[cfg(feature = "banc")]
pub(crate) static DIRECT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// L'image à part, et de quoi la recopier
struct Copy {
    size: UVec2,
    format: TextureFormat,
    view: TextureView,
    pipeline: RenderPipeline,
    bind: BindGroup,
}

#[derive(Resource, Default)]
pub(crate) struct LastPass {
    copy: Option<Copy>,
    /// La vraie image de l'écran, le temps du dessin
    screen: Mutex<Option<TextureView>>,
}

/// La copie, tout à la fin du dessin de l'image
#[derive(RenderLabel, Debug, Clone, PartialEq, Eq, Hash)]
struct Show;

#[derive(Default)]
struct ShowNode;

pub(crate) fn plug(app: &mut App) {
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render.init_resource::<LastPass>();
    render.add_systems(Render, draw_aside.in_set(RenderSet::ManageViews).after(prepare_windows).before(prepare_view_attachments));
    // (dans le même envoi que le reste : envoyée à part, le téléphone croit sa
    // carte graphique au repos et la ralentit, 20 images/s au lieu de 57)
    let mut graph = render.world_mut().resource_mut::<RenderGraph>();
    graph.add_node(Show, ShowNode);
    graph.add_node_edge(CameraDriverLabel, Show);
}

pub(crate) fn draw_aside(mut windows: ResMut<ExtractedWindows>, device: Res<RenderDevice>, mut last: ResMut<LastPass>, mut graph: ResMut<RenderGraph>) {
    let Some(id) = windows.primary else { return };
    // La copie vient après egui (HUD, boutons, menus), sinon il manque à
    // l'image. À redemander à chaque image : egui refait son étape avec la
    // fenêtre. Sans cet ordre assuré, on dessine droit à l'écran.
    match graph.try_add_node_edge(EguiPass::from_window_entity(id), Show) {
        Ok(()) => info!("Image finie en une fois : après l'interface"),
        Err(RenderGraphError::EdgeAlreadyExists(_)) => {}
        Err(e) => {
            bevy::utils::warn_once!("Image finie en une fois : coupée ({e:?})");
            last.copy = None;
            return;
        }
    }
    let Some(window) = windows.windows.get_mut(&id) else { return };
    let size = UVec2::new(window.physical_width, window.physical_height);
    #[cfg(feature = "banc")]
    let size = if DIRECT.load(std::sync::atomic::Ordering::Relaxed) { UVec2::X } else { size };
    if size.y <= size.x {
        last.copy = None;
        return;
    }
    let Some(format) = window.swap_chain_texture_format.map(|f| f.add_srgb_suffix()) else { return };
    let Some(view) = window.swap_chain_texture_view.take() else { return };
    if last.copy.as_ref().is_none_or(|c| c.size != size || c.format != format) {
        last.copy = Some(Copy::new(&device, size, format));
    }
    window.swap_chain_texture_view = last.copy.as_ref().map(|c| c.view.clone());
    last.screen = Mutex::new(Some(view));
}

impl Node for ShowNode {
    fn run<'w>(&self, _: &mut RenderGraphContext, context: &mut RenderContext<'w>, world: &'w World) -> Result<(), NodeRunError> {
        let last = world.resource::<LastPass>();
        let view = last.screen.lock().ok().and_then(|mut s| s.take());
        if let (Some(view), Some(copy)) = (view, &last.copy) {
            copy.paint(context.command_encoder(), &view);
        }
        Ok(())
    }
}

impl Copy {
    fn paint(&self, encoder: &mut CommandEncoder, view: &TextureView) {
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("image finie"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: Operations { load: LoadOp::Clear(LinearRgba::BLACK.into()), store: StoreOp::Store },
                })],
                ..default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &*self.bind, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn new(device: &RenderDevice, size: UVec2, format: TextureFormat) -> Self {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("image à part"),
            size: Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        let layout = device.create_bind_group_layout(
            "image finie",
            &BindGroupLayoutEntries::single(ShaderStages::FRAGMENT, binding_types::texture_2d(TextureSampleType::Float { filterable: false })),
        );
        let bind = device.create_bind_group("image finie", &layout, &BindGroupEntries::single(&view));
        let shader = device.create_shader_module(ShaderModuleDescriptor { label: Some("image finie"), source: ShaderSource::Wgsl(SHADER.into()) });
        let pipeline = device.create_render_pipeline(&RawRenderPipelineDescriptor {
            label: Some("image finie"),
            layout: Some(&device.create_pipeline_layout(&PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&layout], push_constant_ranges: &[] })),
            vertex: RawVertexState { module: &shader, entry_point: Some("vertex"), compilation_options: default(), buffers: &[] },
            fragment: Some(RawFragmentState { module: &shader, entry_point: Some("fragment"), compilation_options: default(), targets: &[Some(format.into())] }),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        Copy { size, format, view, pipeline, bind }
    }
}

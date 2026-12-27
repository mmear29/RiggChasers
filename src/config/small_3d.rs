//! Téléphone couché : la 3D est dessinée un peu plus petite, puis agrandie.
//!
//! La course y remplit tout l'écran, bien plus que dans la « console » du
//! téléphone debout : c'est ce qui coûte le plus à sa carte graphique. Bevy
//! dessine déjà la 3D dans une image à part, qu'il étire ensuite sur l'écran :
//! il suffit de réduire cette image (réglage `PHONE_3D_HEIGHT`), sans étape de
//! plus. Le HUD, dessiné après par egui, garde toute sa finesse. Seulement en
//! course : les menus, eux, sont dessinés avec la 3D et deviendraient flous.

use crate::*;
use bevy::core_pipeline::blit::BlitPipeline;
use bevy::render::camera::ExtractedCamera;
use bevy::render::render_resource::binding_types::{sampler, texture_2d};
use bevy::render::render_resource::*;
use bevy::render::renderer::RenderDevice;
use bevy::render::view::ExtractedView;
use bevy::render::{Extract, Render, RenderApp, RenderSet};

/// Hauteur voulue pour la 3D (0 : celle de l'écran)
#[derive(Resource, Default)]
struct Height(u32);

pub(crate) fn plug(app: &mut App) {
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render
        .init_resource::<Height>()
        .add_systems(ExtractSchedule, |screen: Extract<Res<State<AppState>>>, mut height: ResMut<Height>| {
            let on = touch_landscape() && *screen.get() == AppState::Playing;
            height.0 = if on { PHONE_3D_HEIGHT.get() as u32 } else { 0 };
        })
        .add_systems(Render, shrink.after(RenderSet::ExtractCommands).before(RenderSet::ManageViews));
}

fn shrink(height: Res<Height>, device: Res<RenderDevice>, mut blit: ResMut<BlitPipeline>, mut smooth: Local<bool>, mut cameras: Query<(&mut ExtractedCamera, &mut ExtractedView)>) {
    // Bevy étire l'image sans la lisser : on lisse (avant que son programme
    // ne soit préparé, donc dès la première image)
    if !*smooth {
        *smooth = true;
        blit.texture_bind_group = device.create_bind_group_layout(
            "image lissée",
            &BindGroupLayoutEntries::sequential(ShaderStages::FRAGMENT, (texture_2d(TextureSampleType::Float { filterable: true }), sampler(SamplerBindingType::Filtering))),
        );
        blit.sampler = device.create_sampler(&SamplerDescriptor { mag_filter: FilterMode::Linear, min_filter: FilterMode::Linear, ..default() });
    }
    if height.0 == 0 {
        return;
    }
    for (mut cam, mut view) in &mut cameras {
        // (une vue réduite, celle du reflet par exemple, reste comme elle est)
        let Some(size) = cam.physical_target_size.filter(|s| cam.viewport.is_none() && s.y > height.0) else { continue };
        if !matches!(cam.target, Some(bevy::render::camera::NormalizedRenderTarget::Window(_))) {
            continue;
        }
        let small = UVec2::new((size.x * height.0).div_ceil(size.y), height.0);
        cam.physical_target_size = Some(small);
        cam.physical_viewport_size = Some(small);
        view.viewport = UVec4::new(0, 0, small.x, small.y);
    }
}

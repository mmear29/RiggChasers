//! La 3D dessinée un peu plus petite, puis agrandie : téléphone couché, et PC
//! qui ne suit pas (résolution automatique, config/auto_res.rs).
//!
//! La course y remplit tout l'écran, bien plus que dans la « console » du
//! téléphone debout : c'est ce qui coûte le plus à sa carte graphique. Bevy
//! dessine déjà la 3D dans une image à part, qu'il étire ensuite sur l'écran :
//! il suffit de réduire cette image (réglage `PHONE_3D_HEIGHT`), sans étape de
//! plus. Le HUD, dessiné après par egui, garde toute sa finesse. Seulement en
//! course, et sur téléphone à l'accueil devant le bac à sable (`SANDBOX_3D`),
//! fait avec egui lui aussi : les autres menus sont dessinés avec la 3D et
//! deviendraient flous.

use crate::config::auto_res::{update_auto_res, AutoRes};
use crate::*;
use bevy::core_pipeline::blit::BlitPipeline;
use bevy::render::camera::ExtractedCamera;
use bevy::render::render_resource::binding_types::{sampler, texture_2d};
use bevy::render::render_resource::*;
use bevy::render::renderer::RenderDevice;
use bevy::render::view::ExtractedView;
use bevy::render::{Extract, Render, RenderApp, RenderSet};

/// Finesse voulue pour la 3D : hauteur (0 : celle de l'écran), ou part de
/// celle de l'écran
#[derive(Resource, Default)]
struct Height(u32, f32);

pub(crate) fn plug(app: &mut App) {
    app.init_resource::<AutoRes>().add_systems(Last, update_auto_res);
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render
        .init_resource::<Height>()
        .add_systems(ExtractSchedule, |screen: Extract<Res<State<AppState>>>, auto: Extract<Res<AutoRes>>, picker: Extract<Option<Res<crate::ui::picker::Picker>>>, mut height: ResMut<Height>| {
            let playing = *screen.get() == AppState::Playing;
            height.0 = if touch_landscape() && playing { PHONE_3D_HEIGHT.get() as u32 } else { 0 };
            // (une page de choix ouverte est dessinée avec la 3D)
            let page = picker.as_ref().is_some_and(|p| p.open.is_some());
            let home = touch_on() && crate::sandbox::behind_home(screen.get()) && !page;
            let heavy = matches!(theme(), Theme::Moon | Theme::Lagoon | Theme::Skycity);
            let share = if heavy { SANDBOX_3D_HEAVY.get().min(SANDBOX_3D.get()) } else { SANDBOX_3D.get() };
            height.1 = if playing { auto.scale } else if home { share } else { 1.0 };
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
    if height.0 == 0 && height.1 >= 1.0 {
        return;
    }
    for (mut cam, mut view) in &mut cameras {
        // (une vue réduite, celle du reflet par exemple, reste comme elle est)
        let Some(size) = cam.physical_target_size else { continue };
        let tall = if height.0 > 0 { height.0 } else { (size.y as f32 * height.1) as u32 };
        if tall < 16 || size.y <= tall || (height.0 > 0 && cam.viewport.is_some()) {
            continue;
        }
        if !matches!(cam.target, Some(bevy::render::camera::NormalizedRenderTarget::Window(_))) {
            continue;
        }
        let small = UVec2::new((size.x * tall).div_ceil(size.y), tall);
        cam.physical_target_size = Some(small);
        // (écran partagé : chaque part est réduite d'autant)
        let (mut at, mut part) = (UVec2::ZERO, small);
        if let Some(v) = cam.viewport.as_mut() {
            let place = |p: UVec2| (p.as_vec2() * small.as_vec2() / size.as_vec2()).round().as_uvec2().min(small);
            (at, part) = (place(v.physical_position), place(v.physical_position + v.physical_size));
            part = (part - at).max(UVec2::ONE);
            (v.physical_position, v.physical_size) = (at, part);
        }
        cam.physical_viewport_size = Some(part);
        view.viewport = UVec4::new(at.x, at.y, part.x, part.y);
    }
}

//! Effets visuels.

mod mesh_memory;
mod shared_materials;
pub(crate) mod debris;
pub(crate) mod effects;
pub(crate) mod skids;
pub(crate) mod mud;
pub(crate) mod mud_lab;
pub(crate) mod shield;
pub(crate) mod halo;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod finish;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod neon;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod glitch;
pub(crate) mod blob;
pub(crate) mod reflections;
pub(crate) mod smoke;
pub(crate) mod smoke_field;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod smoke_render;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod volutes;

use crate::*;

pub(crate) struct FxPlugin;

impl Plugin for FxPlugin {
    fn build(&self, app: &mut App) {
        volutes::setup_shader(app);
        halo::setup_shaders(app);
        app.add_plugins(MaterialPlugin::<volutes::VoluteMaterial> { prepass_enabled: false, shadows_enabled: false, ..default() })
            .init_resource::<smoke_field::SmokeField>()
            .add_plugins((finish::FinishPlugin, neon::NeonPlugin, glitch::GlitchPlugin, smoke_render::SmokeRenderPlugin, mesh_memory::MeshMemoryPlugin))
            // toutes les sources de fumée, avant le calcul
            .add_systems(
                Update,
                (
                    // (les vraies voitures sont cachées pendant qu'on fête le vainqueur)
                    (smoke::car_smokes, smoke::dust).run_if(not(crate::victory::celebrating)),
                    (smoke::truck_smokes, smoke::horn_smokes).run_if(crate::sandbox::real_circuit),
                    (smoke::rocket_smokes, smoke::boom_clouds, smoke::ram_clouds),
                )
                    .after(GameSet::ItemVisuals)
                    .after(GameSet::Physics)
                    .after(GameSet::Truck)
                    .before(smoke_field::update_smoke_field)
                    .run_if(world_running),
            )
            .add_systems(Update, (smoke::animate_balls, halo::apply_halo, reflections::update_reflections, reflections::polish_vehicles.after(reflections::update_reflections)))
            .add_systems(Update, smoke_field::update_smoke_field.after(GameSet::ItemVisuals).before(GameSet::Terrain).run_if(world_running.or(in_state(AppState::Garage))))
            .add_systems(Startup, (setup_mud, setup_shield_assets, volutes::setup_volutes, blob::setup_blobs))
            // (après la caméra : les volutes sont triées de la plus loin à la plus proche)
            .add_systems(Update, (volutes::fade_boom_glow, volutes::update_volute_material, volutes::update_volutes.after(GameSet::Camera)))
            .add_systems(Update, (shield_bubbles.after(GameSet::Physics), animate_shield_pops, spawn_shockwaves.after(GameSet::Physics).after(smoke::ram_clouds), animate_shockwaves))
            .add_systems(Update, (spray_mud.after(GameSet::NetSend).run_if(world_running), update_mud).chain())
            // boue des PC puissants (option « Boue »), et son essai (menu Éditeur)
            .init_resource::<mud_lab::MudLab>()
            .add_systems(
                Update,
                (
                    mud_lab::keys.in_set(GameSet::Input).after(keyboard_controls).run_if(mud_lab::in_lab),
                    mud_lab::choose.before(mud_lab::throw).before(spray_mud),
                    // (après la réception : les voitures des autres joueurs sont en place)
                    (mud_lab::throw, mud_lab::stick, mud_lab::cover, mud_lab::draw).chain().after(GameSet::NetSend).run_if(world_running),
                    mud_lab::help.after(GameSet::Hud).run_if(mud_lab::in_lab),
                ),
            )
            .add_systems(OnEnter(AppState::MainMenu), mud_lab::leave)
            .add_systems(OnEnter(AppState::EditorMenu), mud_lab::leave)
            // (modèles arrivés : avant que quelqu'un les copie)
            .add_systems(PreUpdate, crate::content::hollows::shade_loaded_models)
            .add_systems(PreUpdate, shared_materials::share_materials)
            .add_systems(PostUpdate, blob::update_blobs.before(bevy::transform::TransformSystem::TransformPropagate))
            .add_systems(PostUpdate, keep_voxels_in_play_area.before(bevy::transform::TransformSystem::TransformPropagate))
            .add_systems(Update, (despawn_old_skids, animate_fx, car_fx, animate_sparks, update_debris, spawn_impact_sparks.after(GameSet::Physics), spawn_scrape_sparks.after(GameSet::Physics)));
    }
}

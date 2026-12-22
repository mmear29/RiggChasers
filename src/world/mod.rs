//! Le monde : piste, relief, obstacles.

pub(crate) mod track;
pub(crate) mod layout;
pub(crate) mod terrain;
pub(crate) mod ground;
pub(crate) mod decor;
pub(crate) mod reset;
pub(crate) mod build;
pub(crate) mod paint;
pub(crate) mod sky;
pub(crate) mod station;
#[allow(dead_code)] // (code produit par les dérivations de Bevy)
pub(crate) mod surface;

use crate::*;

pub(crate) struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<surface::GroundMaterial>::default())
            .add_systems(PreStartup, surface::setup_ground_surface)
            .add_systems(Update, surface::update_ground_surface)
            .init_resource::<build::ActiveCircuit>()
            .add_systems(Update, build::apply_circuit.before(crate::ai::manage_bots).before(GameSet::Input))
            .add_systems(Update, build::rebuild_props.after(build::apply_circuit))
            .add_systems(Update, (refresh_ground_colors, carve_ruts, slam_marks, ramp_grooves, update_terrain_meshes).chain().in_set(GameSet::Terrain))
            .add_systems(Update, reset::reset_world_on_new_match.after(crate::ai::manage_bots).before(GameSet::Input))
            .add_systems(Update, animate_grass.in_set(GameSet::Terrain).after(update_terrain_meshes))
            .add_event::<station::CarParked>()
            .add_event::<station::CarLeftBay>()
            .add_systems(Update, (station::detect_parking, station::announce_parking).chain().after(GameSet::Physics).run_if(in_state(AppState::Playing)));
    }
}

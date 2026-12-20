//! Le monde : piste, relief, obstacles.

pub(crate) mod track;
pub(crate) mod layout;
pub(crate) mod terrain;
pub(crate) mod ground;
pub(crate) mod decor;
pub(crate) mod reset;
pub(crate) mod build;

use crate::*;

pub(crate) struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<build::ActiveCircuit>()
            .add_systems(Update, build::apply_circuit.before(crate::ai::manage_bots).before(GameSet::Input))
            .add_systems(Update, build::rebuild_props.after(build::apply_circuit))
            .add_systems(Update, (refresh_ground_colors, carve_ruts, slam_marks, ramp_grooves, update_terrain_meshes).chain().in_set(GameSet::Terrain))
            .add_systems(Update, reset::reset_world_on_new_match.after(crate::ai::manage_bots).before(GameSet::Input))
            .add_systems(Update, animate_grass.in_set(GameSet::Terrain).after(update_terrain_meshes));
    }
}

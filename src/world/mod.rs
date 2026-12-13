//! Le monde : piste, relief, obstacles.

pub(crate) mod track;
pub(crate) mod terrain;
pub(crate) mod ground;
pub(crate) mod decor;
pub(crate) mod reset;

use crate::*;

pub(crate) struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn_decor)
            .add_systems(Update, (carve_ruts, slam_marks, ramp_grooves, update_terrain_meshes).chain().in_set(GameSet::Terrain))
            .add_systems(Update, reset::reset_world_on_new_match.after(crate::ai::manage_bots).before(GameSet::Input))
            .add_systems(Update, animate_grass.in_set(GameSet::Terrain).after(update_terrain_meshes));
    }
}

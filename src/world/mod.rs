//! Le monde : piste, relief, obstacles.

pub(crate) mod track;
pub(crate) mod terrain;
pub(crate) mod ground;

use crate::*;

pub(crate) struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, (carve_ruts, update_terrain_meshes).chain().in_set(GameSet::Terrain));
    }
}

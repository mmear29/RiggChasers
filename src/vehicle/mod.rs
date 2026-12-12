//! Les voitures (hors physique).

pub(crate) mod visuals;
pub(crate) mod controls;
pub(crate) mod models;
pub(crate) mod spawn;

use crate::*;

pub(crate) struct VehiclePlugin;

impl Plugin for VehiclePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CarChoice>().add_systems(
            Update,
            (update_wheel_suspension, update_wheel_rotation).chain().in_set(GameSet::VehicleVisuals),
        );
    }
}

//! Le camion.

pub(crate) mod truck;
pub(crate) mod ramps;

use crate::*;

pub(crate) struct TruckPlugin;

impl Plugin for TruckPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (update_truck, update_truck_ramps, update_truck_wheels).chain().in_set(GameSet::Truck),
        );
    }
}

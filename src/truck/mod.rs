//! Le camion.

pub(crate) mod truck;
pub(crate) mod ramps;
pub(crate) mod events;
pub(crate) mod stacks;

use crate::*;

pub(crate) struct TruckPlugin;

impl Plugin for TruckPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TruckEvent>()
            .add_systems(
                Update,
                (run_truck_events, update_truck, update_truck_ramps, update_truck_wheels, truck_event_emitters)
                    .chain()
                    .in_set(GameSet::Truck),
            )
            .add_systems(Update, update_tow_crate.after(GameSet::Physics).before(GameSet::VehicleVisuals))
            .add_systems(Update, update_truck_event_text);
    }
}

//! Le camion.

pub(crate) mod truck;
pub(crate) mod ramps;
pub(crate) mod events;
pub(crate) mod stacks;
pub(crate) mod splash;
pub(crate) mod plough;
pub(crate) mod pump;

use crate::*;

pub(crate) struct TruckPlugin;

impl Plugin for TruckPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TruckEvent>()
            .add_systems(
                Update,
                (
                    run_truck_events,
                    update_truck,
                    pump::update_pump,
                    update_truck_ramps,
                    update_truck_wheels,
                    truck_event_emitters,
                    plough::pose_plough,
                    plough::plough_cars,
                )
                    .chain()
                    .in_set(GameSet::Truck)
                    .run_if(crate::sandbox::real_circuit),
            )
            .add_systems(Update, splash::hide_truck.in_set(GameSet::Truck).after(truck_event_emitters))
            .add_systems(Startup, splash::setup_splash)
            .add_systems(
                Update,
                (splash::ramp_splashes, splash::update_mud_bits, splash::ramp_scrapes)
                    .chain()
                    .after(GameSet::Truck)
                    .run_if(crate::sandbox::real_circuit),
            )
            .add_systems(Update, update_tow_crate.after(GameSet::Physics).before(GameSet::VehicleVisuals));
    }
}

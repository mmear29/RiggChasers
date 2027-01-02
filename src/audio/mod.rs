//! Sons et musiques.

pub(crate) mod car;
pub(crate) mod engine;
pub(crate) mod ambience;
pub(crate) mod sfx;

use crate::*;

pub(crate) struct SoundPlugin;

impl Plugin for SoundPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Listener>()
            .add_systems(Startup, load_sfx)
            .add_systems(Update, (smoke_audio.after(GameSet::Physics), oil_audio))
            .add_systems(
                Update,
                (
                    (update_listener, remote_car_audio, car_audio).chain().after(drive),
                    ambience_audio,
                    item_audio.after(GameSet::ItemVisuals),
                    truck_audio.after(GameSet::Truck),
                ),
            );
    }
}

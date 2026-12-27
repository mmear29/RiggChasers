//! Le joueur.

pub(crate) mod couch;
pub(crate) mod drive;
pub(crate) mod health;
pub(crate) mod input;
pub(crate) mod inventory;
pub(crate) mod local;
pub(crate) mod race;
pub(crate) mod touch;

use crate::*;

pub(crate) struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(touch::TouchPlugin)
            .init_resource::<HealSlot>()
            .add_systems(Update, keyboard_controls.in_set(GameSet::Input))
            .add_systems(Update, drive.in_set(GameSet::Physics))
            .add_systems(Update, emit_vehicle_events.after(GameSet::Physics));
    }
}

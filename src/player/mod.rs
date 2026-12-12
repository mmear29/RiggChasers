//! Le joueur.

pub(crate) mod local;

use crate::*;

pub(crate) struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, emit_vehicle_events.after(GameSet::Physics));
    }
}

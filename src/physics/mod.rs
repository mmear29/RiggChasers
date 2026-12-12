//! Physique.

pub(crate) mod contacts;
pub(crate) mod vehicle;

use crate::*;

pub(crate) struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, drive.in_set(GameSet::Physics));
    }
}

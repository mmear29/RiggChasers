//! Physique.

pub(crate) mod body;
pub(crate) mod colliders;
pub(crate) mod contacts;
pub(crate) mod vehicle;

use crate::*;

pub(crate) struct PhysicsPlugin;

impl Plugin for PhysicsPlugin {
    fn build(&self, app: &mut App) {
        // la physique est une fonction (`step_vehicle`) appelée par la
        // conduite de chaque véhicule : pas de système à elle pour l'instant
        let _ = app;
    }
}

//! Événements du jeu : un système en publie un, d'autres y réagissent chacun
//! de leur côté, sans se connaître (sons, effets, HUD, règles, réseau...).
//!
//! Publier : `mut ev: EventWriter<VehicleDestroyed>` puis `ev.send(...)`.
//! Réagir :  `mut ev: EventReader<VehicleDestroyed>` puis `for e in ev.read()`.

use crate::*;

/// Un véhicule vient de perdre des points de vie
#[derive(Event, Debug)]
pub(crate) struct VehicleDamaged {
    pub(crate) entity: Entity,
    pub(crate) amount: i32,
    pub(crate) hp_left: i32,
}

/// Un véhicule vient d'être mis hors service (plus de points de vie)
#[derive(Event, Debug)]
pub(crate) struct VehicleDestroyed {
    pub(crate) entity: Entity,
    pub(crate) position: Vec3,
    pub(crate) lives_left: u8,
}

/// Un véhicule hors service est de nouveau en jeu
#[derive(Event, Debug)]
pub(crate) struct VehicleRespawned {
    pub(crate) entity: Entity,
}

/// Le joueur n'a plus de vies : la partie est finie
#[derive(Event, Debug)]
pub(crate) struct OutOfLives;

/// Enregistre tous les événements du jeu
pub(crate) struct EventsPlugin;

impl Plugin for EventsPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<VehicleDamaged>()
            .add_event::<VehicleDestroyed>()
            .add_event::<VehicleRespawned>()
            .add_event::<OutOfLives>();
    }
}

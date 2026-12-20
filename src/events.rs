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

/// Une roquette vient de toucher notre véhicule : il se cabosse et perd ses
/// voxels (un par PV perdu) du côté de l'explosion
#[derive(Event, Debug)]
pub(crate) struct RocketHit {
    pub(crate) entity: Entity,
    /// Centre de l'explosion
    pub(crate) blast: Vec3,
}

/// Un véhicule hors service est de nouveau en jeu
#[derive(Event, Debug)]
pub(crate) struct VehicleRespawned {
    pub(crate) entity: Entity,
}

/// Un véhicule vient de cogner quelque chose (mur, camion, autre voiture, sol)
#[derive(Event, Debug)]
pub(crate) struct VehicleImpact {
    /// Le véhicule qui a pris le choc
    pub(crate) entity: Entity,
    pub(crate) position: Vec3,
    /// Direction du choc, vers le véhicule touché
    pub(crate) normal: Vec3,
    pub(crate) speed: f32,
    pub(crate) kind: ImpactKind,
}

/// Un véhicule frotte son flanc contre un autre (étincelles en continu)
#[derive(Event, Debug)]
pub(crate) struct VehicleScrape {
    #[allow(dead_code)]
    pub(crate) entity: Entity,
    pub(crate) position: Vec3,
    pub(crate) speed: f32,
    /// Sens du glissement de ce véhicule par rapport à l'autre
    pub(crate) dir: Vec3,
    /// Vers l'extérieur de l'autre véhicule
    pub(crate) normal: Vec3,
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
            .add_event::<VehicleImpact>()
            .add_event::<VehicleScrape>()
            .add_event::<RocketHit>()
            .add_event::<OutOfLives>()
            .add_event::<BoomSound>()
            .add_event::<MineBeep>();
    }
}

/// Une roquette vient d'exploser (pour le « bang »)
#[derive(Event, Debug)]
pub(crate) struct BoomSound(pub(crate) Vec3, pub(crate) f32);

/// Le bouton d'une mine s'allume : un petit bip (à cet endroit)
#[derive(Event)]
pub(crate) struct MineBeep(pub(crate) Vec3);

//! La voiture du joueur local et son état de jeu (PV, vies, objets...).

use crate::*;

// ───────────────────────────── Jeu ─────────────────────────────

/// La voiture du joueur sur cette machine. Son état de jeu est réparti dans
/// des composants réutilisables par n'importe quel véhicule : `VehicleBody`
/// (physique), `Health` et `Lives`, `Inventory` et `ActiveEffects`,
/// `RaceProgress`, `SkidTrail`, `CarAudioState`.
#[derive(Component)]
pub(crate) struct LocalCar {
    /// Numéro de joueur pour lequel la voiture a été placée sur la grille
    /// (`None` : à replacer, avec tout son état remis à zéro)
    pub(crate) placed_as: Option<u8>,
    /// Matériau de la caisse (coloré selon le joueur)
    pub(crate) body: Handle<StandardMaterial>,
}

/// Publie les événements de vie des voitures (dégâts, mise hors service,
/// retour en jeu) en comparant leur état d'une image à l'autre : peu importe
/// d'où viennent les dégâts (choc, roquette, explosion...), tout le monde est
/// prévenu de la même façon.
pub(crate) fn emit_vehicle_events(
    cars: Query<(Entity, &Transform, &Health, &Lives)>,
    mut seen: Local<HashMap<Entity, (i32, bool)>>,
    mut damaged: EventWriter<VehicleDamaged>,
    mut destroyed: EventWriter<VehicleDestroyed>,
    mut respawned: EventWriter<VehicleRespawned>,
) {
    for (entity, tf, health, lives) in &cars {
        let now = (health.hp, health.dead);
        let Some(before) = seen.insert(entity, now) else { continue };
        if now.0 < before.0 {
            damaged.send(VehicleDamaged { entity, amount: before.0 - now.0, hp_left: now.0 });
        }
        if now.1 && !before.1 {
            destroyed.send(VehicleDestroyed { entity, position: tf.translation, lives_left: lives.0 });
        } else if !now.1 && before.1 {
            respawned.send(VehicleRespawned { entity });
        }
    }
}

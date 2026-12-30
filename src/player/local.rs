//! La voiture du joueur local et son état de jeu (PV, vies, objets...).

use crate::*;

// ───────────────────────────── Jeu ─────────────────────────────

/// La voiture du joueur humain sur cette machine (caméra, clavier, HUD,
/// réseau). Elle est aussi un `DrivenCar`, comme les PNJ.
#[derive(Component)]
pub(crate) struct LocalCar;

/// Véhicule simulé sur cette machine : le joueur local ET les PNJ. Toutes
/// les règles du jeu (physique, PV, objets, soins, dégâts, voxels, sons...)
/// s'appliquent à l'identique à tous les `DrivenCar` ; seul celui qui tient
/// le volant change (clavier pour `LocalCar`, cerveau pour `Bot`). Son état
/// de jeu est réparti dans des composants réutilisables : `VehicleBody`
/// (physique), `Health` et `Lives`, `Inventory` et `ActiveEffects`,
/// `RaceProgress`, `SkidTrail`, `CarAudioState`.
#[derive(Component)]
pub(crate) struct DrivenCar {
    /// Place sur la grille de départ (et couleur) ; pour le joueur local,
    /// c'est son numéro de joueur réseau
    pub(crate) slot: u8,
    /// Place pour laquelle la voiture a été posée sur la grille (`None` : à
    /// replacer, avec tout son état remis à zéro)
    pub(crate) placed_as: Option<u8>,
    /// Matériau de la caisse (coloré selon la place)
    pub(crate) body: Handle<StandardMaterial>,
    /// Éliminé : plus aucune vie (PNJ ; pour le joueur, c'est la fin de partie)
    pub(crate) out: bool,
    /// Bac à sable : retournée depuis (s)
    pub(crate) upside_down: f32,
}

impl DrivenCar {
    pub(crate) fn new(slot: u8, body: Handle<StandardMaterial>) -> Self {
        DrivenCar { slot, placed_as: None, body, out: false, upside_down: 0.0 }
    }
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

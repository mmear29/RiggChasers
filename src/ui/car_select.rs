//! La voiture du joueur, refaite à neuf avec l'apparence choisie.

use crate::*;

/// Voiture locale prête pour une nouvelle partie : profil Joueur, voiture
/// neuve de ce modèle, retour sur la grille (solo, ou départ en réseau)
#[allow(clippy::too_many_arguments)]
pub(crate) fn prepare_local_car(
    commands: &mut Commands,
    entity: Entity,
    (car, car_model, damage, profile): (&mut DrivenCar, &mut CarModel, &mut CarDamage, &mut PlayerProfile),
    models: &CarModels,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    model: u8,
    look: CarLook,
    slot: u8,
) {
    // partie normale : profil Joueur
    profile.0 = ProfileKind::Joueur;
    // voiture neuve (son apparence est reconstruite juste après)
    *damage = CarDamage::default();
    car.placed_as = None; // partie neuve : retour sur la grille, 3 vies
    car.out = false;
    car_model.0 = model;
    let mut body = Handle::default();
    commands.entity(entity).insert(look).despawn_descendants().with_children(|p| {
        body = car_visuals(p, meshes, materials, models, model, (look, slot));
    });
    car.body = body;
}

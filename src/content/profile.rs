//! Profils de joueur : ce qu'un joueur a le droit de faire pendant une
//! partie, en plus des règles du mode. Chaque voiture pilotée (joueur local,
//! PNJ, plus tard joueurs distants) porte son profil (`PlayerProfile`).
//!
//! Règles de la brique :
//! - un profil ne touche JAMAIS à la conduite (moteur, adhérence, masse...) :
//!   seulement aux objets, au choix de la voiture, etc. ;
//! - les profils sont dans le code, pas dans des fichiers : un fichier
//!   modifiable permettrait à n'importe qui de se donner le profil Dieu ;
//! - le profil n'est jamais choisi par le joueur lui-même, mais par le jeu
//!   selon le contexte (essai depuis l'éditeur : Dieu ; partie normale :
//!   Joueur). En ligne, ce sera l'hôte (puis le serveur) qui décidera.
//!
//! Pour ajouter un profil (spectateur, débutant, organisateur d'un tournoi...),
//! on ajoute une variante à `ProfileKind` et ses pouvoirs dans `powers()`.

use crate::*;

/// Les profils existants
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum ProfileKind {
    /// Joueur normal : les règles du mode, rien de plus
    #[default]
    Joueur,
    /// Essai d'un circuit (éditeur) : objets partout et à volonté, changement
    /// de voiture en roulant
    Dieu,
}

/// Ce qu'un profil permet en plus des règles du mode
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Powers {
    /// Objets utilisables n'importe où sur la carte (sinon : seulement dans
    /// la zone rouge, en y entrant par la zone grise)
    pub(crate) items_anywhere: bool,
    /// Objets à volonté : stock jamais vide, et tous les objets, même ceux
    /// que le mode interdit
    pub(crate) items_unlimited: bool,
    /// Changer de voiture en roulant (touches 1 à 9 du haut du clavier)
    pub(crate) car_swap: bool,
}

impl ProfileKind {
    #[allow(dead_code)] // (servira au réseau et aux journaux de parties)
    pub(crate) const ALL: [ProfileKind; 2] = [ProfileKind::Joueur, ProfileKind::Dieu];

    #[allow(dead_code)]
    pub(crate) fn id(self) -> &'static str {
        match self {
            ProfileKind::Joueur => "joueur",
            ProfileKind::Dieu => "dieu",
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            ProfileKind::Joueur => "Joueur",
            ProfileKind::Dieu => "Dieu",
        }
    }

    pub(crate) fn powers(self) -> Powers {
        match self {
            ProfileKind::Joueur => Powers::default(),
            ProfileKind::Dieu => Powers { items_anywhere: true, items_unlimited: true, car_swap: true },
        }
    }
}

/// Profil d'une voiture pilotée
#[derive(Component, Clone, Copy, Default, Debug)]
pub(crate) struct PlayerProfile(pub(crate) ProfileKind);

impl PlayerProfile {
    pub(crate) fn powers(&self) -> Powers {
        self.0.powers()
    }
}

/// Touches 1 à 9 du haut du clavier : numéro de voiture (dans l'ordre de la
/// liste des voitures : 1 = Origine, 2 = Bolide, 3 = 4x4, 4 = Taxi...)
const SWAP_KEYS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

/// Profil qui le permet : changer de voiture en roulant. La voiture garde sa
/// position et sa vitesse ; elle repart neuve (apparence et points de vie).
#[allow(clippy::too_many_arguments)]
pub(crate) fn swap_car_keys(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    models: Res<CarModels>,
    net: Res<Net>,
    mut choice: ResMut<CarChoice>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut local: Query<(Entity, &PlayerProfile, &mut DrivenCar, &mut CarModel, &mut CarDamage, &mut Health, &CarLook), With<LocalCar>>,
) {
    let Ok((entity, profile, mut car, mut car_model, mut damage, mut health, look)) = local.get_single_mut() else { return };
    if !profile.powers().car_swap || health.dead || car.out {
        return;
    }
    let Some(model) = SWAP_KEYS.iter().position(|k| keys.just_pressed(*k)) else { return };
    if model >= car_count() as usize || model as u8 == car_model.0 {
        return;
    }
    let model = model as u8;
    car_model.0 = model;
    choice.0 = Some(model);
    *damage = CarDamage::default();
    *health = Health { immune: health.immune, ..Health::default() };
    let paint = (*look, net.my_index.unwrap_or(0));
    let mut body = Handle::default();
    commands.entity(entity).despawn_descendants().with_children(|p| {
        body = car_visuals(p, &mut meshes, &mut materials, &models, model, paint, true);
    });
    car.body = body;
    info!("Profil {} : voiture {}", profile.0.name(), car_def(model).name);
}

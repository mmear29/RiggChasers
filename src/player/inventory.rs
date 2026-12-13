//! Objets portés par un véhicule et effets en cours (boost, étourdissement).

use crate::*;

/// Un emplacement par type d'objet (0 ou 1, pas d'empilement)
#[derive(Component)]
pub(crate) struct Inventory {
    pub(crate) booster: u8,
    pub(crate) oil: u8,
    pub(crate) rocket: u8,
    /// Objet actuellement sélectionné (molette / 1-2-3), utilisé au clic gauche
    pub(crate) selected: ItemKind,
}

impl Default for Inventory {
    fn default() -> Self {
        Inventory { booster: 0, oil: 0, rocket: 0, selected: ItemKind::Booster }
    }
}

/// Effets temporaires en cours sur un véhicule
#[derive(Component, Default)]
pub(crate) struct ActiveEffects {
    /// Décompte du boost en cours, s'il y en a un
    pub(crate) boost: Option<Timer>,
    /// Décompte de l'étourdissement après avoir pris une roquette
    pub(crate) stun: Option<Timer>,
}

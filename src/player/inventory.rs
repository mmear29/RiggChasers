//! Objets portés par un véhicule et effets en cours (boost, étourdissement).

use crate::*;

/// Un emplacement par type d'objet (0 ou 1, pas d'empilement)
#[derive(Component)]
pub(crate) struct Inventory {
    pub(crate) booster: u8,
    pub(crate) oil: u8,
    pub(crate) rocket: u8,
    pub(crate) mine: u8,
    pub(crate) shield: u8,
    pub(crate) smoke: u8,
    pub(crate) flail: u8,
    /// La balle (mode Foot), et l'objet qu'on avait choisi avant elle
    pub(crate) ball: u8,
    pub(crate) before_ball: ItemKind,
    /// Objet actuellement sélectionné (molette), utilisé au clic gauche
    pub(crate) selected: ItemKind,
}

impl Inventory {
    pub(crate) fn count(&self, kind: ItemKind) -> u8 {
        match kind {
            ItemKind::Booster => self.booster,
            ItemKind::Oil => self.oil,
            ItemKind::Rocket => self.rocket,
            ItemKind::Mine => self.mine,
            ItemKind::Shield => self.shield,
            ItemKind::Smoke => self.smoke,
            ItemKind::Flail => self.flail,
            ItemKind::Ball => self.ball,
        }
    }
}

impl Default for Inventory {
    fn default() -> Self {
        Inventory { booster: 0, oil: 0, rocket: 0, mine: 0, shield: 0, smoke: 0, flail: 0, ball: 0, before_ball: ItemKind::Booster, selected: ItemKind::Booster }
    }
}

/// Effets temporaires en cours sur un véhicule
#[derive(Component, Default)]
pub(crate) struct ActiveEffects {
    /// Décompte du boost en cours, s'il y en a un
    pub(crate) boost: Option<Timer>,
    /// Décompte de l'étourdissement après avoir pris une roquette
    pub(crate) stun: Option<Timer>,
    /// Objet fumée : temps qu'il reste à en lâcher (s)
    pub(crate) smoke_time: f32,
    /// Objet fléau : la boule est sortie, tirée, à lâcher (`items/flail.rs`)
    pub(crate) flail: crate::items::flail::Tow,
    /// Huile : temps qu'il reste à glisser après être passé dans une
    /// flaque, et phase de la chasse de l'arrière (comme le camion)
    pub(crate) oil_time: f32,
    pub(crate) oil_phase: f32,
    /// Angle de chasse appliqué à l'image précédente
    pub(crate) oil_wobble: f32,
    /// Donut : temps depuis le dernier donut (fenêtre pour le petit boost de
    /// sortie), et frein à main à l'image précédente
    pub(crate) donut_recent: f32,
    pub(crate) handbrake_was: bool,
    /// Petit boost de sortie de donut : temps qu'il reste (s)
    pub(crate) donut_kick: f32,
    /// Délai avant de pouvoir compter un nouveau choc au boost (s)
    pub(crate) ram_cooldown: f32,
    /// Donut : horloge qui fait varier la vitesse de patinage des roues arrière
    pub(crate) burn_phase: f32,
    /// Sur un booster posé au sol à l'image précédente
    pub(crate) on_pad: bool,
    /// Fumée que font les pneus (0 : aucune, 1 : donut)
    pub(crate) tire_smoke: f32,
}

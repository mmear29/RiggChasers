//! Objets portés par un véhicule et effets en cours (boost, étourdissement).

use crate::*;

/// Un emplacement par type d'objet (0 ou 1, pas d'empilement ; booster de
/// tier 2 : ses charges)
#[derive(Component, PartialEq)]
pub(crate) struct Inventory {
    pub(crate) booster: u8,
    /// Tier du booster et de la roquette, tirés au sort (`items/tiers.rs`)
    pub(crate) booster_tier: u8,
    pub(crate) rocket_tier: u8,
    /// Booster de tier 3 allumé : temps (s) où il marche encore à volonté
    pub(crate) booster_time: f32,
    pub(crate) oil: u8,
    /// Sorte de cette huile, tirée au sort dans la zone verte (graine : `draws`)
    pub(crate) oil_kind: OilKind,
    pub(crate) draws: u32,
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

/// Ce que les modificateurs de Survie 2 ajoutent aux objets reçus (rien
/// ailleurs) ; voir `shop`
#[derive(Default)]
pub(crate) struct Extras {
    pub(crate) booster: u8,
    pub(crate) booster_floor: u8,
    pub(crate) booster_luck: f32,
    pub(crate) oil: u8,
    pub(crate) rocket: u8,
    pub(crate) rocket_luck: f32,
    pub(crate) mine: u8,
    pub(crate) smoke: u8,
    pub(crate) flail: u8,
}

impl Extras {
    pub(crate) fn of(slot: u8) -> Self {
        let n = |s| perk(slot, s).round() as u8;
        Extras {
            booster: n(Stat::BoostCount),
            booster_floor: n(Stat::BoostFloor),
            booster_luck: perk(slot, Stat::BoostLuck),
            oil: n(Stat::OilCount),
            rocket: n(Stat::RocketCount),
            rocket_luck: perk(slot, Stat::RocketLuck),
            mine: n(Stat::MineCount),
            smoke: n(Stat::SmokeCount),
            flail: n(Stat::FlailCount),
        }
    }
}

impl Inventory {
    /// Reçoit une huile : `fresh` (on entre dans la zone verte, ou il n'y en
    /// avait plus) tire sa sorte au sort
    /// (`more` : modificateurs de la voiture, Survie 2)
    pub(crate) fn take_oil(&mut self, fresh: bool, more: &Extras) {
        if fresh || self.oil == 0 {
            self.oil_kind = OilKind::draw(rand01(&mut self.draws));
        }
        self.oil = 1 + more.oil;
    }

    /// Reçoit un booster, comme une huile ; meilleur et intact, on le garde
    pub(crate) fn take_booster(&mut self, fresh: bool, more: &Extras) {
        if !fresh && self.booster > 0 {
            return;
        }
        let tier = draw_tier(rand01(&mut self.draws), more.booster_luck).max(more.booster_floor);
        let full = |tier: u8| more.booster + if tier == 2 { BOOST_CHARGES.get() as u8 } else { 1 };
        let intact = self.booster_time <= 0.0 && self.booster >= full(self.booster_tier);
        if intact && self.booster_tier > tier {
            return;
        }
        // (du même tier, avec des boosters offerts en plus : on les garde)
        let kept = if intact && self.booster_tier == tier { self.booster } else { 0 };
        (self.booster_tier, self.booster_time) = (tier, 0.0);
        self.booster = full(tier).max(kept);
    }

    /// Booster offert, en plus de ce qu'elle a (modificateur de Survie 2)
    pub(crate) fn gift_booster(&mut self, n: u8) {
        if n > 0 && self.booster == 0 {
            (self.booster_tier, self.booster_time) = (1, 0.0);
        }
        self.booster = self.booster.saturating_add(n);
    }

    pub(crate) fn take_rocket(&mut self, fresh: bool, more: &Extras) {
        if !fresh && self.rocket > 0 {
            return;
        }
        let tier = draw_tier(rand01(&mut self.draws), more.rocket_luck);
        self.rocket_tier = if self.rocket > 0 { tier.max(self.rocket_tier) } else { tier };
        self.rocket = 1 + more.rocket;
    }

    /// Se sert du booster : une charge, ou le temps du tier 3 qui démarre
    pub(crate) fn use_booster(&mut self) {
        if self.booster_tier < 3 {
            self.booster -= 1;
        } else if self.booster_time <= 0.0 {
            self.booster_time = BOOST_FREE_TIME.get().max(0.1);
        }
    }

    /// Tier de cet objet (0 : il n'en a pas, ou on n'en a plus)
    pub(crate) fn tier(&self, kind: ItemKind) -> u8 {
        match kind {
            _ if self.count(kind) == 0 => 0,
            ItemKind::Booster => self.booster_tier,
            ItemKind::Rocket => self.rocket_tier,
            ItemKind::Oil => self.oil_kind as u8 + 1,
            _ => 0,
        }
    }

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
        Inventory { booster: 0, booster_tier: 1, rocket_tier: 1, booster_time: 0.0, oil: 0, oil_kind: OilKind::Tar, draws: 1, rocket: 0, mine: 0, shield: 0, smoke: 0, flail: 0, ball: 0, before_ball: ItemKind::Booster, selected: ItemKind::Booster }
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
    /// Huile collante : temps qu'il reste à être freiné (s)
    pub(crate) glue_time: f32,
    /// Huile multicolore : temps qu'il reste à voir trouble (s)
    pub(crate) dazzled: f32,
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Un booster offert s'ajoute toujours, et la zone verte ne le reprend pas
    #[test]
    fn un_booster_offert_ne_se_perd_pas() {
        let mut inv = Inventory::default();
        inv.gift_booster(1);
        assert_eq!((inv.booster, inv.booster_tier), (1, 1));
        inv.gift_booster(1);
        assert_eq!(inv.booster, 2);
        for _ in 0..50 {
            let before = (inv.booster_tier, inv.booster);
            inv.take_booster(true, &default());
            assert!((inv.booster_tier, inv.booster) >= before);
        }
        // (plus rien : il repart d'un booster simple)
        (inv.booster, inv.booster_tier, inv.booster_time) = (0, 3, 0.0);
        inv.gift_booster(1);
        assert_eq!((inv.booster, inv.booster_tier), (1, 1));
    }
}

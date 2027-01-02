//! Points de vie, invulnérabilité et mise hors service d'un véhicule.

use crate::*;

#[derive(Component)]
pub(crate) struct Health {
    /// Points de vie (0..MAX_HP)
    pub(crate) hp: i32,
    /// Temps d'invulnérabilité restant (après une réapparition, une remise sur roues)
    pub(crate) immune: f32,
    /// Hors service (plus de points de vie) : en attente de réapparition
    pub(crate) dead: bool,
    /// Temps passé immobilisé depuis la mise hors service
    pub(crate) dead_wait: f32,
    /// Délai avant de pouvoir reprendre des dégâts de collision
    pub(crate) hit_cooldown: f32,
    /// Fraction de point de vie accumulée en stationnant sur le plateau
    pub(crate) heal_acc: f32,
    /// En soins : les 4 roues sur le plateau du camion (la voiture se répare)
    pub(crate) healing: bool,
    /// Temps depuis que les 4 roues ne sont plus toutes sur le plateau (les
    /// petits rebonds du camion ne doivent pas interrompre les soins)
    pub(crate) platform_off: f32,
    /// Voxels de carrosserie perdus depuis la dernière remise à neuf
    pub(crate) voxels_lost: u32,
    /// PV que les voxels rapportés au camion permettent encore de soigner
    /// (quand des voxels ont été perdus, on ne se soigne qu'avec eux)
    pub(crate) heal_credit: f32,
    /// Voxels qui doivent encore tomber au sol : un par PV perdu
    pub(crate) drop_pending: u32,
    /// Les soins viennent de ramener la voiture à 100 PV (voir `full_restore`)
    pub(crate) just_restored: bool,
    /// Garée sur le plateau, mais une autre voiture y était avant elle : pas de soins
    pub(crate) heal_blocked: bool,
    /// Dernier à l'avoir touchée (numéro de voiture, `KILLER_TRUCK`) et
    /// depuis combien de temps (s) : c'est lui qui l'élimine si elle meurt
    /// dans les `KILL_CREDIT_TIME` secondes
    pub(crate) last_hit: Option<(u8, f32)>,
    /// Bouclier : temps restant (s). Tant qu'il dure, aucun dégât (chocs,
    /// roquettes, mines, caisse du camion)
    pub(crate) shield: f32,
    /// Part des dégâts qu'elle ne prend pas (modificateurs de Survie 2)
    pub(crate) armour: f32,
    /// ... et la fraction de PV que l'arrondi lui doit encore : sans elle,
    /// 5 % de moins sur un choc de 10 PV ne changerait rien
    pub(crate) spared: f32,
    /// Coups reçus d'autres voitures, pas encore comptés (Survie 2 ;
    /// `shop/prizes.rs`)
    pub(crate) blows: Vec<(u8, crate::shop::prizes::Blow, Option<u32>)>,
}

/// Le plateau ne soigne qu'une voiture à la fois : la première arrivée avec
/// ses 4 roues sur le plateau (les rampes ne comptent pas). Elle garde la
/// priorité tant qu'aucune de ses roues n'en sort.
/// (2e valeur : multiplicateur des soins, plus fort pendant un événement camion)
#[derive(Resource)]
pub(crate) struct HealSlot(pub(crate) Option<Entity>, pub(crate) f32);

impl Default for HealSlot {
    fn default() -> Self {
        HealSlot(None, 1.0)
    }
}

impl Default for Health {
    fn default() -> Self {
        Health { hp: MAX_HP.get(), immune: 0.0, dead: false, dead_wait: 0.0, hit_cooldown: 0.0, heal_acc: 0.0, healing: false, platform_off: 0.0, voxels_lost: 0, heal_credit: 0.0, drop_pending: 0, just_restored: false, heal_blocked: false, last_hit: None, shield: 0.0, armour: 0.0, spared: 0.0, blows: Vec::new() }
    }
}

impl Health {
    /// Touchée par cette voiture (ou le camion) : auteur de l'élimination si
    /// elle meurt bientôt
    pub(crate) fn hit_by(&mut self, who: u8) {
        if who != KILLER_NONE {
            self.last_hit = Some((who, 0.0));
        }
    }

    /// Pareil, d'un coup qui rapporte de l'or à son auteur (pas sous bouclier)
    pub(crate) fn hit_with(&mut self, who: u8, blow: crate::shop::prizes::Blow, id: Option<u32>) {
        self.hit_by(who);
        if shop_on() && self.can_take_damage() {
            self.blows.push((who, blow, id));
        }
    }

    /// Qui l'élimine si elle meurt maintenant
    pub(crate) fn killer(&self) -> u8 {
        match self.last_hit {
            Some((who, age)) if age <= KILL_CREDIT_TIME.get() => who,
            _ => KILLER_SELF,
        }
    }

    pub(crate) fn can_take_damage(&self) -> bool {
        !self.dead && self.immune <= 0.0 && self.shield <= 0.0 && !in_sandbox()
    }

    /// Retire des points de vie. Renvoie vrai si ce coup met le véhicule
    /// hors service (à l'appelant d'en tirer les conséquences : vie perdue...).
    pub(crate) fn damage(&mut self, amount: i32) -> bool {
        if !self.can_take_damage() {
            return false;
        }
        // (le mode en cours peut rendre tous les dégâts plus ou moins forts)
        let full = amount as f32 * active_mode().tuning.damage_mult;
        let amount = if self.armour > 0.0 {
            let exact = full * (1.0 - self.armour.min(0.9)) + self.spared;
            let whole = exact.round();
            self.spared = exact - whole;
            whole as i32
        } else {
            full.round() as i32
        };
        let before = self.hp;
        self.hp = (self.hp - amount).max(0);
        #[cfg(feature = "banc")]
        crate::banc::equilibre::hurt(self.last_hit, before - self.hp);
        // règle : chaque PV perdu fait tomber un voxel de la voiture au sol
        self.drop_pending += (before - self.hp).max(0) as u32;
        if self.hp == 0 {
            self.dead = true;
            self.dead_wait = 0.0;
            return true;
        }
        false
    }

    /// Rend des PV sans camion (modificateurs de Survie 2)
    pub(crate) fn mend(&mut self, hp: i32) {
        if hp > 0 && !self.dead && self.hp < MAX_HP.get() {
            self.hp = (self.hp + hp).min(MAX_HP.get());
            self.just_restored |= self.hp >= MAX_HP.get();
        }
    }

    /// Choc contre un mur ou un véhicule, `speed` = vitesse d'impact
    /// perpendiculaire à la surface touchée (m/s). Renvoie vrai si ce choc
    /// met le véhicule hors service.
    pub(crate) fn impact(&mut self, speed: f32) -> bool {
        if self.hit_cooldown > 0.0 {
            return false;
        }
        let dmg = if speed >= BIG_IMPACT_SPEED.get() {
            BIG_IMPACT_DAMAGE.get()
        } else if speed >= SMALL_IMPACT_SPEED.get() {
            SMALL_IMPACT_DAMAGE.get()
        } else {
            0
        };
        if dmg > 0 && self.can_take_damage() {
            let knocked_out = self.damage(dmg);
            self.hit_cooldown = COLLISION_COOLDOWN.get();
            return knocked_out;
        }
        false
    }

    /// État transmis aux autres joueurs (clignotement, fumée)
    pub(crate) fn status(&self) -> f32 {
        if self.dead {
            STATUS_DEAD
        } else if self.immune > 0.0 {
            STATUS_IMMUNE
        } else if let Some(tier) = engine_tier(self.hp) {
            STATUS_SMOKING + tier as f32 * 0.25
        } else {
            STATUS_OK
        }
    }
}

/// Vies restantes : une de perdue à chaque mise hors service
/// (`LIVES_UNLIMITED` : le mode en cours donne des vies illimitées)
#[derive(Component)]
pub(crate) struct Lives(pub(crate) u8);

pub(crate) const LIVES_UNLIMITED: u8 = u8::MAX;

impl Default for Lives {
    /// Le nombre de vies du mode en cours
    fn default() -> Self {
        match active_mode().rules.lives {
            0 => Lives(LIVES_UNLIMITED),
            n => Lives(n),
        }
    }
}

/// Conséquences d'une mise hors service : une vie en moins, boost coupé
pub(crate) fn knock_out(lives: &mut Lives, effects: &mut ActiveEffects) {
    effects.boost = None;
    if lives.0 != LIVES_UNLIMITED {
        lives.0 = lives.0.saturating_sub(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 5 % de dégâts en moins : vrai aussi sur une suite de petits chocs
    #[test]
    fn le_blindage_compte_sur_les_petits_chocs() {
        let mut h = Health { armour: 0.05, hp: 1000, ..default() };
        let mult = active_mode().tuning.damage_mult;
        (0..40).for_each(|_| _ = h.damage(10));
        let lost = (1000 - h.hp) as f32;
        assert!((lost - 380.0 * mult).abs() <= 1.0, "{lost} PV perdus");
    }
}

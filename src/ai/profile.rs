//! Profils de PNJ : tout ce qui distingue un PNJ facile d'un PNJ difficile
//! est rangé ici (réflexes, vitesse, précision, prudence, agressivité...).
//! Le cerveau (`brain.rs`) est le même pour tous : seul le profil change.

use crate::*;

/// Niveau de difficulté d'un PNJ
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum Difficulty {
    Easy,
    Average,
    Hard,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct BotProfile {
    pub(crate) difficulty: Difficulty,
    /// Temps de réaction (s) : délai entre ce qui arrive et sa réaction
    /// (voiture retournée, roquette qui arrive, adversaire sur le camion...)
    pub(crate) reaction: f32,
    /// Intervalle entre deux décisions « stratégiques » (s)
    pub(crate) think_interval: f32,
    /// Vitesse de croisière, en fraction de la vitesse max
    pub(crate) cruise: f32,
    /// Main pas tout à fait sûre : amplitude du flottement du volant (0..1)
    pub(crate) steer_noise: f32,
    /// Erreur de visée des roquettes (radians)
    pub(crate) aim_error: f32,
    /// Écart de visée accepté pour tirer (m, au niveau de la cible)
    pub(crate) fire_tolerance: f32,
    /// Part sa voiture se soigner sous ces PV
    pub(crate) heal_below: i32,
    /// ... et y reste jusqu'à ces PV (s'il peut encore se soigner)
    pub(crate) heal_until: i32,
    /// Agressivité (0..1) : envie d'attaquer, de chasser les squatteurs du camion
    pub(crate) aggression: f32,
    /// Chance d'esquiver une roquette vue à temps (0..1)
    pub(crate) dodge: f32,
    /// Décalage latéral (m) accepté en arrivant sur les rampes
    pub(crate) ramp_tolerance: f32,
    /// Distance devant lui (m, le long de la piste) jusqu'à laquelle il va
    /// rechercher ses voxels perdus
    pub(crate) scavenge_range: f32,
    /// Ne fonce pas dans un adversaire (booster) sous ces PV
    pub(crate) ram_min_hp: i32,
    /// Vitesse (m/s) à laquelle il aborde la bosse
    pub(crate) bump_speed: f32,
}

impl BotProfile {
    /// Profil d'un niveau : ses valeurs sont des réglages (BOT_EASY_*,
    /// BOT_AVG_*, BOT_HARD_* dans config/tuning.rs), modifiables dans le menu
    /// de debug. Un PNJ facile est prudent et lent ; un PNJ moyen roule assez
    /// vite sans être parfait, vise à peu près, pense à se soigner, se défend
    /// et embête les autres ; un PNJ expert est rapide, précis et agressif.
    pub(crate) fn new(difficulty: Difficulty) -> Self {
        match difficulty {
            Difficulty::Easy => BotProfile {
                difficulty,
                reaction: BOT_EASY_REACTION.get(),
                think_interval: BOT_EASY_THINK.get(),
                cruise: BOT_EASY_CRUISE.get(),
                steer_noise: BOT_EASY_STEER_NOISE.get(),
                aim_error: BOT_EASY_AIM_ERROR.get(),
                fire_tolerance: BOT_EASY_FIRE_TOLERANCE.get(),
                heal_below: BOT_EASY_HEAL_BELOW.get(),
                heal_until: BOT_EASY_HEAL_UNTIL.get(),
                aggression: BOT_EASY_AGGRESSION.get(),
                dodge: BOT_EASY_DODGE.get(),
                ramp_tolerance: BOT_EASY_RAMP_TOLERANCE.get(),
                scavenge_range: BOT_EASY_SCAVENGE_RANGE.get(),
                ram_min_hp: BOT_EASY_RAM_MIN_HP.get(),
                bump_speed: BOT_EASY_BUMP_SPEED.get(),
            },
            Difficulty::Average => BotProfile {
                difficulty,
                reaction: BOT_AVG_REACTION.get(),
                think_interval: BOT_AVG_THINK.get(),
                cruise: BOT_AVG_CRUISE.get(),
                steer_noise: BOT_AVG_STEER_NOISE.get(),
                aim_error: BOT_AVG_AIM_ERROR.get(),
                fire_tolerance: BOT_AVG_FIRE_TOLERANCE.get(),
                heal_below: BOT_AVG_HEAL_BELOW.get(),
                heal_until: BOT_AVG_HEAL_UNTIL.get(),
                aggression: BOT_AVG_AGGRESSION.get(),
                dodge: BOT_AVG_DODGE.get(),
                ramp_tolerance: BOT_AVG_RAMP_TOLERANCE.get(),
                scavenge_range: BOT_AVG_SCAVENGE_RANGE.get(),
                ram_min_hp: BOT_AVG_RAM_MIN_HP.get(),
                bump_speed: BOT_AVG_BUMP_SPEED.get(),
            },
            Difficulty::Hard => BotProfile {
                difficulty,
                reaction: BOT_HARD_REACTION.get(),
                think_interval: BOT_HARD_THINK.get(),
                cruise: BOT_HARD_CRUISE.get(),
                steer_noise: BOT_HARD_STEER_NOISE.get(),
                aim_error: BOT_HARD_AIM_ERROR.get(),
                fire_tolerance: BOT_HARD_FIRE_TOLERANCE.get(),
                heal_below: BOT_HARD_HEAL_BELOW.get(),
                heal_until: BOT_HARD_HEAL_UNTIL.get(),
                aggression: BOT_HARD_AGGRESSION.get(),
                dodge: BOT_HARD_DODGE.get(),
                ramp_tolerance: BOT_HARD_RAMP_TOLERANCE.get(),
                scavenge_range: BOT_HARD_SCAVENGE_RANGE.get(),
                ram_min_hp: BOT_HARD_RAM_MIN_HP.get(),
                bump_speed: BOT_HARD_BUMP_SPEED.get(),
            },
        }
    }

    /// Nom affiché (HUD)
    pub(crate) fn label(&self) -> &'static str {
        match self.difficulty {
            Difficulty::Easy => "PNJ facile",
            Difficulty::Average => "PNJ",
            Difficulty::Hard => "PNJ expert",
        }
    }
}

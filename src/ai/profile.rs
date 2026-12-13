//! Profils de PNJ : tout ce qui distingue un PNJ facile d'un PNJ difficile
//! est rangé ici (réflexes, vitesse, précision, prudence, agressivité...).
//! Le cerveau (`brain.rs`) est le même pour tous : seul le profil change.

/// Niveau de difficulté d'un PNJ
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
pub(crate) enum Difficulty {
    Easy,
    Average,
    Hard,
}

#[derive(Clone, Debug)]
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
    pub(crate) fn new(difficulty: Difficulty) -> Self {
        match difficulty {
            Difficulty::Easy => BotProfile {
                difficulty,
                reaction: 0.45,
                think_interval: 0.3,
                cruise: 0.62,
                steer_noise: 0.14,
                aim_error: 0.09,
                fire_tolerance: 1.0,
                heal_below: 40,
                heal_until: 80,
                aggression: 0.3,
                dodge: 0.1,
                ramp_tolerance: 0.25,
                scavenge_range: 60.0,
                ram_min_hp: 60,
                bump_speed: 18.0,
            },
            // Un joueur « moyen » : roule assez vite sans être parfait, vise
            // à peu près, pense à se soigner, se défend et embête les autres
            Difficulty::Average => BotProfile {
                difficulty,
                reaction: 0.28,
                think_interval: 0.2,
                cruise: 0.76,
                steer_noise: 0.08,
                aim_error: 0.045,
                fire_tolerance: 1.4,
                heal_below: 55,
                heal_until: 95,
                aggression: 0.6,
                dodge: 0.35,
                ramp_tolerance: 0.32,
                scavenge_range: 120.0,
                ram_min_hp: 40,
                bump_speed: 22.0,
            },
            Difficulty::Hard => BotProfile {
                difficulty,
                reaction: 0.16,
                think_interval: 0.12,
                cruise: 0.88,
                steer_noise: 0.03,
                aim_error: 0.02,
                fire_tolerance: 1.8,
                heal_below: 65,
                heal_until: 100,
                aggression: 0.85,
                dodge: 0.65,
                ramp_tolerance: 0.38,
                scavenge_range: 250.0,
                ram_min_hp: 30,
                bump_speed: 25.0,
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

//! Avancement d'un véhicule dans la course : tours, chronos, zone de la piste.

use crate::*;

#[derive(Component)]
pub(crate) struct RaceProgress {
    pub(crate) last_angle: f32,
    /// Angle parcouru depuis le dernier tour (0..TAU)
    pub(crate) progress: f32,
    pub(crate) laps: u32,
    pub(crate) lap_time: f32,
    pub(crate) last: Option<f32>,
    pub(crate) best: Option<f32>,
    /// Zone de la piste où se trouve la voiture (pour le HUD et les règles)
    pub(crate) zone: Zone,
    /// Vrai si on est entré dans la zone rouge en venant de la fin de la zone
    /// grise (sens normal de course) : seule condition pour utiliser les objets.
    pub(crate) use_armed: bool,
}

impl Default for RaceProgress {
    fn default() -> Self {
        RaceProgress {
            last_angle: 0.0,
            progress: 0.0,
            laps: 0,
            lap_time: 0.0,
            last: None,
            best: None,
            zone: Zone::Pickup,
            use_armed: false,
        }
    }
}

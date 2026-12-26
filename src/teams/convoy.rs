//! Mode « Chariot » : le camion ne roule que si une équipe, et une seule, est
//! sur son plateau. Le chemin qu'il fait alors compte pour elle ; la première
//! à lui faire faire le nombre de tours du mode gagne. Les deux équipes
//! dessus : il s'arrête, il faut déloger les autres.

use super::TeamGame;
use crate::*;

/// Vitesse voulue du camion et vivacité (1/s), dans ce mode
pub(crate) fn truck_wish(game: &TeamGame) -> (f32, f32) {
    match game.pusher() {
        Some(_) => (CONVOY_SPEED.get(), CONVOY_START.get()),
        None => (0.0, CONVOY_STOP.get()),
    }
}

/// Le chemin fait par le camion remplit la barre de l'équipe qui est dessus ;
/// rend l'équipe qui a fini
pub(crate) fn push(game: &mut TeamGame, speed: f32, goal: f32, dt: f32) -> Option<u8> {
    let team = game.pusher()?;
    let laps = &mut game.laps[team as usize];
    *laps += speed.max(0.0) * dt / (layout().truck_r * TAU);
    if *laps >= goal {
        *laps = goal;
        return Some(team);
    }
    None
}

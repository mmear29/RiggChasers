//! Mode « Baril d'essence » : accélérer vide le réservoir. Le baril tombe sur
//! la piste, se prend, se passe et se perd comme la balle du foot (`ball.rs`) ;
//! se garer avec dans une place de station fait le plein. Celui qui le porte
//! ne consomme rien. Réservoir vide : éliminé de la manche.

use super::{Player, TeamGame};
use crate::*;

/// Un pas de jeu ; rend ceux qui viennent de tomber en panne
pub(crate) fn burn(game: &mut TeamGame, cars: &[Player], tank: f32, dt: f32) -> Vec<u8> {
    let carrier = game.carrier();
    let mut empty = Vec::new();
    for c in cars.iter().filter(|c| c.alive) {
        let fuel = game.gauge.entry(c.slot).or_insert(1.0);
        if !c.fit || carrier == Some(c.slot) || game.out.contains(&c.slot) {
            continue;
        }
        let rate = if c.gas { 1.0 } else { BARREL_IDLE.get() };
        *fuel = (*fuel - rate * dt / tank).max(0.0);
        if *fuel <= 0.0 {
            game.out.insert(c.slot);
            empty.push(c.slot);
        }
    }
    empty
}

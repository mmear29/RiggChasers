//! Mode « Patate chaude » : une patate tombe sur une voiture au hasard. La
//! toucher la refile (à un adversaire, en équipes). Quand la mèche est finie,
//! elle explose et celui qui la porte est éliminé de la manche ; une autre
//! arrive un peu après.
//!
//! Elle est rangée comme la balle (`Ball`) : porteur, temps qui reste, et
//! dernière voiture qui l'a donnée (`lock`).

use super::ball::{Ball, BallPhase};
use super::{Player, TeamGame};
use crate::*;

/// Une voiture, pour savoir si deux se touchent : trois ronds à la file
const DISC: f32 = 1.05;

fn touching(a: &Player, b: &Player) -> bool {
    let reach = DISC * 2.0 + POTATO_REACH.get();
    let discs = |c: &Player| [-1.1, 0.0, 1.1].map(|k| c.pos.xz() + c.fwd * k);
    (a.pos.y - b.pos.y).abs() < 1.8 && discs(a).iter().any(|p| discs(b).iter().any(|q| crate::sphere::gap(*p, *q) < reach))
}

/// Un pas de jeu ; rend celui sur qui elle vient d'exploser
pub(crate) fn play(game: &mut TeamGame, cars: &[Player], fuse: f32, dt: f32) -> Option<u8> {
    game.ball.lock.1 = (game.ball.lock.1 - dt).max(0.0);
    game.ball.timer -= dt;
    let racing: Vec<&Player> = cars.iter().filter(|c| c.alive && !game.out.contains(&c.slot)).collect();
    if game.ball.phase != BallPhase::Carried {
        let fit: Vec<u8> = racing.iter().filter(|c| c.fit).map(|c| c.slot).collect();
        if game.ball.timer <= 0.0 && racing.len() > 1 && !fit.is_empty() {
            let holder = fit[(game.rand() * fit.len() as f32) as usize % fit.len()];
            // (la mèche n'a jamais tout à fait la même longueur)
            let timer = fuse * (1.0 + (game.rand() * 2.0 - 1.0) * POTATO_LUCK.get());
            game.ball = Ball { phase: BallPhase::Carried, timer, holder, lock: (holder, POTATO_LOCK.get()), ..default() };
        }
        return None;
    }
    let holder = game.ball.holder;
    let Some(c) = racing.iter().find(|c| c.slot == holder) else {
        // parti : une autre arrivera
        game.ball = Ball { timer: POTATO_NEXT.get(), ..default() };
        return None;
    };
    game.ball.pos = c.pos;
    if game.ball.timer <= 0.0 {
        game.ball = Ball { timer: POTATO_NEXT.get(), pos: c.pos, ..default() };
        game.out.insert(holder);
        return Some(holder);
    }
    // (pas de renvoi immédiat : il faut le temps de s'éloigner)
    if c.fit && game.ball.lock.1 <= 0.0 {
        let next = racing.iter().filter(|o| o.slot != holder && o.fit && !game.mates(holder, o.slot) && touching(c, o));
        if let Some(o) = next.min_by(|a, b| a.pos.distance(c.pos).total_cmp(&b.pos.distance(c.pos))) {
            (game.ball.holder, game.ball.pos) = (o.slot, o.pos);
            game.ball.lock = (holder, POTATO_LOCK.get());
        }
    }
    None
}

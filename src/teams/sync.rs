//! Réseau : l'hôte envoie, 30 fois par seconde, l'état du camion (place,
//! vitesse, huile, événement) et celui de la partie en équipes. Les joueurs
//! font rouler leur camion comme avant, mais se recalent sur ces nouvelles.
//!
//! Le message est une simple liste de nombres, dans l'ordre de `send_news`.

use super::ball::{Ball, BallPhase};
use super::TeamGame;
use crate::*;

/// Nouvelles plus vieilles que ça (s) : on continue tout seul
const STALE: f32 = 1.5;

/// Prévision la plus longue (s) : si l'hôte ralentit, son camion aussi
const AHEAD: f32 = 0.3;

/// Le camion de l'hôte, vu par un joueur
#[derive(Clone, Copy, Debug)]
pub(crate) struct TruckNews {
    pub(crate) angle: f32,
    pub(crate) speed: f32,
    pub(crate) oil_time: f32,
    pub(crate) glue_time: f32,
    pub(crate) wobble_phase: f32,
    pub(crate) event: Option<TruckEventKind>,
    pub(crate) time_left: f32,
    pub(crate) next_in: f32,
    pub(crate) count: u32,
    /// Événement essence : arrêt du camion, et côté de la borne
    pub(crate) pump: Option<(f32, f32)>,
}

/// Dernières nouvelles de l'hôte (vide chez l'hôte et hors réseau)
#[derive(Resource, Default)]
pub(crate) struct HostNews {
    pub(crate) truck: Option<TruckNews>,
    /// Vainqueur annoncé par l'hôte (modes sans arbitre), et dans quelle
    /// partie du salon
    pub(crate) winner: Option<(u32, u8)>,
}

const EVENTS: [TruckEventKind; 6] = TruckEventKind::ALL;

/// Nombres qui parlent du camion, puis du vainqueur, avant ceux de la partie
const TRUCK_NUMBERS: usize = 13;

pub(crate) fn send_news(net: Res<Net>, lobby: Res<Lobby>, game: Res<TeamGame>, event: Res<TruckEvent>, (victory, setup): (Res<Victory>, Res<MatchSetup>), truck: Query<&Truck>) {
    if !net.enabled || !matches!(net.role, Role::Host) || !net.send_timer.just_finished() {
        return;
    }
    let Ok(t) = truck.get_single() else { return };
    let kind = event.active.map_or(0, |k| 1 + EVENTS.iter().position(|e| *e == k).unwrap_or(0));
    let (stop, side) = event.pump.unwrap_or((0.0, 0.0));
    // (partie suivante lancée, mais pas encore ici : le vainqueur est l'ancien)
    let winner = victory.winner_of(setup.epoch).filter(|_| lobby.started_epoch == Some(lobby.info.epoch));
    let mut n = vec![lobby.info.epoch as f32, t.angle, t.speed, t.oil_time, t.wobble_phase, kind as f32, event.time_left, event.next_in, event.count as f32, stop, side, t.glue_time, winner.map_or(-1.0, |w| w as f32)];
    debug_assert_eq!(n.len(), TRUCK_NUMBERS);
    n.extend(pack_game(&game));
    let mut msg = vec![TAG_NEWS];
    n.iter().for_each(|v| msg.extend_from_slice(&v.to_le_bytes()));
    for addr in net.peers.keys() {
        net.send(&msg, *addr);
    }
}

fn pack_game(g: &TeamGame) -> Vec<f32> {
    let b = &g.ball;
    let mut n = vec![
        g.goals[0] as f32,
        g.goals[1] as f32,
        g.laps[0],
        g.laps[1],
        g.riders[0] as f32,
        g.riders[1] as f32,
        g.winner.map_or(-1.0, |w| w as f32),
        b.phase as u8 as f32,
        b.timer,
        b.holder as f32,
    ];
    let (pos, vel) = crate::sphere::wired(crate::sphere::to_wire, b.pos, b.vel);
    n.extend(pos.to_array());
    n.extend(vel.to_array());
    // les manches
    let q = &g.series;
    n.extend([q.round as f32, q.pause, q.champion.map_or(-1.0, |c| c as f32)]);
    // des listes : leur longueur, puis leurs paires
    let mut list = |pairs: Vec<[f32; 2]>| {
        n.push(pairs.len() as f32);
        n.extend(pairs.into_iter().flatten());
    };
    list(g.teams.iter().map(|(s, t)| [*s as f32, *t as f32]).collect());
    list(g.gauge.iter().map(|(s, v)| [*s as f32, *v]).collect());
    list(g.out.iter().map(|s| [*s as f32, 1.0]).collect());
    list(q.wins.iter().map(|(s, w)| [*s as f32, *w as f32]).collect());
    n
}

fn unpack_game(n: &[f32], g: &mut TeamGame) {
    if n.len() < 19 || n.iter().any(|v| !v.is_finite()) {
        return;
    }
    let slot = |v: f32| (v >= 0.0).then_some(v as u8);
    g.goals = [n[0] as u32, n[1] as u32];
    g.laps = [n[2], n[3]];
    g.riders = [n[4] as u8, n[5] as u8];
    g.winner = slot(n[6]);
    let phase = match n[7] as u8 {
        1 => BallPhase::Free,
        2 => BallPhase::Carried,
        _ => BallPhase::Waiting,
    };
    let (pos, vel) = crate::sphere::wired(crate::sphere::from_wire, Vec3::from_slice(&n[10..13]), Vec3::from_slice(&n[13..16]));
    g.ball = Ball { phase, timer: n[8], holder: n[9] as u8, pos, vel, lock: g.ball.lock };
    (g.series.round, g.series.pause, g.series.champion) = (n[16] as u8, n[17], slot(n[18]));
    let mut at = 19;
    let mut list = || {
        let count = n.get(at).map_or(0, |c| *c as usize).min(64);
        let pairs: Vec<(u8, f32)> = n.get(at + 1..).unwrap_or_default().chunks_exact(2).take(count).map(|p| (p[0] as u8, p[1])).collect();
        at += 1 + pairs.len() * 2;
        pairs
    };
    g.teams = list().into_iter().map(|(s, t)| (s, (t as u8).min(1))).collect();
    g.gauge = list().into_iter().collect();
    g.out = list().into_iter().map(|p| p.0).collect();
    g.series.wins = list().into_iter().map(|(s, w)| (s, w as u8)).collect();
}

/// Joueur : range les nouvelles reçues
pub(crate) fn read_news(mut net: ResMut<Net>, lobby: Res<Lobby>, setup: Res<MatchSetup>, mut news: ResMut<HostNews>, mut game: ResMut<TeamGame>) {
    let guest = net.enabled && matches!(net.role, Role::Client(_));
    let (fresh, age) = match &net.news {
        Some((n, at)) if guest && n.len() >= TRUCK_NUMBERS && lobby.started_epoch == Some(n[0] as u32) => (n, at.elapsed().as_secs_f32()),
        _ => {
            net.news = None;
            *news = HostNews::default();
            return;
        }
    };
    news.winner = (fresh[12] >= 0.0).then_some((fresh[0] as u32, fresh[12] as u8));
    if age > STALE || fresh[1..TRUCK_NUMBERS].iter().any(|v| !v.is_finite()) {
        news.truck = None;
        return;
    }
    // (là où il est maintenant, d'après la vitesse qu'il avait)
    news.truck = Some(TruckNews {
        angle: fresh[1] + fresh[2] * age.min(AHEAD) / layout().truck_r,
        speed: fresh[2],
        oil_time: (fresh[3] - age).max(0.0),
        glue_time: (fresh[11] - age).max(0.0),
        wobble_phase: fresh[4] + age * TRUCK_WOBBLE_RATE,
        event: (fresh[5] as usize).checked_sub(1).and_then(|k| EVENTS.get(k)).copied(),
        time_left: fresh[6] - age,
        next_in: fresh[7] - age,
        count: fresh[8] as u32,
        pump: (fresh[10] != 0.0).then_some((fresh[9], fresh[10])),
    });
    // (l'état de la partie repart de zéro avec elle : `run_team_game`)
    if game.epoch == Some(setup.epoch) {
        unpack_game(&fresh[TRUCK_NUMBERS..], &mut game);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_partie_voyage_en_entier() {
        let mut a = TeamGame { goals: [2, 1], laps: [0.5, 1.25], riders: [1, 0], winner: Some(1), ..default() };
        a.assign(&[(0, 1), (3, 2)], &[8, 9]);
        a.ball = Ball { phase: BallPhase::Carried, timer: 0.4, pos: Vec3::new(1.0, 2.0, 3.0), vel: Vec3::X, holder: 3, ..default() };
        a.gauge = [(0, 12.5), (3, 0.25)].into();
        a.out = [8].into();
        (a.series.round, a.series.wins, a.series.champion) = (3, [(1, 2)].into(), Some(1));
        let mut b = TeamGame::default();
        unpack_game(&pack_game(&a), &mut b);
        assert_eq!((b.goals, b.laps, b.riders, b.winner, &b.teams), (a.goals, a.laps, a.riders, a.winner, &a.teams));
        assert_eq!((b.carrier(), b.ball.pos, b.ball.timer), (Some(3), a.ball.pos, 0.4));
        assert_eq!((&b.gauge, &b.out, &b.series), (&a.gauge, &a.out, &a.series));
        // un message abîmé ne change rien
        unpack_game(&[f32::NAN; 20], &mut b);
        assert_eq!(b.goals, [2, 1]);
    }
}

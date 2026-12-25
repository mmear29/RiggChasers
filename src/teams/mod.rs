//! Modes en équipe : qui est dans quelle équipe, le score, et les deux modes
//! « Foot » (`ball.rs`) et « Chariot » (`convoy.rs`).
//!
//! L'hôte (ou le PC seul) fait tourner la partie ; en réseau il envoie son
//! état à tous, avec celui du camion (`sync.rs`). Un mode est en équipes
//! quand sa règle de victoire l'est (`ModeRules::teams`).

pub(crate) mod ball;
pub(crate) mod convoy;
pub(crate) mod marks;
pub(crate) mod sync;

use crate::*;
use ball::Ball;
use std::collections::BTreeMap;

pub(crate) const TEAM_COUNT: usize = 2;
pub(crate) const TEAM_NAMES: [&str; TEAM_COUNT] = ["bleue", "rouge"];

pub(crate) fn team_color(team: u8) -> Color {
    if team == 0 { TEAM_BLUE.col() } else { TEAM_RED.col() }
}

/// Vœu d'équipe d'un joueur : 0 = au choix du jeu, 1 = bleue, 2 = rouge
pub(crate) fn team_wish_name(wish: u8) -> &'static str {
    match wish {
        1 => "bleue",
        2 => "rouge",
        _ => "au choix du jeu",
    }
}

/// État de la partie en équipes, le même chez tous les joueurs
#[derive(Resource, Default)]
pub(crate) struct TeamGame {
    pub(crate) epoch: Option<u32>,
    /// Équipe (0 ou 1) de chaque voiture, d'après son numéro
    pub(crate) teams: BTreeMap<u8, u8>,
    /// Foot : points
    pub(crate) goals: [u32; TEAM_COUNT],
    /// Chariot : tours de piste faits par le camion
    pub(crate) laps: [f32; TEAM_COUNT],
    /// Voitures de chaque équipe sur le plateau du camion
    pub(crate) riders: [u8; TEAM_COUNT],
    pub(crate) ball: Ball,
    pub(crate) winner: Option<u8>,
    /// Annonce au milieu de l'écran : texte, équipe, âge (s)
    pub(crate) flash: Option<(String, Option<u8>, f32)>,
    seed: u32,
}

impl TeamGame {
    pub(crate) fn team(&self, slot: u8) -> Option<u8> {
        self.teams.get(&slot).copied()
    }

    /// Deux voitures de la même équipe (jamais vrai hors des modes en équipe)
    pub(crate) fn mates(&self, a: u8, b: u8) -> bool {
        self.team(a).is_some_and(|t| self.team(b) == Some(t))
    }

    /// L'équipe seule sur le camion (aucune si les deux y sont)
    pub(crate) fn pusher(&self) -> Option<u8> {
        match self.riders {
            [a, 0] if a > 0 => Some(0),
            [0, b] if b > 0 => Some(1),
            _ => None,
        }
    }

    /// Celui qui porte la balle
    pub(crate) fn carrier(&self) -> Option<u8> {
        self.ball.carrier()
    }

    /// Range chaque voiture dans une équipe : d'abord les joueurs qui ont
    /// choisi, puis les autres et les PNJ dans l'équipe la moins nombreuse
    pub(crate) fn assign(&mut self, players: &[(u8, u8)], bots: &[u8]) {
        for &(slot, wish) in players.iter().filter(|p| p.1 > 0) {
            self.teams.entry(slot).or_insert((wish - 1).min(1));
        }
        for slot in players.iter().filter(|p| p.1 == 0).map(|p| p.0).chain(bots.iter().copied()) {
            if !self.teams.contains_key(&slot) {
                let red = self.teams.values().filter(|t| **t == 1).count();
                let team = (self.teams.len() - red > red) as u8;
                self.teams.insert(slot, team);
            }
        }
    }

    pub(crate) fn rand(&mut self) -> f32 {
        rand01(&mut self.seed)
    }
}

/// Une voiture, vue par les règles du mode
#[derive(Clone, Copy)]
pub(crate) struct Player {
    pub(crate) slot: u8,
    pub(crate) pos: Vec3,
    pub(crate) vel: Vec3,
    /// En état de jouer (ni hors service, ni éliminée)
    pub(crate) fit: bool,
    /// Sur le plateau du camion
    pub(crate) on_bed: bool,
}

pub(crate) struct TeamPlugin;

impl Plugin for TeamPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TeamGame>()
            .init_resource::<sync::HostNews>()
            .add_systems(Update, sync::read_news.after(net_receive).in_set(GameSet::NetReceive).before(GameSet::Truck))
            .add_systems(Update, run_team_game.in_set(GameSet::Items).after(detect_mine_triggers).before(apply_booms))
            .add_systems(Update, (give_ball, flash_news).in_set(GameSet::Items).after(run_team_game))
            .add_systems(Update, sync::send_news.in_set(GameSet::NetSend).after(net_send))
            .add_systems(Update, (marks::team_marks, marks::show_ball).in_set(GameSet::ItemVisuals))
            .add_systems(Update, marks::hide_marks.run_if(not(match_running)));
    }
}

/// Hôte, ou PC seul : équipes, balle, camion, victoire
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_team_game(
    time: Res<Time>,
    (setup, lobby, play): (Res<MatchSetup>, Res<Lobby>, Res<LocalPlay>),
    mut net: ResMut<Net>,
    ground: Res<Ground>,
    mut game: ResMut<TeamGame>,
    mut chat: ResMut<Chat>,
    driven: Query<(&Transform, &VehicleBody, &Health, &DrivenCar, Has<crate::ai::Bot>)>,
    remote: Query<(&Transform, &RemoteMotion, &CarStatus, &RemoteCar)>,
    truck: Query<&Truck>,
) {
    let net = &mut *net;
    let game = &mut *game;
    let throws = std::mem::take(&mut net.throws);
    let knocks = std::mem::take(&mut net.knocks);
    if game.epoch != Some(setup.epoch) {
        *game = TeamGame { epoch: Some(setup.epoch), seed: setup.seed.unwrap_or_else(crate::ai::seed_from_clock), ..default() };
        game.ball.timer = BALL_FIRST.get();
    }
    let mode = active_mode();
    let rules = &mode.rules;
    if !rules.teams() || matches!(net.role, Role::Client(_)) {
        return;
    }
    // ── Les équipes ──
    if game.teams.is_empty() {
        let players: Vec<(u8, u8)> = if net.enabled {
            lobby.info.players.iter().filter(|p| p.ready).map(|p| (p.index, p.team)).collect()
        } else if play.on() {
            play.seats.iter().enumerate().map(|(n, s)| (n as u8, s.team)).collect()
        } else {
            vec![(net.my_index.unwrap_or(0), 0)]
        };
        game.assign(&players, &[]);
    }
    let bots: Vec<u8> = driven.iter().filter(|c| c.4).map(|c| c.3.slot).collect();
    game.assign(&[], &bots);
    let dt = time.delta_secs().min(0.05);
    if dt <= 0.0 || game.winner.is_some() {
        return;
    }

    // ── Les voitures ──
    let view = ground.obstacles.first().map(crate::ai::perception::TruckView::from_obstacle);
    let on_bed = |pos: Vec3| {
        crate::ai::perception::truck_contact(view.as_ref(), &ground, pos).0 && view.is_some_and(|t| t.local(pos.xz()).0 > TRUCK_RAMP_LEN - 0.3)
    };
    let mut cars: Vec<Player> = driven
        .iter()
        .filter(|c| c.3.placed_as.is_some())
        .map(|(tf, body, health, car, _)| Player { slot: car.slot, pos: tf.translation, vel: body.vel, fit: !health.dead && !car.out, on_bed: on_bed(tf.translation) })
        .collect();
    cars.extend(remote.iter().map(|(tf, motion, status, car)| Player {
        slot: car.index,
        pos: tf.translation,
        vel: Vec3::new(motion.vel.x, 0.0, motion.vel.y),
        fit: status.0 != STATUS_DEAD && status.0 != STATUS_OUT,
        on_bed: on_bed(tf.translation),
    }));
    game.riders = [0; TEAM_COUNT];
    for c in cars.iter().filter(|c| c.fit && c.on_bed) {
        if let Some(t) = game.team(c.slot) {
            game.riders[t as usize] += 1;
        }
    }

    match rules.win {
        WinRule::Goals => {
            if let Some(team) = ball::play(game, &cars, &throws, &knocks, &net.booms, &ground, &mut chat, dt) {
                game.goals[team as usize] += 1;
                chat.system(&format!("But pour l'équipe {} ! Bleue {} - {} Rouge", TEAM_NAMES[team as usize], game.goals[0], game.goals[1]));
                if game.goals[team as usize] >= rules.goals {
                    game.winner = Some(team);
                }
            }
        }
        WinRule::Convoy => {
            if let Ok(truck) = truck.get_single() {
                convoy::push(game, truck.speed, rules.convoy_laps, dt);
            }
        }
        _ => {}
    }
    if let Some(t) = game.winner {
        chat.system(&format!("La partie est terminée, l'équipe {} est victorieuse !", TEAM_NAMES[t as usize]));
    }
}

/// La balle va dans les objets de celui qui la porte
fn give_ball(game: Res<TeamGame>, mut cars: Query<(&DrivenCar, &mut Inventory)>) {
    for (car, mut inv) in &mut cars {
        let ball = (game.carrier() == Some(car.slot)) as u8;
        if inv.ball != ball {
            inv.ball = ball;
            if ball == 0 && inv.selected == ItemKind::Ball {
                inv.selected = inv.before_ball;
            }
        }
    }
}

/// Annonces au milieu de l'écran, déduites de ce qui change (chez chacun)
fn flash_news(time: Res<Time>, mut game: ResMut<TeamGame>, mut last: Local<(Option<u32>, [u32; TEAM_COUNT], Option<u8>, bool)>) {
    if let Some(f) = game.flash.as_mut() {
        f.2 += time.delta_secs();
        if f.2 > TEAM_FLASH_TIME.get() {
            game.flash = None;
        }
    }
    let now = (game.epoch, game.goals, game.carrier(), game.ball.out());
    if now == *last {
        return;
    }
    let was = std::mem::replace(&mut *last, now);
    if was.0 != now.0 || !active_mode().rules.teams() {
        return;
    }
    if let Some(t) = (0..TEAM_COUNT).find(|t| now.1[*t] > was.1[*t]) {
        game.flash = Some((format!("BUT POUR L'ÉQUIPE {} !", TEAM_NAMES[t].to_uppercase()), Some(t as u8), 0.0));
    } else if now.3 && !was.3 {
        game.flash = Some(("LA BALLE EST SUR LA PISTE !".into(), None, 0.0));
    } else if let (Some(c), true) = (now.2, now.2 != was.2) {
        if let Some(t) = game.team(c) {
            game.flash = Some((format!("Balle à l'équipe {}", TEAM_NAMES[t as usize]), Some(t), 0.0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equipes_equilibrees() {
        // seul avec trois PNJ : deux contre deux
        let mut g = TeamGame::default();
        g.assign(&[(0, 0)], &[]);
        g.assign(&[], &[1, 2, 3]);
        assert_eq!(g.teams.values().filter(|t| **t == 0).count(), 2);
        assert_eq!(g.team(0), Some(0));
        // deux joueurs qui se veulent ensemble : les PNJ vont en face
        let mut g = TeamGame::default();
        g.assign(&[(0, 2), (1, 2)], &[4, 5]);
        assert_eq!((g.team(0), g.team(1), g.team(4), g.team(5)), (Some(1), Some(1), Some(0), Some(0)));
        assert!(g.mates(0, 1) && !g.mates(0, 4) && !g.mates(8, 9));
    }

    #[test]
    fn une_seule_equipe_fait_avancer_le_camion() {
        let g = |riders| TeamGame { riders, ..default() }.pusher();
        assert_eq!((g([0, 0]), g([2, 0]), g([0, 1]), g([1, 1])), (None, Some(0), Some(1), None));
    }
}

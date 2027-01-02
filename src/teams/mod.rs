//! L'arbitre : équipes, jauges, éliminés, manches. Il s'occupe des modes en
//! équipes (« Foot » : `ball.rs`, « Chariot » : `convoy.rs`), des modes à
//! jauges (« Maître du camion », « Patate chaude » : `potato.rs`, « Baril » :
//! `barrel.rs`) et de toute partie en plusieurs manches (`ModeRules::refereed`).
//!
//! L'hôte (ou le PC seul) fait tourner la partie ; en réseau il envoie son
//! état à tous, avec celui du camion (`sync.rs`).

pub(crate) mod ball;
pub(crate) mod barrel;
pub(crate) mod potato;
pub(crate) mod show;
pub(crate) mod convoy;
pub(crate) mod marks;
pub(crate) mod sync;

use crate::*;
use ball::Ball;
use std::collections::{BTreeMap, BTreeSet};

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

/// Gagnant d'une manche que personne ne gagne
pub(crate) const DRAW: u8 = 255;

/// Les manches d'une partie : gardées de l'une à l'autre
#[derive(Default, Clone, PartialEq, Debug)]
pub(crate) struct Series {
    /// Numéro de la partie (`MatchSetup::series`)
    id: u32,
    /// Manche en cours (1 : la première)
    pub(crate) round: u8,
    /// Manches gagnées par chaque voiture (son numéro) ou équipe
    pub(crate) wins: BTreeMap<u8, u8>,
    /// Temps (s) depuis la fin de la manche
    pub(crate) pause: f32,
    /// Il a gagné assez de manches : la partie est finie (`DRAW` : égalité)
    pub(crate) champion: Option<u8>,
}

impl Series {
    /// « 2 - 1 » : les manches du vainqueur, puis celles du suivant
    pub(crate) fn score_line(&self, winner: u8) -> String {
        let best = self.wins.iter().filter(|w| *w.0 != winner).map(|w| *w.1).max().unwrap_or(0);
        format!("{} - {best}", self.wins.get(&winner).copied().unwrap_or(0))
    }
}

/// État de la partie arbitrée, le même chez tous les joueurs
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
    /// Jauge de chaque voiture : secondes sur le camion, ou part du plein
    pub(crate) gauge: BTreeMap<u8, f32>,
    /// Éliminés de la manche (panne d'essence, patate)
    pub(crate) out: BTreeSet<u8>,
    /// Gagnant de la manche : numéro de l'équipe en équipes, de la voiture
    /// sinon, ou `DRAW`
    pub(crate) winner: Option<u8>,
    pub(crate) series: Series,
    /// Hôte : c'est l'heure de la manche suivante
    next: bool,
    /// Hôte : adversaires vus ensemble dans la manche (seul, on ne gagne pas
    /// d'office), âge de la manche, temps depuis que plus aucun joueur n'y est
    peak: usize,
    age: f32,
    lonely: f32,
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

    /// Jauge d'une équipe : la somme (temps sur le camion)
    pub(crate) fn team_gauge(&self, team: u8) -> f32 {
        self.gauge.iter().filter(|(s, _)| self.team(**s) == Some(team)).map(|(_, v)| v).sum()
    }

    /// Le camp d'une voiture : son équipe, ou elle-même
    pub(crate) fn side(&self, slot: u8) -> u8 {
        if active_mode().rules.teams() { self.team(slot).unwrap_or(0) } else { slot }
    }

    /// Dernier camp encore en course (`DRAW` s'il n'en reste aucun)
    fn survivor(&mut self, cars: &[Player]) -> Option<u8> {
        let sides: BTreeSet<u8> = cars.iter().filter(|c| c.alive && !self.out.contains(&c.slot)).map(|c| self.side(c.slot)).collect();
        self.peak = self.peak.max(sides.len());
        match sides.len() {
            0 if self.peak > 0 => Some(DRAW),
            1 if self.peak > 1 => sides.first().copied(),
            _ => None,
        }
    }

    /// La manche est gagnée ; la partie aussi, si c'est la dernière qu'il fallait
    fn end_round(&mut self, winner: u8, rounds_to_win: u8) {
        self.winner = Some(winner);
        self.series.pause = 0.0;
        if winner != DRAW {
            let wins = self.series.wins.entry(winner).or_default();
            *wins += 1;
            if *wins >= rounds_to_win {
                self.series.champion = Some(winner);
            }
        } else if self.peak < 2 {
            // (tout seul et éliminé : rejouer la manche n'aurait pas de sens)
            self.series.champion = Some(DRAW);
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
    /// Encore en course (une voiture hors service l'est, un éliminé non)
    pub(crate) alive: bool,
    /// Là où l'objet porté rapporte : camion (balle), place de station (baril)
    pub(crate) scoring: bool,
    pub(crate) fwd: Vec2,
    /// Accélère (ou recule)
    pub(crate) gas: bool,
    pub(crate) laps: u32,
    /// Un joueur, pas un PNJ
    pub(crate) human: bool,
}

pub(crate) struct TeamPlugin;

impl Plugin for TeamPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TeamGame>()
            .init_resource::<sync::HostNews>()
            .add_systems(Update, sync::read_news.after(net_receive).in_set(GameSet::NetReceive).before(GameSet::Truck))
            .add_systems(Update, run_team_game.in_set(GameSet::Items).after(detect_mine_triggers).before(apply_booms).run_if(match_running))
            .add_systems(Update, next_round.after(GameSet::Hud).run_if(match_running))
            .add_systems(Startup, show::load_team_sounds)
            .add_systems(Update, (show::potato_ticks, show::fill_ups).in_set(GameSet::ItemVisuals))
            .add_systems(Update, retire.in_set(GameSet::Items).after(run_team_game).before(give_ball))
            .add_systems(Update, (give_ball, flash_news).in_set(GameSet::Items).after(run_team_game))
            .add_systems(Update, sync::send_news.in_set(GameSet::NetSend).after(net_send).run_if(match_running))
            .add_systems(Update, (marks::team_marks, marks::show_ball).in_set(GameSet::ItemVisuals).run_if(not(crate::victory::celebrating)))
            .add_systems(Update, marks::hide_marks.run_if(not(match_running).or(crate::victory::celebrating)));
    }
}

type DrivenRow = (&'static Transform, &'static VehicleBody, &'static Health, &'static DrivenCar, Has<crate::ai::Bot>, &'static VehicleControls, &'static RaceProgress, &'static CarModel);

/// Hôte, ou PC seul : équipes, balle, camion, jauges, victoire, manches
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_team_game(
    time: Res<Time>,
    (setup, lobby, play, board, active): (Res<MatchSetup>, Res<Lobby>, Res<LocalPlay>, Res<Scoreboard>, Res<ActiveCircuit>),
    mut net: ResMut<Net>,
    mut ground: ResMut<Ground>,
    mut game: ResMut<TeamGame>,
    mut chat: ResMut<Chat>,
    driven: Query<DrivenRow>,
    remote: Query<(&Transform, &RemoteMotion, &CarStatus, &RemoteCar)>,
    (truck, event, loading): (Query<&Truck>, Res<TruckEvent>, Res<crate::ui::loading::Loading>),
) {
    let net = &mut *net;
    let game = &mut *game;
    let throws = std::mem::take(&mut net.throws);
    let knocks = std::mem::take(&mut net.knocks);
    let mode = active_mode();
    let rules = &mode.rules;
    let client = matches!(net.role, Role::Client(_));
    let fresh = game.epoch != Some(setup.epoch);
    if fresh {
        // (manche suivante : mêmes équipes, manches gagnées gardées)
        let old = std::mem::take(game);
        let same = old.series.id == setup.series;
        let (teams, series) = if same { (old.teams, Series { round: setup.round, pause: 0.0, ..old.series }) } else { (default(), Series { id: setup.series, round: 1, ..default() }) };
        let seed = setup.seed.unwrap_or_else(crate::ai::seed_from_clock).wrapping_add(setup.round as u32 * 7919);
        *game = TeamGame { epoch: Some(setup.epoch), seed, teams, series, ..default() };
        game.ball.timer = ball::first_time(rules.win);
    }
    if !rules.refereed() || client {
        return;
    }
    // ── Les équipes ──
    if rules.teams() {
        if fresh {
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
    }
    let dt = time.delta_secs().min(0.05);
    // (pas d'arbitre avant « GO !! » : des voitures reviennent encore sur la
    // grille, et une manche se jouerait sans elles)
    if dt <= 0.0 || loading.on() {
        return;
    }
    game.age += dt;
    if game.winner.is_some() {
        game.series.pause += dt;
        game.next = game.series.champion.is_none() && game.series.pause >= ROUND_PAUSE.get();
        return;
    }

    // ── Les voitures ──
    let view = ground.obstacles.first().map(crate::ai::perception::TruckView::from_obstacle);
    let on_bed = |pos: Vec3| {
        // (planète : le camion vu de cette voiture)
        let from = crate::sphere::around_far(pos.xz());
        let view = if from.same() { view } else { ground.obstacles.first().map(|o| crate::ai::perception::TruckView::from_obstacle(&from.obstacle(o))) };
        crate::ai::perception::truck_contact(view.as_ref(), &ground, pos).0 && view.is_some_and(|t| t.local(pos.xz()).0 > TRUCK_RAMP_LEN - 0.3)
    };
    let stations = usable_stations(&active.data.stations);
    // (sans station sur le circuit, le plateau du camion sert de pompe)
    let scoring = |tf: &Transform, vel: Vec2, model: u8, bed: bool| match rules.win {
        WinRule::Barrel if !stations.is_empty() => vel.length() < BARREL_PARK_SPEED.get() && stations.iter().any(|s| s.holds(&layout(), tf, model)),
        _ => bed,
    };
    let mut cars: Vec<Player> = driven
        .iter()
        .filter(|c| c.3.placed_as.is_some())
        .map(|(tf, body, health, car, bot, controls, race, model)| {
            let bed = on_bed(tf.translation);
            Player {
                slot: car.slot,
                pos: tf.translation,
                vel: body.vel,
                fit: !health.dead && !car.out,
                on_bed: bed,
                alive: !car.out,
                scoring: scoring(tf, body.vel.xz(), model.0, bed),
                fwd: body.forward().xz().normalize_or_zero(),
                gas: uses_gas(controls, body.speed),
                laps: race.laps,
                human: !bot,
            }
        })
        .collect();
    cars.extend(remote.iter().map(|(tf, motion, status, car)| {
        let bed = on_bed(tf.translation);
        Player {
            slot: car.index,
            pos: tf.translation,
            vel: Vec3::new(motion.vel.x, 0.0, motion.vel.y),
            fit: status.0 != STATUS_DEAD && status.0 != STATUS_OUT,
            on_bed: bed,
            alive: status.0 != STATUS_OUT,
            scoring: scoring(tf, motion.vel, car.model, bed),
            fwd: (tf.rotation * Vec3::NEG_Z).xz().normalize_or_zero(),
            gas: motion.gas,
            laps: net.remote.get(&car.index).map_or(0, |(s, _)| s[9] as u32),
            human: true,
        }
    }));
    game.riders = [0; TEAM_COUNT];
    for c in cars.iter().filter(|c| c.fit && c.on_bed) {
        if let Some(t) = game.team(c.slot) {
            game.riders[t as usize] += 1;
        }
    }

    let mut won = None;
    // (récompenses du camion : multipliées pendant l'événement ×2. Au chariot,
    // la récompense est le chemin fait : la double vitesse la double déjà.)
    let fill = if stations.is_empty() { event.reward() } else { 1.0 };
    match rules.win {
        WinRule::Goals => {
            if let Some(team) = ball::play_there(game, &cars, &throws, &knocks, &net.booms, ground.bypass_change_detection(), &mut chat, dt, 1.0).and_then(|slot| game.team(slot)) {
                // (récompenses doublées : un but en vaut deux)
                game.goals[team as usize] += event.reward().round().max(1.0) as u32;
                chat.system(&format!("But pour l'équipe {} ! Bleue {} - {} Rouge", TEAM_NAMES[team as usize], game.goals[0], game.goals[1]));
                won = (game.goals[team as usize] >= rules.goals).then_some(team);
            }
        }
        WinRule::Convoy => {
            if let Ok(truck) = truck.get_single() {
                won = convoy::push(game, truck.speed, rules.convoy_laps, dt);
            }
        }
        WinRule::TruckTime => {
            for c in &cars {
                let g = game.gauge.entry(c.slot).or_default();
                if c.fit && c.on_bed {
                    *g = (*g + dt * event.reward()).min(rules.hold_time);
                }
            }
            let done = |v: f32| v >= rules.hold_time - 1e-3;
            won = if rules.by_team {
                (0..TEAM_COUNT as u8).find(|t| done(game.team_gauge(*t)))
            } else {
                game.gauge.iter().find(|g| done(*g.1)).map(|g| *g.0)
            };
        }
        WinRule::Potato => {
            if let Some(slot) = potato::play(game, &cars, rules.fuse, dt) {
                // (l'explosion secoue aussi ceux qui sont tout près)
                if let Some(c) = cars.iter().find(|c| c.slot == slot) {
                    host_explode(net, c.pos.xz(), KILLER_NONE, 0);
                }
                chat.system(&format!("{} avait la patate : éliminé !", board.name(slot)));
            }
            won = game.survivor(&cars);
        }
        WinRule::Barrel => {
            if let Some(slot) = ball::play_there(game, &cars, &throws, &knocks, &net.booms, ground.bypass_change_detection(), &mut chat, dt, fill) {
                game.gauge.insert(slot, 1.0);
                chat.system(&format!("{} a fait le plein !", board.name(slot)));
            }
            for slot in barrel::burn(game, &cars, rules.tank, dt) {
                chat.system(&format!("{} est en panne d'essence !", board.name(slot)));
            }
            won = game.survivor(&cars);
        }
        // (dernier en vie, tours : arbitrés ici seulement en plusieurs manches)
        WinRule::LastStanding => won = game.survivor(&cars),
        WinRule::Laps => {
            // (les premiers messages d'un joueur parlent encore de la manche d'avant)
            if game.age > 3.0 || !net.enabled {
                won = cars.iter().filter(|c| c.laps >= rules.laps.max(1)).max_by_key(|c| c.laps).map(|c| c.slot);
            }
        }
    }
    // Plus aucun joueur en course : on ne regarde pas les PNJ finir seuls
    let watching = !cars.iter().any(|c| c.human && c.alive && !game.out.contains(&c.slot));
    game.lonely = if watching { game.lonely + dt } else { 0.0 };
    if won.is_none() && ROUND_SKIP.get() > 0.0 && game.lonely > ROUND_SKIP.get() {
        let best = cars.iter().filter(|c| c.alive && !game.out.contains(&c.slot) && game.carrier() != Some(c.slot)).max_by(|a, b| {
            let g = |c: &Player| game.gauge.get(&c.slot).copied().unwrap_or(0.0);
            g(a).total_cmp(&g(b))
        });
        won = best.map(|c| game.side(c.slot));
    }
    let Some(w) = won else { return };
    game.end_round(w, rules.rounds_to_win());
    let who = board.side_name(w, rules.teams());
    let text = match (w, game.series.champion.is_some(), rules.teams()) {
        (DRAW, ..) => "Personne ne gagne cette manche".to_string(),
        (_, true, true) => format!("La partie est terminée, {who} est victorieuse !"),
        (_, true, false) => format!("La partie est terminée, le joueur {who} est victorieux !"),
        _ => format!("Manche {} pour {who}", game.series.round),
    };
    chat.system(&text);
}

/// Accélère-t-elle ? (marche arrière comprise : elle consomme aussi)
pub(crate) fn uses_gas(controls: &VehicleControls, speed: f32) -> bool {
    controls.throttle || controls.brake && speed < 0.5
}

/// Hôte, ou PC seul : la manche suivante part pour tous
fn next_round(mut game: ResMut<TeamGame>, mut setup: ResMut<MatchSetup>, net: Res<Net>, mut lobby: ResMut<Lobby>, screen: Res<State<AppState>>) {
    if !game.next || game.epoch != Some(setup.epoch) || *screen.get() != AppState::Playing {
        return;
    }
    game.next = false;
    if net.enabled {
        // (`lobby_transitions` la lance chez chacun, ici compris)
        host_start(&mut lobby);
    } else {
        setup.next_round();
    }
}

/// Un éliminé de la manche quitte la piste (chacun s'occupe de ses voitures)
#[allow(clippy::type_complexity)]
fn retire(game: Res<TeamGame>, setup: Res<MatchSetup>, mut net: ResMut<Net>, mut cars: Query<(&mut DrivenCar, &mut Lives, &mut CarStatus, &Transform, &CarModel, Has<LocalCar>)>) {
    if game.out.is_empty() || game.epoch != Some(setup.epoch) {
        return;
    }
    for (mut car, mut lives, mut status, tf, model, local) in &mut cars {
        if car.out || car.placed_as.is_none() || !game.out.contains(&car.slot) {
            continue;
        }
        car.out = true;
        lives.0 = 0;
        status.0 = STATUS_OUT;
        if local {
            net.my_state = make_state(tf, STATUS_OUT, model.0, false);
        }
    }
}

/// La balle va dans les objets de celui qui la porte
fn give_ball(game: Res<TeamGame>, mut cars: Query<(&DrivenCar, &mut Inventory)>) {
    // (la patate, elle, ne se tire pas : elle se refile au contact)
    let held = matches!(active_mode().rules.win, WinRule::Goals | WinRule::Barrel);
    for (car, mut inv) in &mut cars {
        let ball = (held && game.carrier() == Some(car.slot)) as u8;
        if inv.ball != ball {
            inv.ball = ball;
            if ball == 0 && inv.selected == ItemKind::Ball {
                inv.selected = inv.before_ball;
            }
        }
    }
}

/// Ce qui change et mérite une annonce
#[derive(Default, PartialEq, Clone)]
pub(crate) struct Seen {
    epoch: Option<u32>,
    goals: [u32; TEAM_COUNT],
    carrier: Option<u8>,
    ball: bool,
    out: BTreeSet<u8>,
    winner: Option<u8>,
}

/// Annonces au milieu de l'écran, déduites de ce qui change (chez chacun)
fn flash_news(time: Res<Time>, mut game: ResMut<TeamGame>, board: Res<Scoreboard>, mut last: Local<Seen>, sounds: Res<show::TeamSounds>, settings: Res<Settings>, mut commands: Commands) {
    if let Some(f) = game.flash.as_mut() {
        f.2 += time.delta_secs();
        if f.2 > TEAM_FLASH_TIME.get() {
            game.flash = None;
        }
    }
    let now = Seen { epoch: game.epoch, goals: game.goals, carrier: game.carrier(), ball: game.ball.out(), out: game.out.clone(), winner: game.winner };
    if now == *last {
        return;
    }
    let was = std::mem::replace(&mut *last, now.clone());
    let mode = active_mode();
    let rules = &mode.rules;
    if !rules.refereed() {
        return;
    }
    let team_of = |slot: u8| game.team(slot).filter(|_| rules.teams());
    if was.epoch != now.epoch {
        if rules.rounds > 1 {
            game.flash = Some((format!("MANCHE {}", game.series.round.max(1)), None, 0.0));
        }
        return;
    }
    let holds = |what: &str, c: u8| match team_of(c) {
        Some(t) => (format!("{what} à l'équipe {}", TEAM_NAMES[t as usize]), Some(t), 0.0),
        None => (format!("{what} : {}", board.name(c)), None, 0.0),
    };
    let news = if let Some(w) = now.winner.filter(|_| was.winner.is_none()) {
        play_at(&mut commands, &sounds.round, ROUND_VOLUME.get() * settings.sfx_gain(), 1.0);
        let who = board.side_name(w, rules.teams()).to_uppercase();
        let what = if game.series.champion.is_some() { "VICTOIRE" } else { "MANCHE" };
        if w == DRAW { Some(("ÉGALITÉ !".into(), None, 0.0)) } else { Some((format!("{what} POUR {who} !"), Some(w).filter(|_| rules.teams()), 0.0)) }
    } else if let Some(t) = (0..TEAM_COUNT).find(|t| now.goals[*t] > was.goals[*t]) {
        Some((format!("BUT POUR L'ÉQUIPE {} !", TEAM_NAMES[t].to_uppercase()), Some(t as u8), 0.0))
    } else if let Some(s) = now.out.difference(&was.out).next() {
        Some((format!("{} EST ÉLIMINÉ !", board.name(*s).to_uppercase()), team_of(*s), 0.0))
    } else {
        match rules.win {
            WinRule::Goals if now.ball && !was.ball => Some(("LA BALLE EST SUR LA PISTE !".into(), None, 0.0)),
            WinRule::Barrel if now.ball && !was.ball => Some(("LE BARIL EST SUR LA PISTE !".into(), None, 0.0)),
            WinRule::Goals => now.carrier.filter(|_| now.carrier != was.carrier).map(|c| holds("Balle", c)),
            WinRule::Barrel => now.carrier.filter(|_| now.carrier != was.carrier).map(|c| holds("Baril", c)),
            WinRule::Potato => now.carrier.filter(|_| now.carrier != was.carrier).map(|c| holds("Patate chaude", c)),
            _ => None,
        }
    };
    if news.is_some() {
        game.flash = news;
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

    fn car(slot: u8, x: f32) -> Player {
        Player { slot, pos: Vec3::new(x, 0.0, 0.0), vel: Vec3::ZERO, fit: true, on_bed: false, alive: true, scoring: false, fwd: Vec2::NEG_Y, gas: true, laps: 0, human: true }
    }

    #[test]
    fn manches_gagnees() {
        let mut g = TeamGame::default();
        // il faut deux manches sur trois ; une égalité ne compte pas
        g.peak = 2;
        g.end_round(4, 2);
        assert_eq!(g.series.champion, None);
        g.end_round(DRAW, 2);
        assert_eq!(g.series.champion, None);
        g.end_round(4, 2);
        assert_eq!((g.series.champion, g.series.wins[&4]), (Some(4), 2));
        // seul en piste et éliminé : la partie s'arrête
        let mut g = TeamGame { peak: 1, ..default() };
        g.end_round(DRAW, 2);
        assert_eq!(g.series.champion, Some(DRAW));
    }

    #[test]
    fn dernier_en_course() {
        let mut g = TeamGame::default();
        assert_eq!(g.survivor(&[]), None);
        let cars = [car(0, 0.0), car(1, 50.0)];
        assert_eq!(g.survivor(&cars), None);
        g.out.insert(0);
        assert_eq!(g.survivor(&cars), Some(1));
        g.out.insert(1);
        assert_eq!(g.survivor(&cars), Some(DRAW));
    }

    #[test]
    fn la_patate_passe_puis_explose() {
        let mut g = TeamGame { seed: 5, ..default() };
        let mut cars = [car(0, 0.0), car(1, 50.0)];
        assert_eq!(potato::play(&mut g, &cars, 20.0, 0.05), None);
        let first = g.carrier().expect("quelqu'un l'a");
        for _ in 0..40 {
            potato::play(&mut g, &cars, 20.0, 0.05);
        }
        assert_eq!(g.carrier(), Some(first));
        // ils se touchent : elle change de main, une seule fois
        cars[1].pos.x = 2.1;
        potato::play(&mut g, &cars, 20.0, 0.05);
        assert_eq!(g.carrier(), Some(1 - first));
        potato::play(&mut g, &cars, 20.0, 0.05);
        assert_eq!(g.carrier(), Some(1 - first));
        cars[1].pos.x = 50.0;
        let boom = (0..2000).find_map(|_| potato::play(&mut g, &cars, 20.0, 0.05));
        assert_eq!(boom, Some(1 - first));
        assert!(g.out.contains(&(1 - first)) && g.carrier().is_none());
    }

    #[test]
    fn accelerer_vide_le_reservoir() {
        let mut g = TeamGame::default();
        let mut cars = [car(0, 0.0), car(1, 50.0)];
        cars[1].gas = false;
        let empty: Vec<u8> = (0..1100).flat_map(|_| barrel::burn(&mut g, &cars, 10.0, 0.01)).collect();
        assert_eq!((empty, g.gauge[&1]), (vec![0], 1.0));
        // le porteur du baril ne consomme pas
        let mut g = TeamGame::default();
        g.ball = Ball { phase: ball::BallPhase::Carried, holder: 0, ..default() };
        barrel::burn(&mut g, &cars, 10.0, 1.0);
        assert_eq!(g.gauge[&0], 1.0);
    }
}

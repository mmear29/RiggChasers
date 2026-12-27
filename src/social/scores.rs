//! Tableau des scores et fil des éliminations.
//!
//! Chaque voiture simulée ici (le joueur, les PNJ) signale sa mort avec son
//! auteur (`Health::killer` : la dernière voiture ou le camion qui l'a touchée
//! dans les 5 secondes, sinon elle-même). L'hôte (ou le solo) tient le compte
//! des morts et des éliminations (kills) de tous, annonce la fin de partie et
//! envoie tout aux joueurs.

use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};

/// Lignes du fil des éliminations affichées en même temps (les plus vieilles
/// partent quand il n'y a plus de place)
pub(crate) const FEED_LINES: usize = 5;
/// Durée d'affichage d'une élimination (s)
pub(crate) const FEED_TIME: f32 = 5.0;

/// Une ligne du tableau des scores
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct ScoreEntry {
    /// Numéro de la voiture (joueur, PNJ)
    pub(crate) key: u8,
    pub(crate) name: String,
    pub(crate) bot: bool,
    /// Vies restantes (`LIVES_UNLIMITED` : illimitées)
    pub(crate) lives: u8,
    /// Points de vie (cercles des rivaux dans le HUD)
    #[serde(default)]
    pub(crate) hp: u8,
    pub(crate) laps: u32,
    pub(crate) deaths: u32,
    pub(crate) kills: u32,
}

impl ScoreEntry {
    /// Éliminations par mort
    pub(crate) fn ratio(&self) -> f32 {
        self.kills as f32 / self.deaths.max(1) as f32
    }
}

/// Façon dont une voiture est morte (fil des éliminations)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DeathKind {
    /// Éliminée par une autre voiture
    Car,
    /// Par le camion
    Truck,
    /// Toute seule, ou à cause du décor
    Alone,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub(crate) struct FeedEvent {
    pub(crate) seq: u32,
    pub(crate) killer: String,
    pub(crate) victim: String,
    pub(crate) kind: DeathKind,
}

/// Une voiture simulée ici vient de mourir
#[derive(Event, Clone, Copy)]
pub(crate) struct DeathRecord {
    pub(crate) victim: u8,
    pub(crate) killer: u8,
}

#[derive(Resource, Default)]
pub(crate) struct Scoreboard {
    /// Lignes du tableau (dans l'ordre des numéros de voiture)
    pub(crate) rows: BTreeMap<u8, ScoreEntry>,
    /// Fil affiché : éliminations et depuis combien de temps (s)
    pub(crate) feed: VecDeque<(FeedEvent, f32)>,
    /// Hôte : dernières éliminations, envoyées aux joueurs
    pub(crate) recent: VecDeque<FeedEvent>,
    /// Voitures éliminées par une autre voiture depuis le début de la partie,
    /// vues d'ici (en réseau aussi) : le Colisée fait une ola à chacune
    pub(crate) car_kills: u32,
    feed_seq: u32,
    /// Partie suivie (numéro de `MatchSetup::epoch`)
    epoch: Option<u32>,
    series: u32,
    /// Hôte, solo : fin de partie déjà annoncée
    ended: bool,
    /// Joueur d'une partie en réseau : nos morts à signaler à l'hôte (numéro, auteur)
    pub(crate) my_deaths: Vec<(u32, u8)>,
    next_death: u32,
}

impl Scoreboard {
    /// Hôte ou solo : une voiture est morte
    fn record(&mut self, victim: u8, killer: u8) {
        let victim_name = self.rows.get(&victim).map_or("?".to_string(), |r| r.name.clone());
        if let Some(r) = self.rows.get_mut(&victim) {
            r.deaths += 1;
        }
        let kind = if killer == KILLER_TRUCK {
            DeathKind::Truck
        } else if killer == victim || !self.rows.contains_key(&killer) {
            DeathKind::Alone
        } else {
            DeathKind::Car
        };
        let killer_name = match kind {
            DeathKind::Car => {
                let r = self.rows.get_mut(&killer).expect("ligne de l'auteur");
                r.kills += 1;
                r.name.clone()
            }
            _ => victim_name.clone(),
        };
        self.feed_seq += 1;
        let ev = FeedEvent { seq: self.feed_seq, killer: killer_name, victim: victim_name, kind };
        info!("Élimination : {} -> {} ({:?})", ev.killer, ev.victim, ev.kind);
        self.recent.push_back(ev.clone());
        while self.recent.len() > FEED_LINES {
            self.recent.pop_front();
        }
        self.show(ev);
    }

    /// Nom court d'une voiture
    pub(crate) fn name(&self, slot: u8) -> String {
        self.rows.get(&slot).map_or_else(|| format!("Voiture {}", slot as u32 + 1), |r| r.name.strip_prefix("Bot ").unwrap_or(&r.name).to_string())
    }

    /// Nom d'un camp : une équipe, ou une voiture
    pub(crate) fn side_name(&self, side: u8, teams: bool) -> String {
        if teams { format!("l'équipe {}", TEAM_NAMES[side as usize % TEAM_COUNT]) } else { self.name(side) }
    }

    /// Ajoute une élimination au fil affiché (place fixe : la plus vieille part)
    pub(crate) fn show(&mut self, ev: FeedEvent) {
        self.car_kills += (ev.kind == DeathKind::Car) as u32;
        self.feed.push_back((ev, 0.0));
        while self.feed.len() > FEED_LINES {
            self.feed.pop_front();
        }
    }

    /// Joueur : tableau et éliminations reçus de l'hôte
    pub(crate) fn receive(&mut self, rows: Vec<ScoreEntry>, recent: Vec<FeedEvent>) {
        self.rows = rows.into_iter().map(|r| (r.key, r)).collect();
        for ev in recent {
            if ev.seq > self.feed_seq {
                self.feed_seq = ev.seq;
                self.show(ev);
            }
        }
    }

    /// Nouvelle partie en réseau (on rejoint ou on crée) : on repart de zéro
    pub(crate) fn clear(&mut self) {
        *self = Scoreboard::default();
    }
}

/// Repère les voitures simulées ici qui viennent de mourir, avec leur auteur
pub(crate) fn detect_deaths(
    mut cars: Query<(Entity, &DrivenCar, &mut Health)>,
    mut was_dead: Local<HashMap<Entity, bool>>,
    mut deaths: EventWriter<DeathRecord>,
) {
    let mut seen = Vec::new();
    for (e, car, mut health) in &mut cars {
        seen.push(e);
        let before = was_dead.insert(e, health.dead).unwrap_or(false);
        if health.dead && !before && car.placed_as.is_some() {
            deaths.send(DeathRecord { victim: car.slot, killer: health.killer() });
            health.last_hit = None;
        }
    }
    was_dead.retain(|e, _| seen.contains(e));
}

/// Tient le tableau des scores : hôte et solo font le compte et annoncent la
/// fin de partie ; un joueur en réseau signale ses morts à l'hôte
#[allow(clippy::too_many_arguments)]
pub(crate) fn update_scoreboard(
    time: Res<Time>,
    mut board: ResMut<Scoreboard>,
    mut chat: ResMut<Chat>,
    mut deaths: EventReader<DeathRecord>,
    (setup, net, mut lobby, identity): (Res<MatchSetup>, Res<Net>, ResMut<Lobby>, Res<PlayerIdentity>),
    (screen, ret): (Res<State<AppState>>, Res<SettingsReturn>),
    local: Query<(&Lives, &RaceProgress, &Health), With<LocalCar>>,
    bots: Query<(&DrivenCar, &crate::ai::Bot, &Lives, &RaceProgress, &Health)>,
    (play, guests): (Res<LocalPlay>, Query<(&Seat, &Lives, &RaceProgress, &Health), With<Guest>>),
) {
    let dt = time.delta_secs();
    for (_, age) in board.feed.iter_mut() {
        *age += dt;
    }
    while board.feed.front().is_some_and(|(_, age)| *age > FEED_TIME) {
        board.feed.pop_front();
    }
    let playing = in_match(screen.get(), &ret);
    let client = lobby.role == LobbyRole::Client;
    if client {
        // nos morts partent chez l'hôte, qui fait le compte
        for d in deaths.read() {
            board.next_death += 1;
            let n = board.next_death;
            board.my_deaths.push((n, d.killer));
            let len = board.my_deaths.len();
            if len > 16 {
                board.my_deaths.drain(..len - 16);
            }
        }
        return;
    }
    if !playing {
        deaths.clear();
        return;
    }
    // nouvelle partie : tableau remis à zéro
    if board.epoch != Some(setup.epoch) {
        // (le fil affiché et la numérotation des éliminations continuent :
        // les joueurs ne prennent que les numéros qu'ils n'ont pas encore vus)
        let keep = std::mem::take(&mut board.feed);
        let seq = board.feed_seq;
        // (manche suivante de la même partie : morts et éliminations gardées)
        let rows = if board.series == setup.series { std::mem::take(&mut board.rows) } else { default() };
        *board = Scoreboard { epoch: Some(setup.epoch), series: setup.series, rows, feed: keep, feed_seq: seq, ..default() };
        let text = if setup.round > 1 { format!("Manche {} !", setup.round) } else { "La partie a débuté".to_string() };
        chat.system(&text);
    }
    // lignes du tableau : nous, les PNJ, les joueurs en réseau
    let me = net.my_index.unwrap_or(0);
    if let Ok((lives, race, health)) = local.get_single() {
        let row = board.rows.entry(me).or_insert_with(|| ScoreEntry { key: me, name: identity.pseudo.clone(), bot: false, lives: 0, hp: 0, laps: 0, deaths: 0, kills: 0 });
        row.name = if play.on() { seat_name(0) } else { identity.pseudo.clone() };
        row.lives = lives.0;
        row.laps = race.laps;
        row.hp = health.hp.clamp(0, 255) as u8;
    }
    for (seat, lives, race, health) in &guests {
        let key = seat.0;
        let row = board.rows.entry(key).or_insert_with(|| ScoreEntry { key, name: seat_name(key), bot: false, lives: 0, hp: 0, laps: 0, deaths: 0, kills: 0 });
        row.lives = lives.0;
        row.laps = race.laps;
        row.hp = health.hp.clamp(0, 255) as u8;
    }
    for (car, bot, lives, race, health) in &bots {
        let row = board.rows.entry(car.slot).or_insert_with(|| ScoreEntry { key: car.slot, name: bot.name.clone(), bot: true, lives: 0, hp: 0, laps: 0, deaths: 0, kills: 0 });
        row.lives = lives.0;
        row.laps = race.laps;
        row.hp = health.hp.clamp(0, 255) as u8;
    }
    // (un PNJ éliminé quitte la piste : il reste au tableau, sans vie)
    for (key, row) in board.rows.iter_mut() {
        if row.bot && !bots.iter().any(|(c, ..)| c.slot == *key) {
            row.lives = 0;
            row.hp = 0;
        }
    }
    let mut records: Vec<(u8, u8)> = deaths.read().map(|d| (d.victim, d.killer)).collect();
    for c in lobby.take_reports() {
        let row = board.rows.entry(c.index).or_insert_with(|| ScoreEntry { key: c.index, name: c.pseudo.clone(), bot: false, lives: 0, hp: 0, laps: 0, deaths: 0, kills: 0 });
        row.name = c.pseudo.clone();
        row.lives = c.lives;
        row.laps = c.laps;
        row.hp = c.hp;
        records.extend(c.new_deaths.iter().map(|k| (c.index, *k)));
    }
    for (victim, killer) in records {
        board.record(victim, killer);
    }
    // fin de partie : le premier à boucler ses tours, ou le dernier en vie
    // (partie arbitrée : `teams` l'annonce)
    if !board.ended && board.rows.len() >= 2 && !active_mode().rules.refereed() {
        let rules = &active_mode().rules;
        let winner = match rules.win {
            WinRule::Laps => board.rows.values().find(|r| r.laps >= rules.laps.max(1)).map(|r| r.name.clone()),
            WinRule::LastStanding if rules.lives > 0 => {
                let alive: Vec<&ScoreEntry> = board.rows.values().filter(|r| r.lives > 0).collect();
                (alive.len() == 1).then(|| alive[0].name.clone())
            }
            _ => None,
        };
        if let Some(w) = winner {
            board.ended = true;
            chat.system(&format!("La partie est terminée, le joueur {w} est victorieux !"));
        }
    }
}

//! Le niveau du joueur : chaque partie en solo finie donne des points, les
//! points font monter de niveau, et certains niveaux font gagner un cadeau.
//! Gardé dans `saves/niveaux.json` ; la barre de l'écran de fin est dans
//! ui/level_bar.rs.
//!
//! - les cadeaux ne changent que l'aspect des voitures (règle 1) ;
//! - ce qui est gagné ne se perd jamais : le niveau ne baisse pas ;
//! - pas de points en réseau, à plusieurs sur un écran, ni dans un essai.
//!
//! Les fonds de garage (`DROPS`) se gagnent par tirage : chaque niveau passé dans
//! leur tranche peut les donner, et le dernier les donne à coup sûr.
//!
//! Nouveau cadeau : une ligne dans `GIFTS`. Qui a déjà le niveau le reçoit au
//! lancement suivant.

use crate::*;
use serde::{Deserialize, Serialize};

pub(crate) const LEVELS_FILE: &str = saves!("niveaux.json");

/// Ce qu'un niveau fait gagner
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Gift {
    /// Jante, par son nom de fichier dans `RIMS`
    Rim(&'static str),
    /// Chapeau, par son nom dans `HATS`
    Hat(&'static str),
    /// Emote, par son nom de fichier dans `EMOTES`
    Emote(&'static str),
    /// Fond de garage, par son nom de fichier dans `ROOMS`
    Room(&'static str),
}

/// Les cadeaux, et le niveau qui les donne (dans l'ordre)
pub(crate) const GIFTS: [(u32, Gift); 11] = [
    (1, Gift::Rim("marguerite")),
    (2, Gift::Hat("Cône de chantier")),
    (3, Gift::Rim("scie")),
    (4, Gift::Emote("dodo")),
    (5, Gift::Hat("Toque de chef")),
    (6, Gift::Rim("flocon")),
    (7, Gift::Emote("bagarre")),
    (8, Gift::Hat("Sombrero")),
    (9, Gift::Rim("beignet")),
    (10, Gift::Emote("donut")),
    (11, Gift::Hat("Canard de bain")),
];

/// Les garages à tirer : du premier au dernier niveau qui peut les donner
/// (tranches choisies par l'auteur)
pub(crate) const DROPS: [(u32, u32, Gift); 3] = [
    (5, 10, Gift::Room("miteux")),
    (10, 15, Gift::Room("banlieue")),
    (15, 20, Gift::Room("labo")),
];

/// Chance que ce niveau donne le garage de cette tranche : une sur les niveaux
/// qui restent, donc autant de chances à chacun, et le dernier le donne toujours
fn drop_chance(level: u32, from: u32, to: u32) -> f32 {
    if level < from { 0.0 } else { 1.0 / (to.saturating_sub(level) + 1) as f32 }
}

/// Tire les garages des niveaux passés, de `before` à `after` ; donne ceux
/// gagnés, et le niveau de chacun. `luck` : un nombre au hasard, de 0 à 1
pub(crate) fn draw_drops(before: u32, after: u32, garage: &mut Garage, mut luck: impl FnMut() -> f32) -> Vec<(u32, Gift)> {
    let mut won = Vec::new();
    for level in before + 1..=after {
        for (from, to, gift) in DROPS {
            if !gift.owned(garage) && luck() < drop_chance(level, from, to) {
                gift.give(garage);
                won.push((level, gift));
            }
        }
    }
    won
}

/// Un nombre au vrai hasard, de 0 à 1
fn chance() -> f32 {
    use std::hash::{BuildHasher, Hasher};
    let n = std::collections::hash_map::RandomState::new().build_hasher().finish();
    (n >> 40) as f32 / (1u64 << 24) as f32
}

impl Gift {
    /// Met ce cadeau au garage ; vrai s'il n'y était pas
    fn give(self, garage: &mut Garage) -> bool {
        let (list, id) = match self {
            Gift::Rim(id) => (&mut garage.rims, id),
            Gift::Hat(name) => (&mut garage.hats, name),
            Gift::Emote(id) => (&mut garage.emotes, id),
            Gift::Room(id) => (&mut garage.rooms, id),
        };
        let new = !list.iter().any(|x| x == id);
        if new {
            list.push(id.to_string());
        }
        new
    }

    pub(crate) fn owned(self, garage: &Garage) -> bool {
        let (list, id) = match self {
            Gift::Rim(id) => (&garage.rims, id),
            Gift::Hat(name) => (&garage.hats, name),
            Gift::Emote(id) => (&garage.emotes, id),
            Gift::Room(id) => (&garage.rooms, id),
        };
        list.iter().any(|x| x == id)
    }

    pub(crate) fn label(self) -> String {
        match self {
            Gift::Rim(id) => format!("jantes « {} »", rim_index(id).map_or(id, |n| RIMS[n as usize].name)),
            Gift::Hat(name) => format!("chapeau « {name} »"),
            Gift::Emote(id) => format!("emote « {} »", emote_index(id).map_or(id, |n| EMOTES[n as usize - 1].name)),
            Gift::Room(id) => format!("fond de garage « {} »", room_index(id).map_or(id, |n| ROOMS[n as usize].name)),
        }
    }

    /// Pareil en court, avec une majuscule (page Progression)
    pub(crate) fn short_label(self) -> String {
        match self {
            Gift::Rim(id) => format!("Jantes {}", rim_index(id).map_or(id, |n| RIMS[n as usize].name).to_lowercase()),
            Gift::Hat(name) => name.into(),
            Gift::Emote(id) => format!("Emote {}", emote_index(id).map_or(id, |n| EMOTES[n as usize - 1].name).to_lowercase()),
            Gift::Room(id) => room_index(id).map_or(id, |n| ROOMS[n as usize].name).into(),
        }
    }
}

/// Tout ce qui se gagne, dans l'ordre : niveau (ou tranche de niveaux) et cadeau
pub(crate) fn all_gifts() -> Vec<(u32, u32, Gift)> {
    let mut all: Vec<_> = GIFTS.iter().map(|g| (g.0, g.0, g.1)).chain(DROPS).collect();
    all.sort_by_key(|g| (g.1, g.0));
    all
}

/// Le prochain cadeau à ce niveau : le premier sûr, sinon un garage à tirer
/// (son dernier niveau)
pub(crate) fn next_gift(level: u32, garage: &Garage) -> Option<(u32, u32, Gift)> {
    let sure = GIFTS.iter().find(|g| g.0 > level).map(|g| (g.0, g.0, g.1));
    sure.or_else(|| DROPS.into_iter().find(|d| !d.2.owned(garage)))
}

/// Le garage que le prochain niveau peut donner
pub(crate) fn next_drop(level: u32, garage: &Garage) -> Option<Gift> {
    DROPS.iter().find(|d| (d.0..=d.1).contains(&(level + 1)) && !d.2.owned(garage)).map(|d| d.2)
}

/// Niveau qui donne ce cadeau (None : libre depuis le début)
pub(crate) fn gift_level(gift: Gift) -> Option<u32> {
    GIFTS.iter().find(|g| g.1 == gift).map(|g| g.0)
}

/// Une échelle de niveaux : le niveau atteint, et les points déjà gagnés vers
/// le suivant
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct Track {
    pub(crate) level: u32,
    pub(crate) points: u32,
    pub(crate) games: u32,
    pub(crate) wins: u32,
}

/// Points qu'il faut pour quitter ce niveau : un peu plus à chaque fois
pub(crate) fn level_cost(level: u32) -> u32 {
    (LEVEL_FIRST.get() + LEVEL_STEP.get() * level as f32).round().max(1.0) as u32
}

impl Track {
    pub(crate) fn plus(mut self, points: u32) -> Self {
        self.points += points;
        while self.points >= level_cost(self.level) {
            self.points -= level_cost(self.level);
            self.level += 1;
        }
        self
    }
}

#[derive(Resource, Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub(crate) struct Levels {
    format: String,
    pub(crate) solo: Track,
}

impl Levels {
    pub(crate) fn load() -> Self {
        let text = std::fs::read_to_string(LEVELS_FILE).unwrap_or_default();
        let mut l = serde_json::from_str::<Levels>(&text).unwrap_or_else(|e| {
            if !text.is_empty() {
                warn!("{LEVELS_FILE} illisible ({e}) : niveau 0, ancien fichier gardé dans niveaux_abime.json");
                let _ = std::fs::write(saves!("niveaux_abime.json"), &text);
            }
            Levels::default()
        });
        l.format = "ring_racers_levels".into();
        l.solo.points = l.solo.points.min(100_000);
        l
    }

    fn save(&self) {
        let _ = std::fs::create_dir_all(saves!(""));
        if let Ok(text) = serde_json::to_string_pretty(self) {
            if let Err(e) = std::fs::write(LEVELS_FILE, text) {
                warn!("Niveau non enregistré : {e}");
            }
        }
    }
}

/// Met au garage tout ce que ce niveau a fait gagner ; vrai s'il y a du neuf
pub(crate) fn give_gifts(level: u32, garage: &mut Garage) -> bool {
    let mut new = false;
    // (un garage dont la tranche est finie : on l'a forcément)
    for (_, _, gift) in all_gifts().into_iter().filter(|g| g.1 <= level) {
        new |= gift.give(garage);
    }
    new
}

/// Points d'une partie finie : `bots` adversaires (ou équipiers), `rounds`
/// manches jouées
fn match_points(won: bool, bots: u8, teams: bool, rounds: u8) -> u32 {
    if bots == 0 {
        return 0;
    }
    // (contre un seul PNJ, une victoire compte moitié ; entière à partir de trois)
    let field = if won { (0.25 + 0.25 * bots as f32).min(1.0) } else { 1.0 };
    let base = if won { LEVEL_WIN.get() * field } else { LEVEL_LOSS.get() };
    let team = if teams { LEVEL_TEAM.get() } else { 1.0 };
    (base * team * (1.0 + LEVEL_ROUND.get() * rounds.saturating_sub(1) as f32)).round().max(0.0) as u32
}

/// Ce que la dernière partie a rapporté, montré par l'écran de fin
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Gain {
    pub(crate) before: Track,
    pub(crate) points: u32,
    /// « Victoire contre 3 PNJ », ou pourquoi il n'y a pas de points
    pub(crate) why: String,
    /// Âge de la barre à l'écran (s), et niveau qu'elle montre
    pub(crate) age: f32,
    pub(crate) shown: u32,
    /// Garages tirés, et le niveau qui a donné chacun
    pub(crate) drops: Vec<(u32, Gift)>,
}

/// La partie en cours, vue par les niveaux
#[derive(Resource, Default)]
pub(crate) struct MatchPoints {
    series: Option<u32>,
    /// Temps joué, toutes manches comprises (s)
    played: f32,
    done: bool,
    pub(crate) gain: Option<Gain>,
}

impl MatchPoints {
    pub(crate) fn show(&mut self, before: Track, points: u32, why: String) {
        self.gain = Some(Gain { before, points, why, age: 0.0, shown: before.level, drops: Vec::new() });
    }
}

/// Compte le temps joué, puis donne les points, une seule fois par partie :
/// une partie quittée avant la fin ne rapporte rien
#[allow(clippy::too_many_arguments)]
pub(crate) fn count_points(
    time: Res<Time>,
    screen: Res<State<AppState>>,
    setup: Res<MatchSetup>,
    outcome: Res<crate::game::MatchOutcome>,
    (net, play, loading): (Res<Net>, Res<LocalPlay>, Res<crate::ui::loading::Loading>),
    mut now: ResMut<MatchPoints>,
    (mut levels, mut garage): (ResMut<Levels>, ResMut<Garage>),
) {
    match screen.get() {
        AppState::Playing => {
            if now.series != Some(setup.series) {
                *now = MatchPoints { series: Some(setup.series), ..default() };
            }
            if !loading.on() {
                now.played += time.delta_secs();
            }
        }
        AppState::GameOver if !now.done && now.series == Some(setup.series) => {
            now.done = true;
            if net.enabled || play.on() || testing() || layout().data.lab {
                return;
            }
            let bots = if setup.npc { setup.bots } else { 0 };
            let teams = active_mode().rules.teams();
            let (points, why) = if bots == 0 {
                (0, "Sans adversaire : pas de points".to_string())
            } else if now.played < LEVEL_MIN_TIME.get() {
                (0, "Partie trop courte : pas de points".to_string())
            } else {
                let what = if outcome.won { "Victoire" } else { "Partie finie" };
                let with = if teams { "en équipe".to_string() } else { format!("contre {bots} PNJ") };
                let rounds = if setup.round > 1 { format!(", {} manches", setup.round) } else { String::new() };
                (match_points(outcome.won, bots, teams, setup.round), format!("{what} {with}{rounds}"))
            };
            let before = levels.solo;
            now.show(before, points, why);
            if points == 0 {
                return;
            }
            levels.solo = before.plus(points);
            levels.solo.games += 1;
            levels.solo.wins += outcome.won as u32;
            levels.save();
            info!("Niveau solo : +{points} points, niveau {} ({} / {})", levels.solo.level, levels.solo.points, level_cost(levels.solo.level));
            let drops = draw_drops(before.level, levels.solo.level, &mut garage, chance);
            let lucky = !drops.is_empty();
            if let Some(gain) = &mut now.gain {
                gain.drops = drops;
            }
            if levels.solo.level > before.level && (give_gifts(levels.solo.level, &mut garage) || lucky) {
                if let Err(e) = garage.save() {
                    warn!("Cadeau non enregistré : {e}");
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_follow_the_rules() {
        // (gagné, PNJ, en équipe, manches)
        for (game, points) in [
            ((true, 3, false, 1), 30),
            ((true, 7, false, 1), 30),
            ((true, 1, false, 1), 15),
            ((false, 3, false, 1), 10),
            ((false, 1, false, 1), 10),
            ((true, 3, true, 1), 15),
            ((false, 3, true, 1), 5),
            ((true, 3, false, 3), 60),
            ((true, 0, false, 1), 0),
        ] {
            let (won, bots, teams, rounds) = game;
            assert_eq!(match_points(won, bots, teams, rounds), points, "{game:?}");
        }
        let two = match_points(true, 2, false, 1);
        assert!((16..30).contains(&two), "{two}");
    }

    #[test]
    fn levels_cost_more_and_more() {
        let start = Track::default();
        assert_eq!((start.plus(99).level, start.plus(100).level), (0, 1));
        // niveau 1 à 100 points, niveau 2 à 120 de plus, niveau 3 à 140 de plus
        assert_eq!((start.plus(219).level, start.plus(220).level, start.plus(360).level), (1, 2, 3));
        let t = start.plus(90).plus(50);
        assert_eq!((t.level, t.points), (1, 40));
    }

    #[test]
    fn gifts_exist_and_are_given_once() {
        // tout ce qui n'est ni la jante d'une voiture ni un ancien chapeau se gagne
        let free = Garage::default();
        for n in 0..RIMS.len() as u8 {
            assert_eq!(gift_level(Gift::Rim(RIMS[n as usize].id)).is_none(), free.owned_rims().contains(&n), "{}", RIMS[n as usize].id);
        }
        assert_eq!((0..=HATS.len() as u8).filter(|h| free.has_hat(*h)).count(), HATS.len() - GIFTS.iter().filter(|g| matches!(g.1, Gift::Hat(_))).count());
        for (_, g) in GIFTS {
            assert!(match g {
                Gift::Rim(id) => rim_index(id).is_some(),
                Gift::Hat(name) => HATS.contains(&name) && name != HATS[CROWN as usize - 1],
                Gift::Emote(id) => emote_index(id).is_some(),
                Gift::Room(id) => room_index(id).is_some(),
            }, "{g:?}");
        }
        // au début, seulement la danse ; une emote au niveau 4 (choix de l'auteur)
        assert_eq!((1..=EMOTES.len() as u8).filter(|n| free.has_emote(*n)).collect::<Vec<_>>(), [DANCE]);
        assert!(GIFTS.iter().any(|g| g.0 == 4 && matches!(g.1, Gift::Emote(_))));
        assert!(GIFTS.windows(2).all(|g| g[0].0 <= g[1].0));
        let mut g = Garage::default();
        assert!(!give_gifts(0, &mut g) && give_gifts(2, &mut g) && !give_gifts(2, &mut g));
        assert_eq!((g.rims.len(), g.hats.len()), (1, 1));
        assert!(g.has_hat(HATS.iter().position(|h| *h == "Cône de chantier").unwrap() as u8 + 1));
        assert!(give_gifts(99, &mut g) && g.owned_rims().len() == RIMS.len() && (0..=HATS.len() as u8).all(|h| g.has_hat(h) != (h == CROWN)));
        assert!((1..=EMOTES.len() as u8).all(|n| g.has_emote(n)));
    }

    /// Chaque garage tombe dans sa tranche, à n'importe lequel de ses niveaux,
    /// jamais deux fois, et toujours avant la fin
    #[test]
    fn garages_drop_in_their_levels() {
        for (n, (from, to, gift)) in DROPS.into_iter().enumerate() {
            assert!(from < to && matches!(gift, Gift::Room(id) if room_index(id).is_some_and(|r| r > 0)));
            let mut seen = vec![0; to as usize + 1];
            for _ in 0..3000 {
                let mut g = Garage::default();
                let won: Vec<_> = (0..25).flat_map(|l| draw_drops(l, l + 1, &mut g, chance)).filter(|w| w.1 == gift).collect();
                assert_eq!(won.len(), 1);
                assert!((from..=to).contains(&won[0].0), "garage {n} au niveau {}", won[0].0);
                seen[won[0].0 as usize] += 1;
            }
            // (six niveaux, autant de chances à chacun)
            assert!(seen[from as usize..].iter().all(|k| (380..=620).contains(k)), "{seen:?}");
        }
        // plusieurs niveaux d'un coup : tous comptent
        let mut g = Garage::default();
        assert_eq!(draw_drops(4, 20, &mut g, chance).len(), 3);
        assert!((0..ROOMS.len() as u8).all(|n| g.has_room(n)));
        // au lancement : seulement les tranches finies
        let mut g = Garage::default();
        give_gifts(12, &mut g);
        assert_eq!(g.rooms, ["miteux"]);
        assert_eq!((next_drop(12, &g), next_drop(3, &g), next_gift(12, &g).map(|n| n.2)), (Some(Gift::Room("banlieue")), None, Some(Gift::Room("banlieue"))));
        give_gifts(99, &mut g);
        assert_eq!(next_gift(99, &g), None);
    }

    #[test]
    fn old_level_files_open() {
        let l: Levels = serde_json::from_str(r#"{"solo":{"level":3}}"#).unwrap();
        assert_eq!((l.solo.level, l.solo.points), (3, 0));
    }
}

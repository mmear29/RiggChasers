//! Modes en équipe : le score en haut à droite (points du foot, ou barres du
//! chariot), ce qui se passe, et les annonces au milieu de l'écran. Dessiné
//! avec le crayon du HUD (`pen.rs`), mesures de la maquette 1920 × 1080.

use crate::teams::ball::BallPhase;
use crate::ui::pen::*;
use crate::*;
use bevy_egui::egui::Color32;

const PLATE: Color32 = Color32::from_rgba_premultiplied(0x0C, 0x18, 0x30, 215);
const GOLD: Color32 = Color32::from_rgb(0xFF, 0xD2, 0x3F);
/// Place prise en haut à droite : les éliminations s'affichent dessous
const TEAM_PANEL: f32 = 158.0;

pub(crate) fn team_ink(team: u8) -> Color32 {
    let c = team_color(team).to_srgba();
    // (un peu éclaircie : le bleu se lit mal sur le panneau sombre)
    let v = |x: f32| ((x.clamp(0.0, 1.0) * 0.72 + 0.28) * 255.0) as u8;
    Color32::from_rgb(v(c.red), v(c.green), v(c.blue))
}

/// Hauteur du panneau des équipes, ligne des manches comprise
pub(crate) fn team_panel(rounds: u8) -> f32 {
    TEAM_PANEL + if rounds > 1 { 40.0 } else { 0.0 }
}

/// « Manche 2, premier à 3 victoires »
fn round_text(game: &TeamGame, rounds: u8) -> String {
    format!("Manche {} - BO{rounds}", game.series.round.max(1))
}

/// Manches gagnées : une pastille par manche à gagner. Finit en `x`.
fn draw_wins(pen: &Pen, x: f32, y: f32, won: u8, need: u8) {
    for k in 0..need {
        let x = x - 19.0 * (need - 1 - k) as f32;
        pen.disc(x, y, 8.0, NAVY);
        pen.disc(x, y, 5.6, if k < won { GOLD } else { Color32::from_rgb(0x4A, 0x5C, 0x80) });
    }
}

/// Une voiture du classement
pub(crate) struct RankCar {
    pub(crate) slot: u8,
    pub(crate) name: String,
    pub(crate) color: Color32,
    pub(crate) laps: u32,
    pub(crate) lives: u8,
    pub(crate) hp: i32,
}

/// Une voiture noire donnerait une barre invisible : on l'éclaircit
fn readable(c: Color32) -> Color32 {
    if c.r().max(c.g()).max(c.b()) < 110 { c.lerp_to_gamma(Color32::WHITE, 0.45) } else { c }
}

struct Rank {
    name: String,
    color: Color32,
    /// Part de la barre (0 à 1) et ce qui est écrit au bout
    share: f32,
    text: String,
    order: f32,
    mine: bool,
    out: bool,
    wins: u8,
    /// C'est une équipe : ligne plus voyante
    team: bool,
    /// Sans barre (essence cachée)
    bare: bool,
    place: usize,
}

/// Voitures affichées dans le classement, au plus (la nôtre en plus)
const RANKS_SHOWN: usize = 12;

/// Classement en direct : une barre par joueur (et par équipe), le meilleur
/// en haut. Le crayon est accroché en haut à droite ; rend sa hauteur.
pub(crate) fn draw_ranking(pen: &mut Pen, game: &TeamGame, cars: &[RankCar], me: Option<u8>) -> f32 {
    let mode = active_mode();
    let rules = &mode.rules;
    let teams = rules.teams();
    let wins = |side: u8| game.series.wins.get(&side).copied().unwrap_or(0);
    // Baril : l'essence des adversaires est un secret, et la nôtre est déjà
    // sur la jauge du HUD ; celle des équipiers reste visible, et tout l'est
    // pour qui ne joue plus
    let secret = |slot: u8| rules.win == WinRule::Barrel && !BARREL_RIVALS.get() && me.is_none_or(|m| !game.out.contains(&m) && (m == slot || !game.mates(m, slot)));
    let mut rows: Vec<Rank> = cars
        .iter()
        .map(|c| {
            let gauge = game.gauge.get(&c.slot).copied();
            let out = game.out.contains(&c.slot) || (rules.lives > 0 && c.lives == 0);
            let holds = game.carrier() == Some(c.slot);
            let (share, text) = match rules.win {
                WinRule::TruckTime => {
                    let s = gauge.unwrap_or(0.0);
                    (s / rules.hold_time.max(1.0), format!("{:.0} s", s.floor()))
                }
                WinRule::Barrel => {
                    let f = gauge.unwrap_or(1.0);
                    if out {
                        (0.0, "panne".into())
                    } else if secret(c.slot) {
                        // (tous pareils : l'ordre ne doit rien dire non plus)
                        (1.0, if holds { "a le baril" } else { "en course" }.into())
                    } else {
                        (f, format!("{:.0} %", (f * 100.0).ceil()))
                    }
                }
                WinRule::Potato => (if out { 0.0 } else { 1.0 }, if out { "éliminé" } else if holds { "patate !" } else { "en course" }.into()),
                WinRule::Laps => (c.laps as f32 / rules.laps.max(1) as f32, format!("{} / {}", c.laps.min(rules.laps), rules.laps)),
                _ => (if out { 0.0 } else { c.hp.max(0) as f32 / MAX_HP.get().max(1) as f32 }, if out { "éliminé".into() } else if rules.lives == 0 { "en course".into() } else { format!("{} vies", c.lives) }),
            };
            let order = if out { -1.0 } else { share + if rules.win == WinRule::LastStanding { c.lives as f32 } else { 0.0 } };
            let color = game.team(c.slot).filter(|_| teams).map_or_else(|| readable(c.color), team_ink);
            Rank { name: c.name.clone(), color, share, text, order, mine: me == Some(c.slot), out, wins: if teams { 0 } else { wins(c.slot) }, team: false, bare: secret(c.slot), place: 0 }
        })
        .collect();
    // (à égalité, l'ordre des voitures : les lignes ne sautent pas)
    rows.sort_by(|a, b| b.order.total_cmp(&a.order));
    rows.iter_mut().enumerate().for_each(|(k, r)| r.place = k + 1);
    // (foule de PNJ : les premiers et nous, puis combien d'autres)
    let hidden = rows.len();
    rows.retain(|r| r.place <= RANKS_SHOWN || r.mine);
    let hidden = hidden - rows.len();
    if teams {
        let mut sides: Vec<Rank> = (0..TEAM_COUNT as u8)
            .map(|t| {
                let of = |c: &&RankCar| game.team(c.slot) == Some(t);
                let left = cars.iter().filter(of).filter(|c| !game.out.contains(&c.slot)).count();
                let all = cars.iter().filter(of).count().max(1);
                let (share, text) = if rules.win == WinRule::TruckTime {
                    let s = game.team_gauge(t);
                    (s / rules.hold_time.max(1.0), format!("{:.0} / {:.0} s", s.floor(), rules.hold_time))
                } else {
                    (left as f32 / all as f32, format!("{left} en course"))
                };
                Rank { name: TEAM_NAMES[t as usize].to_uppercase(), color: team_ink(t), share, text, order: share, mine: me.and_then(|m| game.team(m)) == Some(t), out: false, wins: wins(t), team: true, bare: false, place: 0 }
            })
            .collect();
        sides.sort_by(|a, b| b.order.total_cmp(&a.order));
        sides.append(&mut rows);
        rows = sides;
    }
    let (x, w) = (1450.0, 420.0);
    let (head, line) = (76.0, 31.0);
    let height = head + (rows.len() + (hidden > 0) as usize) as f32 * line + 8.0;
    pen.rect(x, 26.0, w, height, 18.0, PLATE);
    pen.text(x + 16.0, 54.0, &mode.name, ink(23.0, GOLD));
    let right = if rules.rounds > 1 { round_text(game, rules.rounds) } else if rules.win == WinRule::TruckTime { format!("{:.0} s", rules.hold_time) } else { String::new() };
    pen.text(x + w - 16.0, 54.0, &right, ink(19.0, Color32::WHITE).end());
    let (text, color) = status(game, me);
    let size = 19.0 * (388.0 / pen.width(&text, ink(19.0, color)).max(1.0)).min(1.0);
    pen.text(x + w * 0.5, 84.0, &text, ink(size, color).mid());
    let need = if rules.rounds > 1 { rules.rounds_to_win() } else { 0 };
    let dots = need as f32 * 19.0;
    if hidden > 0 {
        pen.text(x + 42.0, 26.0 + head + rows.len() as f32 * line + 21.0, &format!("et {hidden} autres"), ink(17.0, Color32::WHITE));
    }
    for (k, r) in rows.iter().enumerate() {
        let y = 26.0 + head + k as f32 * line;
        if r.mine {
            pen.rect(x + 8.0, y - 1.0, w - 16.0, line - 2.0, 8.0, Color32::from_rgba_unmultiplied(255, 255, 255, 60));
        }
        pen.fade = if r.out { 0.45 } else { 1.0 };
        if !r.team {
            pen.text(x + 33.0, y + 21.0, &r.place.to_string(), ink(17.0, Color32::WHITE).end());
        }
        let name_ink = ink(18.0, if r.team { r.color } else { Color32::WHITE });
        let mut name = r.name.clone();
        while name.chars().count() > 3 && pen.width(&name, name_ink) > 104.0 {
            name.pop();
        }
        pen.text(x + if r.team { 16.0 } else { 42.0 }, y + 21.0, &name, name_ink);
        let end = x + w - 14.0 - dots;
        let bar_x = x + 152.0;
        // (la barre laisse la place de ce qui est écrit au bout)
        let bar_w = (end - pen.width(&r.text, ink(17.0, Color32::WHITE)) - 12.0 - bar_x).min(end - 72.0 - bar_x);
        if r.bare {
            // (sa couleur seulement)
            pen.rect(bar_x, y + 4.0, 20.0, 20.0, 6.0, NAVY);
            pen.rect(bar_x + 3.0, y + 7.0, 14.0, 14.0, 4.0, r.color);
        } else {
            pen.rect(bar_x, y + 4.0, bar_w, 20.0, 6.0, NAVY);
            pen.rect(bar_x + 3.0, y + 7.0, (bar_w - 6.0) * r.share.clamp(0.0, 1.0), 14.0, 4.0, r.color);
        }
        pen.text(end, y + 21.0, &r.text, ink(17.0, Color32::WHITE).end());
        if need > 0 && (r.team || !teams) {
            draw_wins(pen, x + w - 18.0, y + 14.0, r.wins, need);
        }
        pen.fade = 1.0;
    }
    height + 4.0
}

/// Ce qui se passe, vu par la voiture `me`
fn status(game: &TeamGame, me: Option<u8>) -> (String, Color32) {
    let ball = &game.ball;
    let mine = ball.phase == BallPhase::Carried && Some(ball.holder) == me;
    let ours = ball.phase == BallPhase::Carried && me.is_some_and(|m| game.mates(m, ball.holder));
    match active_mode().rules.win {
        WinRule::Potato => {
            return match ball.phase {
                BallPhase::Carried if mine => ("Tu as la patate : touche quelqu'un !".into(), GOLD),
                BallPhase::Carried if ours => ("Un équipier a la patate !".into(), GOLD),
                BallPhase::Carried => ("Évite celui qui a la patate !".into(), Color32::WHITE),
                _ => (format!("Patate dans {:.0} s", ball.timer.max(0.0).ceil()), Color32::WHITE),
            };
        }
        WinRule::Barrel => {
            return match ball.phase {
                BallPhase::Waiting => (format!("Baril dans {:.0} s", ball.timer.max(0.0).ceil()), Color32::WHITE),
                BallPhase::Free => ("Le baril est libre !".into(), GOLD),
                BallPhase::Carried if mine && layout().data.stations.iter().any(|s| station_on_track(&layout(), s)) => ("Tu as le baril : gare-toi à la station !".into(), GOLD),
                BallPhase::Carried if mine => ("Tu as le baril : monte sur le camion !".into(), GOLD),
                BallPhase::Carried if ours => ("Un équipier a le baril".into(), Color32::WHITE),
                BallPhase::Carried => ("Un adversaire a le baril !".into(), GOLD),
            };
        }
        WinRule::TruckTime => return (if game.riders != [0, 0] || !active_mode().rules.teams() { "Reste sur le plateau du camion !" } else { "Personne sur le camion" }.into(), Color32::WHITE),
        WinRule::Laps => return ("Le premier à finir ses tours gagne".into(), Color32::WHITE),
        WinRule::LastStanding => return ("Le dernier en course gagne".into(), Color32::WHITE),
        WinRule::Goals | WinRule::Convoy => {}
    }
    let color = |t: Option<u8>| t.map_or(Color32::WHITE, |_| GOLD);
    if active_mode().rules.win == WinRule::Goals {
        let ball = &game.ball;
        return match ball.phase {
            BallPhase::Waiting => (format!("Balle dans {:.0} s", ball.timer.max(0.0).ceil()), Color32::WHITE),
            BallPhase::Free => ("La balle est libre !".into(), GOLD),
            BallPhase::Carried if Some(ball.holder) == me => ("Tu as la balle : monte sur le camion !".into(), GOLD),
            BallPhase::Carried => {
                let team = game.team(ball.holder);
                let ours = me.and_then(|m| game.team(m)).is_some_and(|t| team == Some(t));
                (if ours { "Ton équipe a la balle".into() } else { format!("Balle à l'équipe {}", TEAM_NAMES[team.unwrap_or(0) as usize]) }, color(team))
            }
        };
    }
    match (game.pusher(), game.riders) {
        (Some(t), _) => (format!("L'équipe {} avance", TEAM_NAMES[t as usize]), GOLD),
        (None, [0, 0]) => ("Personne sur le camion".into(), Color32::WHITE),
        _ => ("Les deux équipes sont dessus : bloqué !".into(), GOLD),
    }
}

/// Le score. Le crayon est accroché en haut à droite.
pub(crate) fn draw_teams(pen: &Pen, game: &TeamGame, me: Option<u8>) {
    let mode = active_mode();
    let mine = me.and_then(|m| game.team(m));
    let (x, w) = (1450.0, 420.0);
    pen.rect(x, 26.0, w, 128.0, 18.0, PLATE);
    for t in 0..TEAM_COUNT as u8 {
        let k = t as usize;
        let color = team_ink(t);
        let name = TEAM_NAMES[k].to_uppercase();
        if mode.rules.win == WinRule::Goals {
            let x = x + 12.0 + 202.0 * t as f32;
            if mine == Some(t) {
                pen.rect(x - 4.0, 34.0, 202.0, 74.0, 14.0, Color32::WHITE);
            }
            pen.rect(x, 38.0, 194.0, 66.0, 11.0, color);
            pen.text(x + 14.0, 78.0, &name, ink(24.0, Color32::WHITE));
            pen.text(x + 178.0, 91.0, &game.goals[k].to_string(), ink(56.0, Color32::WHITE).end().edge(3.0));
        } else {
            let y = 36.0 + 38.0 * t as f32;
            if mine == Some(t) {
                pen.rect(x + 10.0, y - 1.0, 400.0, 34.0, 9.0, Color32::from_rgba_unmultiplied(255, 255, 255, 70));
            }
            pen.text(x + 20.0, y + 24.0, &name, ink(21.0, color));
            let share = game.laps[k] / mode.rules.convoy_laps.max(0.1);
            pen.rect(x + 122.0, y + 5.0, 196.0, 22.0, 6.0, NAVY);
            pen.rect(x + 125.0, y + 8.0, 190.0 * share.clamp(0.0, 1.0), 16.0, 4.0, color);
            // (arrondi vers le bas : « 3 » seulement quand c'est gagné)
            let done = (game.laps[k] * 10.0).floor() / 10.0;
            pen.text(x + 402.0, y + 25.0, &format!("{} / {}", decimal(done), decimal(mode.rules.convoy_laps)), ink(20.0, Color32::WHITE).end());
        }
    }
    let (text, color) = status(game, me);
    let size = 21.0 * (396.0 / pen.width(&text, ink(21.0, color)).max(1.0)).min(1.0);
    pen.text(x + w * 0.5, 138.0, &text, ink(size, color).mid());
    let rounds = mode.rules.rounds;
    if rounds > 1 {
        pen.rect(x, 158.0, w, 36.0, 12.0, PLATE);
        pen.text(x + w * 0.5, 183.0, &round_text(game, rounds), ink(19.0, Color32::WHITE).mid());
        let need = mode.rules.rounds_to_win();
        for t in 0..TEAM_COUNT as u8 {
            let end = if t == 0 { x + 24.0 + 19.0 * (need - 1) as f32 } else { x + w - 24.0 };
            pen.disc(if t == 0 { end + 22.0 } else { end - 19.0 * need as f32 - 3.0 }, 176.0, 5.0, team_ink(t));
            draw_wins(pen, end, 176.0, game.series.wins.get(&t).copied().unwrap_or(0), need);
        }
    }
}

/// Fond d'une grande annonce : une plaque sombre entre deux bandes jaunes et
/// noires qui défilent en sens contraire. `k` : 0 fermée, 1 ouverte
fn hazard_plate(pen: &mut Pen, age: f32, k: f32, tall: f32) {
    let half = 760.0 * k;
    pen.fade = 0.8 * k;
    pen.rect(960.0 - half, 352.0, half * 2.0, tall, 0.0, Color32::from_rgb(12, 14, 26));
    pen.fade = k;
    for (y, way) in [(338.0, 1.0), (344.0 + tall, -1.0)] {
        pen.rect(960.0 - half, y, half * 2.0, 22.0, 0.0, GOLD);
        let shift = (age * 150.0 * way).rem_euclid(56.0);
        let mut x = 960.0 - half - 56.0 + shift;
        while x < 960.0 + half {
            let cut = |x: f32| x.clamp(960.0 - half, 960.0 + half);
            pen.shape(&[(cut(x), y + 22.0), (cut(x + 28.0), y + 22.0), (cut(x + 50.0), y), (cut(x + 22.0), y)], Color32::BLACK);
            x += 56.0;
        }
    }
}

/// Un mot qui arrive trois fois trop grand, `t` secondes après son tour, et
/// tremble en se posant ; `end` : 1, puis 0 quand l'annonce s'efface
fn slam(pen: &mut Pen, word: &str, (x, y): (f32, f32), size: f32, colors: &[Color32], (age, t, end): (f32, f32, f32)) {
    if t <= 0.0 {
        return;
    }
    let drop = (1.0 - t / 0.16).max(0.0);
    let shake = if drop > 0.0 { 0.0 } else { 9.0 * (-(t - 0.16) * 9.0).exp() * (t * 70.0).sin() };
    let beat = 1.0 + 0.035 * (age * 11.0).sin();
    let size = size * (beat + 2.2 * drop * drop) * (1.0 + 0.25 * (1.0 - end));
    pen.fade = (t / 0.08).min(1.0) * end;
    pen.text(x + shake, y + size * 0.02 - shake * 0.6, word, ink(size, blend(colors, (age * 1.3).fract())).mid().edge(8.0));
}

const FLASHY: [Color32; 5] = [GOLD, Color32::WHITE, GOLD, Color32::from_rgb(255, 96, 40), GOLD];

/// « SPECIAL EVENT » : les mots tombent en grand l'un après l'autre et
/// claquent, une bande rayée défile dessous, puis tout s'ouvre et s'efface.
/// Le crayon est au milieu, en haut.
pub(crate) fn draw_special(pen: &mut Pen, age: f32) {
    let long = SPECIAL_TIME.get();
    if age >= long {
        return;
    }
    let end = ((long - age) / 0.3).clamp(0.0, 1.0);
    hazard_plate(pen, age, (age / 0.18).min(1.0) * end, 236.0);
    for (word, x, start) in [("SPECIAL", 716.0, 0.05), ("EVENT", 1246.0, 0.3)] {
        slam(pen, word, (x, 498.0), 128.0, &FLASHY, (age, age - start, end));
    }
    pen.fade = ((age - 0.6) * 6.0).clamp(0.0, 1.0) * end;
    pen.text(960.0, 558.0, "Camion ×2 : vitesse et récompenses doublées !", ink(32.0, Color32::WHITE).mid().edge(3.0));
    pen.fade = 1.0;
}

/// Fin de partie : « WINNER », puis le pseudo du vainqueur à la couleur de sa
/// voiture (ou l'équipe, à la sienne) ; pendant la danse ou le défilé, une
/// petite plaque le rappelle en bas
pub(crate) fn draw_winner(ctx: &bevy_egui::egui::Context, victory: &Victory, color: Color32) {
    let Some((_, name)) = &victory.winner else { return };
    let mut pen = Pen::new(ctx);
    // (téléphone debout : toute la largeur de l'écran)
    let size = ctx.screen_rect().size();
    pen.s = (size.x / 1600.0).min(size.y / 1080.0) * HUD_SCALE.get();
    let (age, long) = (victory.age(), VICTORY_TITLE.get());
    // (peinture sombre : son nom serait illisible)
    let color = color.lerp_to_gamma(Color32::WHITE, if (color.r() as u32 + color.g() as u32 + color.b() as u32) < 270 { 0.6 } else { 0.25 });
    // (nom long : plus petit, il reste dans la plaque)
    let fit = |size: f32, room: f32| size.min(room / name.chars().count().max(1) as f32 * 1.7);
    if age < long {
        pen.at(0.5, 0.42);
        let end = ((long - age) / 0.3).clamp(0.0, 1.0);
        hazard_plate(&mut pen, age, (age / 0.18).min(1.0) * end, 330.0);
        slam(&mut pen, "WINNER", (960.0, 492.0), 150.0, &FLASHY, (age, age - 0.05, end));
        slam(&mut pen, name, (960.0, 632.0), fit(112.0, 1380.0), &[color, Color32::WHITE, color], (age, age - 0.4, end));
    } else {
        pen.at(0.5, 1.0);
        pen.fade = ((age - long) * 4.0).clamp(0.0, 1.0);
        pen.rect(560.0, 930.0, 800.0, 96.0, 0.0, Color32::from_rgba_unmultiplied(12, 14, 26, 205));
        pen.rect(560.0, 926.0, 800.0, 6.0, 0.0, GOLD);
        pen.rect(560.0, 1024.0, 800.0, 6.0, 0.0, GOLD);
        if let Some((_, crew)) = &victory.crew {
            // en équipe : l'équipe, puis les pseudos de ses pilotes
            pen.text(960.0, 966.0, &format!("WINNER : {name}"), ink(38.0, color).mid().edge(3.0));
            let size = 30.0_f32.min(760.0 / crew.chars().count().max(1) as f32 * 1.75);
            pen.text(960.0, 1006.0, crew, ink(size, Color32::WHITE).mid().edge(2.5));
        } else {
            pen.text(960.0, 960.0, "WINNER", ink(26.0, GOLD).mid().edge(2.5));
            pen.text(960.0, 1004.0, name, ink(fit(54.0, 740.0), color).mid().edge(4.0));
        }
    }
    pen.fade = 1.0;
}

/// Annonce, et temps à tenir sur le camion. Le crayon est au milieu, en haut.
pub(crate) fn draw_flash(pen: &mut Pen, game: &TeamGame, me: Option<u8>) {
    if let Some((text, team, age)) = &game.flash {
        pen.fade = ((TEAM_FLASH_TIME.get() - age) * 2.0).clamp(0.0, 1.0);
        let size = 58.0 + 26.0 * (1.0 - age * 5.0).max(0.0);
        pen.text(960.0, 340.0, text, ink(size, team.map_or(GOLD, team_ink)).mid().edge(5.0));
        pen.fade = 1.0;
    }
    let need = crate::teams::ball::hold();
    if active_mode().rules.win != WinRule::Potato && me.is_some() && game.carrier() == me && game.ball.timer > 0.0 && need > 0.0 {
        pen.rect(810.0, 372.0, 300.0, 26.0, 8.0, NAVY);
        pen.rect(814.0, 376.0, 292.0 * (game.ball.timer / need).clamp(0.0, 1.0), 18.0, 5.0, GOLD);
    }
}

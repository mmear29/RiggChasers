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
pub(crate) const TEAM_PANEL: f32 = 158.0;

pub(crate) fn team_ink(team: u8) -> Color32 {
    let c = team_color(team).to_srgba();
    // (un peu éclaircie : le bleu se lit mal sur le panneau sombre)
    let v = |x: f32| ((x.clamp(0.0, 1.0) * 0.72 + 0.28) * 255.0) as u8;
    Color32::from_rgb(v(c.red), v(c.green), v(c.blue))
}

/// Ce qui se passe, vu par la voiture `me`
fn status(game: &TeamGame, me: Option<u8>) -> (String, Color32) {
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
}

/// Annonce, et temps à tenir sur le camion. Le crayon est au milieu, en haut.
pub(crate) fn draw_flash(pen: &mut Pen, game: &TeamGame, me: Option<u8>) {
    if let Some((text, team, age)) = &game.flash {
        pen.fade = ((TEAM_FLASH_TIME.get() - age) * 2.0).clamp(0.0, 1.0);
        let size = 58.0 + 26.0 * (1.0 - age * 5.0).max(0.0);
        pen.text(960.0, 340.0, text, ink(size, team.map_or(GOLD, team_ink)).mid().edge(5.0));
        pen.fade = 1.0;
    }
    let need = BALL_SCORE_TIME.get();
    if me.is_some() && game.carrier() == me && game.ball.timer > 0.0 && need > 0.0 {
        pen.rect(810.0, 372.0, 300.0, 26.0, 8.0, NAVY);
        pen.rect(814.0, 376.0, 292.0 * (game.ball.timer / need).clamp(0.0, 1.0), 18.0, 5.0, GOLD);
    }
}

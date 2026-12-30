//! Tableau des scores (tant que Tab est enfoncé).
//! Le reste de l'affichage en course est dans `race_hud.rs`.

use crate::*;
use bevy_egui::egui;

/// Le tableau des scores. Ses colonnes suivent le mode : les vies seulement
/// si elles sont comptées, les tours seulement dans un mode aux tours.
pub(crate) fn scoreboard_window(ctx: &egui::Context, board: &Scoreboard, game: &TeamGame) {
    let rules = &active_mode().rules;
    let show_lives = rules.lives > 0;
    let show_laps = rules.win == WinRule::Laps;
    let team = |r: &ScoreEntry| game.team(r.key).filter(|_| rules.teams());
    let mut rows: Vec<&ScoreEntry> = board.rows.values().collect();
    rows.sort_by(|a, b| {
        let key = |r: &ScoreEntry| if show_laps { r.laps as i64 } else { r.lives as i64 };
        team(a).cmp(&team(b)).then(key(b).cmp(&key(a))).then(b.kills.cmp(&a.kills)).then(a.deaths.cmp(&b.deaths))
    });
    // (foule de PNJ : les premiers, les joueurs, puis combien d'autres)
    let all = rows.len();
    let mut place = 0;
    rows.retain(|r| {
        place += 1;
        place <= 16 || !r.bot
    });
    let hidden = all - rows.len();
    egui::Area::new(egui::Id::new("scoreboard")).anchor(egui::Align2::CENTER_CENTER, [0.0, -40.0]).order(egui::Order::Foreground).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).fill(egui::Color32::from_rgba_unmultiplied(15, 15, 20, 235)).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(format!("Scores — {}", active_mode().name)).size(24.0).strong());
            });
            ui.add_space(8.0);
            let head = |t: &str| egui::RichText::new(t).size(16.0).strong().color(egui::Color32::from_rgb(200, 200, 210));
            let cell = |t: String| egui::RichText::new(t).size(17.0);
            egui::Grid::new("score_grid").num_columns(8).spacing([22.0, 6.0]).striped(true).show(ui, |ui| {
                ui.label(head("Bot"));
                ui.label(head("Joueur"));
                if rules.teams() {
                    ui.label(head("Équipe"));
                }
                if show_lives {
                    ui.label(head("Vies"));
                }
                if show_laps {
                    ui.label(head("Tours"));
                }
                ui.label(head("Morts"));
                ui.label(head("Kills"));
                ui.label(head("K/M"));
                ui.end_row();
                for r in rows {
                    ui.label(cell(if r.bot { "✔".into() } else { "—".into() }));
                    ui.label(cell(r.name.clone()).strong());
                    if rules.teams() {
                        let t = team(r);
                        ui.label(cell(t.map_or("—", |t| TEAM_NAMES[t as usize]).into()).strong().color(t.map_or(egui::Color32::GRAY, crate::ui::team_hud::team_ink)));
                    }
                    if show_lives {
                        ui.label(cell(if r.lives == LIVES_UNLIMITED { "∞".into() } else { r.lives.to_string() }));
                    }
                    if show_laps {
                        ui.label(cell(format!("{}/{}", r.laps, rules.laps)));
                    }
                    ui.label(cell(r.deaths.to_string()));
                    ui.label(cell(r.kills.to_string()));
                    ui.label(cell(format!("{:.2}", r.ratio())));
                    ui.end_row();
                }
            });
            if hidden > 0 {
                ui.label(cell(format!("et {hidden} autres")));
            }
        });
    });
}

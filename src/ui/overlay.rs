//! Tableau des scores (tant que Tab est enfoncé), et lignes de chat du salon.
//! Le reste de l'affichage en course est dans `race_hud.rs`.

use crate::*;
use bevy_egui::egui;

/// Une ligne du chat : annonce du jeu (en jaune) ou message d'un joueur
pub(crate) fn chat_line(ui: &mut egui::Ui, l: &ChatLine, size: f32) {
    if l.from.is_empty() {
        ui.label(egui::RichText::new(&l.text).size(size).italics().color(egui::Color32::from_rgb(255, 215, 110)));
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.label(egui::RichText::new(format!("{} :", l.from)).size(size).strong().color(egui::Color32::from_rgb(150, 210, 255)));
            ui.label(egui::RichText::new(&l.text).size(size).color(egui::Color32::WHITE));
        });
    }
}

/// Manches (et équipes, si le mode a le choix) : à côté de la liste des modes.
/// Rend vrai si quelque chose a changé.
pub(crate) fn match_options_ui(ui: &mut egui::Ui, mode: &str) -> bool {
    let Some(m) = mode_to_play(mode) else { return false };
    let (was, mut o) = (match_options(), match_options());
    let mut rounds = m.rules.rounds;
    egui::ComboBox::from_id_salt("rounds_combo").width(130.0).selected_text(egui::RichText::new(rounds_label(rounds)).size(17.0)).show_ui(ui, |ui| {
        for n in ROUNDS {
            ui.selectable_value(&mut rounds, n, rounds_label(n));
        }
    })
    .response
    .on_hover_text("Le premier à gagner la majorité des manches remporte la partie");
    if rounds != m.rules.rounds {
        o.rounds = Some(rounds);
    }
    if m.rules.win.optional_teams() {
        let mut teams = m.rules.by_team;
        if ui.checkbox(&mut teams, egui::RichText::new("En équipes").size(17.0)).changed() {
            o.by_team = Some(teams);
        }
    }
    if o != was {
        set_match_options(o);
    }
    o != was
}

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
        });
    });
}

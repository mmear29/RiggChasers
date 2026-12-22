//! Affichage par-dessus la partie : mini-carte (en bas à droite), chat (au-
//! dessus), fil des éliminations (en haut à gauche) et tableau des scores
//! (tant que Tab est enfoncé).

use crate::*;
use bevy_egui::{egui, EguiContexts};
use std::sync::Arc;

/// Mini-carte : côté (pixels), toujours la même quel que soit le circuit
const MAP_SIZE: f32 = 220.0;
const MAP_MARGIN: f32 = 16.0;
/// Chat en partie : largeur, lignes affichées, durée d'affichage d'une ligne (s)
const CHAT_WIDTH: f32 = 330.0;
const CHAT_LINES: usize = 6;
const CHAT_SHOW_TIME: f32 = 12.0;

/// Tracé de la mini-carte, calculé une fois par circuit
pub(crate) struct MiniGeom {
    layout: Arc<TrackLayout>,
    /// Points de la ligne centrale et zone à cet endroit
    center: Vec<(Vec2, Zone)>,
    /// Ligne de départ (bord intérieur, bord extérieur)
    start: (Vec2, Vec2),
    min: Vec2,
    scale: f32,
    offset: Vec2,
}

impl MiniGeom {
    fn new(layout: Arc<TrackLayout>) -> Self {
        let n = 256;
        let center: Vec<(Vec2, Zone)> = (0..=n)
            .map(|k| {
                let u = k as f32 / n as f32 * TAU;
                (layout.point(u, layout.mid_r), layout.zone_kind(u))
            })
            .collect();
        let mut min = Vec2::splat(f32::MAX);
        let mut max = Vec2::splat(f32::MIN);
        for k in 0..n {
            let u = k as f32 / n as f32 * TAU;
            for r in [layout.inner_r(), layout.outer_r()] {
                let p = layout.point(u, r);
                min = min.min(p);
                max = max.max(p);
            }
        }
        let size = (max - min).max(Vec2::splat(1.0));
        let inner = MAP_SIZE - 24.0;
        let scale = inner / size.x.max(size.y);
        // (circuit centré dans le carré)
        let offset = (Vec2::splat(MAP_SIZE) - size * scale) * 0.5;
        let start = (layout.point(layout.start_u, layout.inner_r()), layout.point(layout.start_u, layout.outer_r()));
        MiniGeom { layout, center, start, min, scale, offset }
    }

    fn to_map(&self, origin: egui::Pos2, p: Vec2) -> egui::Pos2 {
        let q = (p - self.min) * self.scale + self.offset;
        origin + egui::vec2(q.x, q.y)
    }
}

fn zone_color(z: Zone) -> egui::Color32 {
    match z {
        Zone::Pickup => egui::Color32::from_rgb(70, 190, 80),
        Zone::Neutral => egui::Color32::from_rgb(150, 150, 150),
        Zone::Use => egui::Color32::from_rgb(220, 70, 60),
    }
}

/// Un point du monde est-il à l'écran (dans le champ de la caméra) ?
fn on_screen(cam: &Camera, cam_tf: &GlobalTransform, p: Vec3) -> bool {
    if (p - cam_tf.translation()).dot(*cam_tf.forward()) <= 0.0 {
        return false;
    }
    cam.world_to_ndc(cam_tf, p).is_some_and(|n| n.x.abs() <= 1.0 && n.y.abs() <= 1.0)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn match_overlay(
    mut contexts: EguiContexts,
    screen: Res<State<AppState>>,
    settings: Res<Settings>,
    (keys, actions): (Res<ButtonInput<KeyCode>>, Res<Actions>),
    (mut chat, board, lobby, identity): (ResMut<Chat>, Res<Scoreboard>, Res<Lobby>, Res<PlayerIdentity>),
    local: Query<&GlobalTransform, With<LocalCar>>,
    others: Query<&GlobalTransform, (Or<(With<RemoteCar>, With<DrivenCar>)>, Without<LocalCar>)>,
    truck: Query<&GlobalTransform, With<Truck>>,
    cam: Query<(&Camera, &GlobalTransform), (With<Camera3d>, Without<crate::world::station_lights::MirrorCamera>)>,
    mut geom: Local<Option<MiniGeom>>,
) {
    let state = *screen.get();
    if !matches!(state, AppState::Playing | AppState::GameOver) {
        chat.typing = false;
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    let lay = layout();
    if geom.as_ref().is_none_or(|g| !Arc::ptr_eq(&g.layout, &lay)) {
        *geom = Some(MiniGeom::new(lay));
    }
    let g = geom.as_ref().unwrap();
    let screen_rect = ctx.screen_rect();

    // ── Mini-carte ──
    if settings.show_minimap {
        let origin = screen_rect.right_bottom() - egui::vec2(MAP_SIZE + MAP_MARGIN, MAP_SIZE + MAP_MARGIN);
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::new("minimap")));
        painter.rect_filled(egui::Rect::from_min_size(origin, egui::vec2(MAP_SIZE, MAP_SIZE)), 10.0_f32, egui::Color32::from_rgba_unmultiplied(15, 25, 15, 170));
        // le tracé, de la couleur de ses zones
        let width = (g.layout.half_w * 2.0 * g.scale).clamp(3.0, 14.0);
        for w in g.center.windows(2) {
            let (a, za) = w[0];
            painter.line_segment([g.to_map(origin, a), g.to_map(origin, w[1].0)], egui::Stroke::new(width, zone_color(za)));
        }
        // la ligne de départ
        painter.line_segment([g.to_map(origin, g.start.0), g.to_map(origin, g.start.1)], egui::Stroke::new(3.0_f32, egui::Color32::WHITE));
        // le camion : un « C » bleu
        if let Ok(t) = truck.get_single() {
            let p = g.to_map(origin, t.translation().xz());
            painter.text(p, egui::Align2::CENTER_CENTER, "C", egui::FontId::proportional(18.0), egui::Color32::from_rgb(60, 140, 255));
        }
        // les autres voitures (rouge), seulement celles qu'on voit à l'écran
        if let Ok((camera, cam_tf)) = cam.get_single() {
            for t in &others {
                let p = t.translation();
                if on_screen(camera, cam_tf, p + Vec3::Y * 0.6) {
                    let m = g.to_map(origin, p.xz());
                    painter.rect_filled(egui::Rect::from_center_size(m, egui::vec2(8.0, 8.0)), 1.0_f32, egui::Color32::from_rgb(235, 50, 45));
                }
            }
        }
        // nous : un carré vert
        if let Ok(t) = local.get_single() {
            let m = g.to_map(origin, t.translation().xz());
            painter.rect_filled(egui::Rect::from_center_size(m, egui::vec2(10.0, 10.0)), 1.0_f32, egui::Color32::from_rgb(60, 230, 70));
            painter.rect_stroke(egui::Rect::from_center_size(m, egui::vec2(10.0, 10.0)), 1.0_f32, egui::Stroke::new(1.0_f32, egui::Color32::BLACK), egui::StrokeKind::Outside);
        }
    }

    // ── Fil des éliminations (en haut à gauche) ──
    if !board.feed.is_empty() {
        egui::Area::new(egui::Id::new("killfeed")).anchor(egui::Align2::LEFT_TOP, [14.0, 14.0]).interactable(false).show(ctx, |ui| {
            for (ev, age) in &board.feed {
                // (la ligne s'efface pendant sa dernière seconde)
                let a = ((FEED_TIME - age).clamp(0.0, 1.0) * 255.0) as u8;
                let white = egui::Color32::from_rgba_unmultiplied(255, 255, 255, a);
                let name = |n: &str| egui::RichText::new(n).size(17.0).strong().color(white);
                egui::Frame::NONE.fill(egui::Color32::from_rgba_unmultiplied(0, 0, 0, a / 2)).inner_margin(egui::Margin::symmetric(8, 3)).corner_radius(4).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.label(name(&ev.killer));
                        if ev.kind == DeathKind::Truck {
                            ui.label(egui::RichText::new("C").size(17.0).strong().color(egui::Color32::from_rgba_unmultiplied(60, 140, 255, a)));
                        }
                        ui.label(egui::RichText::new("☠").size(18.0).color(white));
                        ui.label(name(&ev.victim));
                    });
                });
                ui.add_space(2.0);
            }
        });
    }

    // ── Chat (au-dessus de la mini-carte) ──
    let authority = matches!(lobby.role, LobbyRole::None | LobbyRole::Host);
    if settings.show_chat {
        // Entrée ouvre le chat (cette même touche n'envoie rien)
        let opened = !chat.typing && keys.just_pressed(KeyCode::Enter) && state == AppState::Playing;
        if opened {
            chat.typing = true;
        }
        let bottom = MAP_MARGIN + if settings.show_minimap { MAP_SIZE + 8.0 } else { 0.0 };
        egui::Area::new(egui::Id::new("game_chat")).anchor(egui::Align2::RIGHT_BOTTOM, [-MAP_MARGIN, -bottom]).show(ctx, |ui| {
            ui.set_width(CHAT_WIDTH);
            let typing = chat.typing;
            let n = chat.lines.len();
            let shown: Vec<(ChatLine, f32)> = chat.lines.iter().skip(n.saturating_sub(CHAT_LINES)).filter(|(_, age)| typing || *age < CHAT_SHOW_TIME).cloned().collect();
            if !shown.is_empty() || typing {
                egui::Frame::NONE.fill(egui::Color32::from_rgba_unmultiplied(0, 0, 0, if typing { 170 } else { 110 })).inner_margin(egui::Margin::same(6)).corner_radius(6).show(ui, |ui| {
                    ui.set_width(CHAT_WIDTH - 12.0);
                    for (l, _) in &shown {
                        chat_line(ui, l, 14.0);
                    }
                    if typing {
                        let edit = ui.add(egui::TextEdit::singleline(&mut chat.draft).hint_text("Message (Entrée : envoyer, Échap : annuler)").desired_width(f32::INFINITY).char_limit(CHAT_MAX_LEN));
                        edit.request_focus();
                        if !opened && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            let text = std::mem::take(&mut chat.draft);
                            chat.say(authority, &identity.pseudo, &text);
                            chat.typing = false;
                        } else if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                            chat.draft.clear();
                            chat.typing = false;
                        }
                    }
                });
            }
        });
    } else {
        chat.typing = false;
    }

    // ── Tableau des scores (tant que Tab est enfoncé) ──
    if actions.held(Action::Scores) && !chat.typing {
        scoreboard_window(ctx, &board);
    }
}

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

/// Le tableau des scores. Ses colonnes suivent le mode : les vies seulement
/// si elles sont comptées, les tours seulement dans un mode aux tours.
fn scoreboard_window(ctx: &egui::Context, board: &Scoreboard) {
    let rules = &active_mode().rules;
    let show_lives = rules.lives > 0;
    let show_laps = rules.win == WinRule::Laps;
    let mut rows: Vec<&ScoreEntry> = board.rows.values().collect();
    rows.sort_by(|a, b| {
        let key = |r: &ScoreEntry| if show_laps { r.laps as i64 } else { r.lives as i64 };
        key(b).cmp(&key(a)).then(b.kills.cmp(&a.kills)).then(a.deaths.cmp(&b.deaths))
    });
    egui::Area::new(egui::Id::new("scoreboard")).anchor(egui::Align2::CENTER_CENTER, [0.0, -40.0]).order(egui::Order::Foreground).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).fill(egui::Color32::from_rgba_unmultiplied(15, 15, 20, 235)).inner_margin(egui::Margin::same(16)).show(ui, |ui| {
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new(format!("Scores — {}", active_mode().name)).size(24.0).strong());
            });
            ui.add_space(8.0);
            let head = |t: &str| egui::RichText::new(t).size(16.0).strong().color(egui::Color32::from_rgb(200, 200, 210));
            let cell = |t: String| egui::RichText::new(t).size(17.0);
            egui::Grid::new("score_grid").num_columns(7).spacing([22.0, 6.0]).striped(true).show(ui, |ui| {
                ui.label(head("Bot"));
                ui.label(head("Joueur"));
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

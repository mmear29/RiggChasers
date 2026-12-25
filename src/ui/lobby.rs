//! Écrans de la partie en réseau : « Rejoindre une partie » (adresse de
//! l'hôte) et salle d'attente (joueurs, circuit, mode, voiture, prêt, départ).

use crate::*;
use bevy_egui::{egui, EguiContexts};

/// Adresse en cours de saisie (écran « Rejoindre »)
#[derive(Resource, Default)]
pub(crate) struct JoinAddress(pub(crate) Option<String>);

fn big(text: impl Into<String>, size: f32) -> egui::RichText {
    egui::RichText::new(text).size(size)
}

/// Fenêtre centrale commune aux deux écrans
fn panel(ctx: &egui::Context, id: &str, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    egui::Area::new(egui::Id::new(id)).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).order(egui::Order::Foreground).show(ctx, |ui| {
        egui::Frame::popup(ui.style()).inner_margin(egui::Margin::same(22)).show(ui, |ui| {
            ui.set_width(width);
            add(ui);
        });
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn join_ui(
    mut contexts: EguiContexts,
    mut net: ResMut<Net>,
    mut lobby: ResMut<Lobby>,
    mut address: ResMut<JoinAddress>,
    mut next: ResMut<NextState<AppState>>,
) {
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    let addr = address.0.get_or_insert_with(|| last_join_address(&net));
    panel(ctx, "join_panel", 520.0, |ui| {
        ui.vertical_centered(|ui| {
            ui.label(big("Rejoindre une partie", 30.0).strong());
        });
        ui.add_space(14.0);
        ui.label(big("Adresse de l'hôte (il la voit dans sa salle d'attente) :", 17.0));
        let busy = lobby.role == LobbyRole::Joining;
        let field = ui.add_enabled(!busy, egui::TextEdit::singleline(addr).hint_text("ex. 192.168.1.20 ou 100.101.102.103").font(egui::TextStyle::Heading).desired_width(f32::INFINITY));
        let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        ui.add_space(10.0);
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(big("Connexion à l'hôte...", 18.0));
            });
        } else if let Some(e) = &lobby.error {
            ui.label(big(e, 17.0).color(egui::Color32::from_rgb(255, 150, 120)));
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(!busy, egui::Button::new(big("Rejoindre", 22.0)).min_size(egui::vec2(160.0, 40.0))).clicked() || (enter && !busy) {
                let a = addr.clone();
                if let Err(e) = client_join(&mut net, &mut lobby, &a) {
                    lobby.error = Some(e);
                }
            }
            if ui.add(egui::Button::new(big("Retour", 22.0)).min_size(egui::vec2(120.0, 40.0))).clicked() {
                if lobby.active() {
                    leave(&mut net, &mut lobby, None);
                }
                lobby.error = None;
                next.set(AppState::ModeSelect);
            }
        });
        ui.add_space(8.0);
        ui.label(big("À distance : installez tous Tailscale (gratuit, tailscale.com) dans le même réseau. L'adresse de l'hôte commence alors par 100, et il n'y a rien à ouvrir sur sa box.", 14.0).weak());
    });
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn lobby_ui(
    mut contexts: EguiContexts,
    mut net: ResMut<Net>,
    mut lobby: ResMut<Lobby>,
    sel: Res<crate::editor::SelectedCircuit>,
    (identity, garage): (Res<PlayerIdentity>, Res<Garage>),
    mut host_ip: Local<Option<(f64, String, Option<String>)>>,
    (mut chat, settings): (ResMut<Chat>, Res<Settings>),
) {
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    let lobby = &mut *lobby;
    let is_host = lobby.role == LobbyRole::Host;
    if !matches!(lobby.role, LobbyRole::Host | LobbyRole::Client) {
        return;
    }
    // (relues toutes les 3 s : Tailscale peut être connecté après coup)
    let now = ctx.input(|i| i.time);
    if is_host && host_ip.as_ref().is_none_or(|h| now - h.0 > 3.0) {
        let ip = local_ip().map(|i| i.to_string()).unwrap_or_else(|| "?".into());
        let vpn = vpn_ip().map(|i| i.to_string()).filter(|v| *v != ip);
        *host_ip = Some((now, ip, vpn));
    }
    let (_, ip, vpn) = host_ip.clone().unwrap_or_default();
    panel(ctx, "lobby_panel", 760.0, |ui| {
        ui.vertical_centered(|ui| {
            ui.label(big("Salle d'attente", 30.0).strong());
            if is_host {
                let blue = egui::Color32::from_rgb(150, 220, 255);
                let mut line = |what: &str, address: &str| {
                    ui.horizontal(|ui| {
                        ui.label(big(format!("{what} :"), 17.0));
                        ui.label(big(address, 19.0).strong().color(blue));
                        if ui.button(big("Copier", 15.0)).clicked() {
                            ui.ctx().copy_text(address.to_string());
                        }
                    });
                };
                if let Some(vpn) = &vpn {
                    line("Amis à distance (Tailscale)", vpn);
                }
                line("Même maison (réseau local)", &ip);
                if vpn.is_none() {
                    ui.label(big("Amis à distance : installez tous Tailscale (gratuit) et connectez-le, ton adresse s'affichera ici.", 14.0).weak());
                }
            } else {
                ui.label(big(format!("Version du jeu {GAME_VERSION}"), 14.0).weak());
            }
        });
        ui.add_space(12.0);
        ui.columns(2, |cols| {
            // ── La partie : circuit et mode (choisis par l'hôte) ──
            let ui = &mut cols[0];
            ui.label(big("Partie", 20.0).strong());
            if is_host {
                let (mut circuit, mut mode) = (lobby.host_circuit.clone(), lobby.host_mode.clone());
                ui.horizontal(|ui| {
                    ui.label(big("Circuit :", 17.0));
                    let current = sel.list.iter().find(|(id, _)| *id == circuit).map_or(lobby.info.circuit.clone(), |(_, n)| n.clone());
                    egui::ComboBox::from_id_salt("lobby_circuit").width(200.0).selected_text(big(current, 17.0)).show_ui(ui, |ui| {
                        for (id, name) in &sel.list {
                            ui.selectable_value(&mut circuit, id.clone(), name);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(big("Mode :", 17.0));
                    let all = modes();
                    let current = all.iter().find(|m| m.id == mode).map_or("?".to_string(), |m| m.name.clone());
                    egui::ComboBox::from_id_salt("lobby_mode").width(200.0).selected_text(big(current, 17.0)).show_ui(ui, |ui| {
                        for m in all.iter() {
                            ui.selectable_value(&mut mode, m.id.clone(), &m.name).on_hover_text(&m.description);
                        }
                    });
                });
                let mut options_changed = false;
                ui.horizontal(|ui| {
                    ui.label(big("Manches :", 17.0));
                    options_changed = crate::ui::overlay::match_options_ui(ui, &mode);
                });
                // config de jeu (lois de la partie), envoyée à tous les joueurs
                let mut config = selected_config();
                ui.horizontal(|ui| {
                    ui.label(big("Config :", 17.0));
                    let list = list_configs();
                    egui::ComboBox::from_id_salt("lobby_config").width(200.0).selected_text(big(config_label(&config), 17.0)).show_ui(ui, |ui| {
                        ui.selectable_value(&mut config, String::new(), DEFAULT_CONFIG).on_hover_text("La config du jeu, telle qu'elle est dans le code");
                        for (id, name) in &list {
                            ui.selectable_value(&mut config, id.clone(), name);
                        }
                    })
                    .response
                    .on_hover_text("Les lois de la partie (conduite, dégâts, objets...) : tous les joueurs jouent avec la config de l'hôte");
                });
                let config_changed = config != selected_config();
                if config_changed {
                    select_config(&config);
                }
                if circuit != lobby.host_circuit || mode != lobby.host_mode || config_changed || options_changed {
                    host_set_content(lobby, &circuit, &mode);
                }
                // PNJ : simulés par l'hôte, ils roulent pour tout le monde
                ui.horizontal(|ui| {
                    ui.checkbox(&mut lobby.host_npc, big("Jouer avec des PNJ", 17.0));
                    ui.add_enabled_ui(lobby.host_npc, |ui| {
                        egui::ComboBox::from_id_salt("lobby_bots").width(50.0).selected_text(big(lobby.host_bot_count.to_string(), 17.0)).show_ui(ui, |ui| {
                            for n in 1..=MAX_NET_BOTS {
                                ui.selectable_value(&mut lobby.host_bot_count, n, n.to_string());
                            }
                        });
                    });
                });
            } else {
                ui.label(big(format!("Circuit : {}", lobby.info.circuit), 17.0));
                ui.label(big(format!("Mode : {}", lobby.info.mode), 17.0));
                if !lobby.info.config.is_empty() {
                    ui.label(big(format!("Config : {}", lobby.info.config), 17.0));
                }
                if lobby.info.bots > 0 {
                    ui.label(big(format!("PNJ : {}", lobby.info.bots), 17.0));
                }
            }
            ui.label(big(&lobby.info.mode_summary, 14.0));
            if !is_host {
                ui.add_space(6.0);
                for (k, name) in BLOB_NAMES.iter().enumerate() {
                    let p = lobby.progress(k);
                    let text = if p >= 1.0 { format!("✔ {name} reçu") } else { format!("Réception : {name} {:.0} %", p * 100.0) };
                    ui.label(big(text, 14.0).weak());
                }
            }
            // ── Les joueurs ──
            let ui = &mut cols[1];
            ui.label(big(format!("Joueurs ({}/{MAX_PLAYERS})", lobby.info.players.len()), 20.0).strong());
            for p in &lobby.info.players {
                let car = car_index(&p.car).map_or("?".to_string(), |m| look_name(m, &CarLook::unpack(p.look)));
                let state = if p.index == 0 {
                    "hôte"
                } else if !p.content {
                    "reçoit la partie..."
                } else if p.ready {
                    "✔ prêt"
                } else {
                    "pas prêt"
                };
                let me = Some(p.index) == net.my_index;
                let team = if lobby.info.teams { format!("  —  équipe {}", team_wish_name(p.team)) } else { String::new() };
                let text = big(format!("{}{}  —  {car}{team}  —  {state}", p.pseudo, if me { " (toi)" } else { "" }), 16.0);
                ui.label(if me { text.strong() } else { text });
            }
        });
        ui.add_space(14.0);
        ui.separator();
        // ── Notre voiture, prêt, départ ──
        ui.horizontal(|ui| {
            ui.label(big(format!("{} — ta voiture :", identity.pseudo), 18.0));
            let all = cars();
            // (celles du jeu, puis celles du garage)
            let choices = garage.choices();
            let current = car_index(&lobby.my_car).map_or("?".to_string(), |m| look_name(m, &lobby.my_look));
            let enabled = !lobby.info.playing || is_host;
            ui.add_enabled_ui(enabled && lobby.content_ready(), |ui| {
                egui::ComboBox::from_id_salt("lobby_car").width(260.0).selected_text(big(current, 18.0)).show_ui(ui, |ui| {
                    for (m, look) in choices {
                        let Some(c) = all.get(m as usize) else { continue };
                        if ui.selectable_label(lobby.my_car == c.id && lobby.my_look == look, look_name(m, &look)).clicked() {
                            (lobby.my_car, lobby.my_look) = (c.id.clone(), look);
                        }
                    }
                });
            });
            if lobby.info.teams {
                ui.label(big("Équipe :", 18.0));
                ui.add_enabled_ui(!lobby.info.playing, |ui| {
                    egui::ComboBox::from_id_salt("lobby_team").width(130.0).selected_text(big(team_wish_name(lobby.my_team), 18.0)).show_ui(ui, |ui| {
                        for wish in 0..=2 {
                            ui.selectable_value(&mut lobby.my_team, wish, team_wish_name(wish));
                        }
                    });
                });
            }
            if !is_host {
                let label = if lobby.my_ready { "☑ Prêt" } else { "☐ Prêt" };
                if ui.add_enabled(lobby.content_ready(), egui::Button::new(big(label, 20.0))).clicked() {
                    lobby.my_ready = !lobby.my_ready;
                }
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if is_host {
                let ok = all_ready(lobby);
                let start = ui.add_enabled(ok && !lobby.info.playing, egui::Button::new(big("Lancer la partie", 22.0)).min_size(egui::vec2(220.0, 42.0)));
                if start.clicked() {
                    host_start(lobby);
                }
                if !ok {
                    ui.label(big("En attente des joueurs pas encore prêts", 15.0).weak());
                }
            } else if lobby.info.playing && lobby.skip_epoch == Some(lobby.info.epoch) {
                ui.label(big("Une partie est en cours : tu joueras la suivante.", 16.0));
            } else if lobby.my_ready {
                ui.spinner();
                ui.label(big("En attente du lancement par l'hôte...", 16.0));
            }
        });
        // ── Chat du salon ──
        if settings.show_chat {
            ui.add_space(8.0);
            ui.separator();
            egui::ScrollArea::vertical().max_height(110.0).stick_to_bottom(true).auto_shrink([false, true]).show(ui, |ui| {
                for (l, _) in &chat.lines {
                    crate::ui::overlay::chat_line(ui, l, 15.0);
                }
            });
            ui.horizontal(|ui| {
                let edit = ui.add(egui::TextEdit::singleline(&mut chat.draft).hint_text("Écrire un message...").desired_width(560.0).char_limit(CHAT_MAX_LEN));
                let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.button(big("Envoyer", 16.0)).clicked() || enter {
                    let text = std::mem::take(&mut chat.draft);
                    chat.say(is_host, &identity.pseudo, &text);
                    if enter {
                        edit.request_focus();
                    }
                }
            });
        }
        ui.add_space(6.0);
        if ui.add(egui::Button::new(big(if is_host { "Fermer la partie" } else { "Quitter le salon" }, 18.0))).clicked() {
            leave(&mut net, lobby, None);
        }
    });
}

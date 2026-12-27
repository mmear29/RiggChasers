//! Écrans de la partie en réseau : « Rejoindre une partie » (adresse de
//! l'hôte) et salle d'attente (joueurs, circuit, mode, voiture, prêt, départ).

use super::big::*;
use super::pen::hud_fonts_ready;
use super::picker::{self, Pick, Picker};
use crate::*;
use bevy_egui::{egui, EguiContexts};

/// Adresse en cours de saisie (écran « Rejoindre »)
#[derive(Resource, Default)]
pub(crate) struct JoinAddress(pub(crate) Option<String>);

/// Un petit texte (explications)
fn small(ui: &mut egui::Ui, text: impl Into<String>, size: f32) {
    ui.add(egui::Label::new(words(text, size).color(SOFT)).wrap());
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
    if !hud_fonts_ready(ctx) {
        return;
    }
    let addr = address.0.get_or_insert_with(|| last_join_address(&net));
    page(ctx, "join_panel", 560.0, |ui, width| {
        ui.vertical_centered(|ui| ui.label(words("Rejoindre une partie", 30.0)));
        small(ui, "Adresse de l'hôte (il la voit dans sa salle d'attente) :", 17.0);
        let busy = lobby.role == LobbyRole::Joining;
        let edit = ui.add_enabled(!busy, field(addr, "ex. 192.168.1.20", width));
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(words("Connexion à l'hôte...", 18.0));
            });
        } else if let Some(e) = &lobby.error {
            ui.label(words(e, 17.0).color(egui::Color32::from_rgb(255, 150, 120)));
        }
        if button(ui, "Rejoindre", width, !busy) || (enter && !busy) {
            let a = addr.clone();
            if let Err(e) = client_join(&mut net, &mut lobby, &a) {
                lobby.error = Some(e);
            }
        }
        if button(ui, "Retour", width, true) {
            if lobby.active() {
                leave(&mut net, &mut lobby, None);
            }
            lobby.error = None;
            next.set(AppState::ModeSelect);
        }
        small(ui, "À distance : installez tous Tailscale (gratuit, tailscale.com) dans le même réseau. L'adresse de l'hôte commence alors par 100, et il n'y a rien à ouvrir sur sa box.", 14.0);
    });
}

/// Salle d'attente : à gauche la partie, à droite les joueurs (l'un sous
/// l'autre sur un téléphone debout)
#[allow(clippy::too_many_arguments)]
pub(crate) fn lobby_ui(
    mut contexts: EguiContexts,
    mut net: ResMut<Net>,
    mut lobby: ResMut<Lobby>,
    sel: Res<crate::editor::SelectedCircuit>,
    identity: Res<PlayerIdentity>,
    mut picker: ResMut<Picker>,
    mut host_ip: Local<Option<(f64, String, Option<String>)>>,
    (mut chat, settings): (ResMut<Chat>, Res<Settings>),
) {
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    let lobby = &mut *lobby;
    let is_host = lobby.role == LobbyRole::Host;
    // (une page de choix ouverte prend toute la place)
    if !matches!(lobby.role, LobbyRole::Host | LobbyRole::Client) || picker.open.is_some() || !hud_fonts_ready(ctx) {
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
    let tall = touch_portrait();
    page(ctx, "lobby_panel", 860.0, |ui, width| {
        ui.vertical_centered(|ui| ui.label(words("Salle d'attente", 30.0)));
        if is_host {
            let mut line = |what: &str, address: &str| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(words(format!("{what} :"), 15.0).color(SOFT));
                    ui.label(words(address, 20.0));
                    if ui.button(words("Copier", 17.0)).clicked() {
                        ui.ctx().copy_text(address.to_string());
                    }
                });
            };
            if let Some(vpn) = &vpn {
                line("Amis à distance", vpn);
            }
            line("Même maison", &ip);
            if vpn.is_none() {
                small(ui, "Amis à distance : installez tous Tailscale (gratuit) et connectez-le, ton adresse s'affichera ici.", 13.0);
            }
        } else {
            small(ui, format!("Version du jeu {GAME_VERSION}"), 14.0);
        }
        let mut pick = None;
        if tall {
            lobby_match(ui, width, lobby, &sel, &mut pick);
            lobby_players(ui, width, lobby, &net, &identity, &mut pick);
        } else {
            ui.columns(2, |cols| {
                let half = cols[0].available_width();
                lobby_match(&mut cols[0], half, lobby, &sel, &mut pick);
                lobby_players(&mut cols[1], half, lobby, &net, &identity, &mut pick);
                lobby_chat(&mut cols[1], half, &mut chat, &settings, is_host, &identity);
            });
        }
        if let Some(p) = pick {
            picker::open(&mut picker, p, &identity);
        }
        // ── Prêt, départ ──
        if is_host {
            let ok = all_ready(lobby);
            if button(ui, "Lancer la partie", width, ok && !lobby.info.playing) {
                host_start(lobby);
            }
            if !ok {
                small(ui, "En attente des joueurs pas encore prêts", 15.0);
            }
        } else {
            if button(ui, if lobby.my_ready { "☑  Prêt" } else { "☐  Prêt" }, width, lobby.content_ready()) {
                lobby.my_ready = !lobby.my_ready;
            }
            if lobby.info.playing && lobby.skip_epoch == Some(lobby.info.epoch) {
                small(ui, "Une partie est en cours : tu joueras la suivante.", 16.0);
            } else if lobby.my_ready {
                small(ui, "En attente du lancement par l'hôte...", 16.0);
            }
        }
        if button(ui, if is_host { "Fermer la partie" } else { "Quitter le salon" }, width, true) {
            leave(&mut net, lobby, None);
        }
        if tall {
            lobby_chat(ui, width, &mut chat, &settings, is_host, &identity);
        }
    });
}

fn lobby_chat(ui: &mut egui::Ui, width: f32, chat: &mut Chat, settings: &Settings, is_host: bool, identity: &PlayerIdentity) {
    if !settings.show_chat {
        return;
    }
    egui::ScrollArea::vertical().id_salt("salon_chat").max_height(110.0).stick_to_bottom(true).auto_shrink([false, true]).show(ui, |ui| {
        for (l, _) in &chat.lines {
            crate::ui::overlay::chat_line(ui, l, 15.0);
        }
    });
    ui.horizontal(|ui| {
        let edit = ui.add(field(&mut chat.draft, "Écrire un message...", width - 130.0).char_limit(CHAT_MAX_LEN));
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if ui.add(egui::Button::new(words("Envoyer", 18.0)).min_size(egui::vec2(116.0, 50.0))).clicked() || enter {
            let text = std::mem::take(&mut chat.draft);
            chat.say(is_host, &identity.pseudo, &text);
            if enter {
                edit.request_focus();
            }
        }
    });
}

/// La partie : choisie par l'hôte, montrée aux autres
fn lobby_match(ui: &mut egui::Ui, width: f32, lobby: &mut Lobby, sel: &crate::editor::SelectedCircuit, pick: &mut Option<Pick>) {
    ui.label(words("La partie", 20.0));
    if lobby.role == LobbyRole::Host {
        let circuit = sel.list.iter().find(|(id, _)| *id == lobby.host_circuit).map_or(lobby.info.circuit.clone(), |(_, n)| n.clone());
        let mut line = |ui: &mut egui::Ui, name: &str, value: &str, p: Pick| {
            if setting(ui, name, value, width, true) {
                *pick = Some(p);
            }
        };
        line(ui, "Circuit", &circuit, Pick::Circuit);
        if let Some(m) = mode_to_play(&lobby.host_mode) {
            line(ui, "Mode", &m.name, Pick::Mode);
            line(ui, "Manches", &rounds_label(m.rules.rounds), Pick::Rounds);
            if m.rules.win.optional_teams() && setting(ui, "Équipes", if m.rules.by_team { "oui" } else { "chacun pour soi" }, width, true) {
                let (circuit, mode) = (lobby.host_circuit.clone(), lobby.host_mode.clone());
                picker::toggle_teams(&mode);
                host_set_content(lobby, &circuit, &mode);
            }
        }
        // config de jeu (lois de la partie), envoyée à tous les joueurs
        line(ui, "Config", &config_label(&selected_config()), Pick::Config);
        // PNJ : simulés par l'hôte, ils roulent pour tout le monde
        line(ui, "PNJ", &if lobby.host_npc { lobby.host_bot_count.to_string() } else { "aucun".into() }, Pick::Bots);
    } else {
        let mut line = |name: &str, value: &str| {
            ui.horizontal_wrapped(|ui| {
                ui.label(words(format!("{name} :"), 16.0).color(SOFT));
                ui.label(words(value, 19.0));
            });
        };
        line("Circuit", &lobby.info.circuit);
        line("Mode", &lobby.info.mode);
        if !lobby.info.config.is_empty() {
            line("Config", &lobby.info.config);
        }
        if lobby.info.bots > 0 {
            line("PNJ", &lobby.info.bots.to_string());
        }
    }
    small(ui, &lobby.info.mode_summary, 14.0);
    if lobby.role != LobbyRole::Host {
        for (k, name) in BLOB_NAMES.iter().enumerate() {
            let p = lobby.progress(k);
            small(ui, if p >= 1.0 { format!("✔ {name} reçu") } else { format!("Réception : {name} {:.0} %", p * 100.0) }, 14.0);
        }
    }
}

/// Les joueurs, puis notre voiture et notre équipe
fn lobby_players(ui: &mut egui::Ui, width: f32, lobby: &Lobby, net: &Net, identity: &PlayerIdentity, pick: &mut Option<Pick>) {
    ui.label(words(format!("Joueurs ({}/{MAX_PLAYERS})", lobby.info.players.len()), 20.0));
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
        let text = words(format!("{}{}  —  {car}{team}  —  {state}", p.pseudo, if me { " (toi)" } else { "" }), 16.0);
        ui.add(egui::Label::new(if me { text } else { text.color(SOFT) }).wrap());
    }
    if setting(ui, "Pseudo", &identity.pseudo, width, !lobby.info.playing) {
        *pick = Some(Pick::Name);
    }
    let can = (!lobby.info.playing || lobby.role == LobbyRole::Host) && lobby.content_ready();
    let car = car_index(&lobby.my_car).map_or("?".to_string(), |m| look_name(m, &lobby.my_look));
    if setting(ui, "Voiture", &car, width, can) {
        *pick = Some(Pick::Car);
    }
    if lobby.info.teams && setting(ui, "Équipe", team_wish_name(lobby.my_team), width, !lobby.info.playing) {
        *pick = Some(Pick::Team);
    }
}

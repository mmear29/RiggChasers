//! « Rejoindre un ami » : l'adresse de l'hôte. Le salon lui-même est l'accueil
//! (`ui/home`).

use super::big::*;
use super::pen::hud_fonts_ready;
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
        ui.vertical_centered(|ui| ui.label(words("Rejoindre un ami", 30.0)));
        small(ui, "Adresse de l'hôte (il la voit dans « Inviter un ami ») :", 17.0);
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
            next.set(AppState::MainMenu);
        }
        small(ui, "À distance : installez tous Tailscale (gratuit, tailscale.com) dans le même réseau. L'adresse de l'hôte commence alors par 100, et il n'y a rien à ouvrir sur sa box.", 14.0);
    });
}

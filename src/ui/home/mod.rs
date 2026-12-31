//! L'accueil : un seul écran pour le menu principal et le salon en ligne, posé
//! sur le bac à sable (`src/sandbox`). À gauche le menu, en bas la partie
//! (mode, circuit, manches, PNJ), au milieu les voitures, avec le nom de
//! chacun. JOUER lance tout de suite ; « Inviter un ami » ouvre la partie en
//! ligne sans changer d'écran.
//!
//! Le dessin est dans `draw.rs` : il dit seulement ce qu'on demande (`Do`),
//! `home_actions` le fait.

pub(super) mod draw;

use super::picker::{self, Pick, Picker};
use crate::sandbox::set_busy;
use crate::*;
use bevy_egui::egui;

/// Ce qu'un bouton de l'accueil demande
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Do {
    Play,
    Local,
    Join,
    Garage,
    Progress,
    Editor,
    Settings,
    Quit,
    /// Voiture d'avant, d'après
    Car(i8),
    Emote,
    Pick(Pick),
    Teams,
    Ready,
    Invite,
    /// Liste des décors ; celui de cette place dans `SKIES`
    Skies,
    Sky(u8),
    /// Copier l'adresse (0 : à distance, 1 : même maison)
    Copy(u8),
    /// Rapport de plantage : le copier, l'ouvrir (téléphone : le partager)
    CopyReport,
    ShowReport,
    /// Ferme la partie en ligne, ou quitte le salon
    Leave,
    Close,
    /// Fond d'une fenêtre : ne fait rien, mais arrête les clics
    Nothing,
}

/// Fenêtre ouverte sur l'accueil
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub(crate) enum Page {
    #[default]
    None,
    Skies,
    Invite,
    Progress,
    /// Le jeu a planté la dernière fois (src/crash.rs)
    Report,
}

#[derive(Resource, Default)]
pub(crate) struct Home {
    pub(crate) page: Page,
    pub(crate) asked: Option<Do>,
    /// Bouton sous la souris, ou choisi à la manette
    over: Option<Do>,
    /// Manette : le menu est tenu (sinon on conduit), et ce bouton est choisi
    pad: bool,
    focus: Option<Do>,
    /// Images à laisser passer : l'appui qui a fermé une page ne compte pas ici
    quiet: u8,
    /// En train d'écrire un message
    pub(crate) typing: bool,
    /// Nos adresses (relues toutes les 3 s : Tailscale peut arriver après coup)
    address: Option<(f64, String, Option<String>)>,
    /// Images prêtes pour egui : ciels, cadeaux, emotes
    skies: Vec<egui::TextureId>,
    gifts: Vec<Option<egui::TextureId>>,
    emotes: Vec<Option<egui::TextureId>>,
    /// Le rapport de plantage montré, et ce qu'on vient d'en faire ; cherché
    /// une fois par lancement
    report: crate::crash::Told,
    report_note: &'static str,
    looked: bool,
}

impl Home {
    /// Une fenêtre prend l'écran : la voiture attend
    fn covers(&self) -> bool {
        matches!(self.page, Page::Invite | Page::Progress | Page::Report)
    }
}

/// L'écran d'accueil est-il celui-là ?
pub(crate) fn at_home(screen: Res<State<AppState>>) -> bool {
    matches!(screen.get(), AppState::MainMenu | AppState::Lobby)
}

/// Fait ce que l'accueil demande
#[allow(clippy::too_many_arguments)]
pub(crate) fn home_actions(
    mut commands: Commands,
    mut home: ResMut<Home>,
    (screen, mut next, mut ret): (Res<State<AppState>>, ResMut<NextState<AppState>>, ResMut<SettingsReturn>),
    (mut picker, identity, mut sel): (ResMut<Picker>, Res<PlayerIdentity>, ResMut<crate::editor::SelectedCircuit>),
    (mut net, mut lobby, mut chat): (ResMut<Net>, ResMut<Lobby>, ResMut<Chat>),
    (mut setup, mut active, mut mode, mut picked, mut play): (ResMut<MatchSetup>, ResMut<ActiveCircuit>, ResMut<ActiveModeId>, ResMut<CarChoice>, ResMut<LocalPlay>),
    (mut choice, garage, mut touch): (ResMut<LobbyChoice>, Res<Garage>, ResMut<TouchState>),
    (keys, actions, sandbox): (Res<ButtonInput<KeyCode>>, Res<Actions>, Res<crate::sandbox::Sandbox>),
    (models, mut meshes, mut materials): (Res<CarModels>, ResMut<Assets<Mesh>>, ResMut<Assets<StandardMaterial>>),
    mut local: Query<(Entity, &mut DrivenCar, &mut CarModel, &mut CarDamage, &mut PlayerProfile), With<LocalCar>>,
    mut exit: EventWriter<AppExit>,
) {
    let here = matches!(screen.get(), AppState::MainMenu | AppState::Lobby);
    if screen.is_changed() {
        (home.page, home.asked, home.typing) = (Page::None, None, false);
        if here {
            refresh_circuits(&mut sel, &active);
        }
    }
    if !here {
        return;
    }
    // (derrière l'écran de chargement, rien ne répond)
    if screen.is_changed() || picker.open.is_some() || sandbox.cover(screen.get()) > 0.5 {
        home.quiet = 3;
    }
    home.quiet = home.quiet.saturating_sub(1);
    // le jeu a planté la dernière fois : on le dit dès que l'accueil se voit
    if !home.looked && *screen.get() == AppState::MainMenu && sandbox.cover(screen.get()) <= 0.0 {
        home.looked = true;
        if let Some(path) = crate::crash::unseen().filter(|_| !cfg!(feature = "banc") || std::env::var("BANC_RAPPORT").is_ok()) {
            (home.report, home.page, home.report_note) = (crate::crash::told(path), Page::Report, "");
        }
    }
    let free = picker.open.is_none() && !home.typing && home.quiet == 0;
    // Échap, ou le bouton « retour » : ferme la fenêtre
    if free && home.page != Page::None && (keys.just_pressed(KeyCode::Escape) || actions.pad_back) {
        home.asked = Some(Do::Close);
    }
    if free && home.asked.is_none() && keys.just_pressed(KeyCode::KeyG) {
        home.asked = Some(Do::Garage);
    }
    set_busy(picker.open.is_some() || home.typing || home.covers() || home.pad || sandbox.cover(screen.get()) > 0.5);
    let Some(asked) = home.asked.take().filter(|_| sandbox.cover(screen.get()) <= 0.5) else { return };
    match asked {
        Do::Nothing => {}
        Do::Play if lobby.role == LobbyRole::Host => {
            if all_ready(&lobby) && !lobby.info.playing {
                host_start(&mut lobby);
            }
        }
        Do::Play if lobby.active() => {}
        Do::Play => {
            // partie locale : pas de réseau, on est « l'hôte » de sa partie
            (net.enabled, net.role, net.my_index) = (false, Role::Host, Some(0));
            net.remote.clear();
            match load_circuit(&sel.id) {
                Ok(data) => active.set(&sel.id, data),
                Err(e) => {
                    warn!("Circuit {} : {e} (circuit de base à la place)", sel.id);
                    active.set(BASE_CIRCUIT_ID, CircuitData::base());
                }
            }
            // (le mode avant que les vies soient distribuées)
            mode.set(&sel.mode);
            set_testing(false);
            setup.start_match();
            next.set(AppState::Playing);
            let (model, look) = choice.car(&garage);
            picked.0 = Some(model);
            if let Ok((entity, mut car, mut car_model, mut damage, mut profile)) = local.get_single_mut() {
                prepare_local_car(&mut commands, entity, (&mut car, &mut car_model, &mut damage, &mut profile), &models, &mut meshes, &mut materials, model, look, 0);
            }
        }
        Do::Local => {
            play.seats.clear();
            next.set(AppState::LocalLobby);
        }
        Do::Join => {
            lobby.error = None;
            next.set(AppState::Join);
        }
        Do::Garage => next.set(AppState::Garage),
        Do::Editor => next.set(AppState::EditorMenu),
        Do::Settings => {
            ret.0 = *screen.get();
            next.set(AppState::Settings);
        }
        Do::Quit => {
            exit.send(AppExit::Success);
        }
        Do::Car(step) => {
            let n = choice.at(&garage) as i32 + step as i32;
            choice.take(&garage, n);
        }
        Do::Emote => touch.emote = true,
        Do::Pick(p) => picker::open(&mut picker, p, &identity),
        Do::Teams => {
            let id = if lobby.active() { lobby.host_mode.clone() } else { sel.mode.clone() };
            picker::toggle_teams(&id);
            if lobby.role == LobbyRole::Host {
                let circuit = lobby.host_circuit.clone();
                host_set_content(&mut lobby, &circuit, &id);
            }
        }
        Do::Ready => {
            if lobby.role == LobbyRole::Client && lobby.content_ready() {
                lobby.my_ready = !lobby.my_ready;
            }
        }
        Do::Invite => {
            if !lobby.active() {
                match host_create(&mut net, &mut lobby, &sel.id, &sel.mode) {
                    Ok(()) => {
                        // (les PNJ choisis restent, dans la limite du réseau)
                        lobby.host_npc = setup.npc;
                        lobby.host_bot_count = setup.bots.clamp(1, MAX_NET_BOTS);
                        next.set(AppState::Lobby);
                    }
                    Err(e) => lobby.error = Some(e),
                }
            }
            if lobby.role == LobbyRole::Host {
                home.page = Page::Invite;
            }
        }
        Do::Skies => home.page = if home.page == Page::Skies { Page::None } else { Page::Skies },
        Do::Sky(n) => {
            if let Some(sky) = SKIES.get(n as usize) {
                choice.sky = sky.id.into();
                choice.save();
            }
        }
        Do::Progress => home.page = Page::Progress,
        // (fait en dessinant : seul egui a le presse-papiers)
        Do::Copy(_) => {}
        Do::CopyReport => home.report_note = "Copié : colle-le dans un message.",
        Do::ShowReport => home.report.show(),
        Do::Leave => {
            home.page = Page::None;
            leave(&mut net, &mut lobby, None);
            chat.clear();
        }
        Do::Close => {
            if home.page == Page::Report {
                home.report.dismiss();
            }
            home.page = Page::None;
        }
    }
}

/// Relit la liste des circuits ; celui où l'on vient de jouer reste choisi
pub(crate) fn refresh_circuits(sel: &mut crate::editor::SelectedCircuit, active: &ActiveCircuit) {
    sel.list = list_circuits();
    if sel.list.iter().any(|(id, _)| *id == active.id) {
        sel.id = active.id.clone();
    }
    if !sel.list.iter().any(|(id, _)| *id == sel.id) {
        sel.id = BASE_CIRCUIT_ID.into();
    }
}

pub(crate) struct HomePlugin;

impl Plugin for HomePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Home>()
            .add_systems(Update, home_actions.after(crate::net::session::lobby_transitions).after(super::menus::escape_menu).before(super::picker::pick_actions))
            .add_systems(Update, draw::home_ui.after(home_actions).after(super::menus::rebuild_screen_ui).run_if(at_home).run_if(resource_exists::<bevy_egui::EguiUserTextures>));
    }
}

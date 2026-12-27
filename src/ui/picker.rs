//! « Choisir dans une liste » : une page entière de gros boutons, la même pour
//! le circuit, le mode, les manches, les PNJ... dans tous les écrans, sur PC
//! et sur téléphone. Et la page où l'on écrit son pseudo.

use super::scroll::Scroller;
use crate::*;
use bevy_egui::egui;

/// Ce qu'on choisit
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pick {
    Circuit,
    Mode,
    Rounds,
    Bots,
    Config,
    /// Salon en ligne : notre voiture, notre équipe
    Car,
    Team,
    Name,
}

/// La liste ouverte (elle remplace l'écran, le temps de choisir)
#[derive(Resource, Default)]
pub(crate) struct Picker {
    pub(crate) open: Option<Pick>,
    /// Pseudo en cours de saisie
    draft: String,
    /// Entrée (ou OK sur le clavier du téléphone) : c'est écrit
    enter: bool,
}

/// Une ligne de la liste : nom, explication, choisi ou non
type Line = (String, String, bool);

/// Ce qu'on choisit, d'où que l'on vienne : écran « Nouvelle partie » ou salon
pub(crate) struct Choices<'a> {
    pub(crate) sel: &'a crate::editor::SelectedCircuit,
    pub(crate) setup: &'a MatchSetup,
    pub(crate) lobby: &'a Lobby,
    pub(crate) garage: &'a Garage,
}

impl Choices<'_> {
    fn online(&self) -> bool {
        self.lobby.active()
    }
    pub(crate) fn mode(&self) -> &str {
        if self.online() { &self.lobby.host_mode } else { &self.sel.mode }
    }

    fn lines(&self, pick: Pick) -> Vec<Line> {
        match pick {
            Pick::Circuit => {
                let now = if self.online() { &self.lobby.host_circuit } else { &self.sel.id };
                self.sel.list.iter().map(|(id, name)| (name.clone(), String::new(), id == now)).collect()
            }
            Pick::Mode => modes().iter().map(|m| (m.name.clone(), m.description.clone(), m.id == self.mode())).collect(),
            Pick::Rounds => {
                let now = mode_to_play(self.mode()).map(|m| m.rules.rounds);
                let note = |n: u8| if n > 1 { format!("Il faut en gagner {}", n / 2 + 1) } else { String::new() };
                ROUNDS.iter().map(|n| (rounds_label(*n), note(*n), Some(*n) == now)).collect()
            }
            Pick::Bots => {
                let (now, most) = if self.online() {
                    (if self.lobby.host_npc { self.lobby.host_bot_count } else { 0 }, MAX_NET_BOTS)
                } else {
                    (if self.setup.npc { self.setup.bots } else { 0 }, MAX_SOLO_BOTS)
                };
                (0..=most).map(|n| (if n == 0 { "Aucun PNJ".to_string() } else { format!("{n} PNJ") }, String::new(), n == now)).collect()
            }
            Pick::Config => {
                let now = selected_config();
                config_ids().into_iter().map(|id| (config_label(&id), String::new(), id == now)).collect()
            }
            Pick::Car => {
                let mine = |m: u8, l: &CarLook| car_index(&self.lobby.my_car) == Some(m) && self.lobby.my_look == *l;
                self.garage.choices().into_iter().map(|(m, l)| (look_name(m, &l), String::new(), mine(m, &l))).collect()
            }
            Pick::Team => (0..=2).map(|t| (format!("Équipe {}", team_wish_name(t)), String::new(), t == self.lobby.my_team)).collect(),
            Pick::Name => Vec::new(),
        }
    }
}

/// « Par défaut » d'abord, puis les configs enregistrées
fn config_ids() -> Vec<String> {
    std::iter::once(String::new()).chain(list_configs().into_iter().map(|(id, _)| id)).collect()
}

/// Dessine la page de la liste ouverte
pub(crate) fn spawn_picker(commands: &mut Commands, f: &HudFonts, pick: Pick, choices: &Choices) {
    let title = match pick {
        Pick::Circuit => "Circuit",
        Pick::Mode => "Mode de jeu",
        Pick::Rounds => "Manches",
        Pick::Bots => "PNJ à affronter",
        Pick::Config => "Config de jeu",
        Pick::Car => "Ta voiture",
        Pick::Team => "Ton équipe",
        Pick::Name => "Ton pseudo",
    };
    let tall = touch_portrait();
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: Val::Px(12.0),
                padding: UiRect::axes(Val::Px(8.0), Val::Px(if tall { 36.0 } else { 22.0 })),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.04, 0.08, 0.82)),
            GlobalZIndex(10),
            ScreenUi,
        ))
        .with_children(|p| {
            menu_title(p, f, title, 42.0);
            if pick == Pick::Name {
                // (la case où l'on écrit : `name_ui`)
                p.spawn(Node { height: Val::Px(NAME_ROOM), flex_shrink: 0.0, ..default() });
                menu_note(p, f, "De 2 à 20 caractères. Les autres joueurs le voient en course et au salon.");
                menu_button(p, f, "Valider", MenuAction::Picked(0));
                menu_button(p, f, "Annuler", MenuAction::ClosePick);
                return;
            }
            p.spawn((
                Node { flex_grow: 1.0, flex_basis: Val::Px(0.0), min_height: Val::Px(0.0), width: Val::Percent(100.0), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, overflow: Overflow::scroll_y(), ..default() },
                Scroller("liste"),
                ScrollPosition::default(),
            ))
            .with_children(|list| {
                list.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(10.0), margin: UiRect::vertical(Val::Auto), flex_shrink: 0.0, ..default() }).with_children(|c| {
                    for (k, (name, note, on)) in choices.lines(pick).iter().enumerate() {
                        menu_line_button(c, f, name, note, *on, MenuAction::Picked(k as u16));
                    }
                });
            });
            menu_button(p, f, "Retour", MenuAction::ClosePick);
        });
}

/// Hauteur gardée pour la case du pseudo
const NAME_ROOM: f32 = 76.0;

/// Clics dans la liste, et ouverture depuis les menus
#[allow(clippy::too_many_arguments)]
pub(crate) fn pick_actions(
    buttons: Query<(&Interaction, &MenuAction), Changed<Interaction>>,
    (keys, actions, screen): (Res<ButtonInput<KeyCode>>, Res<Actions>, Res<State<AppState>>),
    mut picker: ResMut<Picker>,
    mut sel: ResMut<crate::editor::SelectedCircuit>,
    mut setup: ResMut<MatchSetup>,
    mut lobby: ResMut<Lobby>,
    garage: Res<Garage>,
    mut profile: ResMut<PlayerIdentity>,
) {
    if screen.is_changed() && picker.open.is_some() {
        picker.open = None;
    }
    if picker.open.is_some() && (keys.just_pressed(KeyCode::Escape) || actions.pad_back) {
        picker.open = None;
        return;
    }
    let clicked = buttons.iter().find(|(i, a)| **i == Interaction::Pressed && matches!(a, MenuAction::OpenPick(_) | MenuAction::Picked(_) | MenuAction::ClosePick | MenuAction::ToggleTeams));
    let action = match clicked {
        Some((_, a)) => *a,
        None if std::mem::take(&mut picker.bypass_change_detection().enter) => MenuAction::Picked(0),
        None => return,
    };
    let online = lobby.active();
    match action {
        MenuAction::OpenPick(p) => open(&mut picker, p, &profile),
        MenuAction::ClosePick => picker.open = None,
        MenuAction::ToggleTeams => {
            toggle_teams(if online { &lobby.host_mode } else { &sel.mode });
            setup.set_changed();
        }
        MenuAction::Picked(k) => {
            let k = k as usize;
            let Some(pick) = picker.open.take() else { return };
            // (hôte : ce que les autres joueurs reçoivent change aussi)
            let mut share = false;
            match pick {
                Pick::Circuit => {
                    let Some((id, _)) = sel.list.get(k).cloned() else { return };
                    if online { lobby.host_circuit = id } else { sel.id = id }
                    share = true;
                }
                Pick::Mode => {
                    let Some(id) = modes().get(k).map(|m| m.id.clone()) else { return };
                    if online { lobby.host_mode = id } else { sel.mode = id }
                    share = true;
                }
                Pick::Rounds => {
                    set_match_options(MatchOptions { rounds: ROUNDS.get(k).copied(), ..match_options() });
                    share = true;
                }
                Pick::Config => {
                    if let Some(id) = config_ids().get(k) {
                        select_config(id);
                    }
                    share = true;
                }
                Pick::Bots if online => {
                    lobby.host_npc = k > 0;
                    lobby.host_bot_count = (k as u8).clamp(1, MAX_NET_BOTS);
                }
                Pick::Bots => {
                    setup.npc = k > 0;
                    if k > 0 {
                        setup.bots = (k as u8).min(MAX_SOLO_BOTS);
                    }
                }
                Pick::Car => {
                    if let Some((m, look)) = garage.choices().get(k).copied() {
                        (lobby.my_car, lobby.my_look) = (car_def(m).id.clone(), look);
                    }
                }
                Pick::Team => lobby.my_team = k as u8,
                Pick::Name => {
                    let name = clean_pseudo(&picker.draft);
                    if name != profile.pseudo {
                        profile.pseudo = name;
                        profile.save();
                    }
                }
            }
            if share && lobby.role == LobbyRole::Host {
                let (circuit, mode) = (lobby.host_circuit.clone(), lobby.host_mode.clone());
                host_set_content(&mut lobby, &circuit, &mode);
            }
        }
        _ => {}
    }
}

pub(crate) fn open(picker: &mut Picker, pick: Pick, profile: &PlayerIdentity) {
    picker.open = Some(pick);
    picker.draft = profile.pseudo.clone();
    picker.enter = false;
}

/// En équipes, ou chacun pour soi (modes qui ont le choix)
pub(crate) fn toggle_teams(mode: &str) {
    if let Some(m) = mode_to_play(mode) {
        set_match_options(MatchOptions { by_team: Some(!m.rules.by_team), ..match_options() });
    }
}

/// La case où l'on écrit son pseudo (egui : c'est lui qui sait lire le
/// clavier, celui du téléphone compris)
pub(crate) fn name_ui(mut contexts: bevy_egui::EguiContexts, mut picker: ResMut<Picker>, mut was: Local<bool>) {
    let on = picker.open == Some(Pick::Name);
    let first = on && !std::mem::replace(&mut *was, on);
    if !on {
        return;
    }
    let Some(ctx) = contexts.try_ctx_mut() else { return };
    if !super::pen::hud_fonts_ready(ctx) {
        *was = false;
        return;
    }
    let width = (ctx.screen_rect().width() - 40.0).min(430.0);
    let top = if touch_portrait() { 36.0 } else { 22.0 } + 42.0 * 1.2 + 6.0 + 12.0;
    egui::Area::new(egui::Id::new("pseudo")).anchor(egui::Align2::CENTER_TOP, [0.0, top]).order(egui::Order::Foreground).show(ctx, |ui| {
        super::big::theme(ui);
        let draft = &mut picker.bypass_change_detection().draft;
        let edit = ui.add(super::big::field(draft, "Ton pseudo", width).char_limit(20));
        if first {
            edit.request_focus();
        }
        if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            picker.bypass_change_detection().enter = true;
        }
    });
}

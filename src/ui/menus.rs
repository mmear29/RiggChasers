//! Menus : principal, paramètres, choix du mode, game over.

use crate::*;

/// Racine de l'interface de l'écran en cours (retirée à chaque changement d'écran)
#[derive(Component)]
pub(crate) struct ScreenUi;

#[derive(Component, Clone, Copy)]
pub(crate) enum MenuAction {
    Play,
    OpenSettings,
    Quit,
    CloseSettings,
    ToggleHud,
    Solo,
    Multi,
    BackToMain,
    BackToModes,
    Replay,
}

/// Reconstruit l'interface quand l'écran change
pub(crate) fn rebuild_screen_ui(
    mut commands: Commands,
    screen: Res<State<AppState>>,
    settings: Res<Settings>,
    net: Res<Net>,
    fonts: Res<HudFonts>,
    asset_server: Res<AssetServer>,
    old: Query<Entity, With<ScreenUi>>,
) {
    if !screen.is_changed() && !settings.is_changed() {
        return;
    }
    for e in &old {
        commands.entity(e).despawn_recursive();
    }
    let f = &*fonts;
    match screen.get() {
        AppState::MainMenu => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Ring Racers", 64.0);
                menu_button(p, f, "Jouer", MenuAction::Play);
                menu_button(p, f, "Paramètres", MenuAction::OpenSettings);
                menu_button(p, f, "Quitter", MenuAction::Quit);
            });
        }
        AppState::Settings => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Paramètres", 48.0);
                let mark = if settings.hide_hud { "☑" } else { "☐" };
                menu_button(p, f, &format!("{mark}  Masquer le HUD"), MenuAction::ToggleHud);
                menu_note(p, f, "La barre de vie et les objets restent affichés");
                menu_button(p, f, "Fermer", MenuAction::CloseSettings);
            });
        }
        AppState::ModeSelect => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Mode de jeu", 48.0);
                menu_button(p, f, "Solo", MenuAction::Solo);
                menu_note(p, f, "Toi et le camion");
                menu_button(p, f, "Multijoueur", MenuAction::Multi);
                let how = match net.launch_role {
                    Role::Host => format!("Tu héberges la partie (port UDP {PORT})"),
                    Role::Client(addr) => format!("Connexion à l'hôte {addr}"),
                };
                menu_note(p, f, &how);
                menu_button(p, f, "Retour", MenuAction::BackToMain);
            });
        }
        AppState::CarSelect => spawn_car_menu(&mut commands, &asset_server, f),
        AppState::GameOver => {
            menu_root(&mut commands).with_children(|p| {
                menu_title(p, f, "Plus de vies !", 56.0);
                menu_button(p, f, "Rejouer", MenuAction::Replay);
                menu_button(p, f, "Menu principal", MenuAction::BackToMain);
            });
        }
        AppState::Playing => {}
    }
}

/// Clics sur les boutons des menus (et effet de survol)
pub(crate) fn menu_actions(
    mut commands: Commands,
    ui: Res<UiSounds>,
    mut next_screen: ResMut<NextState<AppState>>,
    mut settings: ResMut<Settings>,
    mut net: ResMut<Net>,
    mut choice: ResMut<CarChoice>,
    mut exit: EventWriter<AppExit>,
    mut buttons: Query<(&Interaction, &MenuAction, &mut BackgroundColor, &mut BorderColor), Changed<Interaction>>,
    mut local: Query<&mut LocalCar>,
) {
    for (interaction, action, mut bg, mut border) in &mut buttons {
        match *interaction {
            Interaction::Hovered => {
                bg.0 = MENU_BUTTON_HOVER;
                border.0 = Color::WHITE;
                play_ui(&mut commands, &ui.hover, 0.35);
            }
            Interaction::None => {
                bg.0 = MENU_BUTTON_BG;
                border.0 = Color::srgba(1.0, 1.0, 1.0, 0.3);
            }
            Interaction::Pressed => {
                // son de clic (ou de case à cocher) pour tous les boutons
                let snd = if matches!(*action, MenuAction::ToggleHud) { &ui.toggle } else { &ui.click };
                play_ui(&mut commands, snd, 0.6);
                match *action {
                MenuAction::Play => next_screen.set(AppState::ModeSelect),
                MenuAction::OpenSettings => next_screen.set(AppState::Settings),
                MenuAction::CloseSettings => next_screen.set(AppState::MainMenu),
                MenuAction::ToggleHud => settings.hide_hud = !settings.hide_hud,
                MenuAction::Quit => {
                    exit.send(AppExit::Success);
                }
                MenuAction::Solo => {
                    // Partie locale : pas de réseau, on est "l'hôte" de sa propre partie
                    // (c'est lui qui fait vivre roquettes et flaques d'huile)
                    net.enabled = false;
                    net.role = Role::Host;
                    net.my_index = Some(0);
                    net.remote.clear();
                    next_screen.set(AppState::CarSelect);
                }
                MenuAction::Multi => {
                    net.role = net.launch_role;
                    net.my_index = if matches!(net.role, Role::Host) { Some(0) } else { None };
                    net.enabled = true;
                    next_screen.set(AppState::CarSelect);
                }
                MenuAction::BackToModes => next_screen.set(AppState::ModeSelect),
                MenuAction::BackToMain => {
                    // On quitte la partie : réseau coupé, plus d'autres joueurs ni d'objets
                    net.enabled = false;
                    net.remote.clear();
                    net.peers.clear();
                    net.oil.clear();
                    net.rockets.clear();
                    choice.0 = None;
                    next_screen.set(AppState::MainMenu);
                }
                MenuAction::Replay => {
                    if let Ok(mut car) = local.get_single_mut() {
                        car.placed_as = None; // retour sur la grille, 3 vies, chrono à zéro
                    }
                    next_screen.set(AppState::Playing);
                }
                }
            }
        }
    }
}
